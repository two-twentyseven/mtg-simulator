//! Dungeons and venturing into them. CR 309, 701.49.

use std::sync::Arc;

use crate::{
    card::{Ability, When},
    event::Event,
    state::{Game, ObjKind, Object, PlayerSet, Zone},
    types::{CardType, ObjId, PlayerId, Subtype, Title},
    view::Chars,
};

/// Where a player's venture marker is. [CR 309.4]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub struct Marker {
    /// The dungeon card in the command zone.
    pub dungeon: ObjId,
    /// The rooms are numbered in the order of their abilities; the topmost one is 0.
    pub room: usize,
}

/// What venturing into the dungeon comes to now. [CR 309.5]
pub(crate) enum Ahead {
    /// First the dungeon they are at the end of is completed. [CR 309.5b, 701.49c]
    Complete(ObjId),
    /// One of these is brought into the game. [CR 309.2a, 701.49a, 701.49d]
    Dungeons(Vec<Arc<Chars>>),
    /// The marker moves to one of these rooms. [CR 309.5a, 701.49b]
    Rooms(ObjId, Vec<usize>),
}

impl Chars {
    /// The rooms of a dungeon: the name of each, and those of the rooms it leads to.
    /// [CR 309.4, 309.4c]
    pub fn rooms(&self) -> impl Iterator<Item = (&Arc<str>, &[Arc<str>])> {
        self.triggered().filter_map(|(_, a)| match &a.when {
            When::Room { name, leads_to } => Some((name, &leads_to[..])),
            _ => None,
        })
    }
    pub(crate) fn room_name(&self, room: usize) -> Option<&Arc<str>> {
        self.rooms().nth(room).map(|(name, _)| name)
    }
    /// Where the arrows from this room point; nowhere from the bottommost one.
    fn exits(&self, room: usize) -> Vec<usize> {
        let to = self.rooms().nth(room).map_or(&[][..], |(_, to)| to);
        to.iter().filter_map(|n| self.rooms().position(|(m, _)| m == n)).collect()
    }
}

impl Game {
    /// What happens next if this player ventures into the dungeon, or into one of this type.
    pub(crate) fn ahead(&self, p: PlayerId, into: Option<Subtype>) -> Ahead {
        let Some(Marker { dungeon, room }) = self.player(p).marker else {
            let fits = |c: &&Arc<Chars>| match into {
                Some(t) => c.subtypes.contains(&t),
                None => !c.abilities.iter().any(|a| matches!(a, Ability::OnlyByType)),
            };
            return Ahead::Dungeons(self.dungeons.iter().filter(fits).cloned().collect());
        };
        match self.chars(dungeon).exits(room) {
            none if none.is_empty() => Ahead::Complete(dungeon),
            exits => Ahead::Rooms(dungeon, exits),
        }
    }
    /// A dungeon card comes into the game, with the marker on its topmost room.
    /// [CR 309.2b, 309.4a]
    pub(crate) fn enter_dungeon(&mut self, player: PlayerId, card: &Arc<Chars>) -> ObjId {
        let id = self.new_id();
        let kind = ObjKind::Dungeon(card.clone());
        let known_by = PlayerSet::ALL;
        let object = Object::new(id, kind, Zone::Command, player, self.clock);
        self.objects.insert(Object { known_by, ..object });
        self.command.push(id);
        self.players[player.index()].marker = Some(Marker { dungeon: id, room: 0 });
        id
    }
    /// It is removed from the game, which completes it. [CR 309.7]
    pub(crate) fn complete_dungeon(&mut self, player: PlayerId, dungeon: ObjId) {
        let name = self.chars(dungeon).name.clone();
        self.ceases(dungeon);
        let p = &mut self.players[player.index()];
        p.marker = None;
        p.completed.push(name);
    }
    /// A dungeon whose bottommost room this player is in, once that room's ability is over.
    /// [CR 309.6, 704.5t]
    pub(crate) fn finished_dungeon(&self, player: PlayerId) -> Option<Event> {
        let Marker { dungeon, room } = self.player(player).marker?;
        let over = self.chars(dungeon).exits(room).is_empty() && !self.has_triggered(dungeon);
        over.then_some(Event::CompleteDungeon { player, dungeon })
    }
    /// Who the monarch is and who has the initiative. [CR 726.1, 727.1]
    pub fn titles(&self) -> &std::collections::BTreeMap<Title, PlayerId> {
        &self.titles
    }
    /// The name of the room this player is in.
    pub fn room(&self, p: PlayerId) -> Option<&Arc<str>> {
        let Marker { dungeon, room } = self.player(p).marker?;
        self.chars(dungeon).room_name(room)
    }
}

/// Dungeon cards aren't part of anyone's deck or sideboard, where effects that bring in cards from
/// outside the game look. [CR 309.2, 309.2d]
pub(crate) fn is_dungeon(c: &crate::card::CardDef) -> bool {
    c.types.contains(CardType::Dungeon)
}
