//! Tiny games of Magic in which a hand is hidden, played on the real engine and solved by `hidden`.
//!
//! A game is a scene and the hands that could have been dealt. Everybody knows which these are and how likely, and each
//! player sees only their own. What is on top of a library can be a part of that. All cards below are the same.

use crate::{
    exam::Pilots,
    hidden::{Next, Rules, Solved, Strategy, Tree},
    scene::{Scene, after, answers, digest, name, names, say},
    solve::{Solver, Task},
};
use mtg_engine::{
    Game,
    decision::Answer,
    observe::{ObjectView, Observation},
    state::{Config, GameResult, Zone},
    types::PlayerId,
};
use mtg_sim::Seat;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// What the players could have in hand besides what the scene gives them.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deal {
    /// How likely it is, compared with the others.
    pub weight: f64,
    pub hands: [String; 2],
    /// What lies on top of the libraries. Nobody knows it.
    #[serde(default)]
    pub tops: [String; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TinyGame {
    pub name: String,
    /// What it is about.
    pub about: String,
    pub scene: Scene,
    pub deals: Vec<Deal>,
    /// How many of the games the first player wins on average, as worked out before: for tests.
    pub value: f64,
}

/// All that are kept, from `data/tiny.json`.
pub fn all() -> Vec<TinyGame> {
    serde_json::from_str(include_str!("../data/tiny.json")).expect("the tiny games can be read")
}

/// How many positions with open cards may be looked at.
const LIMIT: usize = 2_000_000;

impl TinyGame {
    pub fn tree(&self, limit: usize) -> Result<Tree, String> {
        let table = Table::new(self)?;
        Tree::build(&table, None, limit)
    }
    /// What the first player wins on average if everybody sees all cards.
    pub fn open_value(&self) -> Result<f64, String> {
        let table = Table::new(self)?;
        let Next::Chance(deals) = table.next(&None)? else { unreachable!("cards are dealt first") };
        let mut open = table.open.borrow_mut();
        let one = |(p, s): (f64, Option<State>)| {
            let value = open.value(&s.expect("it is dealt").game);
            Ok(p * value.map_err(|e| format!("{}: {e:?}", self.name))?)
        };
        deals.into_iter().map(one).sum()
    }
    /// The game as a tree, and how it is played best: a perfect opponent gains less than `enough`.
    pub fn solve(&self, enough: f64) -> Result<(Tree, Solved), String> {
        let tree = self.tree(NODES)?;
        let solved = tree.solve(enough, 20_000);
        Ok((tree, solved))
    }
    /// The same if a player may not do something: `forbids` gets a situation and an option in words. How much less
    /// that player wins then is what it costs never to bluff, for example.
    pub fn solve_without(
        &self,
        forbids: impl Fn(&str, &str) -> bool,
        enough: f64,
    ) -> Result<Solved, String> {
        let rules = Without { table: Table::new(self)?, forbids };
        Ok(Tree::build(&rules, None, NODES)?.solve(enough, 20_000))
    }
}

/// What it costs a pilot in a tiny game to play as it does.
pub struct Price {
    /// How much less each player is sure of against a perfect opponent, who knows how the pilot plays but not its cards,
    /// than with the best play.
    pub lost: [f64; 2],
    /// How many answers weren't among the options. They are left out.
    pub strange: usize,
    pub tree: Tree,
    pub strategy: Strategy,
}

impl TinyGame {
    /// Asks the pilot so many times in each situation. Once everything is known, both play on without a mistake.
    pub fn price(&self, pilot: &Pilots, times: u64) -> Result<Price, String> {
        let asks = Asks { table: Table::new(self)?, pilot, times, said: RefCell::default() };
        let tree = Tree::build(&asks, None, NODES)?;
        let (strategy, strange) = asks.said.into_inner();
        // What is known for certain is enough here: `value` is exact to three places.
        let sure = [tree.best_against(&strategy, 1), tree.best_against(&strategy, 0)];
        let lost = [self.value - sure[0], sure[1] - self.value];
        Ok(Price { lost, strange, tree, strategy })
    }
}

/// For the command `tiny PILOT TIMES`.
pub fn prices(pilot: &Pilots, times: u64) -> Result<(), String> {
    let mut all = vec![];
    for game in self::all() {
        let p = game.price(pilot, times)?;
        let [a, b] = p.lost.map(|x| 100.0 * x);
        println!(
            "{}: player 0 loses {a:.1} points, player 1 {b:.1}; {} strange",
            game.name, p.strange
        );
        let reached = p.tree.reached(&p.strategy);
        let first = |s: &str| s.contains("in turn 11");
        for (i, set) in p.tree.sets.iter().enumerate() {
            if reached[i] >= 0.05 && first(&set.name) {
                let each = set.options.iter().zip(p.tree.chances(&p.strategy, i));
                let each: Vec<_> = each.map(|(o, c)| format!("{o} {:.0}%", 100.0 * c)).collect();
                println!("  {:.2} {}: {}", reached[i], set.name, each.join(" | "));
            }
        }
        all.extend([a, b]);
    }
    println!("on average {:.1} points", all.iter().sum::<f64>() / all.len() as f64);
    Ok(())
}

/// The same game, and while it is written down, a pilot is asked in each situation what it does.
struct Asks<'a, 'p> {
    table: Table<'a>,
    pilot: &'a Pilots<'p>,
    times: u64,
    /// How often it takes each option, in the order of `Tree::sets`, and how many answers weren't any of them.
    said: RefCell<(Strategy, usize)>,
}

impl Rules for Asks<'_, '_> {
    type State = Option<State>;
    fn next(&self, s: &Option<State>) -> Result<Next<Option<State>>, String> {
        self.table.next(s)
    }
    fn choose(&self, s: &Option<State>, option: usize) -> Option<State> {
        self.table.choose(s, option)
    }
    /// The tree asks for this exactly once for each situation, in the order in which it keeps them.
    fn say(&self, s: &Option<State>) -> (String, Vec<String>) {
        let (name, options) = self.table.say(s);
        let g = &s.as_ref().expect("dealing isn't a choice").game;
        let mut counts = vec![0.0; options.len()];
        let mut said = self.said.borrow_mut();
        for i in 0..self.times {
            let a = (self.pilot)(i, g).decide(&Seat::deciding(g).expect("there is a question"));
            // Options that are about equal objects have the same words.
            let words = say(g, &a);
            match options.iter().position(|o| *o == words) {
                Some(o) => counts[o] += 1.0,
                None => said.1 += 1,
            }
        }
        let sum: f64 = counts.iter().sum();
        let even = 1.0 / counts.len() as f64;
        said.0.extend(counts.iter().map(|c| if sum > 0.0 { c / sum } else { even }));
        (name, options)
    }
}

/// Larger games than this take too much memory.
const NODES: usize = 3_000_000;

/// For the command `tiny`: solves all of them, and prints what comes of it, with whatever is done at least once in a
/// hundred games.
pub fn report() -> Result<(), String> {
    for game in all() {
        let (tree, s) = game.solve(0.002)?;
        println!("{}: {}", game.name, game.about);
        println!("  player 0 wins {:.4}, certainly {:.4} to {:.4}", s.value, s.sure.0, s.sure.1);
        println!("  with open cards {:.4}; {} nodes", game.open_value()?, tree.len());
        let reached = tree.reached(&s.strategy);
        for (i, set) in tree.sets.iter().enumerate().filter(|(i, _)| reached[*i] >= 0.01) {
            let each = set.options.iter().zip(tree.chances(&s.strategy, i));
            let each: Vec<_> = each.map(|(o, c)| format!("{o} {:.0}%", 100.0 * c)).collect();
            println!("  {:.2} {}: {}", reached[i], set.name, each.join(" | "));
        }
    }
    Ok(())
}

/// A game under way, and what each player has seen and done.
pub struct State {
    game: Game,
    /// What each player saw last, and all they have seen and done until then.
    seen: [(u64, u64); 2],
}

pub struct Table<'a> {
    of: &'a TinyGame,
    /// The cards of each player that everybody knows of: how many can be seen without telling anything about the
    /// hand. The cards of a library are all equal, and say nothing either.
    known: [HashMap<Arc<str>, usize>; 2],
    library: [Option<Arc<str>>; 2],
    /// For each deal, what each player could show because of it: the hand, and what may have been drawn.
    hidden: Vec<[Vec<Arc<str>>; 2]>,
    /// Plays on once everything is known.
    open: RefCell<Solver>,
}

fn count(names: &[Arc<str>]) -> HashMap<Arc<str>, usize> {
    let mut all = HashMap::new();
    names.iter().for_each(|n| *all.entry(n.clone()).or_default() += 1);
    all
}

impl<'a> Table<'a> {
    pub fn new(of: &'a TinyGame) -> Result<Self, String> {
        let side = |i: usize| {
            let s = &of.scene.sides[i];
            let known = count(&[names(&s.battlefield)?, names(&s.hand)?].concat());
            let library = names(&s.library)?;
            if library.windows(2).any(|w| w[0] != w[1]) {
                return Err(format!("{}: a library has different cards", of.name));
            }
            Ok::<_, String>((known, library.first().cloned()))
        };
        let [(a, x), (b, y)] = [side(0)?, side(1)?];
        let lists = |x: &[String; 2]| Ok::<_, String>([names(&x[0])?, names(&x[1])?]);
        let (mut hidden, mut sizes) = (vec![], vec![]);
        for d in &of.deals {
            let (hands, tops) = (lists(&d.hands)?, lists(&d.tops)?);
            sizes.push([0, 1].map(|i| (hands[i].len(), tops[i].len())));
            hidden.push([0, 1].map(|i| [&hands[i][..], &tops[i]].concat()));
        }
        if sizes.windows(2).any(|w| w[0] != w[1]) {
            return Err(format!("{}: the number of cards gives them away", of.name));
        }
        // Nothing but the end of the game counts, and libraries run out.
        let task = Task {
            me: PlayerId(0),
            until: u32::MAX,
            judge: crate::solve::Judge::Result,
            limit: LIMIT,
            forgetful: true,
        };
        let open = RefCell::new(Solver::new(task));
        Ok(Table { of, known: [a, b], library: [x, y], hidden, open })
    }

    /// Whether what everybody has seen leaves only one deal: then nothing is hidden any more.
    fn is_open(&self, g: &Game) -> bool {
        let shown = [0, 1].map(|i| {
            let p = PlayerId(i);
            let everywhere = [Zone::Battlefield, Zone::Stack, Zone::Exile].map(|z| g.zone(z, p));
            let mine = everywhere.into_iter().flatten().chain(g.zone(Zone::Graveyard, p));
            let mine = mine.filter(|o| g.object(**o).is_some_and(|o| o.owner == p));
            count(&mine.map(|o| name(g, *o)).collect::<Vec<_>>())
        });
        let fits = |hidden: &&[Vec<Arc<str>>; 2]| {
            (0..2).all(|i| {
                shown[i].iter().all(|(card, n)| {
                    let known = self.known[i].get(card).copied().unwrap_or(0);
                    let more = hidden[i].iter().filter(|c| *c == card).count();
                    self.library[i].as_ref() == Some(card) || *n <= known + more
                })
            })
        };
        self.hidden.iter().filter(fits).count() == 1
    }

    /// Goes on to the next question that has more than one answer. Everybody sees what happens on the way.
    fn go_on(&self, mut s: State) -> State {
        loop {
            for p in 0..2 {
                let now = sight(&s.game.observe(PlayerId(p)));
                let (last, all) = &mut s.seen[p as usize];
                // A question that somebody else answers without any consequence doesn't show.
                if now != *last {
                    (*last, *all) = (now, digest((*all, now)));
                }
            }
            if s.game.decision().is_none() {
                return s;
            }
            match answers(&s.game).as_deref() {
                Some([only]) => {
                    let only = only.clone();
                    self.note(&mut s, &only);
                    s.game = after(&s.game, &only);
                }
                _ => return s,
            }
        }
    }
    /// Players remember what they have answered.
    fn note(&self, s: &mut State, a: &Answer) {
        let who = s.game.decision().expect("a decision is pending").decider.index();
        s.seen[who].1 = digest((s.seen[who].1, a));
    }
}

/// Stands for all that a player can see, except for the question they are asked, which isn't there for the other one.
// What the cards of tiny games have nothing to do with is only counted, or left out if it is always the same. That can
// make players forget something, but never tell them what they can't see.
fn sight(o: &Observation) -> u64 {
    let objects = |all: &[ObjectView]| -> Vec<u64> { all.iter().map(sight_of).collect() };
    let mut all =
        vec![digest((o.turn, o.active, o.step, o.phased_out.len(), &o.combat, &o.chosen))];
    for part in [&o.battlefield, &o.stack, &o.exile, &o.command] {
        all.push(digest(objects(part)));
    }
    for p in &o.players {
        let library: Vec<_> = p.library.iter().map(|(at, x)| (at, sight_of(x))).collect();
        let sizes = (p.hand_size, p.library_size, p.lands_played, p.mulligans);
        let now = (p.life, &p.counters, &p.mana, p.lost, sizes);
        all.push(digest((now, objects(&p.hand), library, objects(&p.graveyard))));
    }
    digest(all)
}

fn sight_of(o: &ObjectView) -> u64 {
    let who = (o.id, o.owner, o.controller, o.face_down, o.side, o.token, o.attached);
    let now = (o.tapped, o.damage, &o.counters, o.summoning_sick, o.flipped, o.doors);
    let c = &o.chars;
    let looks = (c.names().collect::<Vec<_>>(), c.types, c.power, c.toughness, c.abilities.len());
    let told = o.announced.as_ref().map(|a| (a.source, &a.modes, a.x, &a.targets, &a.divided));
    digest((who, now, looks, told))
}

/// The same game, but with something that a player may not do in some situations: these words say which, and what. What
/// that costs them is the price of never bluffing, or of never holding a card back.
struct Without<'a, F> {
    table: Table<'a>,
    forbids: F,
}

impl<F: Fn(&str, &str) -> bool> Without<'_, F> {
    /// The options that are left. Whoever could do nothing else may do it after all.
    fn left(&self, s: &Option<State>, n: usize) -> Vec<usize> {
        let (name, options) = self.table.say(s);
        let left: Vec<_> = (0..n).filter(|i| !(self.forbids)(&name, &options[*i])).collect();
        if left.is_empty() { (0..n).collect() } else { left }
    }
}

impl<F: Fn(&str, &str) -> bool> Rules for Without<'_, F> {
    type State = Option<State>;
    fn next(&self, s: &Option<State>) -> Result<Next<Option<State>>, String> {
        Ok(match self.table.next(s)? {
            Next::Choice { who, knows, options } => {
                Next::Choice { who, knows, options: self.left(s, options).len() }
            }
            other => other,
        })
    }
    fn choose(&self, s: &Option<State>, option: usize) -> Option<State> {
        let n = self.table.say(s).1.len();
        self.table.choose(s, self.left(s, n)[option])
    }
    fn say(&self, s: &Option<State>) -> (String, Vec<String>) {
        let (name, options) = self.table.say(s);
        let left = self.left(s, options.len());
        (name, left.into_iter().map(|i| options[i].clone()).collect())
    }
}

/// The first state is `None`: nothing has been dealt.
impl Rules for Table<'_> {
    type State = Option<State>;

    fn next(&self, s: &Option<State>) -> Result<Next<Option<State>>, String> {
        let Some(s) = s else {
            let sum: f64 = self.of.deals.iter().map(|d| d.weight).sum();
            let deal = |d: &Deal| {
                let mut scene = self.of.scene.clone();
                for (i, side) in scene.sides.iter_mut().enumerate() {
                    side.hand = format!("{}, {}", side.hand, d.hands[i]);
                    side.library = format!("{}, {}", d.tops[i], side.library);
                }
                // Players are asked even if they can only pass. Otherwise, not being asked would tell the other one
                // something.
                let config = Config { auto_forced: false, ..Config::default() };
                let start = State { game: scene.start(config)?, seen: [(0, 0); 2] };
                Ok((d.weight / sum, Some(self.go_on(start))))
            };
            return Ok(Next::Chance(
                self.of.deals.iter().map(deal).collect::<Result<_, String>>()?,
            ));
        };
        let g = &s.game;
        match g.result() {
            Some(GameResult::Win(p)) => return Ok(Next::Over(f64::from(p.index() == 0))),
            Some(GameResult::Draw) => return Ok(Next::Over(0.5)),
            Some(other) => return Err(format!("{}: {other:?}", self.of.name)),
            None => {}
        }
        if self.is_open(g) {
            let value = self.open.borrow_mut().value(g);
            return Ok(Next::Over(value.map_err(|e| format!("{}: {e:?}", self.of.name))?));
        }
        let d = g.decision().expect("the game isn't over");
        let who = d.decider.index();
        let options = answers(g).ok_or("too many answers")?.len();
        Ok(Next::Choice { who, knows: digest((s.seen[who].1, d)), options })
    }

    fn choose(&self, s: &Option<State>, option: usize) -> Option<State> {
        let s = s.as_ref().expect("dealing isn't a choice");
        let a = answers(&s.game).expect("they were counted").swap_remove(option);
        let mut next = State { game: s.game.clone(), seen: s.seen };
        self.note(&mut next, &a);
        next.game = after(&s.game, &a);
        Some(self.go_on(next))
    }

    fn say(&self, s: &Option<State>) -> (String, Vec<String>) {
        let g = &s.as_ref().expect("dealing isn't a choice").game;
        let d = g.decision().expect("the game isn't over");
        let cards = |zone, p| {
            let all: Vec<_> = g.zone(zone, p).iter().map(|o| name(g, *o).to_string()).collect();
            if all.is_empty() { "nothing".into() } else { all.join(", ") }
        };
        let attackers: Vec<_> = g.turn().attackers.iter().map(|a| name(g, a.obj)).collect();
        let attack = if attackers.is_empty() {
            String::new()
        } else {
            format!(", attacked by {}", attackers.join(", "))
        };
        let (number, step, life) = (g.turn().number, g.turn().step, g.players());
        let words = format!(
            "player {} at {:?} in turn {number}, {step:?}{attack}, life {} and {}, holding {}, stack {}",
            d.decider.index(),
            d.reason,
            life[0].life,
            life[1].life,
            cards(Zone::Hand, d.decider),
            cards(Zone::Stack, d.decider),
        );
        let options = answers(g).expect("they were counted").iter().map(|a| say(g, a)).collect();
        (words, options)
    }
}
