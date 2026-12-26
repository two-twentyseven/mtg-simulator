//! Sagas and their chapters. CR 702.155, 715.

use crate::{
    card::{Ability, Keyword, Value},
    event::{Event, MoveCause, simple_move},
    state::{Game, ObjKind, Zone},
    types::{Entity, LORE, ObjId, PlayerId},
    view::Chars,
};

impl Chars {
    /// The number of a chapter ability, by the position of any part of it. [CR 715.2a]
    fn chapter(&self, i: usize) -> Option<u32> {
        if self.keyword_of(i) != Some(Keyword::Chapter) {
            return None;
        }
        self.abilities[..=i].iter().rev().find_map(chapter_number)
    }
    /// Whether this is part of a read ahead ability that is redundant, as it has another.
    /// [CR 702.155c]
    pub(crate) fn reads_again(&self, i: usize) -> bool {
        self.keyword_of(i) == Some(Keyword::ReadAhead)
            && self.abilities[..i].iter().filter(|a| a.is(Keyword::ReadAhead)).count() > 1
    }
    /// The greatest number among its chapter abilities, or 0: that of its final chapter ability.
    /// [CR 715.2d, 715.2e]
    pub(crate) fn final_chapter(&self) -> u32 {
        self.abilities.iter().filter_map(chapter_number).max().unwrap_or(0)
    }
}
fn chapter_number(a: &Ability) -> Option<u32> {
    match a {
        Ability::Named(n) if n.word == Keyword::Chapter => match n.n {
            Some(Value::N(n)) => Some(n as u32),
            _ => None,
        },
        _ => None,
    }
}

impl Game {
    /// With read ahead, no chapter but the chosen one triggers in the turn it enters.
    /// [CR 702.155a, 702.155c]
    pub(crate) fn chapter_can_trigger(&self, obj: ObjId, i: usize) -> bool {
        let c = self.chars(obj);
        let Some(n) = c.chapter(i).filter(|_| c.with(Keyword::ReadAhead)) else { return true };
        !self.entered_now(self.obj(obj)) || self.counters_on(Entity::Object(obj), &LORE) == n
    }
    /// A lore counter on each Saga of the active player as their precombat main phase begins.
    /// [CR 505.4, 703.4f, 715.3, 715.3c]
    pub(crate) fn lore_counters(&self, by: PlayerId) -> Vec<Event> {
        let theirs = self.battlefield.iter().filter(|o| {
            let c = self.chars(**o);
            self.obj(**o).controller == Some(by) && c.is_a("Saga") && c.final_chapter() > 0
        });
        let put = |o: &ObjId| Event::PutCounters {
            on: Entity::Object(*o),
            kind: LORE.clone(),
            count: 1,
            by,
            effect: false,
            had: 0,
        };
        theirs.map(put).collect()
    }
    /// Whether they roll to visit their Attractions then. [CR 505.5, 703.4g, 718.4]
    pub(crate) fn controls_attractions(&self, p: PlayerId) -> bool {
        let theirs = |o: &&ObjId| self.obj(**o).controller == Some(p);
        self.battlefield.iter().filter(theirs).any(|o| self.chars(*o).is_a("Attraction"))
    }
    /// The sacrifice of a Saga whose last chapter is over. [CR 704.5s, 715.4]
    pub(crate) fn finished_saga(&self, obj: ObjId) -> Option<Event> {
        let c = self.chars(obj);
        let last = c.final_chapter();
        let over = c.is_a("Saga")
            && last > 0
            && self.counters_on(Entity::Object(obj), &LORE) >= last
            && !self.chapter_is_pending(obj);
        let event = simple_move(obj, Zone::Graveyard, MoveCause::Sacrifice);
        (over && !self.cant_happen(&event)).then_some(event)
    }
    /// Whether one of its chapter abilities has triggered and hasn't left the stack.
    fn chapter_is_pending(&self, obj: ObjId) -> bool {
        let c = self.chars(obj);
        let on_stack = self.stack.iter().filter_map(|o| match &self.obj(*o).kind {
            ObjKind::Ability(a) if a.triggered => Some(&**a),
            _ => None,
        });
        on_stack.chain(self.triggered.iter().map(|t| &t.ability)).any(|a| {
            // One that it has lost since can't be told from the others. One that a chapter has
            // created, "when you do", isn't a chapter ability.
            let chapter = |i| c.position(i).is_none_or(|n| c.chapter(n).is_some());
            a.source == obj && a.index.is_some_and(chapter)
        })
    }
}
