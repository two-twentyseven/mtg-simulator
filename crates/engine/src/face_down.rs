//! Face-down spells and permanents (CR 708), and turning them over.

use crate::{
    announce::Means,
    card::{Ability, Cost, Filter, Keyword, PutFaceDown},
    decision::{Choice, Form},
    eval::Scope,
    event::Event,
    state::*,
    types::{CardType, ManaCost, ObjId, PlayerId},
    view::{AbilityId, Chars},
};
use std::sync::{Arc, LazyLock};

/// What casting something face down costs. [CR 702.37a]
pub(crate) static MORPH: LazyLock<ManaCost> = LazyLock::new(|| "{3}".parse().expect("valid"));

/// How this card is face down while it is cast with its morph or disguise ability. No card
/// has both. [CR 702.37c, 702.168b]
pub(crate) fn as_cast(card: &Chars) -> FaceDown {
    let disguise =
        card.abilities.iter().any(|a| matches!(a, Ability::Morph { disguise: true, .. }));
    let chars = if disguise { Chars::disguised() } else { Chars::face_down() };
    FaceDown { chars: Arc::new(chars), cast: true, manifested: false }
}

/// Whether it can be cast face down. [CR 702.37d, 702.168c]
pub(crate) fn has_morph(c: &Chars) -> bool {
    c.abilities.iter().any(|a| matches!(a, Ability::Morph { .. }))
}

impl Game {
    /// This game if that card were like this where it is. Casting it that way is judged by
    /// what it would be then. [CR 702.37c, 702.103d, 708.4]
    pub(crate) fn with_form(&self, card: ObjId, form: Form) -> Game {
        let mut g = self.clone();
        let o = g.objects.get_mut(card);
        match form {
            Form::FaceDown => o.face_down = Some(as_cast(self.chars(card))),
            Form::Bestowed => {
                o.face_down = None;
                let announced = Announced { bestowed: true, ..Announced::default() };
                o.announced = Some(Arc::new(announced));
            }
            Form::Side(n) => (o.face_down, o.side) = (None, n),
        }
        g.apply_layers();
        g
    }
    /// The cards `p`, who has priority, could cast as something else than they are.
    /// [CR 702.37a, 702.37c, 702.37d, 702.103a, 702.103d, 702.168a, 702.168b, 702.168c]
    /// [CR 601.3e, 709.3a, 712.8b, 712.8c, 716.3a, 719.3a, 721.3a]
    pub(crate) fn casts_as(&self, p: PlayerId) -> Vec<Choice> {
        let own = self.player(p);
        let places = self.apnap().flat_map(|q| &self.player(q).graveyard);
        let places = own.hand.iter().chain(places).chain(&self.exile).chain(&self.command);
        let castable = |now: &Game, card: ObjId, form| {
            let g = now.with_form(card, form);
            g.is_playable(p, card)
                && g.could_cast(p, card, g.is_sorcery_time(p), &g.means(p), &g.cants_for(p))
        };
        let mut out = vec![];
        for &card in places.chain(own.library.last()) {
            if !self.obj(card).known_by.contains(p) {
                continue;
            }
            let mut add = |able: bool, now: &Game, form| {
                if able && castable(now, card, form) {
                    out.push(Choice::CastAs { card, form });
                }
            };
            // One that is exiled face down is turned face up first. [CR 406.3a]
            let now = self.as_played(p, card);
            add(has_morph(now.chars(card)), &now, Form::FaceDown);
            add(now.chars(card).with(Keyword::Bestow), &now, Form::Bestowed);
            for n in self.forms(card) {
                add(true, self, Form::Side(n));
            }
            if self.is_sorcery_time(p) && self.could_play_back(p, card) {
                out.push(Choice::PlayBack(card));
            }
        }
        out
    }

    /// What can be paid to turn this permanent face up, and whether that is a megamorph
    /// cost: the morph and disguise costs it would have face up, and its mana cost if it is a
    /// manifested or cloaked creature card.
    /// [CR 701.40b, 701.40c, 701.40d, 701.58b, 701.58c, 701.58d, 702.37e, 702.168d, 708.7]
    pub(crate) fn ways_up(&self, obj: ObjId) -> Vec<(Vec<Cost>, bool)> {
        let Some(f) = &self.obj(obj).face_down else { return vec![] };
        if self.obj(obj).zone == Zone::Command {
            return vec![(vec![], false)]; // [CR 116.2j, 702.106c]
        }
        let mut g = self.clone();
        g.objects.get_mut(obj).face_down = None;
        g.apply_layers();
        let morphs = g.chars(obj).abilities.iter().filter_map(|a| match a {
            Ability::Morph { cost, mega, .. } => Some((cost.clone(), *mega)),
            _ => None,
        });
        // That goes by the card, without any effects.
        let card = self.printed(obj);
        let printed =
            card.mana_cost.clone().filter(|_| f.manifested && card.is(CardType::Creature));
        morphs.chain(printed.map(|m| (vec![Cost::Mana(m)], false))).collect()
    }
    /// The special actions of `p` that turn something face up. [CR 116.2b]
    pub(crate) fn turnable(&self, p: PlayerId, means: &Means) -> Vec<Choice> {
        // [CR 116.2j, 702.106c, 905.4a]
        let mut out: Vec<_> =
            self.agendas(p).map(|obj| Choice::TurnFaceUp { obj, way: 0 }).collect();
        for &obj in &self.battlefield {
            let o = self.obj(obj);
            if o.face_down.is_none() || o.controller != Some(p) || self.stays_down(o) {
                continue;
            }
            for (way, (cost, _)) in self.ways_up(obj).iter().enumerate() {
                if self.could_pay_with(p, cost, &Scope::new(obj, p), means) {
                    out.push(Choice::TurnFaceUp { obj, way });
                }
            }
        }
        out
    }

    /// Nothing happens to one that is face down already. [CR 708.2b]
    pub(crate) fn can_turn_down(&self, obj: ObjId) -> bool {
        let o = self.obj(obj);
        let there = o.is_there() && o.zone == Zone::Battlefield;
        // [CR 712.13, 713.7]
        there
            && o.face_down.is_none()
            && self.back(obj).is_none()
            && !self.has_two_faced_part(o) // [CR 731.2j]
            && !self.is_meld_card(&o.kind)
    }
    /// What happens if an effect turns this face up. An instant or sorcery card is only
    /// shown. [CR 701.40g, 701.58g]
    pub(crate) fn turning_up(&self, obj: ObjId) -> Option<Event> {
        let o = self.present(obj).filter(|o| o.zone == Zone::Battlefield)?;
        o.face_down.as_ref()?;
        Some(if self.printed(obj).types.is_permanent() && !self.stays_down(o) {
            Event::TurnFaceUp { obj, x: None }
        } else {
            Event::Reveal { cards: vec![obj], to: PlayerSet::ALL }
        })
    }

    /// A card exiled face down has no characteristics, whatever its faces are like.
    /// [CR 406.3a, 708.2, 708.2a, 712.12, 712.14]
    pub(crate) fn put_face_down(&self, how: &PutFaceDown, to: Zone, s: &Scope) -> FaceDown {
        let mut chars = match to {
            Zone::Battlefield if how.cloak => Chars::disguised(),
            Zone::Battlefield if how.being.is_empty() => Chars::face_down(),
            _ => Chars::none(),
        };
        if to == Zone::Battlefield && !how.being.is_empty() {
            for m in &how.being {
                chars.modify(&self.settle(m, s, s.source), AbilityId::new(0, 0));
            }
            chars.ids = None;
        }
        let manifested = how.manifest || how.cloak;
        FaceDown { chars: Arc::new(chars), cast: false, manifested }
    }

    /// Whether it would be like this with these characteristics. [CR 708.12]
    pub(crate) fn like_with(&self, id: ObjId, c: Arc<Chars>, like: &[Filter], s: &Scope) -> bool {
        let mut g = self.clone();
        let o = g.objects.get_mut(id);
        if let Some(d) = &mut o.departed {
            d.chars = c;
        } else {
            o.current = Some(c);
        }
        g.has_qualities(id.into(), like, s)
    }

    /// At the end of the game, everything face down is shown, and what was foretold.
    /// [CR 702.106e, 702.143f, 708.9]
    pub(crate) fn show_face_down(&mut self) {
        let foretold =
            |o: &ObjId| self.chars(*o).designations.contains(crate::types::Designation::Foretold);
        let foretold: Vec<_> = self.exile.iter().copied().filter(foretold).collect();
        let field = [&self.battlefield[..], &self.phased_out].concat();
        for id in [&field[..], &self.stack, &self.command, &foretold].concat() {
            let o = self.objects.get_mut(id);
            if o.face_down.is_some() {
                o.known_by = PlayerSet::ALL;
            }
        }
    }
}
