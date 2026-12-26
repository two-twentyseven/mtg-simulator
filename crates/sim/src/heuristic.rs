//! An agent that looks one step ahead. It tries out what it could do in a game it has sampled, lets
//! the stack resolve, and takes what leaves it best off (see `worth`). Attacks, blocks, mulligans,
//! and payments go by rules of thumb (see `quick`).
//!
//! It never plans for a later turn, holds nothing back, and doesn't think about what an opponent
//! could have in hand.

use crate::{
    agent::{Agent, Seat},
    quick::{self, Memory, Pace},
    worth::{WIN, worth},
};
use mtg_engine::{
    Game,
    card::{Body, Effect, Modify, Palette, Until},
    decision::{Answer, Choice, Decision, Kind, Next, Reason},
    rng::Rng,
    state::{Step, Zone},
    types::{CardType, Color, Flag, ManaSymbol, ObjId, PlayerId},
    view::Chars,
};
use std::collections::VecDeque;

/// How many answers to a question it tries out at most.
const WIDTH: usize = 12;
/// How many of its own questions in a row it does that for, such as a mode and then a target.
const DEPTH: usize = 3;
/// What an action has to gain at least, so that it doesn't do anything pointless.
const GAIN: f64 = 0.15;
/// How many answers it goes through at most, while it tries things out for one decision.
const BUDGET: usize = 240;
/// How many answers it follows a line of play for, even if that goes over the budget.
const LENGTH: usize = 40;
/// How often it activates one ability in a turn.
const REPEATS: usize = 4;

pub struct Heuristic {
    rng: Rng,
    /// What it expects to be asked next, after what it chose last, and what it will answer.
    plan: VecDeque<(Decision, Answer)>,
    /// What it has activated in this turn.
    activated: (u32, Vec<(ObjId, u32)>),
    /// Whether its last answer is among those.
    noted_activation: bool,
    memory: Memory,
    /// What is left of the budget for what it is trying out now.
    left: usize,
}

/// What a line of play leads to, and the answers along the way.
struct Line {
    worth: f64,
    answers: Vec<(Decision, Answer)>,
}

impl Heuristic {
    pub fn new(seed: u64) -> Self {
        Heuristic {
            rng: Rng::new(seed, 0),
            plan: VecDeque::new(),
            activated: (0, vec![]),
            noted_activation: false,
            memory: Memory::default(),
            left: 0,
        }
    }

    /// The answers to try out for this question, or `None` if a rule of thumb will do.
    pub(crate) fn candidates(&mut self, g: &Game, d: &Decision) -> Option<Vec<Answer>> {
        let mut out = match (d.reason, &d.kind) {
            (Reason::Priority, Kind::Choose { options, .. }) => {
                let useful = |c: &Choice| {
                    self.is_worth_trying(g, d.decider, c) && !self.memory.has_failed(c)
                };
                // The same card again is no other choice.
                let mut names = vec![];
                let mut is_new = |c: &Choice| {
                    let Choice::Cast(o) = c else { return true };
                    let name = &g.chars(*o).name;
                    let new =
                        !names.contains(name) || g.object(*o).is_none_or(|o| o.zone != Zone::Hand);
                    names.push(name.clone());
                    new
                };
                let all = options.iter().enumerate();
                let some = all.filter(|(_, c)| useful(c) && is_new(c));
                return Some(some.map(|(i, _)| Answer::Choose(i)).collect());
            }
            (
                Reason::StartingPlayer
                | Reason::Mulligan
                | Reason::MulliganBottom
                | Reason::ManaAbilities
                | Reason::ManaColor
                | Reason::SpendMana
                | Reason::HandSize
                | Reason::PayCost
                | Reason::GraveyardOrder
                | Reason::TimestampOrder
                | Reason::TriggerOrder,
                _,
            ) => return None,
            (_, Kind::Choose { options, reverses }) => {
                let fine = (0..options.len()).filter(|i| Some(*i) != *reverses);
                fine.map(Answer::Choose).collect()
            }
            (_, Kind::YesNo) => vec![Answer::YesNo(true), Answer::YesNo(false)],
            (_, Kind::Number { min, max }) => {
                let mut all = vec![*max, min.midpoint(*max), min + 1, *min];
                all.retain(|n| (min..=max).contains(&n));
                all.dedup();
                all.into_iter().map(Answer::Number).collect()
            }
            (_, Kind::Select { from, min, max, .. }) if *max > 0 => {
                let mut liked: Vec<_> =
                    from.iter().map(|e| (quick::likes(g, d.decider, *e), *e)).collect();
                liked.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut all = vec![];
                if *min == 0 {
                    all.push(Answer::Select(vec![]));
                }
                if *max == 1 {
                    // The best ones on both ends.
                    let n = liked.len();
                    let ends = (0..n).map(|i| if i % 2 == 0 { i / 2 } else { n - 1 - i / 2 });
                    all.extend(ends.map(|i| Answer::Select(vec![liked[i].1])));
                } else {
                    for n in [*max, *min] {
                        let these = |v: Vec<_>| Answer::Select(v);
                        all.push(these(liked.iter().take(n).map(|x| x.1).collect()));
                        all.push(these(liked.iter().rev().take(n).map(|x| x.1).collect()));
                    }
                    // Only what others have, or only their own.
                    let (theirs, own): (Vec<_>, Vec<_>) = liked.iter().partition(|x| x.0 < 0.0);
                    for v in [theirs, own] {
                        if (*min..=*max).contains(&v.len()) {
                            all.push(these_only(&v));
                        }
                    }
                }
                all
            }
            _ => return None,
        };
        let mut seen: Vec<Answer> = vec![];
        out.retain(|a| {
            d.check(a).is_ok() && !seen.contains(a) && {
                seen.push(a.clone());
                true
            }
        });
        out.truncate(WIDTH);
        Some(out)
    }

    /// Whether it had to declare attackers or blockers again in this step.
    pub(crate) fn is_repeating(&self) -> bool {
        self.memory.is_repeating()
    }
    /// What it means to answer after what it has just said, as far as it can tell.
    pub(crate) fn plan(&self) -> Vec<(Decision, Answer)> {
        self.plan.iter().cloned().collect()
    }
    /// What was answered is this, and not what it has just said.
    pub(crate) fn correct(&mut self, d: &Decision, answer: &Answer) {
        self.plan.clear();
        if self.noted_activation {
            self.activated.1.pop();
        }
        self.memory.forget_last(d);
        self.note(d, answer);
    }
    fn note(&mut self, d: &Decision, answer: &Answer) {
        self.memory.note(d, answer);
        self.noted_activation = false;
        if let (Kind::Choose { options, .. }, Answer::Choose(i)) = (&d.kind, answer)
            && let Choice::Activate { obj, ability } = options[*i]
            && d.reason == Reason::Priority
        {
            self.activated.1.push((obj, ability));
            self.noted_activation = true;
        }
    }

    /// Whether to look into this now that the player has priority.
    fn is_worth_trying(&self, g: &Game, me: PlayerId, c: &Choice) -> bool {
        let fights = matches!(g.turn().step, Step::DeclareAttackers | Step::DeclareBlockers);
        let own = |o: &ObjId| g.object(*o).and_then(|o| o.controller) == Some(me);
        let answering = g.stack().last().is_some_and(|o| !own(o));
        let main = g.turn().step.is_main() && g.is_active(me) && g.stack().is_empty();
        let late = g.turn().step == Step::End && !g.is_active(me) && g.stack().is_empty();
        if !(fights && g.stack().is_empty() || answering || main || late) {
            return false;
        }
        // What makes creatures bigger is best kept until the blocks are known.
        let blocked = g.turn().step == Step::DeclareBlockers;
        let passing = |b: &Body| !fights && is_passing(b) || !blocked && fights && is_boost(b);
        match c {
            Choice::Cast(o) | Choice::CastAs { card: o, .. } => {
                !g.chars(*o).spells().iter().any(|b| passing(b))
            }
            Choice::Activate { obj, ability } => {
                let c = g.chars(*obj);
                let Some((_, a)) = c.activated().find(|(i, _)| *i == *ability as usize) else {
                    return false;
                };
                let times = self.activated.1.iter().filter(|x| **x == (*obj, *ability)).count();
                // Mana is made when something has to be paid.
                times < REPEATS && !a.is_mana_ability() && !passing(&a.body)
            }
            Choice::Pass => false,
            _ => true,
        }
    }

    /// Carry on after this answer until it is clear what it has led to.
    fn follow(&mut self, mut g: Game, me: PlayerId, first: Answer, depth: usize) -> Line {
        let until = Horizon::of(&g);
        let mut answers = vec![];
        let mut next = Some(first);
        // Triggers can go on for long.
        for i in 0.. {
            if i >= LENGTH && self.left == 0 {
                break;
            }
            let Some(d) = g.decision().cloned() else { break };
            let answer = match next.take() {
                Some(a) => a,
                None if until.is_reached(&g) => break,
                None if d.decider == me
                    && d.reason != Reason::Priority
                    && depth < DEPTH
                    && self.left > 0 =>
                {
                    let tries = self.candidates(&g, &d).filter(|v| v.len() > 1);
                    if let Some(tries) = tries {
                        let mut best = self.best(&g, me, tries, depth + 1);
                        answers.append(&mut best.answers);
                        return Line { answers, ..best };
                    }
                    quick::answer(&g, Pace::Pass, &mut self.rng)
                }
                None => quick::answer(&g, Pace::Pass, &mut self.rng),
            };
            if d.decider == me {
                answers.push((d, answer.clone()));
            }
            self.left = self.left.saturating_sub(1);
            if g.submit(answer).is_err() {
                return Line { worth: -WIN, answers };
            }
            g.run();
        }
        Line { worth: worth(&g, me), answers }
    }

    /// The best one of these answers, the first of several that are equally good.
    fn best(&mut self, g: &Game, me: PlayerId, tries: Vec<Answer>, depth: usize) -> Line {
        let mut best: Option<Line> = None;
        let share = BUDGET / tries.len();
        for a in tries {
            if depth == 0 {
                self.left = share;
            } else if self.left == 0 && best.is_some() {
                break;
            }
            let line = self.follow(g.clone(), me, a, depth);
            if best.as_ref().is_none_or(|b| line.worth > b.worth + 1e-9) {
                best = Some(line);
            }
        }
        best.expect("there is something to try")
    }

    /// Which land to play, if any: one that lets it cast the most now, or else what is in its hand
    /// soon.
    fn land(&mut self, g: &Game, me: PlayerId, options: &[Choice]) -> Option<usize> {
        let mut best = None;
        for (i, c) in options.iter().enumerate() {
            let (Choice::PlayLand(o) | Choice::PlayBack(o)) = c else { continue };
            let before = g.chars(*o).name.clone();
            // The same card again is no other choice.
            if best.as_ref().is_some_and(|(_, _, n)| *n == before) {
                continue;
            }
            let mut then = g.clone();
            if then.submit(Answer::Choose(i)).is_err() {
                continue;
            }
            while then.run().is_some_and(|d| d.reason != Reason::Priority) {
                let a = quick::answer(&then, Pace::Pass, &mut self.rng);
                then.submit(a).expect("it is legal");
            }
            let Some(Decision { kind: Kind::Choose { options, .. }, .. }) = then.decision() else {
                return Some(i);
            };
            let cast = options.iter().filter_map(|c| match c {
                Choice::Cast(o) => Some(then.chars(*o).mana_value(0)),
                _ => None,
            });
            let most = f64::from(cast.max().unwrap_or(0));
            let lands = then.controlled_by(me).filter(|o| then.chars(*o).is(CardType::Land));
            let lands: Vec<_> = lands.collect();
            // One that enters tapped costs nothing if there is nothing to cast.
            let tapped = lands.iter().filter(|o| then.object(**o).is_some_and(|o| o.tapped));
            let score = most + 0.1 * tapped.count() as f64 - missing(&then, me, &lands);
            if best.as_ref().is_none_or(|b| score > b.1) {
                best = Some((i, score, before));
            }
        }
        best.map(|b| b.0)
    }

    /// What to do with priority: the best action if it gains enough, or pass.
    fn act(&mut self, g: &Game, me: PlayerId, d: &Decision) -> Line {
        let Kind::Choose { options, .. } = &d.kind else { unreachable!("it chooses an action") };
        let pass = options.iter().position(|c| *c == Choice::Pass).unwrap_or(0);
        let only = |i: usize| Line { worth: 0.0, answers: vec![(d.clone(), Answer::Choose(i))] };
        let main = g.turn().step.is_main() && g.stack().is_empty();
        if main && let Some(i) = self.land(g, me, options) {
            return only(i);
        }
        let tries = self.candidates(g, d).unwrap_or_default();
        if tries.is_empty() {
            return only(pass);
        }
        let now = if Horizon::of(g).is_reached(g) {
            worth(g, me)
        } else {
            self.follow(g.clone(), me, Answer::Choose(pass), DEPTH).worth
        };
        let best = self.best(g, me, tries, 0);
        if best.worth > now + GAIN { best } else { only(pass) }
    }
}

/// How far these lands are from making the colors for what is in this player's hand. What costs less
/// counts for much more: there is time left for the rest.
fn missing(g: &Game, me: PlayerId, lands: &[ObjId]) -> f64 {
    let makes: Vec<Vec<Color>> = lands.iter().map(|o| colors_made(g.chars(*o))).collect();
    let mut sum = 0.0;
    for o in &g.player(me).hand {
        let c = g.chars(*o);
        let Some(cost) = &c.mana_cost else { continue };
        let mut lacks = 0;
        for color in <Color as Flag>::ALL {
            let needed = cost.0.iter().filter(|s| **s == ManaSymbol::Colored(*color)).count();
            let made = makes.iter().filter(|m| m.contains(color)).count();
            lacks += needed.saturating_sub(made);
        }
        sum += lacks as f64 / f64::from(c.mana_value(0).max(1)).powi(2);
    }
    // All else being equal, another color is good for what will be drawn.
    let colors = <Color as Flag>::ALL.iter().filter(|c| makes.iter().any(|m| m.contains(c)));
    0.5 * sum - 0.05 * colors.count() as f64
}

/// The colors of mana that a land with these characteristics can make, as far as that is easy to see.
fn colors_made(c: &Chars) -> Vec<Color> {
    let abilities = c.activated().filter(|(_, a)| a.is_mana_ability());
    let effects: Vec<_> = abilities.flat_map(|(_, a)| a.body.all_effects()).collect();
    let makes = |color: &Color| {
        effects.iter().any(|e| match e {
            Effect::AddMana(all) | Effect::AddManaTo { mana: all, .. } => {
                all.contains(&(*color).into())
            }
            Effect::AddManaOf { choices: Palette::These(all), .. } => {
                all.contains(&(*color).into())
            }
            Effect::AddManaOf { choices: Palette::Circled, .. } => c.circled.contains(color),
            Effect::AddManaOf { .. } => true,
            _ => false,
        })
    };
    <Color as Flag>::ALL.iter().filter(|c| makes(c)).copied().collect()
}

fn these_only(v: &[&(f64, mtg_engine::types::Entity)]) -> Answer {
    Answer::Select(v.iter().map(|x| x.1).collect())
}

/// Whether what it does lasts only for a short time, so that it is for combat.
fn is_passing(b: &Body) -> bool {
    b.all_effects().any(|e| {
        matches!(
            e,
            Effect::Lasting { until: Until::EndOfTurn | Until::EndOfCombat, .. }
                | Effect::Regenerate(_)
        )
    })
}

/// Whether all it does is to change power and toughness for a turn.
fn is_boost(b: &Body) -> bool {
    b.all_effects().next().is_some()
        && b.all_effects().all(|e| match e {
            Effect::Lasting { does, until: Until::EndOfTurn | Until::EndOfCombat, .. } => {
                does.iter().all(|m| matches!(m, Modify::Boost { .. }))
            }
            _ => false,
        })
}

/// How far it looks ahead.
enum Horizon {
    /// Until nothing is left on the stack.
    Stack,
    /// Until combat damage has been dealt in this turn.
    Combat(u32),
}
impl Horizon {
    fn of(g: &Game) -> Self {
        match g.turn().step {
            Step::DeclareAttackers | Step::DeclareBlockers => Horizon::Combat(g.turn().number),
            _ => Horizon::Stack,
        }
    }
    fn is_reached(&self, g: &Game) -> bool {
        let quiet =
            g.stack().is_empty() && g.decision().is_none_or(|d| d.reason == Reason::Priority);
        quiet
            && match self {
                Horizon::Stack => true,
                Horizon::Combat(turn) => {
                    let step = g.turn().step;
                    g.turn().number != *turn || !step.is_combat() || step == Step::EndCombat
                }
            }
    }
}

impl Agent for Heuristic {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let d = seat.decision();
        self.noted_activation = false;
        if let Next::Done(only) = d.next(&[]) {
            return only;
        }
        if let Some((expected, answer)) = self.plan.pop_front() {
            if expected == *d {
                return answer;
            }
            self.plan.clear();
        }
        // Nothing to try out, so nothing to imagine either.
        let me = seat.player();
        let g = seat.sample(self.rng.next_u64());
        self.memory.now(&g);
        if let Some(less) = self.memory.instead(d, &mut self.rng) {
            return less;
        }
        if self.activated.0 != g.turn().number {
            self.activated = (g.turn().number, vec![]);
        }
        let mut line = if d.reason == Reason::Priority {
            self.act(&g, me, d)
        } else {
            match self.candidates(&g, d).filter(|v| v.len() > 1) {
                Some(tries) => self.best(&g, me, tries, 0),
                None => {
                    let answer = quick::answer(&g, Pace::Pass, &mut self.rng);
                    self.memory.note(d, &answer);
                    return answer;
                }
            }
        };
        let (_, answer) = line.answers.remove(0);
        self.plan = line.answers.into();
        self.note(d, &answer);
        answer
    }
}
