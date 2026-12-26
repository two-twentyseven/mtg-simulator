//! Permanents represented by more than one card, token, or copy: melded ones (CR 713, 701.42) and
//! merged ones (CR 731, 702.140).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{
    card::{Filter, Keyword, Other},
    eval::Scope,
    event::{Event, Move},
    state::{Departed, FaceDown, Game, ObjKind, Object, PlayerSet, Zone},
    types::{Entity, ObjId, PlayerId},
    view::{AbilityId, Chars, Layout},
};

/// What a permanent that several cards represent is, and which cards those are. [CR 713.5c]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Merged {
    pub chars: Arc<Chars>,
    /// Of a merged permanent, in the order in which they became part of it.
    pub parts: Vec<Part>,
    /// It has merged, as opposed to being melded.
    pub mutated: bool,
}
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Part {
    /// What it was before, which stands for it when its owner arranges the parts.
    pub was: ObjId,
    pub kind: ObjKind,
    /// See `Object::side`.
    pub side: u8,
    pub(crate) face_down: Option<FaceDown>,
    /// It was put on top of what was there, not under it.
    pub over: bool,
    /// When it became part of it. [CR 731.2a]
    pub at: u64,
}
impl Part {
    fn new(was: ObjId, kind: ObjKind) -> Self {
        Part { was, kind, side: 0, face_down: None, over: false, at: 0 }
    }
}
impl Merged {
    /// The topmost one. [CR 731.2a]
    pub(crate) fn top(&self) -> &Part {
        self.parts.iter().rfind(|p| p.over).unwrap_or(&self.parts[0])
    }
}
impl ObjKind {
    /// Whether it is a token: a merged permanent goes by what is on top. [CR 111.1, 731.2d]
    pub(crate) fn is_token(&self) -> bool {
        match self {
            ObjKind::Token(_) => true,
            ObjKind::Merged(m) if m.mutated => m.top().kind.is_token(),
            _ => false,
        }
    }
}
/// What is on top, with the abilities of what is under it. [CR 702.140e, 731.2a]
fn joined(top: &Chars, under: &Chars) -> Chars {
    let ids = |c: &Chars| (0..c.abilities.len()).map(|i| c.ability_id(i)).collect::<Vec<_>>();
    Chars {
        abilities: [&top.abilities[..], &under.abilities[..]].concat().into(),
        ids: Some([ids(top), ids(under)].concat()),
        ..top.clone()
    }
}
/// One more part on or under what is there already. Its abilities are its own: they are linked only
/// to each other, and nothing that is there gets another number.
fn with_part(there: &Chars, p: &Part, c: &Chars) -> Chars {
    let id = |i| AbilityId::given(p.at, i, p.was);
    let ids = Some((0..c.abilities.len() as u16).map(id).collect());
    let c = Chars { ids, since: there.since, ..c.clone() };
    if p.over { joined(&c, there) } else { joined(there, &c) }
}

impl Move {
    /// All that it became: several objects if it was represented by several cards.
    /// [CR 713.8, 713.8c, 731.3c]
    pub(crate) fn all_new(&self) -> impl Iterator<Item = ObjId> {
        self.became.into_iter().chain(self.also.iter().copied())
    }
}

impl Game {
    /// Whether it is a meld card, or represented by meld cards. [CR 713.1]
    pub(crate) fn is_meld_card(&self, kind: &ObjKind) -> bool {
        match kind {
            ObjKind::Card(c) => {
                matches!(self.card(*c).def.other.as_deref(), Some(Other::Meld { .. }))
            }
            ObjKind::Merged(m) => m.parts.iter().any(|p| self.is_meld_card(&p.kind)),
            _ => false,
        }
    }
    /// What two objects are together: nothing, unless they are the two cards of a meld pair.
    /// [CR 701.42b, 713.1a]
    pub(crate) fn melded(&self, a: ObjId, b: ObjId) -> Option<Merged> {
        let half = |o: ObjId| {
            let kind = self.present(o)?.kind.clone();
            let ObjKind::Card(c) = kind else { return None };
            let def = &self.card(c).def;
            let Some(Other::Meld { with, into }) = def.other.as_deref() else { return None };
            Some((def.name.clone(), with.clone(), into.clone(), Part::new(o, kind)))
        };
        let ((a, with_a, into_a, first), (b, with_b, into_b, second)) = (half(a)?, half(b)?);
        let into = into_a.or(into_b).filter(|_| a == with_b && b == with_a)?;
        let chars = Arc::new(Chars::of_card(&into));
        Some(Merged { chars, parts: vec![first, second], mutated: false })
    }

    // ---- Merging ----

    /// What this component is with its face up. That it is double-faced or can be flipped is dealt
    /// with here, and not something that the permanent has. [CR 731.2h, 731.2i]
    fn part_chars(&self, p: &Part, flipped: bool) -> Chars {
        let whole = match &p.kind {
            ObjKind::Card(c) => &self.card(*c).printed,
            ObjKind::Copy(c) | ObjKind::Token(c) | ObjKind::Emblem(c) | ObjKind::Dungeon(c) => c,
            ObjKind::Merged(m) => &m.chars,
            ObjKind::Ability(a) => &a.chars,
        };
        let Some(sides) = &whole.other else { return (**whole).clone() };
        let c = match sides.layout {
            Layout::Flip if flipped => &sides.each[0],
            // It is still the face that is up, or prototyped. [CR 719.3b]
            l if l.lasts() && p.side > 0 => &sides.each[0],
            _ => whole,
        };
        let gone = sides.layout.is_double_faced() || sides.layout == Layout::Flip;
        Chars { other: c.other.clone().filter(|_| !gone), ..(**c).clone() }
    }
    /// All of them together, from the bottom of time to now. `up`: as if all were face up.
    /// [CR 702.140e, 731.2a, 731.2e]
    fn all_parts(&self, m: &Merged, flipped: bool, up: bool) -> Chars {
        let view = |p: &Part| match &p.face_down {
            Some(f) if !up => (*f.chars).clone(),
            _ => self.part_chars(p, flipped),
        };
        let first = view(&m.parts[0]);
        m.parts[1..].iter().fold(first, |there, p| with_part(&there, p, &view(p)))
    }
    /// Work out what a merged permanent is again, after one of its components has changed.
    pub(crate) fn remerge(&mut self, obj: ObjId) {
        let o = self.obj(obj);
        let ObjKind::Merged(m) = &o.kind else { return };
        if !m.mutated {
            return;
        }
        // Its status is that of what is on top. [CR 731.2e]
        let face_down = m.top().face_down.clone().map(|f| {
            let chars = Arc::new(self.all_parts(m, o.flipped, false));
            FaceDown { chars, ..f }
        });
        let chars = Arc::new(self.all_parts(m, o.flipped, face_down.is_some()));
        let kind = ObjKind::Merged(Arc::new(Merged { chars, ..(**m).clone() }));
        let o = self.objects.get_mut(obj);
        if o.face_down.is_some() && face_down.is_none() {
            o.known_by = PlayerSet::ALL;
        }
        (o.kind, o.face_down) = (kind, face_down);
    }
    /// Do something to each component of a merged permanent. False if it isn't one.
    pub(crate) fn each_component(&mut self, obj: ObjId, does: impl Fn(&mut Part)) -> bool {
        let ObjKind::Merged(m) = &self.obj(obj).kind else { return false };
        if !m.mutated {
            return false;
        }
        let mut m = (**m).clone();
        m.parts.iter_mut().for_each(does);
        self.objects.get_mut(obj).kind = ObjKind::Merged(Arc::new(m));
        self.remerge(obj);
        true
    }
    /// The components that merged after its copiable values were set by a copy effect still count.
    /// [CR 613.2a, 613.2c, 731.2a]
    pub(crate) fn merge_with_copy(&self, o: &Object) -> Option<Arc<Chars>> {
        let (ObjKind::Merged(m), Some(copy)) = (&o.kind, &o.copiable) else { return None };
        let mut later = m.parts[1..].iter().filter(|p| m.mutated && p.at > copy.since).peekable();
        later.peek()?;
        let all = later.fold((**copy).clone(), |there, p| {
            let c = p.face_down.as_ref().map(|f| (*f.chars).clone());
            with_part(&there, p, &c.unwrap_or_else(|| self.part_chars(p, o.flipped)))
        });
        Some(Arc::new(all))
    }
    /// A spell merges with a permanent, which is still the same object. It doesn't enter the
    /// battlefield. [CR 608.3d, 702.140c, 731.2, 731.2b, 731.2c]
    pub(crate) fn merge(&mut self, spell: ObjId, onto: ObjId, over: bool) {
        let there = |z| move |o: &&Object| o.zone == z;
        let (Some(s), Some(o)) = (
            self.present(spell).filter(there(Zone::Stack)),
            self.present(onto).filter(there(Zone::Battlefield)),
        ) else {
            return;
        };
        // A copy of a spell becomes a token. [CR 111.13, 608.3f]
        let kind = match &s.kind {
            ObjKind::Copy(c) => ObjKind::Token(c.clone()),
            kind => kind.clone(),
        };
        let part = Part {
            side: s.side,
            face_down: s.face_down.clone(),
            over,
            at: self.clock,
            ..Part::new(spell, kind)
        };
        let mut m = match &o.kind {
            ObjKind::Merged(m) if m.mutated => (**m).clone(),
            kind => {
                let (side, face_down) = (o.side, o.face_down.clone());
                let first = Part { side, face_down, ..Part::new(onto, kind.clone()) };
                Merged { chars: Arc::new(Chars::none()), parts: vec![first], mutated: true }
            }
        };
        m.parts.push(part);
        let chars = self.chars_arc(spell);
        self.stack.retain(|o| *o != spell);
        self.objects.get_mut(spell).departed = Some(Departed {
            chars,
            became: Some(onto),
            also: vec![],
            followed: true,
            modified: false,
        });
        // The stickers on it come along, in their order. [CR 123.5b, 613.7k]
        let mut stickers = self.obj(spell).stickers.clone();
        stickers.iter_mut().for_each(|s| s.timestamp = self.clock);
        let o = self.objects.get_mut(onto);
        o.stickers.extend(stickers);
        (o.kind, o.side) = (ObjKind::Merged(Arc::new(m)), 0);
        self.remerge(onto);
        // [CR 702.140f]
        for e in &mut self.lasting {
            e.on.iter_mut().filter(|o| **o == spell).for_each(|o| *o = onto);
            for x in e.scope.slots.values_mut().flatten() {
                if *x == Entity::Object(spell) {
                    *x = onto.into();
                }
            }
        }
    }
    /// Whether one of its components is double-faced. [CR 731.2i, 731.2j]
    pub(crate) fn has_two_faced_part(&self, o: &Object) -> bool {
        self.merged_parts(o).iter().any(|p| self.other_face(p).is_some())
    }
    /// Turn the other face of a permanent up, or those of each of its components that can transform.
    /// [CR 701.27a, 731.2i]
    pub(crate) fn turn_over(&mut self, obj: ObjId) {
        let can = |p: &&Part| self.other_face(p).is_some_and(|c| c.types.is_permanent());
        let can: Vec<_> =
            self.merged_parts(self.obj(obj)).iter().filter(can).map(|p| p.was).collect();
        let turn = |p: &mut Part| p.side = if can.contains(&p.was) { 1 - p.side } else { p.side };
        if !self.each_component(obj, turn) {
            let o = self.objects.get_mut(obj);
            o.side = 1 - o.side;
        }
    }
    /// Whether a permanent that daybound or nightbound may turn is "back face up". Of a merged
    /// permanent that is said of the double-faced component the ability is printed on, or else of
    /// any one that it has. [CR 702.145c, 702.145f, 731.2i]
    pub(crate) fn is_back_up(&self, obj: ObjId) -> bool {
        let o = self.obj(obj);
        let faces = || self.merged_parts(o).iter().filter(|p| self.other_face(p).is_some());
        let turns = |p: &&Part| {
            let c = self.part_chars(p, false);
            c.has(Keyword::Daybound) || c.has(Keyword::Nightbound)
        };
        let part = faces().find(turns).or_else(|| faces().next());
        part.map_or_else(|| self.is_transformed(o), |p| p.side > 0)
    }
    /// The face of a component that isn't up, if it can transform to that.
    pub(crate) fn other_face(&self, p: &Part) -> Option<Chars> {
        let whole = match &p.kind {
            ObjKind::Card(c) => &self.card(*c).printed,
            ObjKind::Token(c) => c,
            _ => return None,
        };
        whole.other.as_ref().filter(|s| s.layout.is_double_faced())?;
        Some(self.part_chars(&Part { side: 1 - p.side, ..p.clone() }, false))
    }
    /// The components of a merged permanent.
    pub(crate) fn merged_parts<'a>(&self, o: &'a Object) -> &'a [Part] {
        match &o.kind {
            ObjKind::Merged(m) if m.mutated => &m.parts,
            _ => &[],
        }
    }
    /// An instant or sorcery card among them can't be turned face up. [CR 731.2g]
    pub(crate) fn stays_down(&self, o: &Object) -> bool {
        let up = |p: &Part| self.part_chars(p, false).types.is_permanent();
        !self.merged_parts(o).iter().all(up)
    }
    /// What the mana value of a permanent of several cards comes from, without copy effects.
    /// [CR 202.3b, 202.3c]
    pub(crate) fn merged_mana_value(&self, m: &Merged) -> u32 {
        if !m.mutated {
            // Of the front faces of all its cards, with no X.
            return m.parts.iter().map(|p| self.part_chars(p, false).mana_value(0)).sum();
        }
        let top = m.top();
        match &top.kind {
            ObjKind::Merged(melded) => self.merged_mana_value(melded),
            ObjKind::Card(c) if self.card(*c).printed.is_nonmodal() => {
                self.card(*c).printed.mana_value(0)
            }
            _ => self.part_chars(top, false).mana_value(0),
        }
    }

    /// Whether this player can look at the face-down components of a permanent. [CR 708.5]
    pub(crate) fn sees_parts(&self, o: &Object, viewer: PlayerId) -> bool {
        o.controller == Some(viewer) || self.result.is_some() // [CR 708.9]
    }
    /// The names of the components that are face down. [CR 708.9]
    pub(crate) fn hidden_parts(&self, o: &Object) -> Vec<Arc<str>> {
        let parts = self.parts(o);
        let hidden = parts.iter().filter(|p| p.face_down.is_some() || o.face_down.is_some());
        hidden.map(|p| self.part_chars(p, o.flipped).name.clone()).collect()
    }
    /// The name of a component, unless `viewer` can't look at it. [CR 708.5, 731.2e]
    pub(crate) fn part_name(&self, o: &Object, p: &Part, viewer: PlayerId) -> Arc<str> {
        if p.face_down.is_some() && !self.sees_parts(o, viewer) {
            return "".into();
        }
        self.part_chars(p, o.flipped).name.clone()
    }

    // ---- Leaving ----

    /// Whether this is a merged token that these qualities fit except that it is one, so that they
    /// fit the cards in it. [CR 731.3e]
    pub(crate) fn cards_of_token(&self, obj: ObjId, what: &[Filter], s: &Scope) -> bool {
        let o = self.obj(obj);
        let card = Filter::Not(Box::new(Filter::Token));
        o.kind.is_token()
            && what.contains(&card)
            && self.parts(o).iter().any(|p| !p.kind.is_token())
            && {
                let rest: Vec<_> = what.iter().filter(|f| **f != card).cloned().collect();
                self.has_qualities(obj.into(), &rest, s)
            }
    }

    /// The cards that represent it, if there are several.
    pub(crate) fn parts(&self, o: &Object) -> Vec<Part> {
        fn each(m: &Merged) -> Vec<Part> {
            let one = |p: &Part| match &p.kind {
                ObjKind::Merged(m) => each(m),
                _ => vec![p.clone()],
            };
            m.parts.iter().flat_map(one).collect()
        }
        match &o.kind {
            ObjKind::Merged(m) => each(m),
            _ => vec![],
        }
    }
    /// What stands for this in a choice of an order: itself, or each of the cards.
    pub(crate) fn each_part(&self, obj: ObjId) -> Vec<ObjId> {
        match &self.parts(self.obj(obj))[..] {
            [] => vec![obj],
            parts => parts.iter().map(|p| p.was).collect(),
        }
    }
    /// The permanents whose owners arrange the cards apart from what else is put into a graveyard.
    /// [CR 713.8a, 713.8b]
    pub(crate) fn to_arrange(&self, events: &[Event]) -> Vec<(PlayerId, Vec<ObjId>)> {
        let mut out = vec![];
        for e in events {
            let Event::Move(m) = e else { continue };
            let asks = match m.to {
                Zone::Library => !m.random,
                Zone::Exile => self.config.ask_timestamp_order,
                _ => false,
            };
            if asks && let parts @ [_, _, ..] = &self.each_part(m.obj)[..] {
                let o = self.obj(m.obj);
                // Whoever exiles it. As a cost, that is who controls it.
                let by = m.by.or(o.controller).filter(|_| m.to == Zone::Exile);
                out.push((by.unwrap_or(o.owner), parts.to_vec()));
            }
        }
        out
    }
    /// The parts leave in this order. They all do so in one event, so what replaces it applies to
    /// all of them. [CR 713.8d, 731.3d]
    pub(crate) fn arrange_parts(&self, events: &mut [Event], chosen: &[ObjId]) {
        for e in events {
            let Event::Move(m) = e else { continue };
            let parts = self.each_part(m.obj);
            if parts.len() > 1 && parts.iter().all(|p| chosen.contains(p)) {
                m.order = chosen.iter().filter(|o| parts.contains(o)).copied().collect();
            }
        }
    }
    /// Cards of a melded permanent need not lie next to each other in a graveyard.
    /// [CR 404.3, 713.8a]
    pub(crate) fn interleave(&mut self, chosen: &[ObjId]) {
        let mut new = vec![];
        for old in chosen {
            let moved = self.committed.iter().find_map(|e| match e {
                Event::Move(m) if m.to != Zone::Graveyard => None,
                Event::Move(m) if m.obj == *old && m.also.is_empty() => m.became,
                Event::Move(m) => {
                    let parts = self.parts(self.obj(m.obj));
                    let kind = &parts.iter().find(|p| p.was == *old)?.kind;
                    m.all_new().find(|o| self.obj(*o).kind == *kind)
                }
                _ => None,
            });
            new.extend(moved.filter(|o| self.obj(*o).zone == Zone::Graveyard));
        }
        let Some(owner) = new.first().map(|o| self.obj(*o).owner) else { return };
        let mut next = new.iter();
        for slot in self.zone_mut(Zone::Graveyard, owner) {
            if new.contains(slot) {
                *slot = *next.next().expect("each of them is there once");
            }
        }
    }
}
