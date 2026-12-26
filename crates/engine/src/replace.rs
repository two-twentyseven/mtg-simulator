//! Replacement and prevention effects: what changes events before they happen.
//! CR 614, 615, 616. See docs/ARCHITECTURE.md §4.
//!
//! They are looked for when an event would happen, among those that exist then, wherever they
//! come from. [CR 614.1, 614.3, 614.4, 614.17a, 615.1, 615.3, 615.4]

use crate::{
    card::{
        Ability, Cant, Effect, Effects, Except, Filter, Instead, Modify, Next, Ref, Replace, Until,
        Value, Would,
    },
    decision::{Choice, Kind, Reason},
    eval::Scope,
    event::{DestroyedBy, Entry, Event, EventsFrame, Joins, Move, MoveCause, simple_move},
    frame::Frame,
    kinds::Has,
    limits::Working,
    resolve::Run,
    state::*,
    types::{CardType, CounterKind, Counters, Entity, FINALITY, ObjId, PlayerId, SHIELD, STUN},
    view::{AbilityId, Chars},
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock};

/// A replacement or prevention effect that has been applied to an event, which it can't be
/// again. [CR 614.5]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Applied {
    source: ObjId,
    ability: AbilityId,
    /// The player who has it, if it is one that a player has.
    bearer: Option<(PlayerId, u16)>,
}

/// An event that may still change.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Item {
    pub event: Event,
    /// What has been applied to it, or to an event that it is part of.
    pub applied: Vec<Applied>,
    /// Nothing changes it any more, and the events it contains are separate items.
    pub done: bool,
    /// For a loss of life: that player's life total after everything else that happens at the
    /// same time. [CR 120.4d]
    pub life: i32,
}
impl Item {
    pub(crate) fn new(event: Event, applied: Vec<Applied>) -> Item {
        Item { event, applied, done: false, life: 0 }
    }
}

/// What happens directly after some events, because of a replacement or prevention effect.
/// [CR 615.5]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Aftermath {
    does: Effects,
    pub(crate) scope: Scope,
    /// If it is what happens instead of an event, what has been applied to that.
    applied: Vec<Applied>,
}

/// The cards put on top of a library, or at the bottom, at the same time as what is shuffled
/// into it. [CR 701.24g]
pub(crate) const PLACED_ON_TOP: &str = "#top";
pub(crate) const PLACED_AT_BOTTOM: &str = "#bottom";

impl Aftermath {
    /// Where it moves its source, if it does that instead of an event. [CR 400.6]
    pub(crate) fn moves_source(&self) -> Option<Zone> {
        self.does.iter().find_map(|e| match e {
            crate::card::Effect::Move { what: Ref::This, to, .. } => Some(*to),
            _ => None,
        })
    }
    pub(crate) fn shuffles(&self) -> bool {
        self.does.iter().any(|e| matches!(e, crate::card::Effect::Shuffle { .. }))
    }
}

/// A question that has been asked about events. Items are given by position.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Asked {
    /// Which of the effects that can be applied to these is applied next.
    Which(Vec<usize>),
    /// Whether this effect is applied to it.
    Whether(usize, Applied),
    /// How much of these events a shield is used for.
    Share(Vec<usize>, Applied),
}

/// Whether what else has to be known about an event is known.
pub(crate) enum Settled {
    Yes,
    /// It is another event now.
    Changed,
    /// It doesn't happen after all.
    Impossible,
    /// A player has been asked.
    Asked,
}

/// A replacement or prevention effect that exists.
#[derive(Clone)]
struct Shield {
    id: Applied,
    scope: Scope,
    what: Arc<Replace>,
    /// Which rule of which lasting effect it is.
    rule: Option<(u64, usize)>,
}

/// When it is applied among others: first those that change under whose control something
/// enters, then those that make it a copy, and then those that turn it.
/// [CR 616.1b, 616.1c, 616.1d, 616.1e]
fn rank(does: &[Instead]) -> u8 {
    let any = |f: &dyn Fn(&Instead) -> bool| does.iter().any(|i| i.includes(f));
    if any(&|i| matches!(i, Instead::Under(_))) {
        0
    } else if any(&|i| matches!(i, Instead::CopyOf { .. })) {
        1
    } else if any(&|i| matches!(i, Instead::Transformed)) {
        2
    } else {
        3
    }
}
/// Whether a player may have to choose something while it is applied.
fn asks(what: &Replace) -> bool {
    what.may || what.does.iter().any(|i| matches!(i, Instead::First(_)))
}

impl Shield {
    /// The most damage that it can still do something about. [CR 615.7]
    fn left(&self) -> Option<u32> {
        match self.what.next {
            Some(Next::Damage(Value::N(n))) => Some(n.max(0) as u32),
            _ => None,
        }
    }
}

/// The number under which an effect finds how much damage it has prevented.
const PREVENTED: &str = "prevented";

fn effect(would: Would, does: Vec<Instead>) -> Arc<Replace> {
    let (only_if, next) = (None, None);
    Arc::new(Replace {
        would,
        only_if,
        does,
        may: false,
        next,
        anywhere: false,
        zone: Zone::Battlefield,
    })
}
fn itself() -> Vec<Filter> {
    vec![Filter::This]
}

/// "The next time [it] would be destroyed this turn, instead remove all damage marked on it,
/// tap it, and remove it from combat." [CR 701.19a]
pub(crate) static REGENERATE: LazyLock<Arc<Replace>> = LazyLock::new(|| {
    let what = vec![Filter::Among(Ref::Slot(crate::layers::IT.into()))];
    let would = Would::Destroy { what, by_effect: false };
    let next = Some(Next::Time);
    Arc::new(Replace { next, ..(*effect(would, vec![Instead::Regenerate])).clone() })
});

/// What counters of some kinds do, however many there are. [CR 122.1c, 122.1d, 122.1h]
static COUNTERS: LazyLock<Vec<(CounterKind, Arc<Replace>)>> = LazyLock::new(|| {
    let remove = |kind: &CounterKind| -> Effects {
        let (kind, count) = (Some(kind.clone()), Some(Value::N(1)));
        [Effect::RemoveCounters { kind, count, from: Ref::This }].into()
    };
    let destroyed = Would::Destroy { what: itself(), by_effect: true };
    let damaged = Would::Damage { by: vec![], to: itself(), combat: None, whole: true };
    let died = Would::Move {
        what: itself(),
        from: Some(Zone::Battlefield),
        to: Some(Zone::Graveyard),
        resolving: false,
        discard: false,
    };
    let exile = Instead::To { zone: Zone::Exile, reveal: false, bottom: false, shuffle: false };
    vec![
        (SHIELD.clone(), effect(destroyed, vec![Instead::Do(remove(&SHIELD))])),
        (
            SHIELD.clone(),
            effect(damaged, vec![Instead::Prevent(None), Instead::Also(remove(&SHIELD))]),
        ),
        (STUN.clone(), effect(Would::Untap { what: itself() }, vec![Instead::Do(remove(&STUN))])),
        (FINALITY.clone(), effect(died, vec![exile])),
    ]
});

/// What the rules say about cards with an Astrotorium card back. [CR 718.6]
static TO_JUNKYARD: LazyLock<Arc<Replace>> = LazyLock::new(|| {
    let moved =
        Would::Move { what: itself(), from: None, to: None, resolving: false, discard: false };
    let command = Instead::To { zone: Zone::Command, reveal: false, bottom: false, shuffle: false };
    effect(moved, vec![command])
});
/// "If a commander would be put into its owner's hand or library from anywhere, its owner may put
/// it into the command zone instead." [CR 903.9b]
static HOME: LazyLock<Arc<Replace>> =
    LazyLock::new(|| Arc::new(Replace { may: true, ..(**TO_JUNKYARD).clone() }));
const TO_COMMAND: AbilityId = AbilityId::new(0, u16::MAX - 1);
const JUNKYARD: AbilityId = AbilityId::new(0, u16::MAX);

impl Game {
    /// [CR 609.6, 609.7c]
    /// Apply replacement and prevention effects to events, find out what else has to be
    /// known, and take out the events they contain, until nothing is left to do. False if a
    /// player has been asked something. [CR 614.1, 614.6, 616.1]
    pub(crate) fn settle_items(&mut self, f: &mut EventsFrame) -> bool {
        'again: loop {
            if !self.replace_all(f) {
                return false;
            }
            let mut i = 0;
            while i < f.items.len() {
                if !f.items[i].done {
                    match self.settle_host(&mut f.items[i].event) {
                        Settled::Yes => {}
                        Settled::Changed => continue 'again,
                        Settled::Asked => return false,
                        Settled::Impossible => {
                            f.items.remove(i);
                            continue;
                        }
                    }
                }
                i += 1;
            }
            // What an event contains can only be replaced after the event. [CR 616.1g]
            let mut more = false;
            for mut item in std::mem::take(&mut f.items) {
                if item.done {
                    f.items.push(item);
                    continue;
                }
                let (stays, inner) = self.lower(&item.event);
                if let Event::Move(Move { entry: Some(x), .. })
                | Event::CreateToken { entry: Some(x), .. } = &item.event
                {
                    f.after.extend(x.then.clone());
                }
                // [CR 614.10b]
                if let Some(span) = span_of(&item.event) {
                    let all = std::mem::take(&mut self.turn.postponed);
                    let (now, later) = all.into_iter().partition(|(s, _)| *s == span);
                    self.turn.postponed = later;
                    let now: Vec<_> = now;
                    f.after.extend(now.into_iter().map(|(_, a)| a));
                }
                let applied = item.applied.clone();
                if stays {
                    item.done = true;
                    f.items.push(item);
                }
                more |= !inner.is_empty();
                for event in inner {
                    // [CR 702.15e]
                    if let Event::GainLife { lifelink: from @ Some(_), amount: more, .. } = event
                        && let Some(amount) = f.items.iter_mut().find_map(|i| match &mut i.event {
                            Event::GainLife { lifelink, amount, .. }
                                if *lifelink == from && !i.done =>
                            {
                                Some(amount)
                            }
                            _ => None,
                        })
                    {
                        *amount += more;
                        continue;
                    }
                    f.items.push(Item::new(event, applied.clone()));
                }
            }
            if !more {
                return true;
            }
        }
    }

    /// The effects that exist now. [CR 614.4, 615.4, 113.6]
    fn shields(&self) -> Vec<Shield> {
        let one = |w: Working| {
            let Ability::Replace(what) = w.ability else { return None };
            if what.zone != Zone::Battlefield {
                return None;
            }
            Some(Shield {
                id: Applied { source: w.source, ability: w.this, bearer: w.bearer },
                scope: w.scope(),
                what: what.clone(),
                rule: w.lasting.map(|e| (e.timestamp, w.index)),
            })
        };
        let mut out: Vec<Shield> = self.working(&[Has::Replace]).filter_map(one).collect();
        // Abilities on the stack have none.
        let elsewhere = self.players.iter().flat_map(|p| &p.graveyard).chain(&self.stack);
        for &obj in elsewhere {
            if !self.has_kind(obj, Has::Replace) {
                continue;
            }
            let c = self.chars(obj);
            for (i, a) in c.abilities.iter().enumerate() {
                if let Ability::Replace(what) = a
                    && what.zone == self.obj(obj).zone
                {
                    let ability = c.ability_id(i);
                    out.push(Shield {
                        id: Applied { source: obj, ability, bearer: None },
                        scope: self.own_scope(obj).given(ability).of_static(),
                        what: what.clone(),
                        rule: None,
                    });
                }
            }
        }
        out
    }
    fn has_shield(&self, about: impl Fn(&Would) -> bool) -> bool {
        self.working(&[Has::Replace])
            .any(|w| matches!(w.ability, Ability::Replace(r) if about(&r.would)))
    }
    pub(crate) fn may_change_draws(&self) -> bool {
        self.has_shield(|w| matches!(w, Would::DrawCards { .. }))
    }
    /// Whether an effect may apply to somebody's draws, also one that works in a graveyard.
    pub(crate) fn may_replace_draws(&self) -> bool {
        let about =
            |s: &Shield| matches!(s.what.would, Would::Draw { .. } | Would::DrawCards { .. });
        self.shields().iter().any(about)
    }
    pub(crate) fn may_change_finding(&self) -> bool {
        self.has_shield(|w| matches!(w, Would::Find { .. }))
    }
    pub(crate) fn may_change_mana(&self) -> bool {
        self.has_shield(|w| matches!(w, Would::Mana { .. }))
    }
    /// Whether this is what something that has yet to enter the battlefield will be.
    fn is_entering(&self, o: ObjId) -> bool {
        let gone = |o: &Object| o.departed.as_ref().is_some_and(|d| d.became.is_none());
        self.objects.get(o).is_some_and(|o| o.zone == Zone::Battlefield && gone(o))
    }
    /// Those that come with the object that an event is about.
    fn own_shields(&self, e: &Event) -> Vec<Shield> {
        // How something enters is said by what it will be. [CR 113.6h, 614.12]
        let (turned_up, turned, expected);
        let (own, c) = match e {
            Event::TurnFaceUp { obj, .. } => {
                turned_up = self.face_up_chars(self.obj(*obj)); // [CR 708.11]
                (Some(*obj), Some(&**turned_up))
            }
            Event::Transform { obj } => {
                turned = self.chars_transformed(*obj); // [CR 701.27i]
                (Some(*obj), Some(&*turned))
            }
            Event::Move(Move { entry: Some(x), .. })
            | Event::CreateToken { entry: Some(x), .. } => {
                expected = self.chars(x.id);
                (Some(x.id), Some(expected))
            }
            Event::PutCounters { on: Entity::Object(o), .. } if self.is_entering(*o) => {
                expected = self.chars(*o);
                (Some(*o), Some(expected))
            }
            _ => (None, None),
        };
        let mut out = vec![];
        if let (Some(obj), Some(c)) = (own, c) {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::Replace(what) = a else { continue };
                // Not those about others as well. [CR 614.12]
                let (Would::Enter { what: of, .. }
                | Would::TurnFaceUp { what: of }
                | Would::Transform { what: of }
                | Would::PutCounters { on: of, entering: true, .. }) = &what.would
                else {
                    continue;
                };
                // Those that work on the stack are looked for there.
                if of.contains(&Filter::This) && what.zone != Zone::Stack && !c.reads_again(i) {
                    let ability = c.ability_id(i);
                    // [CR 107.3m]
                    let x = self.obj(obj).announced.as_ref().and_then(|a| a.x).unwrap_or(0);
                    let scope = self.own_scope(obj).given(ability).of_static();
                    out.push(Shield {
                        id: Applied { source: obj, ability, bearer: None },
                        scope: Scope { x, ..scope },
                        what: what.clone(),
                        rule: None,
                    });
                }
            }
        }
        let obj = match e {
            Event::Move(m) => m.obj,
            Event::Destroy { obj, .. } | Event::Untap { obj } => *obj,
            Event::Damage { target: Entity::Object(obj), .. } => *obj,
            _ => return out,
        };
        let Some(o) = self.present(obj) else { return out };
        if let (Event::Move(m), ObjKind::Card(c)) = (e, &o.kind)
            && !matches!(m.to, Zone::Battlefield | Zone::Exile | Zone::Command)
            && self.card(*c).def.is_attraction()
        {
            out.push(Shield {
                id: Applied { source: obj, ability: JUNKYARD, bearer: None },
                scope: self.own_scope(obj),
                what: TO_JUNKYARD.clone(),
                rule: None,
            });
        }
        if let Event::Move(m) = e
            && matches!(m.to, Zone::Hand | Zone::Library)
            && (m.to != o.zone && m.leaders_to.is_none())
            && self.is_commander(obj)
        {
            out.push(Shield {
                id: Applied { source: obj, ability: TO_COMMAND, bearer: None },
                scope: Scope { you: o.owner, ..self.own_scope(obj) },
                what: HOME.clone(),
                rule: None,
            });
        }
        // What a spell says about how it enters, whatever the permanent will be. [CR 608.3g]
        if let Event::Move(Move { entry: Some(x), .. }) = e
            && o.zone == Zone::Stack
        {
            let c = self.chars(obj);
            for (i, a) in c.abilities.iter().enumerate() {
                if let Ability::Replace(what) = a
                    && what.zone == Zone::Stack
                    && matches!(what.would, Would::Enter { .. })
                {
                    let ability = c.ability_id(i);
                    out.push(Shield {
                        id: Applied { source: obj, ability, bearer: None },
                        scope: self.own_scope(x.id).given(ability).of_static(),
                        what: what.clone(),
                        rule: None,
                    });
                }
            }
        }
        let on_battlefield = o.zone == Zone::Battlefield;
        if on_battlefield {
            for (n, (kind, what)) in COUNTERS.iter().enumerate() {
                if o.counters.contains_key(kind) {
                    let ability = AbilityId::new(0, AbilityId::COUNTERS + n as u16);
                    out.push(Shield {
                        id: Applied { source: obj, ability, bearer: None },
                        scope: self.own_scope(obj),
                        what: what.clone(),
                        rule: None,
                    });
                }
            }
            return out; // The rest work anyway.
        }
        let c = self.chars(obj);
        for (i, a) in c.abilities.iter().enumerate() {
            if let Ability::Replace(what) = a
                && (what.anywhere || what.zone == Zone::Hand && o.zone == Zone::Hand)
            {
                let ability = c.ability_id(i);
                out.push(Shield {
                    id: Applied { source: obj, ability, bearer: None },
                    scope: self.own_scope(obj).given(ability).of_static(),
                    what: what.clone(),
                    rule: None,
                });
            }
        }
        out
    }

    /// Whose choice it is what is applied to an event: the player it affects, or the
    /// controller, or else owner, of the object. [CR 616.1]
    fn affected(&self, e: &Event) -> PlayerId {
        let of = |o: ObjId| {
            let o = self.obj(o);
            o.controller.unwrap_or(o.owner)
        };
        match e {
            Event::Draw { player }
            | Event::DrawCards { player, .. }
            | Event::Mill { player, .. }
            | Event::FlipCoin { player, .. }
            | Event::RollDice { player, .. }
            | Event::Search { player, .. }
            | Event::Find { player, .. }
            | Event::AddMana { player, .. }
            | Event::TurnBegins { player, .. }
            | Event::GainLife { player, .. }
            | Event::LoseLife { player, .. }
            | Event::LoseGame { player, .. }
            | Event::Do { player, .. }
            | Event::CreateTokens { by: player, .. } => *player,
            Event::Damage { target: on, .. } | Event::PutCounters { on, .. } => match on {
                Entity::Player(p) => *p,
                Entity::Object(o) => of(*o),
            },
            // Who would control it.
            Event::Move(m) if m.to == Zone::Battlefield => {
                m.controller.unwrap_or_else(|| of(m.obj))
            }
            Event::CreateToken { by, entry, .. } => {
                entry.as_ref().and_then(|x| x.under).unwrap_or(*by)
            }
            Event::Move(m) => of(m.obj),
            Event::Destroy { obj, .. }
            | Event::Untap { obj }
            | Event::TurnFaceUp { obj, .. }
            | Event::Transform { obj } => of(*obj),
            _ => self.turn.active,
        }
    }

    /// What this effect would be applied to in an event, if it is about it at all. The source of
    /// damage has to fit now, whatever it was when it was chosen.
    /// [CR 614.2, 614.7, 614.7a, 609.7, 609.7b, 615.2, 615.9, 119.10, 614.11, 121.6, 121.6a]
    fn would(&self, w: &Would, e: &Event, s: &Scope) -> Option<Cause> {
        let is = |o: ObjId, what: &[Filter]| self.has_qualities(o.into(), what, s);
        let on = |e: Entity, what: &[Filter]| what.is_empty() || self.has_qualities(e, what, s);
        let object = |o: ObjId| Cause { objects: vec![o], ..Cause::default() };
        let theirs = |who: &Ref, p: PlayerId, amount: u32| {
            let amount = amount as i32;
            let cause = Cause { player: Some(p), amount, ..Cause::default() };
            self.ref_players(who, s).contains(&p).then_some(cause)
        };
        match (w, e) {
            (Would::Move { what, from, to, resolving, discard }, Event::Move(m)) => {
                let now = self.present(m.obj)?.zone;
                let fits = from.is_none_or(|z| z == now)
                    && to.is_none_or(|z| z == m.to)
                    && (!resolving || m.cause == MoveCause::Done)
                    && (!discard || m.cause == MoveCause::Discard);
                let is = |o| is(o, what) || m.cards_to.is_none() && self.cards_of_token(o, what, s);
                (fits && now != m.to && is(m.obj)).then(|| object(m.obj))
            }
            (Would::Destroy { what, by_effect }, Event::Destroy { obj, by }) => {
                let fits = !by_effect || *by != DestroyedBy::Damage;
                (fits && is(*obj, what)).then(|| object(*obj))
            }
            (
                Would::Damage { by, to, combat, .. },
                Event::Damage { source, target, amount, combat: now },
            ) => {
                let fits = *amount > 0 && combat.is_none_or(|c| c == *now);
                // Without a word about either, both have to be within range. [CR 801.13b]
                let near = |e| self.reaches(s.you, s.source, e);
                let any = by.is_empty() && to.is_empty();
                let fits = fits && (!any || near((*source).into()) && near(*target));
                (fits && on((*source).into(), by) && on(*target, to)).then(|| Cause {
                    player: target.player(),
                    other: Some(*target),
                    amount: *amount as i32,
                    ..object(*source)
                })
            }
            (Would::Draw { who, but_first }, Event::Draw { player }) => {
                let first = self.turn.step == Step::Draw
                    && self.is_active(*player)
                    && self.player(*player).drawn_in_step == 0;
                if *but_first && first { None } else { theirs(who, *player, 1) }
            }
            (Would::DrawCards { who, at_least }, Event::DrawCards { player, count })
                if count >= at_least =>
            {
                theirs(who, *player, *count)
            }
            (
                Would::Mana { from, who, at_least },
                Event::AddMana { player, mana, tapped: Some(obj) },
            ) => {
                let count = mana.len() as u32;
                let cause = theirs(who, *player, count)?;
                (count >= *at_least && is(*obj, from))
                    .then(|| Cause { objects: vec![*obj], ..cause })
            }
            // Also if it is that of the player's team. [CR 805.8]
            (Would::Turn { who }, Event::TurnBegins { player, .. }) => {
                self.side(*player).into_iter().find_map(|p| theirs(who, p, 1))
            }
            (Would::Phase { phase, whose }, Event::PhaseBegins { kind, .. }) if phase == kind => {
                self.active_players().into_iter().find_map(|p| theirs(whose, p, 1))
            }
            (Would::Step { step, whose }, Event::StepBegins { step: now, .. }) if step == now => {
                self.active_players().into_iter().find_map(|p| theirs(whose, p, 1))
            }
            (Would::GainLife { who }, Event::GainLife { player, amount, .. }) if *amount > 0 => {
                theirs(who, *player, *amount)
            }
            (Would::Mill { who }, Event::Mill { player, count }) if *count > 0 => {
                theirs(who, *player, *count)
            }
            (Would::FlipCoin { who, first }, Event::FlipCoin { player, .. })
                if !(*first && self.player(*player).flipped) =>
            {
                theirs(who, *player, 1)
            }
            (Would::RollDice { who }, Event::RollDice { player, count, .. }) => {
                theirs(who, *player, *count)
            }
            (Would::Find { who }, Event::Find { player, card }) => {
                theirs(who, *player, 1).map(|c| Cause { objects: vec![*card], ..c })
            }
            (Would::Search { who }, Event::Search { player, zones, .. })
                if zones.contains(&Zone::Library) =>
            {
                theirs(who, *player, 1)
            }
            // [CR 701.22b, 701.25b, 701.25c, 701.50e]
            (
                Would::Act { act, who, what },
                Event::Do { act: now, player, what: it, amount, .. },
            ) if act == now && *amount > 0 => {
                let cause = theirs(who, *player, *amount)?;
                let fits = what.is_empty() || it.iter().any(|e| on(*e, what));
                let objects = it.iter().filter_map(|e| e.object()).collect();
                fits.then_some(Cause { objects, ..cause })
            }
            (
                Would::LoseLife { who, from_damage, radiation: only },
                Event::LoseLife { player, amount, damage, radiation, .. },
            ) if *amount > 0 && (*damage || !from_damage) && (*radiation || !only) => {
                theirs(who, *player, *amount)
            }
            // For whatever reasons they would lose now. [CR 704.7]
            (Would::LoseGame { who }, Event::LoseGame { player, .. }) => theirs(who, *player, 1),
            // [CR 119.4]
            (Would::PayLife { who }, Event::LoseLife { player, amount, paid: true, .. })
                if *amount > 0 =>
            {
                theirs(who, *player, *amount)
            }
            (
                Would::PutCounters { on: what, kind, by_effect, entering },
                Event::PutCounters { on: target, kind: k, count, effect, .. },
            ) => {
                let fits = *count > 0
                    && (*effect || !by_effect)
                    && (!entering || target.object().is_some_and(|o| self.is_entering(o)))
                    && kind.as_ref().is_none_or(|kind| kind == k);
                (fits && self.has_qualities(*target, what, s)).then(|| Cause {
                    objects: target.object().into_iter().collect(),
                    player: target.player(),
                    amount: *count as i32,
                    ..Cause::default()
                })
            }
            // [CR 701.7b]
            (Would::CreateTokens { who, types }, Event::CreateTokens { by, count, token, .. })
                if *count > 0 && types.iter().all(|t| token.is(*t)) =>
            {
                theirs(who, *by, *count)
            }
            (Would::Untap { what }, Event::Untap { obj })
            | (Would::TurnFaceUp { what }, Event::TurnFaceUp { obj, .. })
            | (Would::Transform { what }, Event::Transform { obj }) => {
                is(*obj, what).then(|| object(*obj))
            }
            (Would::Enter { what, from, cast }, e) if self.enters(e) => {
                let (x, zone) = match e {
                    Event::Move(m) => (m.entry.as_ref()?, Some(self.obj(m.obj).zone)),
                    Event::CreateToken { entry, .. } => (entry.as_ref()?, None),
                    _ => return None,
                };
                // Copies of spells aren't cast. [CR 707.10]
                let was_cast =
                    zone == Some(Zone::Stack) && matches!(self.obj(x.id).kind, ObjKind::Card(_));
                let fits = (from.is_empty() || zone.is_some_and(|z| from.contains(&z)))
                    && cast.is_none_or(|c| c == was_cast);
                (fits && is(x.id, what)).then(|| object(x.id))
            }
            _ => None,
        }
    }

    /// The effects that can be applied to this now, with what they are about filled in.
    fn applicable(&self, item: &Item, all: &[Shield]) -> Vec<Shield> {
        if item.done {
            return vec![];
        }
        let own = self.own_shields(&item.event);
        let fits = |s: &Shield| {
            // One of them can be applied again. [CR 614.5, 718.6]
            let done = item.applied.contains(&s.id) && s.id.ability != JUNKYARD;
            if done || s.left() == Some(0) {
                return None;
            }
            let cause = self.would(&s.what.would, &item.event, &s.scope)?;
            let cause = Cause { life: item.life, ..cause };
            let scope = Scope { cause, ..s.scope.clone() };
            if s.what.only_if.as_ref().is_some_and(|c| !self.holds(c, &scope)) {
                return None;
            }
            // [CR 701.19c]
            if s.what.does.contains(&Instead::Regenerate) && !self.can_regenerate(&item.event) {
                return None;
            }
            Some(Shield { scope, ..s.clone() })
        };
        let mut can: Vec<_> = own.iter().chain(all).filter_map(fits).collect();
        // [CR 616.1b, 616.1c, 616.1e]
        let first = can.iter().map(|s| rank(&s.what.does)).min();
        can.retain(|s| Some(rank(&s.what.does)) == first);
        can
    }
    /// Work out what the things that enter would be, those that can be special in some way.
    /// Whatever can't enter stays where it is, or is put into the graveyard if it was a
    /// spell. [CR 614.12, 614.17c, 614.17d, 608.3e, 111.5, 701.40f, 701.58f]
    fn prepare(&mut self, f: &mut EventsFrame) {
        let any = self.all_working().any(|w| about_entering(w.ability));
        let mut i = 0;
        while i < f.items.len() {
            let Item { event, done, .. } = &f.items[i];
            if !done && self.enters(event) && (any || self.enters_specially(event)) {
                let mut event = event.clone();
                self.expect(&mut event);
                f.items[i].event = event;
            }
            let Item { event, done, .. } = &mut f.items[i];
            if !*done && self.cant_happen(event) {
                match event {
                    Event::Move(m)
                        if m.to == Zone::Battlefield && self.obj(m.obj).zone == Zone::Stack =>
                    {
                        *event = simple_move(m.obj, Zone::Graveyard, MoveCause::Done);
                    }
                    _ => {
                        f.items.remove(i);
                        continue;
                    }
                }
            }
            // Everybody sees what somebody chooses for it.
            if let Event::Move(Move { obj, entry: Some(_), face_down: None, .. }) = event {
                self.show(&[*obj], PlayerSet::ALL);
            }
            i += 1;
        }
    }
    /// Whether there is something about how this one enters. Loyalty and defense are counters
    /// it enters with, and a Saga has a lore counter.
    fn enters_specially(&self, e: &Event) -> bool {
        let special = |c: &Chars| {
            c.is(CardType::Planeswalker)
                || c.is(CardType::Battle)
                || c.is_a("Saga")
                || c.abilities.iter().any(about_entering)
        };
        match e {
            Event::Move(m) if !m.counters.is_empty() => true,
            Event::CreateToken { counters, .. } if !counters.is_empty() => true,
            Event::Move(m) if m.face_down.is_some() => false,
            // Only what the two are together. [CR 713.5c, 713.6]
            Event::Move(Move { obj, melds: Some(with), .. }) => {
                self.melded(*obj, *with).is_some_and(|m| special(&m.chars))
            }
            Event::Move(m) if m.side > 0 => self.back(m.obj).is_some_and(|c| special(c)),
            // Whatever it has lost where it is now.
            Event::Move(m) => {
                special(self.face_up_chars(self.obj(m.obj))) || special(self.chars(m.obj))
            }
            Event::CreateToken { token, .. } => special(token),
            _ => false,
        }
    }
    fn can_regenerate(&self, e: &Event) -> bool {
        let Event::Destroy { obj, by } = e else { return false };
        let forbids = |(s, c): (Scope, &Cant)| {
            matches!(c, Cant::BeRegenerated(what)
                if self.has_qualities((*obj).into(), what, &s))
        };
        *by != DestroyedBy::ForGood && !self.cants().into_iter().any(forbids)
    }
    /// [CR 615.12]
    fn unpreventable(&self, source: ObjId, combat: bool) -> bool {
        self.cants().into_iter().any(|(s, c)| {
            matches!(c, Cant::PreventDamage { by, combat: when }
                if when.is_none_or(|w| w == combat)
                    && (by.is_empty() || self.has_qualities(source.into(), by, &s)))
        })
    }

    /// Apply what can be applied, one effect at a time, until there is nothing more. False if
    /// a player has been asked something. [CR 616.1, 616.1e, 616.1f, 616.2]
    fn replace_all(&mut self, f: &mut EventsFrame) -> bool {
        loop {
            let mut asked = f.asked.take();
            // Nobody has answered: ask the same again.
            if self.answer.is_none() {
                match asked.take() {
                    Some(Asked::Whether(i, id)) => {
                        let by = self.shield(&f.items[i], &id);
                        self.ask_whether(f, i, &by);
                        return false;
                    }
                    Some(Asked::Share(from, id)) => {
                        let by = self.shield(&f.items[from[0]], &id);
                        self.ask_shares(f, from, &by);
                        return false;
                    }
                    Some(Asked::Which(_)) | None => {}
                }
            }
            f.during = None;
            if asked.is_none() {
                self.prepare(f); // [CR 614.17c]
                self.foresee_life(f);
            }
            let all = self.shields();
            let mut own = f.items.iter().filter(|i| !i.done);
            if all.is_empty() && own.all(|i| self.own_shields(&i.event).is_empty()) {
                return true; // As nearly always.
            }
            let (i, by) = match asked {
                Some(Asked::Whether(i, id)) => {
                    if !self.take_yes().expect("it was asked") {
                        f.items[i].applied.push(id);
                        continue;
                    }
                    let by = self.shield(&f.items[i], &id);
                    let shares = self.taken_together(f, i, &by);
                    self.apply_shield(f, shares, &by);
                    if !f.first.is_empty() {
                        return false;
                    }
                    continue;
                }
                Some(Asked::Share(from, id)) => {
                    let by = self.shield(&f.items[from[0]], &id);
                    let shares = self.take_division().expect("it was asked");
                    self.apply_shield(f, from.into_iter().zip(shares).collect(), &by);
                    continue;
                }
                Some(Asked::Which(of)) => {
                    let n = self.take_choice().expect("it was asked");
                    let can = of.into_iter().flat_map(|i| {
                        let can = self.applicable(&f.items[i], &all).into_iter();
                        can.map(move |s| (i, s))
                    });
                    can.collect::<Vec<_>>().swap_remove(n)
                }
                None => {
                    // Players choose in APNAP order. [CR 101.4, 616.1]
                    let mut order: Vec<_> = (0..f.items.len()).collect();
                    order.retain(|i| !f.items[*i].done);
                    order.sort_by_key(|i| self.seat(self.affected(&f.items[*i].event)));
                    let whose = |i: &usize| self.affected(&f.items[*i].event);
                    let can = order.iter().map(|i| (*i, self.applicable(&f.items[*i], &all)));
                    let mut can = can.filter(|(_, can)| !can.is_empty()).peekable();
                    let Some((i, _)) = can.peek() else { return true };
                    let player = whose(i);
                    let mut can: Vec<_> = can.take_while(|(i, _)| whose(i) == player).collect();
                    // If they have to choose something for several, they also choose where to
                    // begin. Otherwise that doesn't matter. [CR 101.4c, 101.4d]
                    let simple =
                        |(_, can): &(usize, Vec<Shield>)| !can.iter().any(|s| asks(&s.what));
                    let first = can.iter().position(simple);
                    if let Some(n) = first.or((can.len() == 1).then_some(0)) {
                        can = vec![can.swap_remove(n)];
                    }
                    let several = can.len() > 1;
                    let of = can.iter().map(|(i, _)| *i).collect();
                    let mut can: Vec<_> = can
                        .into_iter()
                        .flat_map(|(i, v)| v.into_iter().map(move |s| (i, s)))
                        .collect();
                    if can.len() > 1 {
                        let on = |s: &Shield| s.scope.cause.objects.first().copied();
                        let option = |(nth, (_, s)): (usize, &(usize, Shield))| Choice::Replace {
                            source: s.id.source,
                            nth,
                            on: on(s).filter(|_| several),
                        };
                        let options = can.iter().enumerate().map(option).collect();
                        let kind = Kind::Choose { options, reverses: None };
                        f.asked = Some(Asked::Which(of));
                        self.ask(player, Reason::Replacement, kind);
                        return false;
                    }
                    can.remove(0)
                }
            };
            if by.what.may {
                self.ask_whether(f, i, &by);
                return false;
            }
            let shares = self.taken_together(f, i, &by);
            let total = shares.iter().map(|(i, _)| amount_of(&f.items[*i].event)).sum();
            // If it can't take all of that, the player chooses. [CR 615.7]
            if by.left().is_some_and(|n| n < total) && shares.len() > 1 {
                self.ask_shares(f, shares.into_iter().map(|(i, _)| i).collect(), &by);
                return false;
            }
            self.apply_shield(f, shares, &by);
            if !f.first.is_empty() {
                return false;
            }
        }
    }
    /// [CR 120.4b, 120.4d]
    fn foresee_life(&self, f: &mut EventsFrame) {
        let change = |x: &Item| match x.event {
            Event::GainLife { player, amount, .. } => Some((player, amount as i32)),
            Event::LoseLife { player, amount, .. } => Some((player, -(amount as i32))),
            // Of damage, the loss of life is a separate event by now.
            _ => None,
        };
        if !f.items.iter().any(|x| matches!(x.event, Event::LoseLife { .. }) && !x.done) {
            return;
        }
        let all: Vec<_> = f.items.iter().map(change).collect();
        for (i, x) in f.items.iter_mut().enumerate() {
            let Event::LoseLife { player, .. } = x.event else { continue };
            let others = all.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, c)| *c);
            let same = self.sharers(player);
            let sum: i32 = others.filter(|c| same.contains(&c.0)).map(|c| c.1).sum();
            x.life = self.player(player).life + sum;
        }
    }
    /// What an effect adds to the damage event itself: life for the damage it has prevented.
    /// [CR 120.4b, 120.4d#2]
    fn added_life(&self, e: &Effect, s: &Scope) -> Option<Vec<Event>> {
        match e {
            Effect::GainLife { who, amount } => {
                let one = |player| {
                    let amount = self.value(amount, s, Some(Entity::Player(player))).max(0) as u32;
                    Event::GainLife { player, amount, lifelink: None }
                };
                let all = self.ref_players(who, s).into_iter().map(one);
                Some(all.filter(|e| amount_of(e) > 0).collect())
            }
            Effect::If { cond, then, .. } if self.holds(cond, s) => {
                let all: Option<Vec<_>> = then.iter().map(|e| self.added_life(e, s)).collect();
                Some(all?.concat())
            }
            _ => None,
        }
    }

    /// The effect that a question about this event is about.
    fn shield(&self, item: &Item, id: &Applied) -> Shield {
        let mut can = self.applicable(item, &self.shields()).into_iter();
        can.find(|s| s.id == *id).expect("nothing has changed since it was asked")
    }
    fn ask_whether(&mut self, f: &mut EventsFrame, i: usize, by: &Shield) {
        f.asked = Some(Asked::Whether(i, by.id.clone()));
        self.ask_about(by.scope.you, Reason::May, Kind::YesNo, Some(by.id.source));
    }
    fn ask_shares(&mut self, f: &mut EventsFrame, from: Vec<usize>, by: &Shield) {
        let of = |i: &usize| match f.items[*i].event {
            Event::Damage { source, target, amount, .. } => (source.into(), target, amount),
            _ => unreachable!("only damage has such shields"),
        };
        let all: Vec<(Entity, Entity, u32)> = from.iter().map(of).collect();
        let one_source = all.iter().all(|e| e.0 == all[0].0);
        let among = all.iter().map(|e| if one_source { e.1 } else { e.0 }).collect();
        let most = all.iter().map(|e| e.2).collect();
        let total = by.left().expect("it is a shield for some amount");
        let player = self.affected(&f.items[from[0]].event);
        f.asked = Some(Asked::Share(from, by.id.clone()));
        let kind = Kind::Divide { total, among, min_each: 0, ranks: vec![], most };
        self.ask_about(player, Reason::WhichDamage, kind, Some(by.id.source));
    }
    /// The events that an effect applies to at the same time as to this one, each with the
    /// most damage it can do something about. All the damage dealt at the same time is dealt
    /// "the next time". [CR 615.7, 615.8]
    fn taken_together(&self, f: &EventsFrame, i: usize, by: &Shield) -> Vec<(usize, u32)> {
        let Event::Damage { target: to, .. } = f.items[i].event else {
            return vec![(i, u32::MAX)];
        };
        // [CR 122.1c]
        let whole = matches!(by.what.would, Would::Damage { whole: true, .. });
        let next = by.what.next.is_some();
        if !next && !whole {
            return vec![(i, u32::MAX)];
        }
        let own = std::slice::from_ref(by);
        let all = f.items.iter().enumerate();
        let all = all.filter(|(_, x)| {
            matches!(x.event, Event::Damage { target, .. } if next || target == to)
                && self.applicable(x, own).iter().any(|s| s.id == by.id)
        });
        all.map(|(i, _)| (i, u32::MAX)).collect()
    }
    fn seat(&self, p: PlayerId) -> usize {
        self.apnap().position(|q| q == p).unwrap_or(usize::MAX)
    }
    /// Change events by an effect: of each of these, up to this much.
    fn apply_shield(&mut self, f: &mut EventsFrame, shares: Vec<(usize, u32)>, by: &Shield) {
        let begun = f.after.len();
        let mut used = 0;
        // What is before an item stays where it is.
        for (i, most) in shares.into_iter().rev().filter(|(_, n)| *n > 0) {
            let own = self.applicable(&f.items[i], std::slice::from_ref(by));
            let by = own.into_iter().find(|s| s.id == by.id).unwrap_or_else(|| by.clone());
            used += self.apply_to(f, i, &by, most);
        }
        // What else it does is about the whole of it.
        for a in f.after.split_off(begun) {
            match f.after[begun..].iter_mut().find(|b| b.does == a.does) {
                Some(b) => {
                    b.scope.cause.amount += a.scope.cause.amount;
                    let n = a.scope.numbers.get(PREVENTED).copied().unwrap_or(0);
                    *b.scope.numbers.entry(PREVENTED.into()).or_default() += n;
                }
                None => f.after.push(a),
            }
        }
        // Life for the damage that was prevented is a part of the same event.
        for a in f.after.split_off(begun) {
            let life = a.does.iter().map(|e| self.added_life(e, &a.scope));
            match life.collect::<Option<Vec<_>>>() {
                Some(life) if a.scope.numbers.contains_key(PREVENTED) => {
                    let new = |e| Item::new(e, vec![by.id.clone()]);
                    f.items.extend(life.concat().into_iter().map(new));
                }
                _ => f.after.push(a),
            }
        }
        // At once, since other events may need it as well.
        if let (Some((at, rule)), true, true) = (by.rule, by.what.next.is_some(), used > 0) {
            self.commit(vec![Event::UseShield { at, rule, amount: used }]);
        }
    }
    /// How much damage the effect has done something about; 1 if it isn't about damage.
    /// [CR 614.6, 614.9, 615.6]
    fn apply_to(&mut self, f: &mut EventsFrame, i: usize, by: &Shield, most: u32) -> u32 {
        let mut item = f.items.remove(i);
        // This one can be applied again if something changes where it goes. [CR 903.9b]
        if !item.applied.contains(&by.id) && by.id.ability != TO_COMMAND {
            item.applied.push(by.id.clone());
        }
        let applied = item.applied.clone();
        let left = by.left().unwrap_or(u32::MAX).min(most);
        let Shield { mut scope, what, .. } = by.clone();
        let amount = scope.cause.amount.max(0) as u32;
        let (mut stays, mut used) = (true, 0);
        let mut more: Vec<Item> = vec![];
        let open = |event| Item::new(event, applied.clone());
        for d in &what.does {
            match d {
                // [CR 614.1a, 614.6]
                Instead::Do(does) => {
                    (stays, used) = (false, 1);
                    if let (Some(span), false) = (span_of(&item.event), does.is_empty()) {
                        let (does, scope) = (does.clone(), scope.clone());
                        let first = Aftermath { does, scope, applied: vec![] };
                        self.turn.postponed.push((span, first));
                    } else if !does.is_empty() {
                        let (does, scope) = (does.clone(), scope.clone());
                        f.after.push(Aftermath { does, scope, applied: applied.clone() });
                    }
                }
                // [CR 615.5]
                Instead::Also(does) => {
                    let (does, scope) = (does.clone(), scope.clone());
                    f.after.push(Aftermath { does, scope, applied: vec![] });
                }
                // Twice that much, for example. [CR 701.10g]
                Instead::Amount(v) => {
                    used = 1;
                    let n = self.count(v, &scope) as u32;
                    set_amount(&mut item.event, n);
                    // Losing no life is no event.
                    stays &= n > 0 || !matches!(item.event, Event::LoseLife { .. });
                }
                // [CR 615.1a, 615.6, 615.10, 615.12, 615.12a]
                Instead::Prevent(most) => {
                    let Event::Damage { source, target, amount, combat } = &mut item.event else {
                        continue;
                    };
                    let most = most.as_ref().map_or(*amount, |v| self.count(v, &scope) as u32);
                    let mut n = most.min(*amount).min(left);
                    if self.unpreventable(*source, *combat) {
                        n = 0;
                    }
                    *amount -= n;
                    used = n;
                    scope.numbers.insert(PREVENTED.into(), n as i32);
                    if n > 0 {
                        let (source, target) = (*source, *target);
                        let event =
                            Event::Prevented { source, target, amount: n, by: by.id.clone() };
                        more.push(Item { done: true, ..open(event) });
                    }
                }
                // [CR 614.9]
                Instead::Redirect(to) => {
                    let to = self.refs(to, &scope).first().copied();
                    let to = to.filter(|e| self.can_be_dealt_damage(*e));
                    let (Some(to), Event::Damage { source, target, combat, .. }) =
                        (to, &mut item.event)
                    else {
                        continue;
                    };
                    used = amount.min(left);
                    if used == amount {
                        *target = to;
                    } else {
                        let (source, combat) = (*source, *combat);
                        let event = Event::Damage { source, target: to, amount: used, combat };
                        more.push(open(event));
                        set_amount(&mut item.event, amount - used);
                    }
                }
                Instead::To { zone, reveal, bottom, shuffle } => {
                    let Event::Move(m) = &mut item.event else { continue };
                    used = 1;
                    // The other cards go where they would have gone. [CR 903.9c]
                    if by.id.ability == TO_COMMAND
                        && self.parts(self.obj(m.obj)).iter().any(|p| !self.leads(&p.kind))
                        && matches!(self.obj(m.obj).kind, ObjKind::Merged(_))
                    {
                        m.leaders_to = Some(*zone);
                        continue;
                    }
                    // [CR 731.3e]
                    if let Would::Move { what: moving, .. } = &what.would
                        && self.cards_of_token(m.obj, moving, &scope)
                    {
                        m.cards_to = Some(*zone);
                        continue;
                    }
                    *m = Move {
                        by: m.by,
                        shown: m.shown || *reveal,
                        bottom: *bottom,
                        // Nobody knows where it is once the library has been shuffled.
                        random: *shuffle,
                        ..Move::new(m.obj, *zone, m.cause)
                    };
                    if *shuffle {
                        // The card is another object after that, so not at the same time.
                        let who = Ref::Owner(Box::new(Ref::Triggering));
                        let does = [crate::card::Effect::Shuffle { who, except: None }].into();
                        f.after.push(Aftermath { does, scope: scope.clone(), applied: vec![] });
                    }
                }
                // [CR 614.8, 701.19, 701.19a, 701.19b]
                Instead::Regenerate => {
                    let Event::Destroy { obj, .. } = item.event else { continue };
                    (stays, used) = (false, 1);
                    more.push(open(Event::HealDamage { obj }));
                    if !self.obj(obj).tapped {
                        more.push(open(Event::Tap { obj }));
                    }
                    more.push(open(Event::RemoveFromCombat { obj }));
                    more.push(open(Event::Regenerated { obj }));
                }
                // They are done one after another, so what is paid for one is gone for the next.
                // [CR 603.6d, 607.2g, 614.12a, 614.12b, 614.13]
                Instead::First(does) => {
                    used = 1;
                    f.during = Some(i);
                    let (does, scope) = (does.clone(), scope.clone());
                    f.first.push(Aftermath { does, scope, applied: vec![] });
                }
                // [CR 508.4, 508.4e]
                Instead::Joins(how) => {
                    used = 1;
                    let how = self.joins(Some(how), &scope);
                    if let Event::Move(Move { joins, .. }) | Event::CreateToken { joins, .. } =
                        &mut item.event
                    {
                        // What one of them says about whom it attacks applies whatever the order.
                        *joins = match joins {
                            None | Some(Joins::Attack(None)) => how.or(*joins),
                            _ => *joins,
                        };
                    }
                }
                Instead::Tokens(new) => {
                    used = 1;
                    let new = new.chars(&|v| self.value(v, &scope, None));
                    if let Event::CreateTokens { token, .. } = &mut item.event {
                        *token = Arc::new(new);
                    }
                }
                Instead::TwoCoins => {
                    used = 1;
                    if let Event::FlipCoin { coins, .. } = &mut item.event {
                        *coins *= 2;
                    }
                }
                Instead::Heads => {
                    used = 1;
                    if let Event::FlipCoin { heads, .. } = &mut item.event {
                        *heads = true;
                    }
                }
                Instead::ExtraDie => {
                    used = 1;
                    if let Event::RollDice { count, ignored, .. } = &mut item.event {
                        (*count, *ignored) = (*count + 1, *ignored + 1);
                    }
                }
                Instead::TopOnly(n) => {
                    used = 1;
                    if let Event::Search { top, .. } = &mut item.event {
                        *top = Some(top.map_or(*n, |t| t.min(*n)));
                    }
                }
                // Whatever comes with the mana comes with all of it. [CR 106.6a]
                Instead::ManaTimes(n) => {
                    used = 1;
                    if let Event::AddMana { mana, .. } = &mut item.event {
                        let all = std::mem::take(mana).into_iter();
                        *mana = all.flat_map(|m| std::iter::repeat_n(m, *n as usize)).collect();
                    }
                }
                Instead::ManaOf { of, count } => {
                    used = 1;
                    let kind = self.palette(of, &scope).first().copied();
                    let count = count.as_ref().map(|v| self.count(v, &scope));
                    if let Event::AddMana { mana, .. } = &mut item.event {
                        if let (Some(n), Some(first)) = (count, mana.first().cloned()) {
                            *mana = vec![first; n];
                        }
                        match kind {
                            Some(kind) => mana.iter_mut().for_each(|m| m.kind = kind),
                            // [CR 106.5]
                            None => mana.clear(),
                        }
                    }
                }
                // Only what is represented by such a card. If the other face can't be a permanent,
                // a spell is put into the graveyard. [CR 702.145b, 701.27j, 701.28h, 712.11b]
                Instead::Transformed => {
                    used = 1;
                    let Event::Move(m) = &mut item.event else { continue };
                    let is_card = matches!(self.obj(m.obj).kind, ObjKind::Card(_));
                    let sides = self.sides(m.obj);
                    // Modal ones are double-faced as well.
                    let two = sides.filter(|s| is_card && s.layout.is_double_faced());
                    let Some(back) = two else { continue };
                    if back.each[0].types.is_permanent() {
                        m.side = 1;
                        self.expect(&mut item.event);
                    } else if self.obj(m.obj).zone == Zone::Stack {
                        item.event = simple_move(m.obj, Zone::Graveyard, MoveCause::Done);
                    } else {
                        stays = false;
                    }
                }
                Instead::Prepared => {
                    used = 1;
                    if let Some(x) = entry_of(&mut item.event) {
                        x.prepared = true;
                    }
                }
                Instead::Tapped => {
                    used = 1;
                    if let Event::Move(Move { tapped, .. }) | Event::CreateToken { tapped, .. } =
                        &mut item.event
                    {
                        *tapped = true;
                    }
                }
                Instead::Counters { kind, count } => {
                    used = 1;
                    let n = self.count(count, &scope) as u32;
                    if let Event::TurnFaceUp { obj, .. } | Event::Transform { obj } = item.event {
                        let (on, kind, by) = (obj.into(), kind.clone(), scope.you);
                        let event =
                            Event::PutCounters { on, kind, count: n, by, effect: true, had: 0 };
                        more.push(open(event));
                    } else if let Some(x) = entry_of(&mut item.event) {
                        *x.counters.entry(kind.clone()).or_default() += n;
                    }
                }
                // [CR 616.1b]
                Instead::Under(who) => {
                    used = 1;
                    let Some(p) = self.ref_players(who, &scope).first().copied() else { continue };
                    if let Event::Move(m) = &mut item.event {
                        m.controller = Some(p);
                    } else if let Some(x) = entry_of(&mut item.event) {
                        x.under = Some(p);
                    }
                }
                Instead::CopyOf { of, except, then } => {
                    used = 1;
                    let of = self.refs(of, &scope).into_iter().find_map(Entity::object);
                    if let Some(of) = of {
                        self.enter_as(&mut item.event, of, (except, then), &scope);
                    }
                }
                Instead::Being(does) => {
                    used = 1;
                    let id = match &item.event {
                        Event::TurnFaceUp { obj, .. } | Event::Transform { obj } => *obj,
                        Event::Move(Move { entry: Some(x), .. })
                        | Event::CreateToken { entry: Some(x), .. } => x.id,
                        _ => continue,
                    };
                    let mut c = (**self.face_up_chars(self.obj(id))).clone();
                    for m in does {
                        let m = self.settle(m, &scope, id);
                        c.modify(&m, AbilityId::new(0, 0));
                    }
                    c.ids = None; // From now on they are its own.
                    if let Some(x) = entry_of(&mut item.event) {
                        x.copy = Some(Arc::new(c));
                    } else {
                        for mut e in self.begin_lasting(vec![id], &[], &Until::Forever, &scope) {
                            if let Event::Lasting(e) = &mut e {
                                e.becomes = Some(Arc::new(c.clone()));
                            }
                            more.push(open(e));
                        }
                    }
                }
            }
        }
        if stays {
            more.insert(0, item);
        }
        f.items.splice(i..i, more);
        used
    }
    /// Something enters as a copy. Its abilities are new ones, even if it copies something
    /// with the same, and what an earlier copy effect did besides copying is gone.
    /// [CR 607.2h, 707.5, 707.6, 707.9e, 707.9f, 707.9g]
    fn enter_as(
        &mut self,
        e: &mut Event,
        of: ObjId,
        (except, then): (&[Except], &Effects),
        s: &Scope,
    ) {
        let Some(id) = entry_of(e).map(|x| x.id) else { return };
        let of_source = self.chars(s.source);
        let this = s.this.and_then(|a| of_source.position(a)).map(|i| &of_source.abilities[i]);
        let mut c = self.copy_of(of, except, s, (Some(id), this));
        self.clock += 1;
        c.since = self.clock;
        let x = entry_of(e).expect("it has just had one");
        (x.copy, x.with_copy) = (Some(Arc::new(c)), Counters::new());
        x.then = (!then.is_empty()).then(|| Aftermath {
            does: then.clone(),
            scope: s.clone(),
            applied: vec![],
        });
        let mut todo: Vec<&Except> = except.iter().collect();
        while !todo.is_empty() {
            for one in std::mem::take(&mut todo) {
                self.expect(e);
                let x = entry_of(e).expect("it has one");
                match one {
                    Except::Counters { kind, count } => {
                        *x.with_copy.entry(kind.clone()).or_default() +=
                            self.count(count, s) as u32;
                    }
                    Except::IfIs { what, then } if self.has_qualities(id.into(), what, s) => {
                        todo.extend(then);
                        for m in then.iter().filter_map(|e| match e {
                            Except::Is(does) => Some(does),
                            _ => None,
                        }) {
                            let mut c = (**x.copy.as_ref().expect("just set")).clone();
                            for m in m {
                                c.modify(&self.settle(m, s, id), AbilityId::new(0, 0));
                            }
                            c.ids = None;
                            x.copy = Some(Arc::new(c));
                        }
                    }
                    _ => {}
                }
            }
        }
        self.expect(e);
    }
    /// Carry out `Effect::Change`: change the event for which something is being done first.
    pub(crate) fn change_event(&mut self, does: &[Instead], s: &Scope) {
        let above = |f: &Frame| matches!(f, Frame::Events(f) if f.during.is_some());
        let Some(at) = self.frames.iter().rposition(above) else { return };
        let Frame::Events(mut f) = self.frames.remove(at) else { unreachable!("just seen") };
        let i = f.during.expect("just seen");
        let would = Would::Enter { what: itself(), from: vec![], cast: None };
        let by = Shield {
            id: f.items[i].applied.last().expect("the effect that this is a part of").clone(),
            scope: s.clone(),
            what: effect(would, does.to_vec()),
            rule: None,
        };
        self.apply_to(&mut f, i, &by, u32::MAX);
        self.frames.insert(at, Frame::Events(f));
    }
    /// What enters or leaves some zone at the time that something is being done first, so that
    /// it can't be chosen for that or taken from the top of a library. [CR 614.13a, 614.13b]
    pub(crate) fn is_moving(&self, id: ObjId) -> bool {
        self.frames.iter().any(|f| {
            let Frame::Events(f) = f else { return false };
            f.items.iter().any(|i| matches!(&i.event, Event::Move(m) if m.obj == id))
        })
    }

    /// [CR 614.9]
    fn can_be_dealt_damage(&self, e: Entity) -> bool {
        let o = match e {
            Entity::Object(o) => o,
            Entity::Player(p) => return self.is_playing(p),
        };
        let types = [CardType::Creature, CardType::Planeswalker, CardType::Battle];
        self.present(o).is_some_and(|o| o.zone == Zone::Battlefield)
            && types.iter().any(|t| self.chars(o).is(*t))
    }

    /// Part of carrying out an event.
    pub(crate) fn use_shield(&mut self, at: u64, rule: usize, amount: u32) {
        let Some(i) = self.lasting.iter().position(|e| e.timestamp == at) else { return };
        let e = &mut self.lasting[i];
        if let Some(Ability::Replace(r)) = e.rules.get_mut(rule) {
            let r = Arc::make_mut(r);
            let left = match &r.next {
                Some(Next::Damage(Value::N(n))) => n - amount as i32,
                _ => 0,
            };
            r.next = Some(Next::Damage(Value::N(left)));
        }
        let spent = |a: &Ability| matches!(a, Ability::Replace(r) if r.next == Some(Next::Damage(Value::N(0))));
        if e.rules.iter().all(spent) {
            self.lasting.remove(i);
        }
    }

    /// Carry out what comes directly after the events just committed, before anything else goes
    /// on: a sequence of draws, for one. Events that were replaced or prevented are not among
    /// those, so nothing triggers on them. [CR 603.2g, 614.11a, 121.6b, 121.7]
    pub(crate) fn begin_aftermath(&mut self, after: Vec<Aftermath>) {
        if !after.is_empty() {
            // Whoever proposed the events still has to see them.
            self.frames.push(Frame::Committed(self.committed.clone()));
            self.frames.push(Frame::Aftermath(after));
        }
    }
    pub(crate) fn step_aftermath(&mut self, mut left: Vec<Aftermath>) {
        let Aftermath { does, scope, applied } = left.remove(0);
        if !left.is_empty() {
            self.frames.push(Frame::Aftermath(left));
        }
        if !applied.is_empty() {
            self.frames.push(Frame::Instead(applied));
        }
        let scope = Scope { of_static: false, ..scope };
        self.frames.push(Frame::Run(Box::new(Run::afterwards(scope, does))));
    }

    /// What could be chosen as a source of damage. [CR 120.7, 609.7a]
    pub(crate) fn damage_sources(&self, what: &[Filter], s: &Scope) -> Vec<Entity> {
        let mut all: Vec<Entity> = vec![];
        let mut add = |v: &mut dyn Iterator<Item = Entity>| {
            for e in v {
                if e.object().is_some() && !all.contains(&e) {
                    all.push(e);
                }
            }
        };
        let named = |s: &Scope| {
            let slots = s.slots.values().flatten().copied();
            let targets = s.targets.iter().flatten().copied();
            let cause = s.cause.objects.iter().map(|o| Entity::Object(*o)).chain(s.cause.other);
            let all = slots.chain(targets).chain(cause).chain([s.source.into()]);
            all.collect::<Vec<_>>()
        };
        add(&mut self.battlefield.iter().map(|o| Entity::Object(*o)));
        for o in &self.stack {
            let it = self.obj(*o);
            add(&mut [Entity::Object(*o)].into_iter());
            if let Some(a) = &it.announced {
                add(&mut named(&self.stack_scope(*o, a)).into_iter());
                let targets = a.parts.iter().flat_map(|p| p.targets.iter().flatten().copied());
                add(&mut targets.collect::<Vec<_>>().into_iter());
            }
        }
        let shields = self
            .lasting
            .iter()
            .filter(|e| e.rules.iter().any(|a| matches!(a, Ability::Replace(_))));
        shields.for_each(|e| add(&mut named(&e.scope).into_iter()));
        for d in &self.delayed {
            add(&mut d.slots.values().flatten().copied().chain([d.source.into()]));
        }
        let command = self.command.iter().filter(|o| self.obj(**o).face_down.is_none());
        add(&mut command.map(|o| Entity::Object(*o)));
        let ability = |e: &Entity| {
            let o = e.object().expect("only objects");
            matches!(self.obj(o).kind, ObjKind::Ability(_))
        };
        all.retain(|e| !ability(e) && self.has_qualities(*e, what, s));
        all
    }
}

/// Whether it is about how things enter, or gives something an ability that is.
fn about_entering(a: &Ability) -> bool {
    match a {
        Ability::Replace(r) => matches!(r.would, Would::Enter { .. }),
        Ability::Cant { what: Cant::Enter { .. }, .. } => true,
        Ability::Static(s) => s.does.iter().any(|m| match m {
            Modify::Gain(v) | Modify::Text(v) => v.iter().any(about_entering),
            _ => false,
        }),
        a => a.means().iter().any(about_entering),
    }
}
fn entry_of(e: &mut Event) -> Option<&mut Entry> {
    match e {
        Event::Move(Move { entry, .. }) | Event::CreateToken { entry, .. } => entry.as_deref_mut(),
        _ => None,
    }
}
/// What begins with it, which could be skipped.
fn span_of(e: &Event) -> Option<Span> {
    match e {
        Event::TurnBegins { .. } => Some(Span::Turn),
        Event::PhaseBegins { .. } => Some(Span::Phase),
        Event::StepBegins { .. } => Some(Span::Step),
        _ => None,
    }
}
/// "Skip that step": instead of doing it, do nothing. [CR 614.1b, 614.10]
pub(crate) fn skip(step: Step) -> Arc<Replace> {
    effect(Would::Step { step, whose: Ref::Players }, vec![Instead::Do([].into())])
}
fn amount_of(e: &Event) -> u32 {
    match e {
        Event::Damage { amount, .. } | Event::GainLife { amount, .. } => *amount,
        _ => 0,
    }
}
fn set_amount(e: &mut Event, n: u32) {
    match e {
        Event::Damage { amount, .. }
        | Event::GainLife { amount, .. }
        | Event::Do { amount, .. }
        | Event::LoseLife { amount, .. } => *amount = n,
        Event::PutCounters { count, .. }
        | Event::CreateTokens { count, .. }
        | Event::Mill { count, .. }
        | Event::DrawCards { count, .. } => *count = n,
        _ => {}
    }
}
