//! Playing with a network, and writing down what happened to learn from it.

use crate::{
    both::Both,
    cards::Book,
    decks::Named,
    input::{Encoder, GLOBALS, GROUPS, Input, OBJECT, OPTION, Row},
    mind::{Mind, Net},
    planted::{Fault, Planted},
    playbook::{Case, Look, Playbook, Player},
    scripts::{Script, Style},
    search::{Doubles, Search, Setup},
    think::{HIDDEN, truly_holds},
};
use mtg_engine::{
    Game,
    decision::{Answer, Choice, Decision, Kind, Next, Pick, Reason},
    names::Reference,
    rng::Rng,
    state::{Config, GameResult},
    types::PlayerId,
};
use mtg_sim::{
    AgentKind, Matchup, Seat,
    agent::Agent,
    quick::{self, Pace},
    run::{agent_seed, game_seed},
};
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;

/// Who plays.
#[derive(Clone, Copy)]
pub enum Pilot<'a> {
    Built(AgentKind),
    /// `Heuristic` with double blocks.
    Doubles,
    /// The same, and it wastes no tricks.
    Thrifty,
    Script(Style),
    /// Bot 1.
    Search(Setup),
    /// Bot 4: a network, and a search for its attacks and blocks.
    Both {
        how: Setup,
        net: &'a Net,
        book: &'a Book,
        /// Write down what it chose as if the network had, so that the network can learn from it.
        record: bool,
    },
    Net {
        net: &'a Net,
        book: &'a Book,
        /// Always the likeliest option, instead of each as often as it is likely.
        best: bool,
        /// Write down what it saw and chose.
        record: bool,
    },
    /// One that is there already plays, and what it chose is written down as if the network had.
    Copied {
        from: AgentKind,
        /// If there is one, a player with this library instead of `from`.
        rules: Option<&'a Playbook>,
        net: &'a Net,
        book: &'a Book,
    },
    /// The heuristic player with a library of rules. If it is to `look`, it also finds out what is better.
    Rules {
        rules: &'a Playbook,
        look: Option<Look>,
    },
    /// One that the referee has to reject.
    Planted(Fault),
}

/// One pick that wasn't forced.
pub struct Step {
    pub input: Input,
    pub chosen: u32,
    pub chance: f32,
    pub value: f32,
    /// What the opponent really held. It isn't part of `input`, and only the lesson looks at it.
    pub hidden: [f32; HIDDEN],
}

/// Rules for the games.
#[derive(Clone, Copy, Debug)]
pub struct Terms {
    /// After this many turns, the game is over and nobody has won, if it isn't 0.
    pub turns: u32,
    pub decisions: u64,
    /// With more permanents than this, a game is stopped, and nobody learns from it. With some thousand attackers, the
    /// engine needs hours for their damage. Whoever made them would have won, so it must not count as a draw.
    pub permanents: usize,
    /// The number of each seat's pilot, if pilots have random numbers of their own. Otherwise these go with the seat, and
    /// two bots that are the same play every pair the same way: exactly 50%, which tests nothing.
    pub own: Option<[usize; 2]>,
    /// Note the answers.
    pub watch: bool,
    /// Tells the time in seconds, if somebody wants to know how long the answers take. Whoever plays brings it along,
    /// so that nothing here depends on it.
    pub clock: Option<fn() -> f64>,
    /// Whoever decides sees the game with all that is hidden exchanged, by this seed (`planted.rs`).
    pub exchanged: Option<u64>,
}
impl Default for Terms {
    fn default() -> Self {
        Terms {
            turns: 0,
            decisions: 5_000,
            permanents: 500,
            own: None,
            watch: false,
            clock: None,
            exchanged: None,
        }
    }
}

pub struct Played {
    pub steps: [Vec<Step>; 2],
    /// 1 for a win, 0 for a loss, and half if nobody won.
    pub result: [f32; 2],
    pub turns: u32,
    /// It was given up, because it took too long.
    pub endless: bool,
    /// It was stopped, because there was too much on the battlefield.
    pub huge: bool,
    /// The engine broke down. That is an error to be repaired, and one game of thousands shouldn't end a training.
    pub broken: bool,
    /// What a player with a library looked into.
    pub cases: Vec<Case>,
    pub watched: Watched,
}

/// What a referee wants to know about the pilots.
#[derive(Default)]
pub struct Watched {
    /// In which turn, by whom, and what.
    pub answers: Vec<(u32, PlayerId, Answer)>,
    /// How long each has thought.
    pub seconds: [f64; 2],
    /// How often each had a choice.
    pub free: [u32; 2],
}

enum Hand<'a> {
    Built(Box<dyn Agent + 'a>),
    Net(Box<NetHand<'a>>),
    Copied(Box<dyn Agent + 'a>, Box<NetHand<'a>>),
    Rules(Box<Player<'a>>),
    Planted(Planted),
}

struct NetHand<'a> {
    mind: Mind<'a>,
    see: Encoder<'a>,
    rng: Rng,
    best: bool,
    record: bool,
}

/// A network outside of `play_one`, for exams. It gets a sample instead of the game, so it can't see anything hidden.
pub struct NetAgent<'a>(NetHand<'a>);

impl<'a> NetAgent<'a> {
    /// It chooses each option as often as it is likely, with this deck.
    pub fn new(net: &'a Net, book: &'a Book, deck: &'a Named, seed: u64) -> Self {
        NetAgent(NetHand {
            mind: Mind::new(net, book),
            see: Encoder::new(book, &deck.deck).remembering(net.remembers()).peeking(net.peeks()),
            rng: Rng::new(seed, 1),
            best: false,
            record: false,
        })
    }
}

impl<'a> NetAgent<'a> {
    /// One that goes on from what was seen before, with this luck.
    pub(crate) fn resume(net: &'a Net, book: &'a Book, (see, rng): (Encoder<'a>, Rng)) -> Self {
        let mind = Mind::new(net, book);
        // Whoever set this up may not have known which network it is for.
        let see = see.remembering(net.remembers()).peeking(net.peeks());
        NetAgent(NetHand { mind, see, rng, best: false, record: false })
    }
    /// What `resume` needs.
    pub(crate) fn seen(self) -> (Encoder<'a>, Rng) {
        (self.0.see, self.0.rng)
    }
    /// From now on it has seen what this one has, and has other luck. It keeps what it knows about cards, which makes it fast.
    pub fn follow(&mut self, other: &NetAgent<'a>, seed: u64) {
        self.0.see = other.0.see.clone();
        self.0.rng = Rng::new(seed, 1);
    }
    /// What it does, and how likely it thinks it is to win, unless it had no choice.
    pub fn think(&mut self, seat: &Seat) -> (Answer, Option<f64>) {
        let NetHand { mind, see, rng, .. } = &mut self.0;
        let game = seat.sample(rng.next_u64());
        if is_payment(seat.decision()) {
            return (quick::answer(&game, Pace::Pass, rng), None);
        }
        let mut steps = vec![];
        let how = |chances: &[f32]| draw(chances, rng);
        let answer = decide(&game, seat.player(), mind, see, how, Some(&mut steps));
        (answer, steps.first().map(|s| f64::from(s.value)))
    }
    /// What it has seen so far.
    pub(crate) fn sight(&self) -> Encoder<'a> {
        self.0.see.clone()
    }
    /// The picks that would lead to this answer, for one that has seen this. None if the network isn't offered it.
    pub(crate) fn steps_for(
        &mut self,
        seat: &Seat,
        mut see: Encoder<'a>,
        answer: &Answer,
    ) -> Vec<Step> {
        let NetHand { mind, rng, .. } = &mut self.0;
        let (game, mut steps) = (seat.sample(rng.next_u64()), vec![]);
        copy(&game, seat.player(), mind, &mut see, answer, &mut steps);
        steps
    }
}

impl Agent for NetAgent<'_> {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let NetHand { mind, see, rng, .. } = &mut self.0;
        let game = seat.sample(rng.next_u64());
        if is_payment(seat.decision()) {
            return quick::answer(&game, Pace::Pass, rng);
        }
        decide(&game, seat.player(), mind, see, |chances| draw(chances, rng), None)
    }
}

/// Whether the engine's advice pays instead of the bot: the default until it can choose to pay by hand.
pub(crate) fn is_payment(d: &Decision) -> bool {
    matches!(d.reason, Reason::ManaAbilities | Reason::SpendMana)
}

/// Whether whoever has to decide has a choice.
pub(crate) fn is_free(g: &Game) -> bool {
    let d = g.decision().expect("a decision is pending");
    !is_payment(d) && matches!(d.next(&[]), Next::Pick(options) if options.len() > 1)
}

/// Whether the network gets to choose this. What isn't offered is listed here, because each of these is something that
/// the bot can't do (`docs/BOT.md`, 2.4).
fn is_offered(g: &Game, see: &Encoder, d: &Decision, p: &Pick) -> bool {
    !is_only_mana(g, d, p) && !(d.reason == Reason::Priority && see.is_hopeless(p))
}

/// Making mana while nothing asks for it. It is offered nearly always, hardly ever good for anything, and was two of
/// three decisions. This belongs to the default for paying, and goes when that does (`docs/BOT.md`, 2.4).
fn is_only_mana(g: &Game, d: &Decision, p: &Pick) -> bool {
    let Pick::Choose(Choice::Activate { obj, ability }) = p else { return false };
    let mut all = g.chars(*obj).activated();
    d.reason == Reason::Priority && all.any(|(i, a)| i == *ability as usize && a.is_mana_ability())
}

/// Two decks against each other. The first one belongs to the first pilot, whoever begins.
pub fn play_one<'a>(
    decks: [&Named; 2],
    pilots: [Pilot<'a>; 2],
    reference: &Reference,
    terms: Terms,
    series: u64,
    index: u64,
) -> Result<Played, String> {
    // Only those who look at it need it.
    let looks = |p: &Pilot| {
        let net = match p {
            Pilot::Both { net, .. } | Pilot::Net { net, .. } | Pilot::Copied { net, .. } => {
                net.remembers()
            }
            _ => false,
        };
        let other = matches!(
            p,
            Pilot::Script(Style::Never)
                | Pilot::Search(Setup { habits: true, .. })
                | Pilot::Both { how: Setup { habits: true, .. }, .. }
        );
        net || other
    };
    let record_public = pilots.iter().any(looks);
    let config = Config { decision_limit: terms.decisions, record_public, ..Config::default() };
    let m = Matchup {
        config,
        ..Matchup::new(
            decks.iter().map(|d| d.deck.clone()).collect(),
            vec![AgentKind::Random; 2],
            reference.clone(),
        )
    };
    let (mut game, _) = m.game(series, index)?;
    let seed = game_seed(series, index);
    // Those with the numbers 0 and 1 are the ones that go with the seats.
    let agent_seed = |seed, i: usize| agent_seed(seed, terms.own.map_or(i, |who| 2 + who[i]));
    let mut hands = [0, 1].map(|i| {
        let hand = |net: &'a Net, book, best, record| {
            Box::new(NetHand {
                mind: Mind::new(net, book),
                see: Encoder::new(book, &decks[i].deck)
                    .remembering(net.remembers())
                    .peeking(net.peeks()),
                rng: Rng::new(agent_seed(seed, i), 1),
                best,
                record,
            })
        };
        match pilots[i] {
            Pilot::Built(kind) => Hand::Built(kind.build(agent_seed(seed, i))),
            Pilot::Doubles => Hand::Built(Box::new(Doubles::new(agent_seed(seed, i)))),
            Pilot::Thrifty => Hand::Built(Box::new(Doubles::new(agent_seed(seed, i)).thrifty())),
            Pilot::Script(style) => Hand::Built(Box::new(Script::new(style, agent_seed(seed, i)))),
            Pilot::Search(how) => Hand::Built(Box::new(Search::new(how, agent_seed(seed, i)))),
            Pilot::Both { how, net, book, record } => {
                let two = [decks[i], decks[1 - i]];
                let it = Box::new(Both::new(how, net, book, two, agent_seed(seed, i)));
                if record {
                    Hand::Copied(it, hand(net, book, false, true))
                } else {
                    Hand::Built(it)
                }
            }
            Pilot::Net { net, book, best, record } => Hand::Net(hand(net, book, best, record)),
            Pilot::Copied { from, rules, net, book } => {
                let seed = agent_seed(seed, i);
                let teacher: Box<dyn Agent> = match rules {
                    Some(rules) => Box::new(Player::new(rules, seed, None)),
                    None => from.build(seed),
                };
                Hand::Copied(teacher, hand(net, book, false, true))
            }
            Pilot::Rules { rules, look } => {
                Hand::Rules(Box::new(Player::new(rules, agent_seed(seed, i), look)))
            }
            Pilot::Planted(fault) => Hand::Planted(Planted::new(fault, agent_seed(seed, i))),
        }
    });
    let mut steps = [vec![], vec![]];
    let mut huge = false;
    let mut watched = Watched::default();
    while game.run().is_some() && (terms.turns == 0 || game.turn().number <= terms.turns) {
        if game.battlefield().len() > terms.permanents {
            huge = true;
            steps = [vec![], vec![]];
            break;
        }
        // Only until it has answered, so that no pilot can be forgotten here.
        let real = terms.exchanged.map(|n| {
            let viewer = game.decision().expect("a decision is pending").decider;
            let mut other = game.sample(viewer, n.wrapping_add(game.decisions() << 8));
            other.run();
            std::mem::replace(&mut game, other)
        });
        let free = terms.clock.is_some() && is_free(&game);
        let since = terms.clock.map(|now| (now, now()));
        let seat = Seat::deciding(&game).expect("a decision is pending");
        let i = seat.player().index();
        let answer = match &mut hands[i] {
            Hand::Built(agent) => agent.decide(&seat),
            Hand::Rules(agent) => agent.decide(&seat),
            Hand::Planted(agent) => agent.decide(&game, &seat),
            Hand::Copied(agent, h) => {
                let answer = agent.decide(&seat);
                if !is_payment(seat.decision()) {
                    let NetHand { mind, see, .. } = &mut **h;
                    copy(&game, seat.player(), mind, see, &answer, &mut steps[i]);
                }
                answer
            }
            // This uses nothing that the player doesn't know.
            Hand::Net(h) if is_payment(seat.decision()) => {
                quick::answer(&game, Pace::Pass, &mut h.rng)
            }
            Hand::Net(h) => {
                let NetHand { mind, see, rng, best, record } = &mut **h;
                let how = |chances: &[f32]| {
                    if *best { likeliest(chances) } else { draw(chances, rng) }
                };
                decide(&game, seat.player(), mind, see, how, record.then_some(&mut steps[i]))
            }
        };
        if let Some((now, since)) = since {
            watched.seconds[i] += now() - since;
            watched.free[i] += u32::from(free);
        }
        if terms.watch {
            watched.answers.push((game.turn().number, PlayerId(i as u8), answer.clone()));
        }
        if let Some(real) = real {
            game = real;
        }
        game.submit(answer.clone()).map_err(|e| format!("illegal answer {answer:?}: {e}"))?;
    }
    let result = match game.result() {
        Some(GameResult::Win(PlayerId(0))) => [1.0, 0.0],
        Some(GameResult::Win(_)) => [0.0, 1.0],
        _ => [0.5; 2],
    };
    let endless = matches!(game.result(), Some(GameResult::Aborted(_)));
    let cases =
        hands.into_iter().flat_map(|h| if let Hand::Rules(p) = h { p.cases } else { vec![] });
    let cases = if huge { vec![] } else { cases.collect() };
    Ok(Played {
        steps,
        result,
        turns: game.turn().number,
        endless,
        huge,
        broken: false,
        cases,
        watched,
    })
}

pub(crate) fn likeliest(chances: &[f32]) -> usize {
    let top = chances.iter().copied().fold(0.0, f32::max);
    chances.iter().position(|c| *c == top).unwrap_or(0)
}

fn draw(chances: &[f32], rng: &mut Rng) -> usize {
    let mut at = (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32;
    for (i, c) in chances.iter().enumerate() {
        if at < *c {
            return i;
        }
        at -= c;
    }
    // What is left is rounding.
    chances.iter().rposition(|c| *c > 0.0).unwrap_or(0)
}

/// The answer of a network, one pick after the other.
pub(crate) fn decide(
    game: &Game,
    viewer: PlayerId,
    mind: &mut Mind,
    see: &mut Encoder,
    mut how: impl FnMut(&[f32]) -> usize,
    mut record: Option<&mut Vec<Step>>,
) -> Answer {
    let d = game.decision().expect("a decision is pending");
    let (mut input, places) = see.state(game, viewer);
    let (picked, next) = {
        let mut taken: Vec<Pick> = vec![];
        d.walk(|options| {
            // Where each of those that are left is among all.
            let left: Vec<usize> =
                (0..options.len()).filter(|i| is_offered(game, see, d, &options[*i])).collect();
            if let [only] = left[..] {
                taken.push(options[only]);
                return Some(only);
            }
            let shown: Vec<Pick> = left.iter().map(|i| options[*i]).collect();
            see.options(game, &mut input, &places, &shown, &taken, viewer);
            let verdict = mind.judge(&input);
            let i = how(&verdict.chances);
            taken.push(shown[i]);
            if let Some(steps) = &mut record {
                steps.push(Step {
                    input: input.clone(),
                    chosen: i as u32,
                    chance: verdict.chances[i],
                    value: verdict.value,
                    hidden: truly_holds(game, PlayerId(1 - viewer.0)),
                });
            }
            Some(left[i])
        })
    };
    see.note(&picked);
    match next {
        Next::Done(answer) => answer,
        Next::Pick(_) => unreachable!("each pick was made"),
    }
}

/// Writes down the picks that lead to this answer. If there are none, because it isn't offered to the network, nothing is.
fn copy(
    game: &Game,
    viewer: PlayerId,
    mind: &mut Mind,
    see: &mut Encoder,
    answer: &Answer,
    steps: &mut Vec<Step>,
) {
    let d = game.decision().expect("a decision is pending");
    let Some(picks) = picks_for(d, answer) else { return };
    let offered = |p: &Pick| is_offered(game, see, d, p);
    if !picks.iter().all(offered) {
        see.note(&picks);
        return;
    }
    let mut left = picks.into_iter();
    let (mut input, places) = see.state(game, viewer);
    let mut taken: Vec<Pick> = vec![];
    let (picked, _) = d.walk(|options| {
        let pick = left.next()?;
        let shown: Vec<Pick> =
            options.iter().copied().filter(|p| is_offered(game, see, d, p)).collect();
        if shown.len() > 1 {
            see.options(game, &mut input, &places, &shown, &taken, viewer);
            let verdict = mind.judge(&input);
            let chosen = shown.iter().position(|p| *p == pick)?;
            steps.push(Step {
                input: input.clone(),
                chosen: chosen as u32,
                chance: verdict.chances[chosen],
                value: verdict.value,
                hidden: truly_holds(game, PlayerId(1 - viewer.0)),
            });
        }
        taken.push(pick);
        options.iter().position(|p| *p == pick)
    });
    see.note(&picked);
}

/// The picks, apart from forced ones, that build this answer, or one that differs only in an order that means nothing.
pub fn picks_for(d: &Decision, answer: &Answer) -> Option<Vec<Pick>> {
    let mut used: Vec<Pick> = vec![];
    let fits = |p: &Pick, used: &[Pick]| match (p, answer, &d.kind) {
        (_, Answer::Choose(i), Kind::Choose { options, .. }) => *p == Pick::Choose(options[*i]),
        (Pick::Choose(Choice::Mode(m)), Answer::Choose(i), _) => m == i,
        (Pick::Yes, Answer::YesNo(yes), _) => *yes,
        (Pick::No, Answer::YesNo(yes), _) => !yes,
        (Pick::Number(n), Answer::Number(m), _) => n == m,
        (Pick::Take(e), Answer::Select(v), Kind::Select { ordered: true, .. }) => {
            v.iter().find(|x| !used.contains(&Pick::Take(**x))) == Some(e)
        }
        (Pick::Take(e), Answer::Select(v), _) => v.contains(e),
        (Pick::Attack(a, to), Answer::Attack(v), _) => v.contains(&(*a, *to)),
        (Pick::Block { blocker, attacker }, Answer::Block(v), _) => {
            v.contains(&(*blocker, *attacker))
        }
        (Pick::Assign(e, n), Answer::Divide(v), Kind::Divide { among, .. }) => {
            // The same one is never there twice.
            among.iter().position(|x| x == e).is_some_and(|i| v[i] == *n)
        }
        _ => false,
    };
    let (picked, next) = d.walk(|options| {
        // Not to take something, or to stop, is what is left when nothing fits.
        let rest = |p: &Pick| matches!(p, Pick::Skip(_) | Pick::Choose(Choice::Done));
        let i = (options.iter().position(|p| fits(p, &used)))
            .or_else(|| options.iter().position(rest))?;
        used.push(options[i]);
        Some(i)
    });
    let Next::Done(built) = next else { return None };
    let sorted = |a: &Answer| match a {
        Answer::Select(v) if !matches!(d.kind, Kind::Select { ordered: true, .. }) => {
            let mut v: Vec<_> = v.iter().map(|e| format!("{e:?}")).collect();
            v.sort();
            format!("{v:?}")
        }
        Answer::Attack(v) => {
            let mut v = v.clone();
            v.sort_by_key(|x| x.0);
            format!("{v:?}")
        }
        Answer::Block(v) => {
            let mut v = v.clone();
            v.sort();
            format!("{v:?}")
        }
        a => format!("{a:?}"),
    };
    (sorted(&built) == sorted(answer)).then_some(picked)
}

/// The same, but if the engine breaks down, it says with which game, and nobody has won.
pub(crate) fn try_one(
    decks: [&Named; 2],
    pilots: [Pilot; 2],
    reference: &Reference,
    terms: Terms,
    series: u64,
    index: u64,
) -> Result<Played, String> {
    let play = || play_one(decks, pilots, reference, terms, series, index);
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(play)).unwrap_or_else(|_| {
        let [a, b] = decks.map(|d| &d.name);
        eprintln!("BROKEN: game {index} of seed {series}, {a} against {b}");
        let steps = [vec![], vec![]];
        let cases = vec![];
        Ok(Played {
            steps,
            result: [0.5; 2],
            turns: 0,
            endless: false,
            huge: false,
            broken: true,
            cases,
            watched: Watched::default(),
        })
    })
}

/// Who plays with what: the numbers of two decks.
pub type Pairing = (usize, usize);

/// Plays many games. Each pair of decks is played with the same cards from both seats, one game after the other, so
/// that luck counts less: game 2n + 1 is game 2n with the pilots exchanged. If each has decks of its own (`apart`), it is
/// another game instead, in which the other one begins.
pub fn play_many(
    decks: &[Named],
    pairings: &[Pairing],
    pilots: [Pilot; 2],
    reference: &Reference,
    terms: Terms,
    series: u64,
    apart: bool,
) -> Result<Vec<(Pairing, Played)>, String> {
    (0..pairings.len() * 2)
        .into_par_iter()
        .map(|n| {
            let (a, b) = pairings[n / 2];
            let index = (n / 2) as u64;
            if apart || n % 2 == 0 {
                let index = if apart { n as u64 } else { index };
                let p = try_one([&decks[a], &decks[b]], pilots, reference, terms, series, index)?;
                return Ok(((a, b), p));
            }
            // The other way round, and told as the first pilot sees it.
            let turned = [pilots[1], pilots[0]];
            let terms = Terms { own: terms.own.map(|[a, b]| [b, a]), ..terms };
            let mut p = try_one([&decks[a], &decks[b]], turned, reference, terms, series, index)?;
            p.steps.swap(0, 1);
            p.result.swap(0, 1);
            p.watched.seconds.swap(0, 1);
            p.watched.free.swap(0, 1);
            Ok(((b, a), p))
        })
        .collect()
}

/// Everything that was written down, for `python/mtg_bot/games.py`: a line of JSON that says what follows, and then
/// one list of numbers after the other.
pub fn pack(played: &[(Pairing, Played)], book: &Book) -> Vec<u8> {
    let each = || {
        played.iter().enumerate().flat_map(|(g, (_, p))| {
            (0..2).flat_map(move |seat| p.steps[seat].iter().map(move |s| (g, seat, s)))
        })
    };
    let mut lists: Vec<(&str, &str, Vec<usize>, Vec<u8>)> = vec![];
    let mut floats = |name, shape: Vec<usize>, all: Vec<f32>| {
        lists.push((name, "<f4", shape, all.iter().flat_map(|x| x.to_le_bytes()).collect()));
    };
    let n = each().count();
    let rows = book.rows();
    floats("globals", vec![n, GLOBALS], each().flat_map(|s| s.2.input.globals.clone()).collect());
    floats("chance", vec![n], each().map(|s| s.2.chance).collect());
    floats("hidden", vec![n, HIDDEN], each().flat_map(|s| s.2.hidden).collect());
    floats("value", vec![n], each().map(|s| s.2.value).collect());
    floats("result", vec![n], each().map(|(g, seat, _)| played[g].1.result[seat]).collect());
    let features = rows.iter().flat_map(|r| r.features.iter().copied()).collect();
    floats("card_features", vec![rows.len(), crate::cards::FEATURES], features);
    let mut whole = |name, all: Vec<i64>| {
        let bytes = all.iter().flat_map(|x| (*x as i32).to_le_bytes()).collect();
        lists.push((name, "<i4", vec![all.len()], bytes));
    };
    let objects = || each().flat_map(|s| &s.2.input.objects);
    let options = || each().flat_map(|s| &s.2.input.options);
    let at = |o: Option<u32>| o.map_or(-1, i64::from);
    whole("card_identity", rows.iter().map(|r| r.identity.into()).collect());
    whole("card_nodes", rows.iter().map(|r| r.nodes.len() as i64).collect());
    let nodes = || rows.iter().flat_map(|r| r.nodes.iter());
    whole("node_ability", nodes().map(|n| n.ability.into()).collect());
    whole("node_kind", nodes().flat_map(|n| n.kind.map(i64::from)).collect());
    whole("objects", each().map(|s| s.2.input.objects.len() as i64).collect());
    whole("options", each().map(|s| s.2.input.options.len() as i64).collect());
    whole("takens", each().map(|s| s.2.input.taken.len() as i64).collect());
    whole("chosen", each().map(|s| s.2.chosen.into()).collect());
    whole("trajectory", each().map(|(g, seat, _)| (g * 2 + seat) as i64).collect());
    // The same object is there at one step after the other. Each is written down once, with its number at each step:
    // learning is several times faster if it looks at each only once.
    let mut seen: HashMap<(u32, [i8; OBJECT]), i64> = HashMap::new();
    let mut distinct = vec![];
    let row = |o: &Row| {
        let key = (o.card, o.about);
        *seen.entry(key).or_insert_with(|| {
            distinct.push(key);
            distinct.len() as i64 - 1
        })
    };
    whole("object_row", objects().map(row).collect());
    whole("row_card", distinct.iter().map(|k| k.0.into()).collect());
    whole("object_group", objects().map(|o| o.group.into()).collect());
    whole("object_count", objects().map(|o| o.count.into()).collect());
    whole("option_from", options().map(|o| at(o.objects[0])).collect());
    whole("option_to", options().map(|o| at(o.objects[1])).collect());
    whole("taken", each().flat_map(|s| s.2.input.taken.iter().map(|t| (*t).into())).collect());
    let links = || each().flat_map(|s| &s.2.input.links);
    whole("links", each().map(|s| s.2.input.links.len() as i64).collect());
    whole("link_bond", links().map(|l| l.bond as i64).collect());
    whole("link_from", links().map(|l| l.from.into()).collect());
    whole("link_to", links().map(|l| l.to.into()).collect());
    let bytes = |all: &[i8]| all.iter().map(|x| *x as u8).collect::<Vec<_>>();
    let about = distinct.iter().flat_map(|k: &(u32, [i8; OBJECT])| bytes(&k.1)).collect();
    lists.push(("row_about", "|i1", vec![distinct.len(), OBJECT], about));
    let about = options().flat_map(|o| bytes(&o.about)).collect();
    lists.push(("option_about", "|i1", vec![options().count(), OPTION], about));
    let games: Vec<_> =
        (played.iter()).map(|((a, b), p)| json!([a, b, p.result[0], p.turns, p.endless])).collect();
    let names: Vec<_> = rows.iter().map(|r| &r.name).collect();
    let listed: Vec<_> = lists.iter().map(|(n, t, s, _)| json!([n, t, s])).collect();
    let head = json!({ "lists": listed, "games": games, "groups": GROUPS, "names": names });
    let mut out = format!("{head}\n").into_bytes();
    for (_, _, _, b) in lists {
        out.extend(b);
    }
    out
}
