//! What effects forbid, and when they allow casting (CR 101.2, 601.3, 602.5,
//! 614.17).

use crate::{
    announce::{Means, OwnPermit, Permit},
    card::{
        Ability, Affected, AsThoughFlash, Cant, Condition, Cost, Effect, Filter, HandSize, Keyword,
        MayPlay, Modify, Ref, Special, SpecialTime, Until, Value,
    },
    decision::Choice,
    eval::{Paying, Scope},
    event::{Event, Move},
    keywords,
    kinds::{Has, Kinds},
    layers::{BEGAN, IT, Lasting},
    state::{Announced, Cause, Game, PlayerSet, Zone, paid_as},
    types::{CardType, Entity, ObjId, POISON, PlayerId},
    view::AbilityId,
};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, ops::Range, sync::LazyLock};

/// What can't be a target, and whatever is treated as though it lacked the ability that says so.
/// [CR 702.11e]
pub(crate) type Bar<'a> = (Scope, &'a [Filter], Vec<(Scope, &'a [Filter])>);

/// An effect that lets a player play a card, and what else it does then. [CR 601.3]
pub(crate) struct Permission {
    pub source: ObjId,
    /// Which of its abilities it is, as `Working` counts them.
    pub index: usize,
    /// If it can be used only once each turn: the ability.
    pub once: Option<AbilityId>,
    pub gains: Vec<Modify>,
    pub scope: Scope,
}
impl Permission {
    pub fn choice(&self) -> Choice {
        Choice::Because { obj: self.source, ability: self.index }
    }
    /// That it is used now, and what this card gains by it. [CR 400.7b, 400.7i, 611.3d]
    pub fn used(&self, g: &Game, card: ObjId) -> (Option<Event>, Option<Box<Lasting>>) {
        let using = self.once.map(|this| Event::UsePermission { source: self.source, this });
        if self.gains.is_empty() {
            return (using, None);
        }
        let gain = g.begin_lasting(vec![card], &self.gains, &Until::Forever, &self.scope);
        let gain = gain.into_iter().find_map(|e| match e {
            Event::Lasting(e) => Some(e),
            _ => None,
        });
        (using, gain)
    }
}

/// Why a spell can be cast at this time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Timing {
    /// Its type or flash allows it, or an effect says to cast it.
    #[default]
    Normal,
    /// An effect lets it be cast as though it had flash. That doesn't depend on
    /// choices still to be made. [CR 601.3d, 601.6a]
    AsThoughFlash,
    /// The same, but it does depend on choices. [CR 601.3b]
    MaybeAsThoughFlash,
}

/// An ability that works now, or what a spell or ability said when it resolved that
/// goes on changing the rules of the game.
#[derive(Clone, Copy)]
pub(crate) struct Working<'a> {
    pub source: ObjId,
    pub you: PlayerId,
    /// Which one of the object's abilities, or of what the effect says.
    pub index: usize,
    pub ability: &'a Ability,
    pub this: AbilityId,
    pub lasting: Option<&'a Lasting>,
    /// The player who has it, who is `you` too, and which of the abilities that this gives
    /// players it is. [CR 702.11c]
    pub bearer: Option<(PlayerId, u16)>,
}

impl Working<'_> {
    pub fn scope(&self) -> Scope {
        let own = || Scope::new(self.source, self.you).given(self.this).of_static();
        let s = self.lasting.map_or_else(own, |e| e.scope.clone());
        match self.bearer {
            Some((p, _)) => Scope { you: p, bearer: Some(p), ..s },
            None => s,
        }
    }
}

/// The conditions that it consists of.
pub(crate) fn all_of(c: &Condition) -> &[Condition] {
    if let Condition::AllOf(v) = c { v } else { std::slice::from_ref(c) }
}

impl Game {
    /// Abilities that work all the time, on the battlefield or as emblems, and what
    /// effects have changed about the rules for a time.
    /// [CR 113.6, 113.6p, 611.2c, 613.11]
    pub(crate) fn working(&self, kinds: &[Has]) -> impl Iterator<Item = Working<'_>> {
        self.working_among(Some(Kinds::these(kinds)))
    }
    pub(crate) fn all_working(&self) -> impl Iterator<Item = Working<'_>> {
        self.working_among(None)
    }
    fn working_among(&self, kinds: Option<Kinds>) -> impl Iterator<Item = Working<'_>> {
        const INDIRECT: Kinds = Kinds::these(&[Has::PlayersHave]);
        let asked = move |a: &Ability| kinds.is_none_or(|k| k.has(a));
        let may_have = move |o: &ObjId| kinds.is_none_or(|k| self.kinds(*o).meets(k.and(INDIRECT)));
        let any = kinds.is_none_or(|k| self.kinds_at_work().meets(k.and(INDIRECT)));
        let field = if any { &self.battlefield[..] } else { &[] };
        let others = if any { [&self.command[..], &self.stack] } else { [&[][..]; 2] };
        let all = field.iter().chain(others.into_iter().flatten());
        // Commanders and Attraction cards that lie in the command zone do nothing there.
        // [CR 113.6]
        let card = |o: &ObjId| {
            let o = self.obj(*o);
            let card = matches!(o.kind, crate::state::ObjKind::Card(_));
            o.zone == Zone::Command && card && o.controller.is_none()
        };
        let all = all.filter(move |o| may_have(o) && !card(o));
        let all = all.flat_map(|o| {
            let it = self.obj(*o);
            let you = it.controller.unwrap_or(it.owner);
            let c = self.chars(*o);
            // Those of spells are for the spells themselves, unless they say otherwise.
            // [CR 113.6, 702.61a]
            let on_stack = it.zone == Zone::Stack;
            let works = move |a: &Ability| {
                let far = matches!(a, Ability::Cant { zone: Zone::Stack, .. });
                far == on_stack
            };
            let all = c.abilities.iter().enumerate().filter(move |(_, a)| works(a));
            all.map(move |(index, ability)| Working {
                source: *o,
                you,
                index,
                ability,
                this: c.ability_id(index),
                lasting: None,
                bearer: None,
            })
        });
        let lasting = self.lasting.iter().flat_map(|e| {
            e.rules.iter().enumerate().map(|(index, ability)| Working {
                source: e.scope.source,
                you: e.scope.you,
                index,
                ability,
                this: AbilityId::new(e.timestamp, index as u16),
                lasting: Some(e),
                bearer: None,
            })
        });
        let all = all.chain(lasting).filter(move |w| asked(w.ability) || INDIRECT.has(w.ability));
        all.flat_map(move |w| {
            let theirs = self.players_have(&w, asked);
            asked(w.ability).then_some(w).into_iter().chain(theirs)
        })
    }
    /// The abilities that this one says players have.
    /// [CR 113.1b, 613.10, 702.11c, 702.16b, 702.18a]
    fn players_have<'a>(
        &self,
        w: &Working<'a>,
        asked: impl Fn(&Ability) -> bool,
    ) -> Vec<Working<'a>> {
        let Ability::PlayersHave { who, have, only_if } = w.ability else { return vec![] };
        if !have.iter().any(|a| asked(a) || a.means().iter().any(&asked)) {
            return vec![];
        }
        let s = w.scope();
        if !only_if.as_ref().is_none_or(|c| self.holds(c, &s)) {
            return vec![];
        }
        let have = have.iter().flat_map(|a| std::iter::once(a).chain(a.means()));
        let have: Vec<_> = have.collect();
        let one = |p| {
            let each = have.iter().enumerate().filter(|(_, a)| asked(a));
            each.map(move |(i, a)| Working {
                you: p,
                ability: a,
                bearer: Some((p, i as u16)),
                ..*w
            })
        };
        self.ref_players(who, &s).into_iter().flat_map(one).collect()
    }
    /// The keyword ability that this is, or is part of what one means.
    fn word_of(&self, w: &Working) -> Option<Keyword> {
        let find = |all: &[Ability], i: usize| {
            let place = keywords::places(all).find(|p| p.contains(&i))?;
            all[place.start].word()
        };
        match (w.bearer, w.lasting) {
            (None, None) => self.chars(w.source).keyword_of(w.index),
            (None, Some(_)) => None,
            (Some((_, i)), _) => {
                let from = match w.lasting {
                    Some(e) => &e.rules[w.index],
                    None => &self.chars(w.source).abilities[w.index],
                };
                let Ability::PlayersHave { have, .. } = from else { return None };
                find(&keywords::spelled_out(have), i as usize)
            }
        }
    }

    /// Whether one of these is about it. [CR 702.11b, 702.16b, 702.18a]
    pub(crate) fn is_hidden(&self, e: Entity, bars: &[Bar]) -> bool {
        let is = |s: &Scope, what: &[Filter]| self.has_qualities(e, what, s);
        bars.iter()
            .any(|(bar, what, lifted)| is(bar, what) && !lifted.iter().any(|(s, what)| is(s, what)))
    }
    /// Whether an effect says that the damage this deals is dealt as though it had a keyword.
    /// [CR 609.4]
    pub(crate) fn damages_as_though(&self, source: ObjId, k: Keyword) -> bool {
        self.working(&[Has::DamageAsThough]).any(|w| {
            matches!(w.ability, Ability::DamageAsThough { by, has }
                if *has == k && self.has_qualities(source.into(), by, &w.scope()))
        })
    }

    /// What stops things from being the target of what the scope is about.
    pub(crate) fn hidden_from(&self, s: &Scope) -> Vec<Bar<'_>> {
        // [CR 609.4, 702.11e]
        let though = self.working(&[Has::TargetAsThough]).filter_map(|w| match w.ability {
            Ability::TargetAsThough { what, lacks } if w.scope().you == s.you => {
                Some((w.scope(), &what[..], *lacks))
            }
            _ => None,
        });
        let though: Vec<_> = though.collect();
        let all = self.working(&[Has::Cant]).filter_map(|w| match w.ability {
            Ability::Cant { what: Cant::BeTargeted { .. }, .. } => {
                Some((self.cant(w.ability, || w.scope())?, self.word_of(&w)))
            }
            _ => None,
        });
        let from = |from: &[Filter], bar: &Scope| {
            // From a player means from their abilities as well. [CR 702.16k]
            let theirs = |f: &Filter| matches!(f, Filter::BelongsTo(r) if self.ref_players(r, bar).contains(&s.you));
            self.has_qualities(s.source.into(), from, bar) || from.iter().any(theirs)
        };
        let mut out = vec![];
        for ((bar, cant), word) in all {
            let Cant::BeTargeted { what, from: by, of } = cant else { continue };
            if !of.as_ref().is_none_or(|r| self.ref_players(r, &bar).contains(&s.you))
                || !from(by, &bar)
            {
                continue;
            }
            let lifted = though.iter().filter(|x| word.is_some_and(|w| w.is(x.2)));
            let lifted: Vec<_> = lifted.map(|x| (x.0.clone(), x.1)).collect();
            out.push((bar, &what[..], lifted));
        }
        out
    }
    pub(crate) fn abilities_of(&self, o: ObjId) -> impl Iterator<Item = (ObjId, usize, &Ability)> {
        self.chars(o).abilities.iter().enumerate().map(move |(i, a)| (o, i, a))
    }

    /// Whether an ability or effect with the scope `from` about these spells or abilities is about what
    /// `s` is casting or activating. Returns the scope for the rest of the ability, in
    /// which the player doing that is `Ref::TriggeringPlayer`. If `open`, choices that
    /// aren't made yet are taken to go whichever way makes it apply.
    pub(crate) fn affects(
        &self,
        of: &Affected,
        from: &Scope,
        s: &Scope,
        open: bool,
    ) -> Option<Scope> {
        let cause = Cause { player: Some(s.you), ..Cause::default() };
        let scope = Scope { x: s.x, cause, ..from.clone() };
        let by =
            |r: &Option<_>| r.as_ref().is_none_or(|r| self.ref_players(r, &scope).contains(&s.you));
        let like = |what: &[Filter]| {
            let known = |f: &&Filter| !(open && self.is_open(f, s.source));
            let what: Vec<_> = what.iter().filter(known).cloned().collect();
            self.has_qualities(s.source.into(), &what, &scope)
        };
        let affected = match (of, s.paying) {
            // Those of a spell itself work from wherever it is cast. [CR 113.6d, 113.6e]
            (Affected::This, Paying::Cast) => from.source == s.source,
            (Affected::Spells { cast_by, what, from: zones }, Paying::Cast) => {
                let o = self.obj(s.source);
                let cast_from = o.announced.as_ref().and_then(|a| a.cast_from).unwrap_or(o.zone);
                by(cast_by) && like(what) && (zones.is_empty() || zones.contains(&cast_from))
            }
            (Affected::Next { like: what }, Paying::Cast) => match from.slots.get(IT) {
                Some(it) => it.contains(&s.source.into()),
                None => from.you == s.you && like(what),
            },
            (
                Affected::Abilities { activated_by, of, mana, loyalty, word },
                Paying::Activate { mana: m, loyalty: l, word: w },
            ) => {
                (*mana || !m)
                    && (l || !loyalty)
                    && word.is_none_or(|k| w.is_some_and(|w| w.is(k)))
                    && by(activated_by)
                    && (of.is_empty() || self.matches(s.source.into(), of, &scope))
            }
            _ => false,
        };
        affected.then_some(scope)
    }

    /// Whether a quality of a spell being cast depends on choices still to be made.
    fn is_open(&self, f: &Filter, spell: ObjId) -> bool {
        match f {
            Filter::Targets(_) | Filter::TargetsOnly(_) | Filter::TargetCount(..) => true,
            Filter::ManaValue(..) | Filter::EvenManaValue => {
                self.has_qualities(spell.into(), &[Filter::HasX], &Scope::new(spell, PlayerId(0)))
            }
            Filter::Not(f) => self.is_open(f, spell),
            Filter::OneOf(v) | Filter::AllOf(v) | Filter::Bracketed(v) => {
                v.iter().any(|f| self.is_open(f, spell))
            }
            _ => false,
        }
    }
    pub(crate) fn is_open_condition(&self, c: &Condition, spell: ObjId) -> bool {
        match c {
            Condition::Compare(a, _, b) => [a, b].contains(&&Value::X),
            Condition::Is(_, f) => f.iter().any(|f| self.is_open(f, spell)),
            Condition::Not(c) => self.is_open_condition(c, spell),
            _ => false,
        }
    }

    // ---- Zones ----

    /// Whether `p` can cast this from where it is for its usual costs, and which other costs
    /// something allows instead. [CR 118.9, 601.3]
    pub(crate) fn permit(&self, p: PlayerId, card: ObjId) -> Permit {
        let own = self.own_permits(p, card, &self.special_permissions());
        let special = |o: &OwnPermit| o.paying.is_some() || !o.plus.is_empty() || o.name.is_some();
        let usual = own.is_empty()
            || !own.iter().all(special)
            || self.obj(card).zone == Zone::Hand
            || self.allowed(p).contains(&card);
        Permit { usual, own: own.into_iter().filter(special).collect() }
    }
    /// The abilities of a card in a graveyard or in exile that let its owner cast it, and what
    /// for. Casting isn't playing a land. [CR 113.6f, 604.6, 701.18b]
    /// `effects` are the `special_permissions`.
    fn own_permits(&self, p: PlayerId, card: ObjId, effects: &[Working]) -> Vec<OwnPermit> {
        let there = self.obj(card);
        if ![Zone::Graveyard, Zone::Exile].contains(&there.zone) {
            return vec![];
        }
        let mut out = self.permits_of_effects(p, card, effects);
        let turned = self.abilities_to_turn(card);
        let c = turned.map_or_else(|| self.chars(card), |c| c);
        let abilities = &c.abilities;
        if !abilities.iter().any(|a| matches!(a, Ability::MayCastFrom { .. }))
            || there.owner != p && !self.borrows(p, there.zone)
        {
            return out;
        }
        let s = Scope::new(card, p);
        let all = abilities.iter().enumerate();
        out.extend(all.filter_map(|(i, a)| match a {
            Ability::MayCastFrom { zones, play, only_if, paying, plus, name, transformed }
                if zones.contains(&there.zone)
                    && *transformed == turned.is_some()
                    && (*play || !self.chars(card).is(CardType::Land))
                    && only_if.as_ref().is_none_or(|i| self.holds(i, &s)) =>
            {
                let within = |p: &Range<usize>| p.contains(&i);
                let place = keywords::places(abilities).find(within).expect("each is somewhere");
                Some(OwnPermit {
                    ability: i,
                    id: c.ability_id(i),
                    written: Some(abilities[place.start].clone()),
                    paying: paying.clone(),
                    plus: plus.clone(),
                    name: name.clone(),
                })
            }
            _ => None,
        }));
        out
    }
    /// Whether an effect lets `p` play that exiled card now. If it is face down, what it has to be
    /// like is about what it will be, and `p` must be allowed to look at it. [CR 406.3b, 601.3, 601.3f]
    fn lets_play(&self, w: &Working, m: &MayPlay, p: PlayerId, card: ObjId) -> bool {
        let there = self.present(card).filter(|o| o.zone == Zone::Exile);
        let s = w.scope();
        let may = there.is_some_and(|o| {
            (if m.by_owner { o.owner == p } else { w.you == p })
                && (o.face_down.is_none() || o.known_by.contains(p))
        }) && s.numbers.get(BEGAN).is_none_or(|n| self.turn.number > *n as u32);
        may && {
            // What it will be matters only if it has to be like something.
            let g = match m.what {
                Ref::Those(..) | Ref::All(_) => self.as_played(p, card),
                _ => Cow::Borrowed(self),
            };
            g.ref_objects(&m.what, &s).contains(&card)
        } && m.only_if.as_ref().is_none_or(|c| self.holds(c, &Scope { you: p, ..s }))
    }
    /// The effects that let players cast exiled cards for something else than their mana cost.
    fn special_permissions(&self) -> Vec<Working<'_>> {
        let special = |w: &Working| matches!(w.ability, Ability::MayPlay(m) if m.paying.is_some() || m.word.is_some());
        self.working(&[Has::MayPlay]).filter(special).collect()
    }
    /// What effects let `p` cast an exiled card for rather than its mana cost.
    /// [CR 702.143d, 702.170d]
    fn permits_of_effects(&self, p: PlayerId, card: ObjId, all: &[Working]) -> Vec<OwnPermit> {
        if all.is_empty() {
            return vec![];
        }
        let face = self.face_up_chars(self.obj(card));
        if face.is(CardType::Land) {
            return vec![];
        }
        let after = self.chars(card).abilities.len();
        let mut out = vec![];
        for w in all {
            let Ability::MayPlay(m) = w.ability else { continue };
            if !self.lets_play(w, m, p, card) {
                continue;
            }
            // The costs written on the card.
            let of_word = keywords::written(&face.abilities).into_iter().filter_map(|a| match a {
                Ability::Named(n) if m.word.is_some_and(|k| n.word.is(k)) => Some(n.cost.clone()),
                _ => None,
            });
            for cost in m.paying.iter().cloned().chain(of_word) {
                out.push(OwnPermit {
                    ability: after + out.len(),
                    id: AbilityId::new(0, 0),
                    written: None,
                    paying: Some(cost),
                    plus: vec![],
                    name: m.name.clone(),
                });
            }
        }
        out
    }
    /// This game if that card, exiled face down, were face up, as it will be just before it is
    /// played, or if it had what it will gain as `p` casts it. [CR 406.3a, 601.2a, 610.5]
    pub(crate) fn as_played(&self, p: PlayerId, card: ObjId) -> Cow<'_, Game> {
        let o = self.obj(card);
        if o.zone == Zone::Exile && o.face_down.is_some() {
            let mut g = self.clone();
            g.objects.get_mut(card).face_down = None;
            g.apply_layers();
            return Cow::Owned(g);
        }
        if o.zone != Zone::Stack && self.begins_with(card, p) {
            let mut g = self.clone();
            g.begin_with(card, p);
            return Cow::Owned(g);
        }
        Cow::Borrowed(self)
    }
    /// Whether `p` can play cards of other players there as though they were their own.
    /// [CR 609.4a]
    fn borrows(&self, p: PlayerId, zone: Zone) -> bool {
        self.working(&[Has::AsThoughOwn])
            .any(|w| w.you == p && matches!(w.ability, Ability::AsThoughOwn(z) if *z == zone))
    }
    /// The special actions `p`, who has priority, could take with their cards. [CR 116.2]
    pub(crate) fn specials(&self, p: PlayerId, means: &Means) -> Vec<Choice> {
        let own = self.player(p);
        // Of a card nobody has shown them, they can't tell.
        let top = own.library.last().filter(|o| self.obj(**o).known_by.contains(p));
        let cards = own.hand.iter().chain(top).chain(&own.companion);
        let mut out = vec![];
        for &obj in cards {
            for (ability, a) in self.chars(obj).abilities.iter().enumerate() {
                let Some(x) = self.special_of(p, obj, a) else { continue };
                let s = Scope::new(obj, p);
                let now = match x.when {
                    SpecialTime::AnyTime => true,
                    SpecialTime::YourTurn => self.is_active(p),
                    SpecialTime::Sorcery => self.is_sorcery_time(p),
                    SpecialTime::ToCast => self.could_begin_to_cast(p, obj),
                };
                let cost = if now { self.concrete(&x.cost, &s) } else { None };
                if cost.is_some_and(|cost| self.could_pay_with(p, &cost, &s, means)) {
                    out.push(Choice::Special { obj, ability });
                }
            }
        }
        out
    }
    /// The special action this ability allows from where the card is.
    pub(crate) fn special_of<'a>(
        &self,
        p: PlayerId,
        obj: ObjId,
        a: &'a Ability,
    ) -> Option<&'a Special> {
        // Once it isn't there any more, that is over. [CR 116.2g, 702.139a, 702.139c]
        static COMPANION: LazyLock<Special> = LazyLock::new(|| Special {
            cost: vec![Cost::Mana("{3}".parse().expect("valid"))],
            when: SpecialTime::Sorcery,
            zone: Zone::Outside,
            effects: ron::from_str("[Move(what: This, to: Hand)]").expect("valid"),
        });
        let x = match a {
            Ability::Special(x) => &**x,
            Ability::Companion { .. } | Ability::SetsAside { .. }
                if self.player(p).companion == Some(obj) && self.may_come_in(self.obj(obj)) =>
            {
                &*COMPANION
            }
            _ => return None,
        };
        let o = self.present(obj)?;
        let elsewhere = || {
            let all = &self.chars(obj).abilities;
            let i = all.iter().position(|b| std::ptr::eq(a, b));
            let word = i.and_then(|i| self.chars(obj).keyword_of(i));
            self.working(&[Has::SpecialFrom]).any(|w| {
                matches!(w.ability, Ability::SpecialFrom { word: k, zone, what }
                    if w.you == p && *zone == o.zone && word.is_some_and(|w| w.is(*k))
                        && self.has_qualities(obj.into(), what, &w.scope()))
            })
        };
        (o.zone == x.zone || elsewhere()).then_some(x)
    }
    /// The cards from outside the game that could be the companion of `p`. [CR 103.2b, 702.139b]
    pub(crate) fn companions(&self, p: PlayerId) -> Vec<ObjId> {
        let fits = |card: &ObjId| {
            let s = Scope::new(*card, p);
            self.chars(*card).abilities.iter().any(|a| match a {
                Ability::Companion { each, is } => self.player(p).library.iter().all(|c| {
                    !self.has_qualities((*c).into(), each, &s)
                        || self.has_qualities((*c).into(), is, &s)
                }),
                _ => false,
            })
        };
        self.player(p).outside.iter().copied().filter(fits).collect()
    }
    /// The cards `p` might play now, going only by where they are. [CR 601.2a, 701.18b]
    pub(crate) fn playable(&self, p: PlayerId) -> Vec<ObjId> {
        let mut out = self.player(p).hand.clone();
        out.extend(self.allowed(p));
        out.extend(self.castable_leaders(p));
        let others = self.borrows(p, Zone::Graveyard).then(|| self.apnap().filter(|q| *q != p));
        let others = others.into_iter().flatten().flat_map(|q| &self.player(q).graveyard);
        let own = self.player(p).graveyard.iter().chain(&self.exile);
        let effects = self.special_permissions();
        for c in own.chain(others) {
            if !out.contains(c) && !self.own_permits(p, *c, &effects).is_empty() {
                out.push(*c);
            }
        }
        out
    }
    /// Whether this is one of them.
    pub(crate) fn is_playable(&self, p: PlayerId, card: ObjId) -> bool {
        let o = self.obj(card);
        let own = match o.zone {
            Zone::Hand if o.owner == p => return true,
            Zone::Command => return self.is_castable_leader(p, card),
            Zone::Graveyard => o.owner == p || self.borrows(p, Zone::Graveyard),
            Zone::Exile => true,
            _ => false,
        };
        self.allowed(p).contains(&card)
            || own && !self.own_permits(p, card, &self.special_permissions()).is_empty()
    }
    /// The cards outside their hand that `p` might play because an effect says so.
    fn allowed(&self, p: PlayerId) -> Vec<ObjId> {
        let mut out = vec![];
        for w in self.working(&[Has::MayPlayFrom]).filter(|w| w.you == p) {
            let Ability::MayPlayFrom { from, what, once, .. } = w.ability else { continue };
            if *once && !self.may_use_again(&w) {
                continue;
            }
            let cards = self.zone(*from, p);
            let mut cards = match from {
                Zone::Library => cards[cards.len().saturating_sub(1)..].to_vec(),
                _ => cards.to_vec(),
            };
            if *from == Zone::Graveyard && self.borrows(p, *from) {
                let others = self.apnap().filter(|q| *q != p);
                cards.extend(others.flat_map(|q| &self.player(q).graveyard));
            }
            let s = w.scope();
            let able = |c: &ObjId| {
                // Of a card nobody has shown them, they can't tell. [CR 601.3f]
                self.obj(*c).known_by.contains(p) && self.has_qualities((*c).into(), what, &s)
            };
            for c in cards.iter().filter(|c| able(c)) {
                if !out.contains(c) {
                    out.push(*c);
                }
            }
        }
        out.extend(self.ready_spells(p));
        for w in self.working(&[Has::MayPlay]) {
            let Ability::MayPlay(m) = w.ability else { continue };
            if m.paying.is_none() && m.word.is_none() {
                let cards = self.exile.iter().copied();
                out.extend(cards.filter(|c| self.lets_play(&w, m, p, *c)));
            }
        }
        out
    }
    /// "Once during each of your turns".
    fn may_use_again(&self, w: &Working) -> bool {
        self.is_active(w.you) && !self.turn.used.contains(&(w.source, w.this))
    }
    /// The effects that let `p` play this card from where it is, if it matters which: one can be
    /// used only once each turn, or the card gains something by it. [CR 601.3, 611.3d]
    pub(crate) fn permissions(&self, p: PlayerId, card: ObjId) -> Vec<Permission> {
        let matters = |a: &Ability| matches!(a, Ability::MayPlayFrom { once, gains, .. } if *once || !gains.is_empty());
        let zone = self.obj(card).zone;
        if zone == Zone::Hand
            || !self.working(&[Has::MayPlayFrom]).any(|w| w.you == p && matters(w.ability))
        {
            return vec![];
        }
        let mut out = vec![];
        for w in self.working(&[Has::MayPlayFrom]).filter(|w| w.you == p) {
            let Ability::MayPlayFrom { from, what, once, gains } = w.ability else { continue };
            let s = w.scope();
            let own = self.obj(card).owner == p || self.borrows(p, zone);
            let fits = *from == zone && own && self.has_qualities(card.into(), what, &s);
            if !fits || *once && !self.may_use_again(&w) {
                continue;
            }
            out.push(Permission {
                source: w.source,
                index: w.index,
                once: once.then_some(w.this),
                gains: gains.clone(),
                scope: s,
            });
        }
        let plain = |p: &Permission| p.once.is_none() && p.gains.is_empty();
        // It doesn't matter which one of those is used that do nothing else.
        let first = out.iter().position(plain);
        let mut i = 0;
        out.retain(|p| {
            i += 1;
            !plain(p) || Some(i - 1) == first
        });
        out
    }
    /// Cards in hidden zones that some players may see all the time. [CR 401.5]
    pub(crate) fn open_to(&self) -> Vec<(Vec<ObjId>, PlayerSet)> {
        let shows = |w: Working| {
            let Ability::Shows { what, to } = w.ability else { return None };
            let s = w.scope();
            let to = self.ref_players(to, &s).into_iter();
            Some((self.ref_objects(what, &s), to.fold(PlayerSet::NONE, PlayerSet::and)))
        };
        self.working(&[Has::Shows]).filter_map(shows).collect()
    }

    // ---- "Can't" ----

    /// All "can't" effects of abilities that work now. [CR 101.2]
    pub(crate) fn cants(&self) -> Vec<(Scope, &Cant)> {
        self.working(&[Has::Cant]).filter_map(|w| self.cant(w.ability, || w.scope())).collect()
    }
    /// Without those that `p` ignores. [CR 116.2d]
    pub(crate) fn cants_for(&self, p: PlayerId) -> Vec<(Scope, &Cant)> {
        let ignored = |w: &Working| {
            let id = || self.chars(w.source).ability_id(w.index);
            w.lasting.is_none()
                && !self.turn.ignored.is_empty()
                && self.turn.ignored.contains(&(p, w.source, id()))
        };
        let all = self.working(&[Has::Cant]).filter(|w| !ignored(w));
        all.filter_map(|w| self.cant(w.ability, || w.scope())).collect()
    }
    /// The effects `p` could pay to ignore. [CR 116.2d]
    pub(crate) fn ignorable(&self, p: PlayerId) -> Vec<Choice> {
        let mut out = vec![];
        for w in self.working(&[Has::Cant]).filter(|w| w.lasting.is_none()) {
            let (obj, ability, a) = (w.source, w.index, w.ability);
            if let Ability::Cant { unless_paid: Some(cost), .. } = a
                && !self.turn.ignored.contains(&(p, obj, self.chars(obj).ability_id(ability)))
                && self.could_pay(p, cost, &Scope::new(obj, p))
            {
                out.push(Choice::Ignore { obj, ability });
            }
        }
        out
    }
    /// How many lands a player can play in a turn of theirs. [CR 305.2, 305.2a]
    pub(crate) fn land_limit(&self, p: PlayerId) -> u32 {
        let more = self.working(&[Has::MoreLands]).map(|w| match w.ability {
            Ability::MoreLands(n) if w.you == p => *n,
            _ => 0,
        });
        1 + more.sum::<u32>()
    }
    /// How many cards a player may keep, or any number of them. [CR 402.2, 613.11]
    pub(crate) fn hand_limit(&self, p: PlayerId) -> Option<usize> {
        let mut all: Vec<_> = self
            .working(&[Has::HandSize])
            .filter_map(|w| match w.ability {
                Ability::HandSize { who, to } => Some((w, who, to)),
                _ => None,
            })
            .collect();
        // [CR 613.7a]
        let own = |w: &Working| (self.obj(w.source).timestamp.max(w.this.at), w.source);
        all.sort_by_key(|(w, ..)| w.lasting.map_or_else(|| own(w), |e| (e.timestamp, w.source)));
        let mut limit = Some(7 + self.hand_modifier(p));
        for (w, who, to) in all {
            let s = w.scope();
            if self.ref_players(who, &s).contains(&p) {
                limit = match to {
                    HandSize::Is(n) => Some(self.value(n, &s, None)),
                    HandSize::Change(n) => limit.map(|x| x + self.value(n, &s, None)),
                    HandSize::Unlimited => None,
                };
            }
        }
        limit.map(|n| n.max(0) as usize) // [CR 107.1b]
    }
    /// What it says can't happen, and the scope for that.
    fn cant<'a>(&self, a: &'a Ability, scope: impl FnOnce() -> Scope) -> Option<(Scope, &'a Cant)> {
        let Ability::Cant { what, only_if, .. } = a else { return None };
        let s = scope();
        only_if.as_ref().is_none_or(|c| self.holds(c, &s)).then_some((s, what))
    }

    /// The scope of an object's own abilities, whoever gave it them. [CR 109.5, 303.4e]
    pub(crate) fn own_scope(&self, o: ObjId) -> Scope {
        let it = self.obj(o);
        Scope::new(o, it.controller.unwrap_or(it.owner))
    }

    /// Whether casting or activating what is in the scope is forbidden. Before the
    /// choices are made (`open`), only if no choice could change that.
    /// [CR 601.3, 601.3a, 602.5]
    pub(crate) fn is_forbidden(&self, cants: &[(Scope, &Cant)], s: &Scope, open: bool) -> bool {
        let own = self.abilities_of(s.source);
        let own = own.filter_map(|(o, _, a)| self.cant(a, || self.own_scope(o)));
        let own = own.filter(|(_, c)| matches!(c, Cant::Use(Affected::This)));
        let others = cants.iter().map(|(s, c)| (s.clone(), *c));
        own.chain(others).any(|(from, c)| match c {
            Cant::Use(of) => {
                !(open && of.like().iter().any(|f| self.is_open(f, s.source)))
                    && self.affects(of, &from, s, false).is_some()
            }
            // Spells cast before the effect began count too.
            Cant::CastMoreThan { who, each_turn } => {
                s.paying == Paying::Cast
                    && self.ref_players(who, &from).contains(&s.you)
                    && self.spells_cast(s.you) >= *each_turn as usize
            }
            _ => false,
        })
    }

    /// Whether some effect stops this for that player.
    fn stops(&self, p: PlayerId, of: impl Fn(&Cant) -> Option<&Ref>) -> bool {
        let of = &of;
        self.cants_for(p)
            .into_iter()
            .any(|(s, c)| of(c).is_some_and(|who| self.ref_players(who, &s).contains(&p)))
    }
    /// The same for a player and those who share a life total with them.
    /// [CR 810.8a, 810.9g, 810.9h]
    fn stops_team(&self, p: PlayerId, of: impl Fn(&Cant) -> Option<&Ref>) -> bool {
        self.sharers(p).into_iter().any(|q| self.stops(q, &of))
    }
    pub(crate) fn cant_gain_life(&self, p: PlayerId) -> bool {
        self.stops_team(p, |c| if let Cant::GainLife(who) = c { Some(who) } else { None })
    }
    pub(crate) fn cant_lose_life(&self, p: PlayerId) -> bool {
        self.stops_team(p, |c| if let Cant::LoseLife(who) = c { Some(who) } else { None })
    }
    pub(crate) fn cant_lose(&self, p: PlayerId) -> bool {
        self.stops_team(p, |c| if let Cant::LoseGame(who) = c { Some(who) } else { None })
    }
    /// "You don't lose the game for having 0 or less life." [CR 104.3b, 810.8a]
    pub(crate) fn outlives(&self, p: PlayerId) -> bool {
        self.stops_team(p, |c| if let Cant::LoseForLife(who) = c { Some(who) } else { None })
    }
    pub(crate) fn cant_play_lands(&self, p: PlayerId) -> bool {
        self.stops(p, |c| if let Cant::PlayLands(who) = c { Some(who) } else { None })
    }
    /// Whether they could play this land if it were the time for it. [CR 305.2, 305.2a, 305.2b, 305.3]
    pub(crate) fn could_play_land(&self, p: PlayerId, card: ObjId) -> bool {
        // Each player of the active team can. [CR 805.4c]
        self.is_active(p)
            && self.as_played(p, card).chars(card).is(CardType::Land)
            && self.player(p).lands_played < self.land_limit(p)
            && !self.cant_play_land(p, card)
    }
    /// Whether they can't play this land, or any. [CR 305.1, 101.2]
    pub(crate) fn cant_play_land(&self, p: PlayerId, card: ObjId) -> bool {
        let from = self.obj(card).zone;
        self.cant_play_lands(p)
            || self.stops(p, |c| match c {
                Cant::PlayLandsFrom(who, zone) if *zone == from => Some(who),
                _ => None,
            })
            || self.cants_for(p).iter().any(|(s, c)| match c {
                Cant::PlayLandsLike(what) => self.has_qualities(card.into(), what, s),
                _ => false,
            })
    }
    /// [CR 104.2b, 810.8a]
    fn cant_win(&self, p: PlayerId) -> bool {
        self.stops_team(p, |c| if let Cant::WinGame(who) = c { Some(who) } else { None })
    }
    /// Which of these zones a player can search. [CR 101.2]
    pub(crate) fn searchable(&self, p: PlayerId, zones: &[Zone]) -> Vec<Zone> {
        let library = !self.stops(p, |c| if let Cant::Search(who) = c { Some(who) } else { None });
        zones.iter().copied().filter(|z| library || *z != Zone::Library).collect()
    }
    /// How many cards a player can still draw this turn. [CR 121.2b]
    pub(crate) fn draws_left(&self, p: PlayerId) -> u32 {
        let limit = |(s, c): (Scope, &Cant)| match c {
            Cant::DrawMoreThan { who, each_turn } => {
                self.ref_players(who, &s).contains(&p).then_some(*each_turn)
            }
            _ => None,
        };
        let limit = self.cants_for(p).into_iter().filter_map(limit).min();
        limit.map_or(u32::MAX, |n| n.saturating_sub(self.player(p).drawn))
    }

    /// Whether counters can be put on this. [CR 113.6i, 614.17d]
    pub(crate) fn can_get(&self, on: Entity) -> bool {
        let is = |(s, c): (Scope, &Cant)| matches!(c, Cant::PutCounters(what) if self.has_qualities(on, what, &s));
        let entering = on.object().filter(|o| self.present(*o).is_none());
        let own = entering.into_iter().flat_map(|o| self.abilities_of(o));
        let mut own = own.filter_map(|(o, _, a)| self.cant(a, || self.own_scope(o)));
        !own.any(is) && !self.cants().into_iter().any(is)
    }
    /// Whether an effect says that this can't happen. [CR 101.2, 614.17]
    pub(crate) fn cant_happen(&self, e: &Event) -> bool {
        if self.concerns_nobody(e) || self.is_out_of_reach(e) {
            return true;
        }
        match e {
            Event::GainLife { player, .. } => self.cant_gain_life(*player),
            Event::LoseLife { player, .. } => self.cant_lose_life(*player),
            Event::Draw { player } => self.draws_left(*player) == 0,
            Event::Move(m) if self.must_stay(m) => true,
            Event::Do { act, player, what, .. } => {
                let says = |(_, c): (Scope, &Cant)| matches!(c, Cant::Do(a) if a == act);
                self.cant_scheme(*act, *player, what) || self.cants().into_iter().any(says)
            }
            Event::PhaseOut { obj, .. } => self.cants().into_iter().any(|(s, c)| {
                matches!(c, Cant::PhaseOut(what) if self.has_qualities((*obj).into(), what, &s))
            }),
            // [CR 702.12b]
            Event::Destroy { obj, .. } => self.cants().into_iter().any(|(s, c)| {
                matches!(c, Cant::BeDestroyed(what) if self.has_qualities((*obj).into(), what, &s))
            }),
            // Conceding doesn't come here: it works no matter what. [CR 101.1, 104.3a]
            Event::LoseGame { reason: crate::state::LossReason::Drawn, .. } => false,
            Event::LoseGame { player, .. } => self.cant_lose(*player),
            Event::WinGame { player } => self.cant_win(*player),
            // [CR 113.6i, 614.17d]
            // No player of a team that shares poison counters gets any if one can't. [CR 810.10c]
            Event::PutCounters { on: Entity::Player(p), kind, .. } if *kind == *POISON => {
                self.sharers(*p).into_iter().any(|q| !self.can_get(q.into()))
            }
            Event::PutCounters { on, .. } => !self.can_get(*on),
            // [CR 110.4, 111.5, 614.17d, 701.40f]
            Event::Move(Move { entry: Some(x), .. })
            | Event::CreateToken { entry: Some(x), .. } => {
                let zone = match e {
                    Event::Move(m) => Some(self.obj(m.obj).zone),
                    _ => None,
                };
                let is = |(s, c): (Scope, &Cant)| {
                    matches!(c, Cant::Enter { what, from }
                        if (from.is_empty() || zone.is_some_and(|z| from.contains(&z)))
                            && self.has_qualities(x.id.into(), what, &s))
                };
                self.cants().into_iter().any(is)
            }
            Event::Counter { obj, .. } => {
                let is = |(s, c): (Scope, &Cant)| {
                    matches!(c, Cant::BeCountered(what)
                        if self.has_qualities((*obj).into(), what, &s))
                };
                let says = |a: &Announced| a.parts.iter().any(|p| p.body.uncounterable);
                if self.obj(*obj).announced.as_deref().is_some_and(says) {
                    return true; // [CR 603.1a]
                }
                // [CR 113.6g]
                let own = self.abilities_of(*obj);
                let mut own = own.filter_map(|(o, _, a)| self.cant(a, || self.own_scope(o)));
                own.any(is) || self.cants().into_iter().any(is)
            }
            _ => false,
        }
    }

    /// Whether a player may choose to do this: not if it includes drawing more cards
    /// than they still can, though an empty library doesn't matter, or begins with giving
    /// up what isn't there. [CR 121.2b, 121.3, 121.3a, 608.2d]
    pub(crate) fn may_choose(&self, effects: &[Effect], s: &Scope) -> bool {
        let there = match effects.first() {
            Some(Effect::Discard { who, count, .. }) => {
                let n = self.count(count, s);
                self.ref_players(who, s).into_iter().all(|p| n <= self.player(p).hand.len())
            }
            Some(Effect::Sacrifice { who, what, count, .. }) => {
                let n = self.count(count, s);
                let fits = |o: &ObjId| self.has_qualities((*o).into(), what, s);
                let has = |p| self.controlled_by(p).filter(|o| fits(o)).count();
                self.ref_players(who, s).into_iter().all(|p| n <= has(p))
            }
            Some(Effect::Choose { who, from, min, .. }) => {
                self.count(min, s) <= self.choosable(who, from, s).len()
            }
            _ => true,
        };
        there
            && effects.iter().all(|e| match e {
                Effect::Draw { who, count, .. } => {
                    let n = self.count(count, s) as u32;
                    self.ref_players(who, s).into_iter().all(|p| n <= self.draws_left(p))
                }
                // [CR 701.63a, 608.2d]
                Effect::PutCounters { on, .. } => {
                    self.refs(on, s).into_iter().any(|e| self.can_have_counters(e))
                }
                // [CR 701.17b]
                Effect::Mill { who, count, .. } => {
                    let n = self.count(count, s);
                    self.ref_players(who, s).into_iter().all(|p| n <= self.player(p).library.len())
                }
                _ => true,
            })
    }

    // ---- Timing ----

    /// What lets a spell be cast as though it had flash. Before the choices are made
    /// (`open`), whatever might. [CR 601.3b, 601.3c, 601.3d]
    fn flash_permissions(&self, s: &Scope, open: bool) -> Vec<(&AsThoughFlash, u64)> {
        let c = self.chars(s.source);
        let own = self.abilities_of(s.source).filter_map(|(o, i, a)| {
            let from = || Scope { you: s.you, ..self.own_scope(o).given(c.ability_id(i)) };
            Some((self.lets_cast(a, from, s, open)?, c.ability_id(i).link))
        });
        let others = self.working(&[Has::AsThoughFlash]);
        let others = others
            .filter_map(|w| Some((self.lets_cast(w.ability, || w.scope(), s, open)?, w.this.link)));
        own.chain(others).collect()
    }
    fn lets_cast<'a>(
        &self,
        a: &'a Ability,
        from: impl FnOnce() -> Scope,
        s: &Scope,
        open: bool,
    ) -> Option<&'a AsThoughFlash> {
        let Ability::AsThoughFlash(f) = a else { return None };
        let scope = self.affects(&f.of, &from(), s, open)?;
        let is_open =
            |c: &Condition| self.is_open_condition(c, s.source) || matches!(c, Condition::Paid(_));
        let holds = |c: &Condition| open && is_open(c) || self.holds(c, &scope);
        f.only_if.iter().flat_map(all_of).all(holds).then_some(f)
    }
    fn permission_is_open(&self, f: &AsThoughFlash, spell: ObjId) -> bool {
        f.of.like().iter().any(|f| self.is_open(f, spell))
            || f.only_if
                .iter()
                .flat_map(all_of)
                .any(|c| self.is_open_condition(c, spell) || matches!(c, Condition::Paid(_)))
    }

    /// When `p` can cast this card now with priority, if at all.
    /// [CR 117.1a, 302.1, 303.1, 306.1, 307.1, 601.3, 702.8a]
    pub(crate) fn casting_time(&self, s: &Scope, sorcery_time: bool) -> Option<Timing> {
        let c = self.chars(s.source);
        if sorcery_time || c.is(CardType::Instant) || c.has(Keyword::Flash) {
            return Some(Timing::Normal);
        }
        let ways = self.flash_permissions(s, true);
        let sure = ways.iter().any(|(f, _)| !self.permission_is_open(f, s.source));
        match sure {
            _ if ways.is_empty() => None,
            true => Some(Timing::AsThoughFlash),
            false => Some(Timing::MaybeAsThoughFlash),
        }
    }
    /// Whether only the card's own ability lets it be cast at this time. [CR 601.3b, 603.7g]
    pub(crate) fn is_own_time(&self, s: &Scope, t: Timing) -> bool {
        t != Timing::Normal
            && self.flash_permissions(s, false).iter().all(|(f, _)| f.of == Affected::This)
    }
    /// What has to be paid for casting it at this time. [CR 601.3c]
    pub(crate) fn cost_of_timing(&self, s: &Scope, t: Timing) -> Vec<Cost> {
        if t == Timing::Normal {
            return vec![];
        }
        // Those that certainly apply come first, and of the others the one that costs least.
        let ways = self.flash_permissions(s, true).into_iter().map(|(f, _)| f);
        let cheapest = ways.min_by_key(|f| (self.permission_is_open(f, s.source), f.cost.len()));
        cheapest.map(|f| f.cost.clone()).unwrap_or_default()
    }

    /// The optional or alternative costs of which one has to be paid to cast it at this time, if nothing else
    /// would do. [CR 702.48a]
    pub(crate) fn costs_for_timing(&self, s: &Scope, t: Timing) -> Option<Vec<crate::card::Slot>> {
        if t != Timing::MaybeAsThoughFlash {
            return None;
        }
        let ways = self.flash_permissions(s, true).into_iter();
        ways.map(|(f, link)| {
            f.only_if.iter().flat_map(all_of).find_map(|c| match c {
                Condition::Paid(name) => Some(paid_as(name, link)),
                _ => None,
            })
        })
        .collect()
    }

    /// "Cast this spell only ..." [CR 601.3, 113.6e]
    fn may_be_cast_now(&self, s: &Scope) -> bool {
        // [CR 205.4e]
        let c = self.chars(s.source);
        let legendary = c.supertypes.contains(crate::types::Supertype::Legendary)
            && (c.is(CardType::Instant) || c.is(CardType::Sorcery));
        let leads = |o: ObjId| {
            let c = self.chars(o);
            c.supertypes.contains(crate::types::Supertype::Legendary)
                && (c.is(CardType::Creature) || c.is(CardType::Planeswalker))
        };
        if legendary && !self.controlled_by(s.you).any(leads) {
            return false;
        }
        self.abilities_of(s.source).all(|(_, _, a)| match a {
            Ability::CastOnlyIf(c) => self.holds(c, s),
            _ => true,
        })
    }
    /// Whether nothing stops a player from beginning to cast this.
    pub(crate) fn may_begin(&self, s: &Scope, cants: &[(Scope, &Cant)]) -> bool {
        self.may_be_cast_now(s) && self.is_one_spell(s.source) && !self.is_forbidden(cants, s, true)
    }
    /// The check once everything but the costs has been announced. [CR 601.2e, 601.6]
    pub(crate) fn is_legal_spell(&self, s: &Scope, t: Timing) -> bool {
        self.may_be_cast_now(s)
            && !self.is_forbidden(&self.cants_for(s.you), s, false)
            && (t != Timing::MaybeAsThoughFlash || !self.flash_permissions(s, false).is_empty())
    }
}
