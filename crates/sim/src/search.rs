//! An agent that plays games to the end in its head: a determinized Monte Carlo search.
//!
//! For each decision it samples what it can't see, answers in each of several ways, and lets rules
//! of thumb (see `quick`) play on for everybody. It takes the answer after which it did best on
//! average. All answers get the same samples and the same luck, so that they are compared and not
//! the draws. Half of them are given up each round, so that most games go to the best ones.
//!
//! Such a search believes that it will know in each sample what it can't know in the real game, so
//! it doesn't see what there is to gain from hiding or finding out something.

use crate::{
    agent::{Agent, Seat},
    heuristic::Heuristic,
    quick::{self, Pace},
    worth::{WIN, worth},
};
use mtg_engine::{
    Game,
    decision::{Answer, Choice, Decision, Kind, Next, Pick, Reason},
    rng::Rng,
    types::PlayerId,
};

/// How many turns a game is played on for, before it is judged by what everybody has.
const TURNS: u32 = 6;
/// How many answers, if the turns take that long.
const LENGTH: usize = 1500;
/// How much better something else must do than what the heuristic player would do, as a chance of
/// winning, and in standard errors of the difference.
const DOUBT: f64 = 0.01;
const ERRORS: f64 = 1.0;
/// What a lead has to be worth for a good chance of winning (about 73%).
const LEAD: f64 = 8.0;
/// How many ways to attack or block it looks at.
const WAYS: usize = 10;

pub struct MonteCarlo {
    rng: Rng,
    /// How many games it plays for one decision, about.
    playouts: u32,
    /// It suggests what to look at.
    adviser: Heuristic,
}

impl MonteCarlo {
    pub fn new(seed: u64, playouts: u32) -> Self {
        MonteCarlo { rng: Rng::new(seed, 1), playouts, adviser: Heuristic::new(seed) }
    }

    /// How likely this player is to win after this answer, and those of a plan as long as it is asked
    /// for them, from one game.
    fn play_out(
        mut g: Game,
        me: PlayerId,
        answer: &Answer,
        plan: &[(Decision, Answer)],
        seed: u64,
    ) -> f64 {
        let mut rng = Rng::new(seed, 2);
        if g.submit(answer.clone()).is_err() {
            return 0.0;
        }
        g.run();
        for (d, a) in plan {
            if g.decision() != Some(d) || g.submit(a.clone()).is_err() {
                break;
            }
            g.run();
        }
        let end = g.turn().number + TURNS;
        for _ in 0..LENGTH {
            if g.decision().is_none() || g.turn().number >= end {
                break;
            }
            let a = quick::answer(&g, Pace::Play, &mut rng);
            // It is made to fit the question.
            if g.submit(a).is_err() {
                break;
            }
            g.run();
        }
        let lead = worth(&g, me);
        if lead.abs() >= WIN { f64::from(lead > 0.0) } else { 1.0 / (1.0 + (-lead / LEAD).exp()) }
    }

    /// The best of these answers. The first one is what the heuristic player would do. Another one
    /// has to be better by more than what could well be luck.
    fn best(&mut self, seat: &Seat, tries: Vec<Answer>) -> Answer {
        let me = seat.player();
        // What came of each in each game. All of them have the same games.
        let mut chances: Vec<Vec<f64>> = vec![vec![]; tries.len()];
        // What the first one is meant to lead to: a target, for example.
        let plan = self.adviser.plan();
        let mut others: Vec<usize> = (1..tries.len()).collect();
        let rounds = others.len().next_power_of_two().trailing_zeros() + 1;
        for _ in 0..rounds {
            let each = (self.playouts / (rounds * (others.len() as u32 + 1))).max(1);
            for _ in 0..each {
                let (world, luck) = (self.rng.next_u64(), self.rng.next_u64());
                let g = seat.sample(world);
                // The first one always plays, for comparison.
                for i in std::iter::once(&0).chain(&others) {
                    let plan = if *i == 0 { &plan[..] } else { &[] };
                    chances[*i].push(Self::play_out(g.clone(), me, &tries[*i], plan, luck));
                }
            }
            others.sort_by(|a, b| mean(&chances[*b]).total_cmp(&mean(&chances[*a])).then(a.cmp(b)));
            others.truncate(others.len().div_ceil(2));
        }
        let last = others[0];
        let gains = chances[last].iter().zip(&chances[0]).map(|(a, b)| a - b);
        let gains: Vec<f64> = gains.collect();
        let gain = mean(&gains);
        let n = gains.len() as f64;
        let spread = gains.iter().map(|x| (x - gain).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
        let better = gain > DOUBT.max(ERRORS * (spread / n).sqrt());
        tries[if better { last } else { 0 }].clone()
    }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// Other ways to attack or block than this one: not at all, with everything, and with one creature
/// more or less.
fn other_ways(d: &Decision, this: &Answer) -> Vec<Answer> {
    let does = |p: &Pick| matches!(p, Pick::Attack(..) | Pick::Block { .. });
    let mut picks = vec![];
    match (&d.kind, this) {
        (Kind::Attack(all), Answer::Attack(_)) => {
            picks.extend(all.pairs.iter().map(|(a, e)| Pick::Attack(*a, *e)));
        }
        (Kind::Block(all), Answer::Block(_)) => {
            let object = |(b, e): &(_, mtg_engine::types::Entity)| {
                Some(Pick::Block { blocker: *b, attacker: e.object()? })
            };
            picks.extend(all.pairs.iter().filter_map(object));
        }
        _ => return vec![],
    }
    let has = |p: &Pick| match (p, this) {
        (Pick::Attack(a, e), Answer::Attack(v)) => v.contains(&(*a, *e)),
        (Pick::Block { blocker, attacker }, Answer::Block(v)) => v.contains(&(*blocker, *attacker)),
        _ => false,
    };
    let score = |yes: bool| if yes { 1.0 } else { -1.0 };
    let mut out =
        vec![quick::pick(d, |p, _| score(!does(p))), quick::pick(d, |p, _| score(does(p)))];
    for changed in picks {
        out.push(quick::pick(d, |p, _| {
            if *p == changed { 2.0 * score(!has(p)) } else { score(has(p) || !does(p)) }
        }));
    }
    out
}

impl Agent for MonteCarlo {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let d = seat.decision();
        if let Next::Done(only) = d.next(&[]) {
            return only;
        }
        let first = self.adviser.decide(seat);
        let mut others = match (&d.kind, &first) {
            (Kind::Attack(_) | Kind::Block(_), _) if !self.adviser.is_repeating() => {
                other_ways(d, &first)
            }
            // Lands are played as the adviser says. And if it doesn't find anything worth doing,
            // nothing is done: the rules of thumb use up cards too early in the games it plays in
            // its head, so that they would make it look good to waste one now.
            (Kind::Choose { options, .. }, Answer::Choose(i))
                if matches!(
                    options[*i],
                    Choice::PlayLand(_) | Choice::PlayBack(_) | Choice::Pass
                ) =>
            {
                return first;
            }
            _ => {
                let g = seat.sample(self.rng.next_u64());
                self.adviser.candidates(&g, d).unwrap_or_default()
            }
        };
        if d.reason == Reason::Priority
            && let Kind::Choose { options, .. } = &d.kind
            && let Some(pass) = options.iter().position(|c| *c == Choice::Pass)
        {
            others.insert(0, Answer::Choose(pass));
        }
        let mut tries = vec![first.clone()];
        for a in others {
            if tries.len() < WAYS && !tries.contains(&a) && d.check(&a).is_ok() {
                tries.push(a);
            }
        }
        if tries.len() == 1 {
            return first;
        }
        let best = self.best(seat, tries);
        if best != first {
            self.adviser.correct(d, &best);
        }
        best
    }
}
