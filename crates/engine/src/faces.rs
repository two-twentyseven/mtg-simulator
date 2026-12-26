//! Objects with several sets of characteristics: double-faced cards, split cards, and those with
//! an inset frame, flip cards, and Rooms. CR 701.27, 701.28, 709, 710, 712, 716, 719, 721.

use std::sync::{Arc, LazyLock};

use crate::{
    announce::{Means, Permit, What},
    card::{Ability, Cant, Cost, Effects, Filter, Keyword},
    decision::{Choice, Form},
    eval::Scope,
    event::{Event, Move},
    face_down::has_morph,
    limits::Timing,
    state::{Game, ObjKind, Object, Zone},
    types::{CardType, ObjId, PlayerId},
    view::{Chars, Layout, Sides},
};

/// How an effect lets a player cast or play something.
pub(crate) struct Offer<'a> {
    /// For what. Without paying the mana cost if it doesn't say.
    pub permit: Option<&'a Permit>,
    /// "Play": it can be a land.
    pub play: bool,
    /// "Transformed".
    pub transformed: bool,
    /// What the resulting spell has to be like, with the scope of the effect.
    pub only: (&'a [Filter], &'a Scope),
}

impl Game {
    pub(crate) fn sides(&self, obj: ObjId) -> Option<&Arc<Sides>> {
        self.ordinary_chars(self.obj(obj)).other.as_ref()
    }
    /// The face of a double-faced object that isn't up. [CR 712.7]
    pub(crate) fn back(&self, obj: ObjId) -> Option<&Arc<Chars>> {
        let faces = self.sides(obj).filter(|s| s.layout.is_double_faced())?;
        let o = self.obj(obj);
        Some(if o.side > 0 { self.ordinary_chars(o) } else { &faces.each[0] })
    }
    /// The front face of a nonmodal double-faced object, if the back face is up. Its mana value
    /// goes by that. [CR 202.3b, 712.6b, 712.6d]
    pub(crate) fn front_of_back<'a>(&'a self, o: &'a Object) -> Option<&'a Arc<Chars>> {
        let own = self.ordinary_chars(o);
        let faces = own.other.as_ref().filter(|s| s.layout == Layout::Back)?;
        (faces.reversed != (o.side > 0)).then(|| if o.side > 0 { own } else { &faces.each[0] })
    }
    /// Whether it is a "transformed permanent". [CR 701.27h]
    pub(crate) fn is_transformed(&self, o: &Object) -> bool {
        let faces = self.ordinary_chars(o).other.as_ref().filter(|s| s.layout.is_double_faced());
        o.zone == Zone::Battlefield
            && o.face_down.is_none()
            && faces.is_some_and(|s| s.reversed != (o.side > 0))
    }
    /// Whether an instruction to transform this permanent does anything. It isn't turning face up.
    /// [CR 701.27b, 701.28b]
    /// [CR 701.27d, 701.27e, 701.28d, 701.28e, 701.28g, 712.12a]
    pub(crate) fn can_transform(&self, obj: ObjId) -> bool {
        self.can_transform_by(obj, None)
    }
    /// The same if this keyword ability of its own does it, "except due to" which it can't.
    /// [CR 702.145b, 702.145e]
    pub(crate) fn can_transform_by(&self, obj: ObjId, by: Option<Keyword>) -> bool {
        let Some(o) = self.present(obj).filter(|o| o.zone == Zone::Battlefield) else {
            return false;
        };
        o.face_down.is_none()
            && (self.back(obj).is_some_and(|c| c.types.is_permanent())
                || self.merged_parts(o).iter().any(|p| {
                    self.other_face(p).is_some_and(|c| c.types.is_permanent()) // [CR 731.2i]
                }))
            && !self.cants().into_iter().any(|(s, c)| {
                let word = || {
                    let c = self.chars(s.source);
                    s.this.and_then(|a| c.position(a)).and_then(|i| c.keyword_of(i))
                };
                let excepted = by.is_some() && s.source == obj && word() == by;
                matches!(c, Cant::Transform(what) if !excepted && self.has_qualities(obj.into(), what, &s))
            })
    }
    /// Whether it has transformed since this ability of its own was put onto the stack, or was
    /// created if it is a delayed one. [CR 701.27g, 701.28f]
    pub(crate) fn has_since_turned(&self, obj: ObjId, ability: Option<ObjId>) -> bool {
        let Some(on_stack) = ability.map(|a| self.obj(a)) else { return false };
        let ObjKind::Ability(a) = &on_stack.kind else { return false };
        a.source == obj && self.obj(obj).turned_at > a.created.unwrap_or(on_stack.arrived)
    }
    /// What it will be just after it transforms. [CR 701.27i]
    pub(crate) fn chars_transformed(&self, obj: ObjId) -> Arc<Chars> {
        let mut g = self.clone();
        g.turn_over(obj);
        g.apply_layers();
        g.chars_arc(obj)
    }

    /// The abilities of the front face that let a player cast it with its back face up. They count
    /// although only that face is cast. Otherwise it is the front face. [CR 712.8, 712.8c, 712.8d]
    pub(crate) fn abilities_to_turn(&self, card: ObjId) -> Option<&Arc<Chars>> {
        let o = self.obj(card);
        let own = self.ordinary_chars(o);
        let nonmodal = own.other.as_ref().is_some_and(|s| s.layout == Layout::Back);
        (nonmodal && o.side > 0).then_some(own)
    }
    /// The other things this card can be cast as, or played as if it is a land.
    /// [CR 709.3, 712.8b, 712.9, 716.3, 719.3, 721.3]
    pub(crate) fn forms(&self, card: ObjId) -> std::ops::Range<u8> {
        let turns = |a: &Ability| {
            matches!(
                a,
                Ability::MayCastFrom { transformed: true, .. }
                    | Ability::AlternativeCost { transformed: true, .. }
            )
        };
        match self.sides(card) {
            Some(s)
                if s.layout == Layout::Back && !self.chars(card).abilities.iter().any(turns) =>
            {
                1..1
            }
            Some(s) => 1..s.castable() + 1,
            None => 1..1,
        }
    }
    /// Whether it can be cast just as it is where it is. Of a split card only one half can be cast,
    /// unless it is cast from the hand with fuse. [CR 702.102a, 709.3]
    pub(crate) fn is_one_spell(&self, card: ObjId) -> bool {
        let o = self.obj(card);
        o.zone == Zone::Stack
            || o.side > 0
            || o.face_down.is_some()
            || self.sides(card).is_none_or(|s| !matches!(s.layout, Layout::Split | Layout::Room))
            || o.zone == Zone::Hand && self.chars(card).with(Keyword::Fuse)
    }

    /// All ways for `p` to cast this card, or to play it as a land, while something resolves.
    /// [CR 608.2g, 701.57a, 702.85a, 712.8a, 712.8b]
    pub(crate) fn ways_to_cast(&self, p: PlayerId, card: ObjId, how: &Offer) -> Vec<Choice> {
        let able = |g: &Game| {
            let fits = how.only.0.is_empty() || {
                let g = g.as_played(p, card);
                g.has_qualities(card.into(), how.only.0, how.only.1)
            };
            fits && match how.permit {
                Some(permit) => g.could_cast_as(p, card, permit),
                None => g.could_cast_free(p, card),
            }
        };
        let mut out = vec![];
        if !how.transformed {
            if able(self) {
                out.push(Choice::Cast(card));
            }
            if how.play && self.could_play_land(p, card) {
                out.push(Choice::PlayLand(card));
            }
        }
        let faces = self.sides(card).map(|s| (s.layout, s.castable()));
        for n in 1..=faces.map_or(0, |(_, n)| n) {
            let turned = faces.is_some_and(|(l, _)| l == Layout::Back);
            // Converted for a cost that an ability of the card gives, if its costs are to be paid.
            // [CR 702.162a]
            let by_itself = how.permit.is_some_and(|p| p.usual) && self.forms(card).contains(&n);
            if turned != how.transformed && !(turned && by_itself) {
                continue;
            }
            let form = Form::Side(n);
            let g = self.with_form(card, form);
            if able(&g) {
                out.push(Choice::CastAs { card, form });
            }
            if how.play && !turned && g.could_play_land(p, card) {
                out.push(Choice::PlayBack(card));
            }
        }
        // For what those abilities cost, which is an alternative cost, so not if another one is
        // to be paid or none. [CR 118.9a, 702.37c, 702.103a]
        if let Some(permit) = how.permit.filter(|p| p.usual) {
            let now = self.as_played(p, card);
            let c = now.chars(card);
            for (has, form) in
                [(has_morph(c), Form::FaceDown), (c.with(Keyword::Bestow), Form::Bestowed)]
            {
                if has && now.with_form(card, form).could_cast_so(p, card, permit) {
                    out.push(Choice::CastAs { card, form });
                }
            }
        }
        out
    }
    /// Where a card cast as an Adventure or Omen goes as it resolves. [CR 716.3d, 721.3d]
    pub(crate) fn instead_of_graveyard(&self, spell: ObjId) -> Option<Effects> {
        static ADVENTURE: LazyLock<Effects> = LazyLock::new(|| {
            ron::from_str(
                "[Move(what: This, to: Exile, slot: Some(\"#it\")), Rules(
                    rules: [MayPlay((what: Those(Slot(\"#it\"), [Not(Subtype(\"Adventure\"))])))],
                    until: While(Exists([In(Exile), Among(Slot(\"#it\"))])),
                )]",
            )
            .expect("valid")
        });
        static OMEN: LazyLock<Effects> = LazyLock::new(|| {
            ron::from_str("[Move(what: This, to: Library), Shuffle(who: Owner(This))]")
                .expect("valid")
        });
        let o = self.obj(spell);
        let layout = match &o.kind {
            ObjKind::Card(_) if o.side > 0 => self.sides(spell)?.layout,
            // A copy of one is one too. Only a spell cast as such has that type. The copy ceases to
            // exist where it goes, but the library is shuffled. [CR 716.3c, 721.3c]
            ObjKind::Copy(c) if c.is_a("Adventure") => Layout::Adventure,
            ObjKind::Copy(c) if c.is_a("Omen") => Layout::Omen,
            _ => return None,
        };
        match layout {
            Layout::Adventure => Some(ADVENTURE.clone()),
            Layout::Omen => Some(OMEN.clone()),
            _ => None,
        }
    }
    /// "Has an Adventure" or "has an Omen", whether or not it uses that now. [CR 716.2a, 721.2a]
    pub(crate) fn has_inset(&self, o: &Object, c: &Chars, layout: Layout, word: &str) -> bool {
        let has = |c: &Chars| c.other.as_ref().is_some_and(|s| s.layout == layout);
        has(c) || o.side > 0 && has(self.ordinary_chars(o)) || c.is_a(word)
    }

    /// Which side a copy of this spell begins with: the same half of a Room. [CR 709.5b, 707.10]
    pub(crate) fn copied_side(&self, spell: ObjId) -> u8 {
        let is_room = self.sides(spell).is_some_and(|s| s.layout == Layout::Room);
        if is_room { self.obj(spell).side } else { 0 }
    }
    /// Everything on a permanent of which only a part counts at a time. [CR 709.5, 710.2]
    pub(crate) fn whole<'a>(&'a self, o: &'a Object) -> Option<&'a Arc<Chars>> {
        let whole = Some(self.before_status(o));
        let is = |c: &&Arc<Chars>| c.other.as_ref().is_some_and(|s| s.layout.goes_by_status());
        whole.filter(is).filter(|_| o.zone == Zone::Battlefield && o.face_down.is_none())
    }
    /// The halves of a Room, if this permanent has them. [CR 709.5]
    fn halves<'a>(&'a self, o: &'a Object) -> Option<&'a Arc<Sides>> {
        let sides = self.whole(o).filter(|_| o.is_there())?.other.as_ref();
        sides.filter(|s| s.layout == Layout::Room)
    }
    /// The halves of this permanent that are locked, or those that are unlocked. [CR 709.5c]
    pub(crate) fn doors(&self, obj: ObjId, locked: bool) -> Vec<u8> {
        let o = self.obj(obj);
        let is = |n: &u8| (o.doors & 1 << n == 0) == locked;
        if self.halves(o).is_some() { (0..2).filter(is).collect() } else { vec![] }
    }
    /// What it costs to unlock that half. [CR 709.5e]
    pub(crate) fn unlock_cost(&self, obj: ObjId, half: u8) -> Option<Vec<Cost>> {
        let cost = self.halves(self.obj(obj))?.each[half as usize].mana_cost.clone()?;
        Some(vec![Cost::Mana(cost)])
    }
    /// The special actions of `p` that unlock half of a permanent. [CR 116.2m, 709.5e]
    pub(crate) fn unlockable(&self, p: PlayerId, means: &Means) -> Vec<Choice> {
        let mut out = vec![];
        if !self.is_sorcery_time(p) {
            return out;
        }
        let own = self.battlefield.iter().filter(|o| self.obj(**o).controller == Some(p));
        for &obj in own {
            for half in self.doors(obj, true) {
                let cost = self.unlock_cost(obj, half);
                if cost.is_some_and(|c| self.could_pay_with(p, &c, &Scope::new(obj, p), means)) {
                    out.push(Choice::Door { obj, half });
                }
            }
        }
        out
    }
    /// What this event unlocks, if anything: the permanent, its halves as in `Object::doors`, and
    /// who does it. A Room can enter with one unlocked. [CR 709.5d, 709.5h]
    pub(crate) fn unlocks(&self, e: &Event) -> Option<(ObjId, u8, PlayerId)> {
        match e {
            Event::Door { obj, half, by, unlock: true } => Some((*obj, 1 << half, *by)),
            Event::Move(Move { to: Zone::Battlefield, became: Some(id), .. }) => {
                let o = self.obj(*id);
                (o.doors > 0).then_some((*id, o.doors, o.controller?))
            }
            _ => None,
        }
    }

    /// Do one of these. If it proves illegal, the game goes back to `before`.
    pub(crate) fn cast_or_play(
        &mut self,
        p: PlayerId,
        way: Choice,
        permit: Option<Permit>,
        before: Arc<Game>,
    ) {
        let (card, form) = match way {
            Choice::PlayLand(card) => return self.play_land(p, card, 0),
            Choice::PlayBack(card) => return self.play_land(p, card, 1),
            Choice::Cast(card) => (card, None),
            Choice::CastAs { card, form } => (card, Some(form)),
            _ => unreachable!("no way to cast something"),
        };
        let what = What::Cast { card, free: permit.is_none(), form, timing: Timing::Normal };
        match permit {
            Some(permit) => self.announce_as(p, what, Some(before), permit),
            None => self.announce(p, what, Some(before)),
        }
    }
    /// The card with that face up, as a land to be played. [CR 712.9]
    pub(crate) fn could_play_back(&self, p: PlayerId, card: ObjId) -> bool {
        self.sides(card).is_some_and(|s| s.layout == Layout::Modal && s.each[0].is(CardType::Land))
            && {
                let g = self.with_form(card, Form::Side(1));
                // One in the command zone can only be cast. [CR 903.8]
                g.playable(p).contains(&card) && g.could_play_land(p, card)
            }
    }
}
