//! Plays random games while checking that the engine keeps its promises.
//!
//! After every event the engine checks its own structure
//! (`Config::check_invariants`). At decisions, this module also checks that:
//!
//! - every option offered is accepted, and answers that break the rules of the
//!   decision are refused without changing anything;
//! - an observation is the same for every state the player can't tell apart;
//! - a clone, and a game saved and loaded, continue exactly like the original;
//! - replaying the answers gives the same final state.

use crate::{
    agent::random_answer,
    run::{Matchup, Outcome, game_seed, in_pool, replay},
};
use mtg_engine::{
    Game,
    decision::{Answer, Decision, Kind},
    pairing::{Pair, Pairing},
    rng::Rng,
    types::{Entity, ObjId, PlayerId},
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Attacks or blocks that are possible one by one, but not together.
fn unpaired(p: &Pairing) -> Vec<Vec<Pair>> {
    let mut out = vec![];
    out.extend(p.pairs.first().map(|x| vec![*x; 2]));
    if p.several.is_empty() {
        let same = p.pairs.windows(2).find(|w| w[0].0 == w[1].0);
        out.extend(same.map(<[Pair]>::to_vec));
    }
    let of = |v: &[usize]| v.iter().map(|i| p.pairs[*i]).collect::<Vec<_>>();
    // Several of the same creature would be wrong for another reason.
    let creatures = |v: &[usize]| {
        let mut v = of(v);
        v.dedup_by_key(|x| x.0);
        v
    };
    for m in &p.most {
        let v = creatures(&m.pairs);
        out.extend((v.len() > m.n as usize).then_some(v));
    }
    if p.needed > 0 {
        out.push(vec![]);
    }
    out
}

/// Answers that do not fit the decision.
pub fn wrong_answers(d: &Decision) -> Vec<Answer> {
    let nobody = ObjId(u32::MAX);
    let no_one = Entity::Object(nobody);
    let kind = match &d.kind {
        Kind::Choose { .. } | Kind::Name { .. } => Answer::YesNo(true),
        _ => Answer::Choose(0),
    };
    let mut v = vec![kind];
    match &d.kind {
        Kind::Choose { options, .. } => v.push(Answer::Choose(options.len())),
        Kind::Name { names } => v.push(Answer::Choose(names.len())),
        Kind::YesNo => {}
        Kind::Number { min, max } => {
            v.push(Answer::Number(max + 1));
            v.extend(min.checked_sub(1).map(Answer::Number));
        }
        Kind::Select { from, min, max, .. } => {
            if *min > 0 {
                v.push(Answer::Select(from[..min - 1].to_vec()));
                v.push(Answer::Select(vec![no_one; *min]));
            }
            if *min > 1 {
                v.push(Answer::Select(vec![from[0]; *min]));
            }
            if *max < from.len() {
                v.push(Answer::Select(from[..=*max].to_vec()));
            }
        }
        Kind::Gather { from, worth, total } => {
            if *total > 0 {
                v.push(Answer::Select(vec![]));
            }
            v.push(Answer::Select([&from[..], &[no_one]].concat()));
            // The same one twice.
            if let Some(i) = worth.iter().position(|w| w * 2 >= *total) {
                v.push(Answer::Select(vec![from[i]; 2]));
            }
        }
        Kind::Attack(p) => {
            v.push(Answer::Attack(vec![(nobody, d.player.into())]));
            v.extend(p.pairs.first().map(|(a, _)| Answer::Attack(vec![(*a, d.player.into())])));
            v.extend(unpaired(p).into_iter().map(Answer::Attack));
        }
        Kind::Block(p) => {
            let attacker = |(b, a): Pair| (b, a.object().expect("blocks are of attackers"));
            v.extend(p.pairs.first().map(|(b, _)| Answer::Block(vec![(*b, nobody)])));
            v.extend(p.pairs.first().map(|(b, _)| Answer::Block(vec![(*b, *b)])));
            let v2 = unpaired(p).into_iter();
            v.extend(v2.map(|v| Answer::Block(v.into_iter().map(attacker).collect())));
        }
        Kind::Divide { total, among, min_each, .. } => {
            let mut some = vec![*min_each; among.len()];
            let rest = min_each * (among.len() as u32 - 1);
            some[0] = total + 1 - rest;
            v.push(Answer::Divide(some.clone()));
            some[0] = total - 1 - rest;
            v.push(Answer::Divide(some));
            v.push(Answer::Divide(vec![*total]));
        }
    }
    v
}

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// Where two texts first differ, with a few lines around that.
fn difference(a: &str, b: &str) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    let at = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let near = |x: &[&str]| x[at.saturating_sub(12)..(at + 6).min(x.len())].join("\n");
    format!("{}\n--- and not ---\n{}", near(&a), near(&b))
}

/// The checks at one decision.
fn check_decision(game: &mut Game, rng: &mut Rng) -> Result<(), String> {
    let d = game.decision().expect("a decision is pending").clone();
    let hash = game.state_hash();

    for a in wrong_answers(&d) {
        ensure(game.submit(a.clone()).is_err(), || format!("{a:?} was accepted for {d:?}"))?;
        ensure(game.state_hash() == hash, || format!("refusing {a:?} changed the state"))?;
    }
    let candidates: Vec<Answer> = match &d.kind {
        Kind::Choose { options, .. } => (0..options.len()).map(Answer::Choose).collect(),
        Kind::YesNo => vec![Answer::YesNo(true), Answer::YesNo(false)],
        _ => (0..3).map(|_| random_answer(&d, rng)).collect(),
    };
    for a in candidates {
        let mut g = game.clone();
        g.submit(a.clone()).map_err(|e| format!("{a:?} was refused for {d:?}: {e}"))?;
        g.run();
    }
    // Somebody can concede at any time, and the others play on. [CR 104.3a, 800.4a]
    if game.players().len() > 2 {
        let mut g = game.clone();
        let who = PlayerId(rng.below(g.players().len()) as u8);
        g.concede(who);
        for _ in 0..12 {
            let Some(d) = g.run().cloned() else { break };
            let a = random_answer(&d, rng);
            g.submit(a.clone()).map_err(|e| format!("{a:?} after {who:?} conceded: {e}"))?;
        }
        // Whoever concedes a subgame still plays the main game. [CR 730.5]
        let over = g.with_main_games().count() < game.with_main_games().count();
        let lost = g.players()[who.index()].lost.is_some();
        ensure(lost || over, || format!("{who:?} is back at {d:?}"))?;
        g.check_invariants().map_err(|e| format!("after {who:?} conceded at {d:?}: {e}"))?;
    }
    ensure(game.state_hash() == hash, || "playing on a clone changed the original".into())?;

    for i in 0..game.players().len() {
        let viewer = PlayerId(i as u8);
        let seen = game.observe(viewer);
        let mut other = game.sample(viewer, rng.next_u64());
        other.check_invariants().map_err(|e| format!("in a sampled game: {e}"))?;
        let sampled = other.observe(viewer);
        ensure(sampled == seen, || {
            let how = difference(&format!("{seen:#?}"), &format!("{sampled:#?}"));
            format!(
                "{viewer:?} can tell a sampled game from the real one at {:?}:\n{how}",
                d.reason
            )
        })?;
        // It must also be playable.
        for _ in 0..5 {
            let Some(d) = other.run() else { break };
            let a = random_answer(d, rng);
            other.submit(a.clone()).map_err(|e| format!("{a:?} in a sampled game: {e}"))?;
        }
    }

    let saved = serde_json::to_string(game).map_err(|e| e.to_string())?;
    let mut loaded: Game = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
    ensure(loaded.state_hash() == hash, || "loading a saved game changed it".into())?;
    let mut copy = game.clone();
    for _ in 0..20 {
        let Some(d) = copy.run().cloned() else { break };
        ensure(loaded.run() == Some(&d), || "a loaded game asks something else".into())?;
        let a = random_answer(&d, rng);
        copy.submit(a.clone())?;
        loaded.submit(a)?;
    }
    copy.run();
    loaded.run();
    ensure(copy.state_hash() == loaded.state_hash(), || "a loaded game went its own way".into())
}

/// Play one random game. Structure is checked after every event and replay at
/// the end; the costlier checks are made at about one decision in `every`.
pub fn check_game(m: &Matchup, series: u64, index: u64, every: usize) -> Result<Outcome, String> {
    let mut m = m.clone();
    m.config.check_invariants = true;
    let fail = |e: String| format!("game {index} (seed {}): {e}", game_seed(series, index));
    let (mut game, mut agents) = m.game(series, index)?;
    // The replay goes through the same states, which have been checked by then.
    m.config.check_invariants = false;
    let (mut start, _) = m.game(series, index)?;
    let mut rng = Rng::new(game_seed(series, index), 2 << 32);
    let mut answers = vec![];
    while game.run().is_some() {
        if rng.below(every) == 0 {
            check_decision(&mut game, &mut rng).map_err(fail)?;
        }
        let seat = crate::Seat::deciding(&game).expect("a decision is pending");
        let answer = agents[seat.player().index()].decide(&seat);
        game.submit(answer.clone()).map_err(fail)?;
        answers.push(answer);
    }
    game.check_invariants().map_err(fail)?;
    replay(&mut start, &answers).map_err(fail)?;
    ensure(start.state_hash() == game.state_hash(), || {
        fail("the replay ended in a different state".into())
    })?;
    let end = game.state_hash().rotate_left(index as u32 % 64);
    ENDS.fetch_xor(end ^ series.wrapping_mul(0x9E3779B97F4A7C15), Relaxed);
    Ok(m.outcome(&game, index))
}
/// The final states of all games so far.
static ENDS: AtomicU64 = AtomicU64::new(0);

/// Check games `0..games` in parallel and report the first failure. With `MTG_ENDS` set, it prints
/// what stands for all final states, which a change that only makes things faster leaves alone.
pub fn check_many(
    m: &Matchup,
    series: u64,
    games: u64,
    every: usize,
    threads: Option<usize>,
) -> Result<Vec<Outcome>, String> {
    let all = in_pool(threads, || {
        (0..games).into_par_iter().map(|i| check_game(m, series, i, every)).collect()
    });
    if std::env::var("MTG_ENDS").is_ok() {
        println!("ENDS {:016x}", ENDS.load(Relaxed));
    }
    all
}
