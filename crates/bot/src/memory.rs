//! What a network with the part `memory` remembers of its opponent, for two players. Only what everybody at the table has seen
//! (`Game::happened`), so games need `Config::record_public`. Without it, all of this is 0, as before anything has happened.
//!
//! These are the facts that the habits of `guess.rs` are made of, as far as they are about the opponent and not about one hand.

use crate::guess::Situation;
use mtg_engine::{
    Game,
    history::{Played, Public},
    types::PlayerId,
};

/// How many numbers there are.
pub const MEMORY: usize = 14;

/// What `me` remembers in this game.
pub fn remembered(g: &Game, me: PlayerId) -> [f32; MEMORY] {
    if g.happened().is_empty() {
        return [0.0; MEMORY];
    }
    let they = PlayerId(1 - me.0);
    let s = Situation::new(g, me);
    let is = |x: bool| f32::from(u8::from(x));
    // Their turns, those of them with a land, and those since they last cast a spell.
    let (mut turns, mut lands, mut since) = (0.0f32, 0.0f32, 0.0f32);
    let (mut spells, mut answers, mut attacks) = (0.0f32, 0.0f32, 0.0f32);
    let (mut last, mut dropped) = (0, false);
    for h in g.happened() {
        if h.active == they && h.turn > last {
            (last, dropped) = (h.turn, false);
            turns += 1.0;
            since += 1.0;
        }
        match &h.what {
            Public::Played { player, what: Played::Land, .. } if *player == they && !dropped => {
                dropped = true;
                lands += 1.0;
            }
            Public::Played { player, what: Played::Spell, .. } if *player == they => {
                spells += 1.0;
                since = 0.0;
                // In my turn, or in a fight.
                answers += is(h.active == me || h.step.is_combat());
            }
            Public::Attacked { by, attackers } if *by == they => {
                attacks += is(!attackers.is_empty())
            }
            _ => {}
        }
    }
    [
        is(s.land == Some(true)),
        is(s.land == Some(false)),
        s.idle as f32 / 5.0,
        is(s.idle >= 2),
        s.chances.min(6) as f32 / 3.0,
        is(s.chances > 0),
        is(s.quiet && turns > 0.0),
        is(s.bold),
        (turns - lands).min(8.0) / 4.0,
        since.min(8.0) / 4.0,
        spells.min(20.0) / 10.0,
        answers.min(8.0) / 4.0,
        attacks / turns.max(1.0),
        turns.min(20.0) / 10.0,
    ]
}
