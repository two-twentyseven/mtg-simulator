//! Phasing (CR 702.26). A phased-out permanent stays in its zone and keeps everything it has,
//! but it isn't in the list of the battlefield and not `present`, so nothing finds it.
//! These events aren't those of changing zones, attaching, or tapping, so what triggers on
//! those doesn't see them. [CR 702.26d, 702.26j]

use crate::{
    card::Keyword,
    event::Event,
    state::{Game, Object, Zone},
    types::{Entity, ObjId},
};
use serde::{Deserialize, Serialize};

/// How a permanent is phased out. [CR 110.5]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Phased {
    /// It is attached to this, which has phased out at the same time and which it waits for:
    /// "indirectly". [CR 702.26g]
    pub with: Option<ObjId>,
    /// "Until" something happens, so not during an untap step. [CR 610.4a]
    pub held: bool,
    /// When it did.
    pub(crate) timestamp: u64,
}

impl Object {
    /// Whether it is where its zone says, and exists as far as the rules are concerned.
    /// [CR 702.26b]
    pub fn is_there(&self) -> bool {
        self.departed.is_none() && self.phased.is_none()
    }
}

impl Game {
    /// The permanents that are phased out. [CR 702.26b]
    pub fn phased_out(&self) -> &[ObjId] {
        &self.phased_out
    }
    /// Whether it is on the battlefield, phased out or not. [CR 702.26d]
    pub(crate) fn is_permanent(&self, id: ObjId) -> bool {
        let o = self.object(id);
        o.is_some_and(|o| o.departed.is_none() && o.zone == Zone::Battlefield)
    }

    /// These phase out, and what is attached to them does with them.
    /// [CR 702.26g, 702.26h]
    pub(crate) fn phasing_out(&self, these: &[ObjId], held: bool) -> Vec<Event> {
        let can = |o: &ObjId| {
            let it = self.present(*o).is_some_and(|o| o.zone == Zone::Battlefield);
            it && !self.cant_happen(&Event::PhaseOut { obj: *o, with: None, held })
        };
        let mut all: Vec<(ObjId, Option<ObjId>)> = vec![];
        for obj in these.iter().copied().filter(can) {
            if !all.iter().any(|(o, _)| *o == obj) {
                all.push((obj, None));
            }
        }
        let mut next = 0;
        while let Some(&(host, _)) = all.get(next) {
            for &obj in &self.battlefield {
                if self.obj(obj).attached != Some(Entity::Object(host)) {
                    continue;
                }
                match all.iter_mut().find(|(o, _)| *o == obj) {
                    Some((_, with)) => *with = Some(host),
                    None => all.push((obj, Some(host))),
                }
            }
            next += 1;
        }
        let event = |(obj, with): (ObjId, Option<_>)| {
            // What isn't phased out itself waits for its host only.
            Event::PhaseOut { obj, with, held: held && with.is_none() }
        };
        all.into_iter().map(event).collect()
    }
    /// These phase in, each followed by what phased out with it. [CR 702.26c, 702.26g]
    pub(crate) fn phasing_in(&self, these: &[ObjId], tapped: bool) -> Vec<Event> {
        let mut out = vec![];
        let mut next: Vec<_> = these.iter().rev().map(|o| (*o, tapped)).collect();
        while let Some((obj, tapped)) = next.pop() {
            out.push(Event::PhaseIn { obj, tapped });
            let with =
                |o: &&ObjId| self.obj(**o).phased.as_ref().is_some_and(|p| p.with == Some(obj));
            next.extend(self.phased_out.iter().rev().filter(with).map(|o| (*o, false)));
        }
        out
    }
    /// What happens first in the active player's untap step. A permanent phases in under
    /// whoever controlled it when it phased out. [CR 502.1, 702.26a, 702.26p, 703.4a]
    pub(crate) fn untap_step_phasing(&self) -> Vec<Event> {
        let phasing = |o: &ObjId| self.chars(*o).with(Keyword::Phasing);
        let team = self.active_players();
        let out: Vec<_> =
            team.iter().flat_map(|p| self.controlled_by(*p)).filter(phasing).collect();
        let back = |o: &&ObjId| {
            let it = self.obj(**o);
            let gone = it.controller.and_then(|p| self.player(p).left.as_ref());
            // [CR 702.26n]
            (it.controller.is_some_and(|p| self.is_active(p))
                || gone.is_some_and(|l| l.turn_passed))
                && it.phased.as_ref().is_some_and(|p| p.with.is_none() && !p.held)
        };
        let back: Vec<_> = self.phased_out.iter().filter(back).copied().collect();
        [self.phasing_out(&out, false), self.phasing_in(&back, false)].concat()
    }

    pub(crate) fn phase_out(&mut self, id: ObjId, with: Option<ObjId>, held: bool) {
        if self.present(id).is_none_or(|o| o.zone != Zone::Battlefield) {
            return;
        }
        self.battlefield.retain(|o| *o != id);
        self.phased_out.push(id);
        self.remove_from_combat(id); // [CR 506.4]
        let timestamp = self.clock;
        self.objects.get_mut(id).phased = Some(Phased { with, held, timestamp });
    }
    pub(crate) fn phase_in(&mut self, id: ObjId, tapped: bool) {
        if self.obj(id).phased.is_none() {
            return;
        }
        self.phased_out.retain(|o| *o != id);
        self.battlefield.push(id);
        // It needs another copy of its prepare spell. [CR 723.3c]
        let prepared = &mut self.objects.get_mut(id).prepared;
        *prepared = prepared.map(|_| None);
        // It isn't attached to something that isn't there. What is still phased out is, and may
        // phase in with it; if it doesn't, state-based actions see to that. [CR 702.26i]
        let host = self.obj(id).attached.filter(|e| match e {
            Entity::Object(o) => self
                .objects
                .get(*o)
                .is_some_and(|o| o.zone == Zone::Battlefield && o.departed.is_none()),
            Entity::Player(p) => self.is_playing(*p),
        });
        let o = self.objects.get_mut(id);
        (o.phased, o.attached) = (None, host);
        if host.is_none() {
            o.end_bestowed(); // [CR 702.103g]
        }
        o.tapped |= tapped;
    }
}
