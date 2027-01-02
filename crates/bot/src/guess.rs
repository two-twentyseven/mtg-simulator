//! What the opponent's behavior says about their hand (`docs/bot_outline/5-hidden-information.md`, 2.3, step 1). A card that they
//! could have played and didn't is one that they couldn't use, so four lands left untapped speak for a trick.
//!
//! Hands are dealt at random, as before, and then each gets a weight: `exp` of a sum with one number for each fact below. The
//! numbers come from games in which the hand is known: `habits` writes those down, `python -m mtg_bot.guess` finds the numbers.
//! Only what everybody has seen is used, so games need `Config::record_public`. For two players.

use crate::{
    decks::Named,
    scripts::{Script, Style},
    search::{
        Doubles, Knows, Search, Setup, cost, holds_trick, is_trick, size, untapped_lands, world,
    },
};
use mtg_engine::{
    Game,
    decision::Kind,
    history::{Played, Public},
    names::Reference,
    rng::Rng,
    state::{Config, Step, Zone},
    types::{CardType, PlayerId},
};
use mtg_sim::{AgentKind, Matchup, Seat, agent::Agent, heuristic::Heuristic};
use rayon::prelude::*;
use serde::Deserialize;
use std::sync::LazyLock;

/// What is counted in a hand, each in its own situation.
const FACTS: [&str; 16] = [
    "land, and none was played in their last turn",
    "land, and one was played",
    "land, and none was played yet in this turn of theirs",
    "land, and one was played in this turn of theirs",
    "other card they had the mana for, my turn",
    "other card they had the mana for, their turn",
    "other card that was too expensive, my turn",
    "other card that was too expensive, their turn",
    "trick, no chance passed",
    "trick, one chance passed",
    "trick, two or more chances passed",
    "trick they have no mana for now",
    "trick, and they attack into something bigger",
    "no trick, and they attack into something bigger",
    "trick, nothing cast in their last turn with mana left",
    "second trick",
];
pub const COUNT: usize = FACTS.len();
/// How many dealt hands are written down for each true one.
pub const DEALT: usize = 64;

pub fn names() -> Vec<String> {
    FACTS.map(String::from).to_vec()
}

/// What everybody has seen of this opponent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Situation {
    they: PlayerId,
    their_turn: bool,
    /// Whether they played a land in their last turn, or in this one if it is theirs. `None` before their first one.
    pub land: Option<bool>,
    /// The mana that they left unused when they last could have cast anything.
    pub idle: u32,
    /// How often there were blocks to declare since they last cast something, while they had mana and cards.
    pub chances: usize,
    /// They cast nothing in that turn.
    pub quiet: bool,
    /// Their untapped lands.
    open: u32,
    /// One of their attackers would die to a blocker without killing it.
    pub bold: bool,
}

impl Situation {
    /// In this game as the player sees it: a sample will do.
    pub fn new(g: &Game, me: PlayerId) -> Self {
        let they = PlayerId(1 - me.0);
        let now = (g.turn().number, g.turn().step);
        let mut s = Situation {
            they,
            their_turn: g.is_active(they),
            land: None,
            idle: 0,
            chances: 0,
            quiet: true,
            open: untapped_lands(g, they) as u32,
            bold: false,
        };
        let mut last = 0;
        for h in g.happened() {
            if h.active == they && h.turn > last {
                last = h.turn;
                (s.land, s.quiet) = (Some(false), true);
            }
            match &h.what {
                Public::Played { player, what: Played::Land, .. } if *player == they => {
                    s.land = Some(true);
                }
                Public::Played { player, what: Played::Spell, .. } if *player == they => {
                    (s.chances, s.quiet) = (0, false);
                }
                Public::Ready { players } => {
                    let (open, cards) = players[they.index()];
                    if h.step != Step::DeclareBlockers {
                        s.idle = if h.active == they { open } else { s.idle };
                    } else if open > 0 && cards > 0 && (h.turn, h.step) != now {
                        s.chances += 1;
                    }
                }
                Public::Attacked { by, attackers } if *by == they && h.turn == now.0 => {
                    let mine: Vec<(i32, i32)> = g
                        .controlled_by(me)
                        .filter(|o| g.chars(*o).is(CardType::Creature))
                        .filter(|o| g.object(*o).is_some_and(|o| !o.tapped))
                        .map(|o| size(g, o))
                        .collect();
                    s.bold = attackers.iter().filter(|a| g.object(a.0).is_some()).any(|a| {
                        let (power, left) = size(g, a.0);
                        mine.iter().any(|(p, l)| *p >= left && *l > power)
                    });
                }
                _ => {}
            }
        }
        s
    }

    /// What their hand in this game is, seen from this situation.
    pub fn facts(&self, g: &Game) -> [f32; COUNT] {
        let mut out = [0.0; COUNT];
        let theirs = usize::from(self.their_turn);
        let mut tricks = 0;
        for o in g.zone(Zone::Hand, self.they) {
            let c = g.chars(*o);
            if c.is(CardType::Land) {
                if let Some(played) = self.land {
                    out[2 * theirs + usize::from(played)] += 1.0;
                }
                continue;
            }
            let cost = cost(g, *o) as u32;
            if !is_trick(g, *o) {
                out[4 + theirs + if cost <= self.idle { 0 } else { 2 }] += 1.0;
                continue;
            }
            tricks += 1;
            out[if cost > self.open { 11 } else { 8 + self.chances.min(2) }] += 1.0;
            out[14] += f32::from(u8::from(self.quiet && cost <= self.idle));
        }
        if self.bold {
            out[if tricks > 0 { 12 } else { 13 }] = 1.0;
        }
        out[15] = (tricks - 1).max(0) as f32;
        out
    }
}

#[derive(Deserialize)]
pub struct Habits {
    facts: Vec<String>,
    numbers: Vec<f64>,
}

impl Habits {
    pub fn read(text: &str) -> Result<Habits, String> {
        let h: Habits = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let fits = h.facts == names() && h.numbers.len() == COUNT;
        if fits { Ok(h) } else { Err("they were made with other facts".into()) }
    }
    /// Those in `data/habits.json`.
    pub fn learned() -> &'static Habits {
        static LEARNED: LazyLock<Habits> = LazyLock::new(|| {
            Habits::read(include_str!("../data/habits.json")).expect("the habits can be read")
        });
        &LEARNED
    }
    /// How much likelier or less likely than a dealt hand this one is, times a constant.
    pub fn weight(&self, facts: &[f32; COUNT]) -> f64 {
        let sum = facts.iter().zip(&self.numbers).map(|(x, n)| f64::from(*x) * n).sum::<f64>();
        sum.exp()
    }
}

fn player(name: &str, seed: u64) -> Result<Box<dyn Agent>, String> {
    Ok(match name {
        "heuristic" => Box::new(Heuristic::new(seed)),
        "doubles" => Box::new(Doubles::new(seed)),
        "thrifty" => Box::new(Doubles::new(seed).thrifty()),
        _ => match (name.strip_prefix("search:"), Style::named(name)) {
            (Some(how), _) => Box::new(Search::new(Setup::read(how)?, seed)),
            (_, Some(style)) => Box::new(Script::new(style, seed)),
            _ => return Err(format!("who is {name}?")),
        },
    })
}

/// Attacks and blocks from games of a player against itself, one in four. For each: the number of the game, and then for the
/// opponent's true hand and for `DEALT` others whether it holds a trick that they have the mana for, and its facts.
pub fn hands(
    decks: &[Named],
    reference: &Reference,
    who: &str,
    games: u64,
    seed: u64,
) -> Result<Vec<f32>, String> {
    player(who, 0)?;
    let one = |index: u64| {
        let both = decks.iter().map(|d| d.deck.clone()).collect();
        let config = Config { record_public: true, ..Config::default() };
        let m = Matchup::new(both, vec![AgentKind::Random; 2], reference.clone());
        let (mut g, _) =
            Matchup { config, ..m }.game(seed, index).expect("the decks can be played");
        let mut players = [0, 1].map(|i| player(who, 2 * index + i).expect("this player exists"));
        let mut rng = Rng::new(seed ^ index, 13);
        let mut rows = vec![];
        while g.run().is_some() && g.decisions() < 5_000 {
            let seat = Seat::deciding(&g).expect("a decision is pending");
            let me = seat.player();
            let asks = matches!(seat.decision().kind, Kind::Attack(_) | Kind::Block(_));
            let cards = g.zone(Zone::Hand, PlayerId(1 - me.0)).len();
            if asks && cards > 0 && rng.below(4) == 0 {
                let s = Situation::new(&seat.sample(0), me);
                let mut write = |g: &Game| {
                    rows.push(f32::from(u8::from(holds_trick(g, me))));
                    rows.extend(s.facts(g));
                };
                write(&g);
                (0..DEALT).for_each(|_| write(&world(&seat, Knows::List, rng.next_u64())));
            }
            let answer = players[me.index()].decide(&seat);
            if g.submit(answer).is_err() {
                break;
            }
        }
        let width = (DEALT + 1) * (COUNT + 1);
        rows.chunks(width).flat_map(|r| [&[index as f32], r].concat()).collect::<Vec<f32>>()
    };
    Ok((0..games).into_par_iter().flat_map_iter(one).collect())
}
