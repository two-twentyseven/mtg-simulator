//! Playing for ante. CR 407.

use crate::{
    card::Ref,
    decks::DeckRule,
    eval::Scope,
    event::{Event, Move, MoveCause},
    state::{Game, GameResult, Zone},
    types::{ObjId, PlayerId},
};

impl Game {
    /// Everybody puts a random card of their deck into the ante zone. [CR 407.2]
    pub(crate) fn play_for_ante(&mut self) -> Vec<Event> {
        let players: Vec<_> = self.apnap().filter(|_| self.config.ante).collect();
        let mut out = vec![];
        for p in players {
            let n = self.player(p).library.len();
            if n > 0 {
                let i = self.rng.below(n);
                let card = self.player(p).library[i];
                let up = Move::new(card, Zone::Ante, MoveCause::Effect);
                out.push(Event::Move(Move { by: Some(p), ..up }));
            }
        }
        out
    }
    /// The winner owns what is in the ante zone. If a team wins, nothing says who of them does.
    /// [CR 407.2]
    pub(crate) fn win_ante(&mut self) {
        if let Some(GameResult::Win(p)) = self.result {
            for o in self.ante.clone() {
                self.now_owned_by(o, p);
            }
        }
    }
    /// "[who] owns [what]" from now on. [CR 407.3]
    pub(crate) fn own(&self, who: &Ref, what: &Ref, s: &Scope) -> Vec<Event> {
        let Some(player) = self.ref_players(who, s).first().copied() else { return vec![] };
        let all = self.ref_objects(what, s).into_iter();
        all.map(|obj| Event::Own { player, obj }).collect()
    }
    /// In a zone of which each player has their own, it is in that of its new owner then.
    /// [CR 400.3, 407.3]
    pub(crate) fn now_owned_by(&mut self, obj: ObjId, p: PlayerId) {
        let (zone, old) = (self.obj(obj).zone, self.obj(obj).owner);
        if old == p {
            return;
        }
        let there = self.cards_there().into_iter().filter(|(_, o)| o.id == obj);
        let cards: Vec<_> = there.map(|(c, _)| c).collect();
        for c in cards {
            std::sync::Arc::make_mut(&mut self.cards)[c.index()].owner = p;
        }
        self.objects.get_mut(obj).owner = p;
        let shared = [Zone::Battlefield, Zone::Stack, Zone::Exile, Zone::Command, Zone::Ante];
        if !shared.contains(&zone) {
            self.zone_mut(zone, old).retain(|o| *o != obj);
            self.zone_mut(zone, p).push(obj);
        }
        self.objects.unsettle();
    }
}

impl crate::card::CardDef {
    /// Whether it can only be in a deck or a sideboard if the game is played for ante. [CR 407.3]
    pub fn is_for_ante(&self) -> bool {
        crate::decks::rules(self).any(|r| *r == DeckRule::OnlyForAnte)
    }
}
