//! Keyword actions (CR 701) that are made of other instructions. What each of them means is
//! data, in `actions.ron`.

use crate::{
    card::{Effect, Effects, Ref, Slot, Value},
    eval::Scope,
    event::Event,
    state::Game,
    teams::TeamOrder,
    types::{Entity, ObjId, Subtype},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

/// A keyword action. Its own rule says what it means. [CR 701.1]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Act {
    /// "Adapt N". [CR 701.46]
    Adapt,
    /// "Airbend [that]". [CR 701.65]
    Airbend,
    /// "Amass [subtype] N". [CR 701.47]
    Amass,
    /// "Assimilate [that]". [CR 701.72]
    Assimilate,
    /// "Blight N". [CR 701.68]
    Blight,
    /// "Bolster N". [CR 701.39]
    Bolster,
    /// [CR 701.30]
    Clash,
    /// "[This] connives N". [CR 701.50]
    Connive,
    /// Discard a card for its cycling ability. [CR 702.29c]
    Cycle,
    /// Between exiling cards for a cascade ability and casting one: "as you cascade".
    /// [CR 702.85b]
    Cascade,
    /// Only as a cost. [CR 701.67]
    Waterbend,
    /// Only as a cost. [CR 701.59]
    CollectEvidence,
    /// "Detain [that]". [CR 701.35]
    Detain,
    /// "Discover N". [CR 701.57]
    Discover,
    /// "Earthbend N", of a target. [CR 701.66]
    Earthbend,
    /// "Empower Jace N". [CR 701.71]
    EmpowerJace,
    /// "[This] endures N". [CR 701.63]
    Endure,
    /// "Exert [this]". [CR 701.43]
    Exert,
    /// "[This] explores". [CR 701.44]
    Explore,
    /// There is no template for it: `Effect::Fight` does it. [CR 701.14]
    Fight,
    /// "Fateseal N". [CR 701.29]
    Fateseal,
    /// Only as a cost. [CR 701.61]
    Forage,
    /// "Harness [this]". [CR 701.64]
    Harness,
    /// [CR 701.16]
    /// [CR 701.53]
    Incubate,
    Investigate,
    /// [CR 701.48]
    Learn,
    /// "Manifest dread". [CR 701.62]
    ManifestDread,
    /// "Monstrosity N". [CR 701.37]
    Monstrosity,
    /// [CR 701.36]
    Populate,
    /// [CR 701.34]
    Proliferate,
    /// [CR 701.70]
    Recruit,
    /// "Scry N". [CR 701.22]
    Scry,
    /// "Surveil N". [CR 701.25]
    Surveil,
    /// "Suspect [that]". [CR 701.60]
    Suspect,
    /// "The Ring tempts [who]". `what` is the creature chosen, if there was one. [CR 701.54]
    Tempt,
    /// "Choose a creature as your Ring-bearer". Only as something that triggers. [CR 701.54a]
    ChooseRingBearer,
    /// "Open an Attraction". The object is the Attraction. [CR 701.51]
    OpenAttraction,
    /// "Roll to visit your Attractions". As something that triggers, once that has been done; the
    /// number is the result. [CR 701.52]
    RollToVisit,
    /// "Visits an Attraction", which is the object. [CR 701.52a]
    Visit,
    /// "Sets a scheme in motion": the top one of their deck, or `what` again (which can't be `This`). If it is several, one at
    /// a time. The object is the scheme. [CR 701.32]
    SetInMotion,
    /// "Abandon this scheme". [CR 701.33]
    Abandon,
    /// "Planeswalk", or "planeswalk to [that]", which is in the planar deck. As something that
    /// triggers, "planeswalks to [that]", which is also how phenomena are encountered.
    /// [CR 312.5, 701.31]
    Planeswalk,
    /// "Planeswalks away from [that]". Only as something that triggers. [CR 701.31d]
    PlaneswalkAway,
    /// "Chaos ensues", for all planes, or "for [that]". [CR 311.7]
    ChaosEnsues,
    /// "Antes [that]", which only its owner can do. [CR 407.4]
    Ante,
    /// "Commits a crime". Only as something that triggers, or that has been done. [CR 700.13]
    CommitCrime,
    /// "Faces a dilemma". Only as something that triggers, or that has been done. [CR 700.17]
    FaceDilemma,
    /// Begun by `Effect::VillainousChoice`, so that it can be replaced. [CR 701.55c]
    VillainousChoice,
    /// "Evolves", when counters are put on it that way. [CR 702.100b]
    Evolve,
    /// "Exploits a creature". [CR 702.110b]
    Exploit,
    /// "Is championed": `what` is, and `to` is what championed it. [CR 702.72c]
    Champion,
    /// "Mentors a creature". [CR 702.134c]
    Mentor,
    /// "Becomes renowned". [CR 702.112b]
    Renown,
    /// "Trains". [CR 702.149c]
    Train,
    /// "Crews": `what` is tapped to crew `to`. [CR 702.122b]
    Crew,
    /// "Becomes crewed", when the ability resolves. The number is how many creatures crewed it.
    /// [CR 702.122e]
    BecomeCrewed,
    /// "Foretells a card": the special action. [CR 702.143c]
    Foretell,
    /// "[That] becomes foretold", of a card in exile. [CR 702.143d]
    BecomeForetold,
    /// "Plots a card": the special action. [CR 702.170e]
    Plot,
    /// "[That] becomes plotted", of a card in exile. [CR 702.170c]
    BecomePlotted,
    /// Only for the cards that a warp ability has exiled. [CR 702.185b]
    BecomeWarped,
    /// "Firebends": the ability has resolved. [CR 702.189b]
    Firebend,
    /// "Is beamed up": it is returned to a hand to pay for that. [CR 702.196b]
    BeamUp,
    /// "Gives a gift". [CR 702.174c]
    Gift,
    /// "Time travel". [CR 701.56]
    TimeTravel,
    /// "Saddles": `what` is tapped to saddle `to`. [CR 702.171c]
    Saddle,
    /// "Enlists": `what` is tapped for an enlist ability of `to`. [CR 702.154c]
    Enlist,
}

/// In the instructions, `Slot("#who")` is who does it, in turn order, `Slot("#it")` what does it
/// or what it is done to, and `Stored("#n")` the number, and
/// the word "#kind" the subtype if it has one. What they put into `Slot("#out")` is
/// what other instructions can refer to.
static MEANINGS: LazyLock<BTreeMap<Act, Effects>> = LazyLock::new(|| {
    let read = ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .with_default_extension(ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES)
        .from_str(include_str!("actions.ron"));
    read.unwrap_or_else(|e| panic!("actions.ron: {e}"))
});

/// A list of instructions, and where in it we are.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Block {
    pub effects: Effects,
    pub next: usize,
    /// It is carried out again for each of these.
    pub each: Option<Each>,
    /// What it is about, if it is a keyword action.
    pub group: Option<Group>,
}

/// Those that do a keyword action together.
#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Group {
    pub number: u32,
    pub who: Vec<Entity>,
    pub it: Vec<Entity>,
    pub kind: Option<Subtype>,
}

#[derive(Clone, Hash, Debug, Serialize, Deserialize)]
pub(crate) struct Each {
    pub slot: Slot,
    pub left: Vec<Entity>,
    /// If they are players.
    pub order: TeamOrder,
}

impl Block {
    pub fn new(effects: Effects) -> Self {
        Block { effects, next: 0, each: None, group: None }
    }
    /// At its end, which is where the first of `left` is taken.
    pub fn for_each(effects: Effects, slot: Slot, left: Vec<Entity>) -> Self {
        Block {
            next: effects.len(),
            effects,
            each: Some(Each { slot, left, order: TeamOrder::Open }),
            group: None,
        }
    }
}

impl Act {
    /// Whether permanents do it, not players.
    fn by_permanents(self) -> bool {
        matches!(
            self,
            Act::Adapt
                | Act::Connive
                | Act::Endure
                | Act::Explore
                | Act::Harness
                | Act::Monstrosity
        )
    }
    pub(crate) fn meaning(self) -> &'static Effects {
        MEANINGS.get(&self).unwrap_or_else(|| panic!("{self:?} isn't in actions.ron"))
    }
}

impl Game {
    /// Set out to do this: an event for each player, or for each permanent if it is something
    /// that permanents do. The player is then who controls it, or did last.
    /// [CR 701.44c, 701.50b, 701.22c]
    pub(crate) fn acts(
        &self,
        (act, who, what, count, kind): (Act, &Ref, &Ref, &Value, Option<Subtype>),
        s: &Scope,
    ) -> Vec<Event> {
        let amount = self.value(count, s, None).max(0) as u32;
        // Without an object, it is the top scheme of their deck. [CR 701.32b]
        let top = act == Act::SetInMotion && *what == Ref::This;
        let top = top || act == Act::Planeswalk && *what == Ref::This;
        let it = if top { vec![] } else { self.refs(what, s) };
        if act.by_permanents() {
            let one = |e: Entity| {
                let o = self.obj(e.object()?);
                let player = o.controller.unwrap_or(o.owner);
                Some(Event::Do { act, player, what: vec![e], amount, kind })
            };
            return it.into_iter().filter_map(one).collect();
        }
        let players = self.ref_players(who, s);
        // [CR 701.31a, 901.12d]
        let players = if act == Act::Planeswalk {
            players.into_iter().filter_map(|p| self.planeswalker(p)).collect()
        } else {
            players
        };
        let it = if act == Act::ChaosEnsues && *what == Ref::This {
            let near = |o: &ObjId| players.iter().any(|p| self.reaches_plane(*p, *o));
            self.face_up_planes().filter(near).map(Entity::Object).collect()
        } else {
            it
        };
        let players = self.apnap().filter(|p| players.contains(p));
        players.map(|player| Event::Do { act, player, what: it.clone(), amount, kind }).collect()
    }

    /// What it means for those that still do it after replacement effects. Those with the same
    /// number do it together. The last block is carried out first.
    pub(crate) fn begin_acts(&self, act: Act, slot: Option<Slot>) -> Vec<Block> {
        let mut groups: Vec<Group> = vec![];
        for e in &self.committed {
            let Event::Do { act: now, player, what, amount, kind } = e else { continue };
            if *now != act {
                continue;
            }
            let i = groups.iter().position(|g| g.number == *amount).unwrap_or_else(|| {
                groups.push(Group { number: *amount, who: vec![], it: vec![], kind: *kind });
                groups.len() - 1
            });
            groups[i].who.push(Entity::Player(*player));
            for e in what {
                if !groups[i].it.contains(e) {
                    groups[i].it.push(*e);
                }
            }
        }
        let note = |slot| Effect::Note { what: Ref::Slot("#out".into()), slot };
        let after = Block::new(slot.into_iter().map(note).collect());
        let meaning = |g| Block { group: Some(g), ..Block::new(act.meaning().clone()) };
        // [CR 701.32c]
        let times = |g: Group| {
            let n = if act == Act::SetInMotion { g.number as usize } else { 1 };
            std::iter::repeat_n(meaning(g), n)
        };
        std::iter::once(after).chain(groups.into_iter().rev().flat_map(times)).collect()
    }

    /// Those that the next of several objects is chosen from: of the first player in turn
    /// order who controls any, or did last. Players are taken in turn order.
    /// [CR 701.44c, 701.44d, 701.50b, 701.50c]
    pub(crate) fn next_of(&self, left: &[Entity]) -> Vec<Entity> {
        let whose = |o: ObjId| {
            let o = self.obj(o);
            o.controller.unwrap_or(o.owner)
        };
        let of = |e: &Entity| match e {
            Entity::Player(p) => *p,
            Entity::Object(o) => whose(*o),
        };
        // Those of a player who has left meanwhile come last. [CR 800.4]
        let first = self.apnap().find(|p| left.iter().any(|e| of(e) == *p));
        let first = first.or_else(|| left.first().map(of));
        let all = left.iter().filter(|e| Some(of(e)) == first).copied();
        all.collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_meaning_can_be_read() {
        assert!(super::MEANINGS.len() > 10);
    }
}
