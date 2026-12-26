//! What a game was like, turn by turn, for those who study many of them. It has no influence on how
//! the game goes, and nobody in it can see it. Subgames aren't included.

use crate::{
    event::{Event, Move, MoveCause},
    state::{Game, Step},
    types::{CardType, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub(crate) struct History {
    turns: Vec<TurnEnd>,
    plays: Vec<Play>,
    /// For each player.
    now: Vec<Tally>,
    /// How often the game was restarted.
    restarts: u32,
}
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
struct Tally {
    /// The turns they have begun.
    turns: u32,
    /// In this turn.
    spells: u32,
    mana: u32,
}

/// How things were as a turn ended, or as the game ended during it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TurnEnd {
    /// How often the game had been restarted before: turns are counted anew each time. [CR 728.1]
    pub restarts: u32,
    pub turn: u32,
    pub active: PlayerId,
    pub players: Vec<PlayerThen>,
}
/// What a player had then, and what they had done in that turn.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PlayerThen {
    /// How many turns they had begun, or shared, since the game or the position began.
    pub own_turn: u32,
    pub life: i32,
    pub hand: u32,
    pub library: u32,
    pub graveyard: u32,
    /// Lands they controlled. One that is also a creature is counted here as well as there.
    pub lands: u32,
    pub creatures: u32,
    /// The power of those creatures together.
    pub power: i32,
    /// Other permanents.
    pub others: u32,
    pub drawn: u32,
    pub lands_played: u32,
    pub spells: u32,
    pub mana_spent: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Played {
    Land,
    Spell,
    /// An activated ability that isn't a mana ability.
    Ability,
}
/// Something that a player has played, cast, or activated.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Play {
    /// See `TurnEnd`.
    pub restarts: u32,
    pub turn: u32,
    pub step: Step,
    pub player: PlayerId,
    /// How many turns that player had begun, this one included.
    pub own_turn: u32,
    pub what: Played,
    /// Its name, or that of the object which has the ability. Empty if it was cast face down.
    pub card: Arc<str>,
    pub mana_spent: u32,
}

impl Game {
    /// Each turn so far, if `Config::record_turns` is on. The one that isn't over is among them only
    /// if the game is.
    pub fn turn_ends(&self) -> Vec<TurnEnd> {
        let mut all = self.history.turns.clone();
        if self.config.record_turns && self.result.is_some() && self.turn.number > 0 {
            all.push(self.turn_end());
        }
        all
    }
    /// What was played so far, if `Config::record_plays` is on.
    pub fn plays(&self) -> &[Play] {
        &self.history.plays
    }

    fn records(&self) -> bool {
        (self.config.record_turns || self.config.record_plays) && self.main.is_none()
    }
    fn turn_end(&self) -> TurnEnd {
        let one = |i: usize| {
            let (id, p) = (PlayerId(i as u8), &self.players[i]);
            let now = self.history.now.get(i).cloned().unwrap_or_default();
            let mut then = PlayerThen {
                own_turn: now.turns,
                life: p.life,
                hand: p.hand.len() as u32,
                library: p.library.len() as u32,
                graveyard: p.graveyard.len() as u32,
                lands: 0,
                creatures: 0,
                power: 0,
                others: 0,
                drawn: p.drawn,
                lands_played: p.lands_played,
                spells: now.spells,
                mana_spent: now.mana,
            };
            for o in self.controlled_by(id) {
                let c = self.chars(o);
                let (land, creature) = (c.is(CardType::Land), c.is(CardType::Creature));
                then.lands += u32::from(land);
                then.creatures += u32::from(creature);
                then.power += c.power.filter(|_| creature).unwrap_or(0);
                then.others += u32::from(!land && !creature);
            }
            then
        };
        TurnEnd {
            restarts: self.history.restarts,
            turn: self.turn.number,
            active: self.turn.active,
            players: (0..self.players.len()).map(one).collect(),
        }
    }
    /// Just before the turn of this player begins.
    pub(crate) fn record_turn(&mut self, next: PlayerId) {
        if !self.records() {
            return;
        }
        let ended = (self.config.record_turns && self.turn.number > 0).then(|| self.turn_end());
        let h = Arc::make_mut(&mut self.history);
        h.turns.extend(ended);
        for p in &mut h.now {
            (p.spells, p.mana) = (0, 0);
        }
        self.count_turn(next);
    }
    /// This turn ends here, and turns are counted from the beginning again. [CR 728.1]
    pub(crate) fn record_restart(&mut self) {
        if !self.records() {
            return;
        }
        let ended = (self.config.record_turns && self.turn.number > 0).then(|| self.turn_end());
        let h = Arc::make_mut(&mut self.history);
        h.turns.extend(ended);
        h.now.clear();
        h.restarts += 1;
    }
    /// A turn of this player is one more of their own. Also the one in which a position begins.
    pub(crate) fn count_turn(&mut self, active: PlayerId) {
        if !self.records() {
            return;
        }
        let (players, team) = (self.players.len(), self.side(active));
        let h = Arc::make_mut(&mut self.history);
        h.now.resize_with(players, Tally::default);
        for p in team {
            h.now[p.index()].turns += 1;
        }
    }
    /// After these events have happened.
    pub(crate) fn record(&mut self, events: &[Event]) {
        if !self.records() {
            return;
        }
        let spent = |o: ObjId| {
            let a = self.obj(o).announced.as_ref();
            a.map_or(0, |a| a.spent.len() as u32)
        };
        let mut plays = vec![];
        let mut mana = vec![];
        for e in events {
            let (player, what, card, mana_spent) = match e {
                Event::SpendMana { player, mana: m } => {
                    mana.push((*player, m.len() as u32));
                    continue;
                }
                Event::Move(Move { cause: MoveCause::PlayLand, became: Some(o), .. }) => {
                    let by = self.obj(*o).controller.expect("somebody has played it");
                    (by, Played::Land, *o, 0)
                }
                Event::SpellCast { spell } => {
                    let by = self.obj(*spell).controller.expect("somebody has cast it");
                    (by, Played::Spell, *spell, spent(*spell))
                }
                Event::Activated { player, source, .. } => {
                    let ability = events.iter().find_map(|e| match e {
                        Event::Announce { obj, .. } => Some(*obj),
                        _ => None,
                    });
                    (*player, Played::Ability, *source, ability.map_or(0, spent))
                }
                _ => continue,
            };
            plays.push(Play {
                restarts: self.history.restarts,
                turn: self.turn.number,
                step: self.turn.step,
                player,
                own_turn: self.history.now.get(player.index()).map_or(0, |t| t.turns),
                what,
                card: self.chars(card).name.clone(),
                mana_spent,
            });
        }
        if plays.is_empty() && mana.is_empty() {
            return;
        }
        let (players, keep) = (self.players.len(), self.config.record_plays);
        let h = Arc::make_mut(&mut self.history);
        h.now.resize_with(players, Tally::default);
        for (p, n) in mana {
            h.now[p.index()].mana += n;
        }
        for p in plays {
            h.now[p.player.index()].spells += u32::from(p.what == Played::Spell);
            if keep {
                h.plays.push(p);
            }
        }
    }
}
