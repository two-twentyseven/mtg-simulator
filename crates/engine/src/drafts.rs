//! What happened in a draft, as far as it matters for the game: what players noted, and cards they
//! drafted but don't play with. CR 607.2n, 905.2b.

use crate::{
    card::{Ability, Filter},
    eval::Scope,
    event::{Event, Move, MoveCause},
    state::{Game, Zone},
    types::{Entity, ObjId, PlayerId},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Something a player noted as they drafted a card. [CR 905.2b]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct DraftNote {
    /// The name of the card that asked for it.
    pub card: Arc<str>,
    pub noted: Noted,
}
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Noted {
    Number(u32),
    /// The name of a card, a creature type, or a color.
    Word(Arc<str>),
}

impl Game {
    fn notes(&self, p: PlayerId, card: &str) -> impl Iterator<Item = &Noted> {
        let all = self.player(p).notes.iter().filter(move |n| *n.card == *card);
        all.map(|n| &n.noted)
    }
    /// "The highest number you noted for cards named [card]". [CR 905.2b]
    pub(crate) fn highest_noted(&self, p: PlayerId, card: &str) -> i32 {
        let number = |n: &Noted| if let Noted::Number(n) = n { Some(*n as i32) } else { None };
        self.notes(p, card).filter_map(number).max().unwrap_or(0)
    }
    /// The words they noted for cards named [card]. [CR 905.2b]
    pub(crate) fn words_noted(&self, p: PlayerId, card: &str) -> impl Iterator<Item = &Arc<str>> {
        self.notes(p, card).filter_map(|n| if let Noted::Word(w) = n { Some(w) } else { None })
    }

    /// The next card of their deck, from this place on, that lets them set aside cards they drafted.
    /// Its place, how many cards at least and at most, and those there are. [CR 607.2n]
    pub(crate) fn sets_aside(
        &self,
        p: PlayerId,
        from: usize,
    ) -> Option<(usize, usize, usize, Vec<Entity>)> {
        let mut left = self.player(p).library.iter().enumerate().skip(from);
        let (at, card, what, min, max) = left.find_map(|(i, o)| {
            self.chars(*o).abilities.iter().find_map(|a| match a {
                Ability::SetsAside { what, min, max } => Some((i, *o, what, *min, *max)),
                _ => None,
            })
        })?;
        let filters: Vec<_> = [Filter::In(Zone::Outside)].into_iter().chain(what.clone()).collect();
        let scope = Scope::new(card, p);
        // Not the cards of the main game, if this is a subgame.
        let theirs = self.player(p).outside.iter().filter(|o| self.obj(**o).in_main.is_none());
        let theirs = theirs.map(|o| Entity::Object(*o));
        let from: Vec<_> = theirs.filter(|e| self.matches(*e, &filters, &scope)).collect();
        let max = max.map_or(from.len(), |m| (m as usize).min(from.len()));
        Some((at, min as usize, max, from))
    }
    /// They exile these for a card that they have revealed from their deck. [CR 607.2n]
    pub(crate) fn set_aside(&self, p: PlayerId, card: ObjId, those: &[ObjId]) -> Vec<Event> {
        let name = &self.chars(card).name;
        let exile = those.iter().map(|o| {
            let set_aside = Some(name.clone());
            Event::Move(Move {
                by: Some(p),
                set_aside,
                ..Move::new(*o, Zone::Exile, MoveCause::Effect)
            })
        });
        exile.collect()
    }
}
