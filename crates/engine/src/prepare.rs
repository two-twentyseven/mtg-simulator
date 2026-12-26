//! Preparation cards (CR 723).

use std::sync::Arc;

use crate::{
    event::{Event, Move},
    state::{Game, ObjKind, Object, PlayerSet, Zone},
    types::{ObjId, PlayerId},
    view::{Chars, Layout},
};

impl Game {
    /// The prepare spell that this has, whatever else applies to it. [CR 723.2a, 723.3c]
    fn prepare_spell(&self, obj: ObjId) -> Option<&Arc<Chars>> {
        let sides = self.chars(obj).other.as_ref()?;
        (sides.layout == Layout::Prepare).then(|| &sides.each[0])
    }
    /// Whether it can become prepared. [CR 723.3a]
    pub(crate) fn can_prepare(&self, obj: ObjId) -> bool {
        let o = self.present(obj).filter(|o| o.zone == Zone::Battlefield);
        o.is_some_and(|o| o.prepared.is_none()) && self.prepare_spell(obj).is_some()
    }
    /// Create the copies for what has just become prepared, or has phased in prepared.
    /// [CR 723.3a, 723.3c]
    pub(crate) fn copy_prepare_spells(&mut self, events: &[Event]) {
        let may = |e: &Event| {
            matches!(
                e,
                Event::Prepare { on: true, .. }
                    | Event::PhaseIn { .. }
                    | Event::Move(Move { to: Zone::Battlefield, .. })
                    | Event::CreateToken { .. }
            )
        };
        if !events.iter().any(may) {
            return;
        }
        let new = |o: &&ObjId| self.obj(**o).prepared == Some(None);
        let new: Vec<_> = self.battlefield.iter().filter(new).copied().collect();
        for obj in new {
            let spell = self.prepare_spell(obj).cloned();
            let copy = spell.map(|c| {
                let id = self.new_id();
                let by = self.obj(obj).controller.expect("it is a permanent");
                let made = Object::new(id, ObjKind::Copy(c), Zone::Exile, by, self.clock);
                self.objects.insert(Object { known_by: PlayerSet::ALL, ..made });
                self.exile.push(id);
                id
            });
            self.objects.get_mut(obj).prepared = copy.map(Some);
        }
    }
    /// What the prepared permanent of each such copy is, while it is prepared.
    fn prepared_with(&self) -> impl Iterator<Item = (ObjId, ObjId)> {
        let all = self.battlefield.iter();
        all.filter_map(|o| Some((*o, self.obj(*o).prepared.flatten()?)))
    }
    /// Whether this copy stays in exile. [CR 723.3c, 704.5e]
    pub(crate) fn is_kept_ready(&self, copy: ObjId) -> bool {
        self.prepared_with().any(|(_, c)| c == copy)
    }
    /// The copies that `p` may cast. [CR 723.3c]
    pub(crate) fn ready_spells(&self, p: PlayerId) -> impl Iterator<Item = ObjId> {
        let own = self.prepared_with().filter(move |(o, _)| self.obj(*o).controller == Some(p));
        own.map(|(_, c)| c).filter(|c| self.present(*c).is_some())
    }
    /// What was prepared with this spell isn't any more, now that it has been cast. [CR 723.3c]
    pub(crate) fn use_up(&mut self, spell: ObjId) {
        let was = |c: ObjId| self.obj(c).departed.as_ref().is_some_and(|d| d.became == Some(spell));
        let done: Vec<_> = self.prepared_with().filter(|(_, c)| was(*c)).map(|(o, _)| o).collect();
        for obj in done {
            self.objects.get_mut(obj).prepared = None;
        }
    }
}
