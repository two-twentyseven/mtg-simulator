//! Reading the game through the effect language: references, values, conditions,
//! and filters. Nothing here changes anything.

use crate::actions::Act;
use crate::card::{Body, Cost, Instead, Would};
use crate::kinds::Has;
use crate::stickers::StickerKind;
use crate::view::{AbilityId, Chars, Layout};
use crate::{
    card::{
        Ability, Activated, Chosen, Condition, Effect, Filter, Keyword, Palette, PowerUse, Ref,
        Slot, Spending, Stat, Value,
    },
    state::*,
    types::{
        CardType, CardTypes, Color, CounterKind, Counters, Entity, EnumSet, Flag, ManaSymbol,
        ManaType, ObjId, POISON, PlayerId, SubtypeKind, Supertype,
    },
    words::Word,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the words of a spell or ability refer to.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Scope {
    /// "This": the spell, or the source of the ability. [CR 113.7]
    pub source: ObjId,
    /// [CR 109.5, 109.4a]
    pub you: PlayerId,
    /// The timestamp of the effect that gave its source the ability, or 0 if it is its
    /// own. Abilities given by the same effect are linked. [CR 607.5, 707.7]
    pub given: u64,
    /// Which ability of its source it is, if it is one. [CR 113.7]
    pub this: Option<AbilityId>,
    pub x: i32,
    /// The player who has the ability, if it is one that a player has. `Filter::This` is them.
    /// [CR 702.11c, 702.16b]
    pub bearer: Option<PlayerId>,
    pub cause: Cause,
    pub slots: Slots,
    /// Numbers remembered while resolving.
    pub numbers: BTreeMap<Slot, i32>,
    /// Words chosen while resolving.
    pub words: BTreeMap<Slot, Chosen>,
    pub targets: Vec<Vec<Entity>>,
    pub divided: Vec<Vec<u32>>,
    /// Which of the targets include one that has become illegal. [CR 608.2b]
    pub lost: Vec<usize>,
    pub paying: Paying,
    /// It belongs to a static ability, which can't use last-known information. [CR 604.7]
    pub of_static: bool,
    /// What has been revealed while resolving, so that everybody can follow where it
    /// goes.
    pub shown: Vec<ObjId>,
    /// The defending player, while someone declares attackers or blockers.
    pub defender: Option<PlayerId>,
    /// Who controls the creature that somebody considers to block. [CR 805.10c]
    pub attacker: Option<PlayerId>,
    /// Objects that are treated as though they had a keyword, or didn't. [CR 609.4]
    pub as_though: Vec<(ObjId, Keyword, bool)>,
    /// Costs of the source that are treated as paid, to find out whether there would be
    /// targets then. [CR 702.33g]
    pub assumed: Vec<Slot>,
    /// The same for how many modes are chosen.
    pub modes: Option<u32>,
    /// Range of influence doesn't matter for this. [CR 801.5c]
    pub beyond: bool,
}

/// What is known about the mana that permanents could produce. [CR 106.7]
pub(crate) type Producers = BTreeMap<ObjId, Producer>;

pub(crate) struct Producer {
    makes: EnumSet<ManaType>,
    /// As much as any of these could, or only the colors.
    from: Vec<(Vec<ObjId>, bool)>,
}

/// What any of these could produce, as far as it is known.
fn could_be(from: &[ObjId], colors_only: bool, known: &Producers) -> EnumSet<ManaType> {
    let mut out = EnumSet::EMPTY;
    out.extend(from.iter().flat_map(|o| known[o].makes.iter()));
    if colors_only {
        out.remove(ManaType::Colorless);
    }
    out
}

/// What a cost is paid for. [CR 106.6]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Paying {
    /// Casting the scope's source.
    Cast,
    /// Activating an ability of it, and whether that is a mana ability or a loyalty ability.
    /// And which keyword ability, if it is one.
    Activate { mana: bool, loyalty: bool, word: Option<Keyword> },
    #[default]
    Else,
}

impl Paying {
    pub(crate) const MANA: Self = Paying::Activate { mana: true, loyalty: false, word: None };
    /// The ability at `i` of something that is like this.
    pub(crate) fn activating(a: &Activated, c: &Chars, i: Option<usize>) -> Self {
        let word = i.and_then(|i| c.keyword_of(i));
        Paying::Activate { mana: a.is_mana_ability(), loyalty: a.is_loyalty(), word }
    }
}

impl Scope {
    pub fn new(source: ObjId, you: PlayerId) -> Self {
        Scope {
            source,
            you,
            given: 0,
            this: None,
            x: 0,
            bearer: None,
            cause: Cause::default(),
            slots: Slots::new(),
            numbers: BTreeMap::new(),
            words: BTreeMap::new(),
            targets: vec![],
            divided: vec![],
            lost: vec![],
            paying: Paying::Else,
            of_static: false,
            shown: vec![],
            defender: None,
            attacker: None,
            as_though: vec![],
            assumed: vec![],
            modes: None,
            beyond: false,
        }
    }
    pub(crate) fn paying(self, paying: Paying) -> Self {
        Scope { paying, ..self }
    }
    /// In which "it" is this.
    pub(crate) fn about(&self, it: Entity) -> Self {
        let mut s = self.clone();
        s.slots.insert(crate::layers::IT.into(), vec![it]);
        s
    }
    pub(crate) fn of_static(self) -> Self {
        Scope { of_static: true, ..self }
    }
    pub(crate) fn given(self, by: AbilityId) -> Self {
        Scope { given: by.link, this: Some(by), ..self }
    }
    /// For the instructions and targets of a spell ability that something gave the spell.
    pub(crate) fn for_body(mut self, b: &crate::card::Body) -> Self {
        if b.given != 0 {
            self.given = b.given;
        }
        self
    }
    /// Whether a number depends on information about an illegal target, so that whatever
    /// needs it won't happen. [CR 608.2b]
    pub(crate) fn unknown(&self, v: &Value) -> bool {
        match v {
            Value::Power(r)
            | Value::Toughness(r)
            | Value::ManaValue(r)
            | Value::ColorCount(r)
            | Value::Highest(_, r)
            | Value::Lowest(_, r)
            | Value::ColorsAmong(r)
            | Value::TypesAmong(r)
            | Value::Counters(_, r)
            | Value::AllCounters(r)
            | Value::XOf(r)
            | Value::Life(r)
            | Value::HandSize(r)
            | Value::CardsIn(_, r)
            | Value::Unspent(_, r) => self.about_lost(r),
            Value::Half { of, .. } | Value::Times(_, of) => self.unknown(of),
            Value::Sum(v) => v.iter().any(|v| self.unknown(v)),
            // It couldn't be worked out before.
            Value::Stored(slot) => !self.numbers.contains_key(slot) && !self.lost.is_empty(),
            _ => false,
        }
    }
    fn about_lost(&self, r: &Ref) -> bool {
        match r {
            Ref::Target(i) => self.lost.contains(i),
            Ref::Controller(r)
            | Ref::Owner(r)
            | Ref::OpponentsOf(r)
            | Ref::Now(r)
            | Ref::PairedWith(r)
            | Ref::TiedTo(r)
            | Ref::Host(r) => self.about_lost(r),
            Ref::Each(v) => v.iter().any(|r| self.about_lost(r)),
            _ => false,
        }
    }
    /// This recipient's share of a divided amount.
    fn share(&self, of: Entity) -> i32 {
        let each = self.targets.iter().zip(&self.divided);
        let mut shares = each.flat_map(|(t, d)| t.iter().zip(d));
        shares.find(|(t, _)| **t == of).map_or(0, |(_, n)| *n as i32)
    }
}

/// Zones a filter names. None means the battlefield. [CR 109.2, 115.2, 403.2]
fn zones(filters: &[Filter], out: &mut Vec<Zone>) {
    for f in filters {
        match f {
            Filter::In(z) if !out.contains(z) => out.push(*z),
            Filter::OneOf(v) | Filter::AllOf(v) => zones(v, out),
            _ => {}
        }
    }
}

/// Everything chosen as a target of something on the stack. [CR 115.9a]
fn targets_of(o: &Object) -> impl Iterator<Item = Entity> {
    let parts = o.announced.iter().flat_map(|a| &a.parts);
    parts.flat_map(|p| p.targets.iter().flatten().copied())
}

impl Game {
    /// Only `Ref::Target` and the like are about targets. Everything else is looked up
    /// when it is needed. [CR 115.10, 115.10a]
    pub(crate) fn refs(&self, r: &Ref, s: &Scope) -> Vec<Entity> {
        let mut out = self.all_refs(r, s);
        for e in &mut out {
            if let Entity::Object(o) = e {
                *o = self.follow(*o);
            }
        }
        // [CR 604.7] What it is an ability of may still be entering. [CR 614.12]
        if s.of_static {
            let there = |o| o == s.source || self.present(o).is_some();
            out.retain(|e| e.object().is_none_or(there));
        }
        // [CR 801.10, 801.11]
        if !s.beyond && self.is_limited(s.you) && !self.reaches_all(s.source) {
            out.retain(|e| self.in_range(s.you, *e));
        }
        out
    }
    /// Where effects that refer to this find it. [CR 400.7k]
    fn follow(&self, mut o: ObjId) -> ObjId {
        while let Some(d) = self.obj(o).departed.as_ref().filter(|d| d.followed)
            && let Some(now) = d.became
        {
            o = now;
        }
        o
    }
    fn all_refs(&self, r: &Ref, s: &Scope) -> Vec<Entity> {
        let players = |v: Vec<Entity>, f: &dyn Fn(&Object) -> Option<PlayerId>| {
            let mut out = vec![];
            for e in v {
                let p = match e {
                    Entity::Object(o) => self.object(o).and_then(f),
                    Entity::Player(p) => Some(p),
                };
                out.extend(p.map(Entity::Player).filter(|p| !out.contains(p)));
            }
            out
        };
        match r {
            Ref::This => vec![s.source.into()],
            Ref::You if self.config.shared_turns => {
                self.you(s).into_iter().map(Entity::Player).collect()
            }
            Ref::You => vec![Entity::Player(s.you)],
            Ref::Opponents => self.opponents_of(s.you).map(Entity::Player).collect(),
            // [CR 102.4]
            Ref::Team => self.team(s.you).map(Entity::Player).collect(),
            Ref::OpponentsOf(r) => {
                let of = self.ref_players(r, s);
                let against = |p: &PlayerId| of.iter().any(|q| self.are_opponents(*q, *p));
                self.apnap().filter(against).map(Entity::Player).collect()
            }
            Ref::Players => self.apnap().map(Entity::Player).collect(),
            Ref::Target(i) => s.targets.get(*i).cloned().unwrap_or_default(),
            // Its owner if it has none. [CR 109.4, 108.4a]
            Ref::Controller(r) => {
                players(self.refs(r, s), &|o| Some(o.controller.unwrap_or(o.owner)))
            }
            Ref::Owner(r) => players(self.refs(r, s), &|o| Some(o.owner)),
            Ref::All(f) => self.find(f, s),
            Ref::Each(v) => {
                let mut out = vec![];
                for e in v.iter().flat_map(|r| self.refs(r, s)) {
                    if !out.contains(&e) {
                        out.push(e);
                    }
                }
                out
            }
            Ref::Those(r, f) => {
                let mut v = self.refs(r, s);
                v.retain(|e| self.has_qualities(*e, f, s));
                v
            }
            Ref::TopOf(deck, of) => {
                let top = |p| self.zone(*deck, p).last().map(|o| Entity::Object(*o));
                self.ref_players(of, s).into_iter().filter_map(top).collect()
            }
            Ref::TopCards { deck, of, count, until } => {
                let n = self.count(count, s);
                let mut out = vec![];
                for p in self.ref_players(of, s) {
                    let mut left = n;
                    for o in self.zone(*deck, p).iter().rev() {
                        if left == 0 {
                            break;
                        }
                        out.push(Entity::Object(*o));
                        left -= usize::from(self.has_qualities((*o).into(), until, s));
                    }
                }
                out
            }
            Ref::Top { of, count } => {
                let n = self.count(count, s);
                let there = |o: &&ObjId| !self.is_moving(**o);
                let top = |p| self.player(p).library.iter().rev().filter(there).take(n);
                let of = self.ref_players(of, s).into_iter();
                of.flat_map(top).map(|o| Entity::Object(*o)).collect()
            }
            Ref::TopUntil { of, what } => {
                let mut out = vec![];
                for p in self.ref_players(of, s) {
                    let there = |o: &&ObjId| !self.is_moving(**o);
                    for o in self.player(p).library.iter().rev().filter(there) {
                        out.push(Entity::Object(*o));
                        if self.has_qualities((*o).into(), what, s) {
                            break;
                        }
                    }
                }
                out
            }
            Ref::Triggering => s.cause.objects.iter().map(|o| Entity::Object(*o)).collect(),
            Ref::Now(r) => {
                let now = |e: Entity| match e {
                    Entity::Player(_) => vec![e],
                    // Only in the first zone it went to. [CR 400.7e, 400.7f, 400.7h, 400.7j, 603.6c]
                    // Every card that it was. [CR 713.8c]
                    Entity::Object(o) => match &self.obj(o).departed {
                        Some(d) => d.became.iter().chain(&d.also).map(|o| (*o).into()).collect(),
                        None => vec![e],
                    },
                };
                // Where something went isn't last-known information. [CR 604.7]
                let s = &Scope { of_static: false, ..s.clone() };
                self.refs(r, s).into_iter().flat_map(now).collect()
            }
            // Whatever kind of permanent it is. [CR 301.5f, 303.4b, 303.4m]
            Ref::Host(r) => {
                let objects = self.refs(r, s).into_iter().filter_map(Entity::object);
                objects.filter_map(|o| self.obj(o).attached).collect()
            }
            Ref::PairedWith(r) => {
                let objects = self.refs(r, s).into_iter().filter_map(Entity::object);
                objects.filter_map(|o| self.obj(o).paired).map(Entity::Object).collect()
            }
            Ref::TiedTo(r) => {
                let objects = self.refs(r, s).into_iter().filter_map(Entity::object);
                objects.filter_map(|o| self.obj(o).tied).map(Entity::Object).collect()
            }
            Ref::WhomAttacked(r) => {
                let by = |o: &ObjId| self.turn.defenders.iter().rev().find(|x| x.0 == *o);
                // About the past, so this is no last-known information. [CR 702.190b]
                let s = &Scope { of_static: false, ..s.clone() };
                self.refs(r, s)
                    .iter()
                    .filter_map(|e| e.object())
                    .filter_map(|o| by(&o))
                    .map(|x| x.2)
                    .collect()
            }
            Ref::TriggeringOther => s.cause.other.into_iter().collect(),
            Ref::Giver => {
                let by = s.this.map(|t| t.by).filter(|o| *o != ObjId(0));
                vec![by.unwrap_or(s.source).into()]
            }
            Ref::Maker(o) => self.objects.get(*o).map(|o| o.id.into()).into_iter().collect(),
            // Each of them, if there are several. [CR 607.3]
            Ref::Linked(name) => {
                let linked = self.links(s);
                linked.and_then(|l| l.things.get(name)).cloned().unwrap_or_default()
            }
            Ref::Commanders => self.commanders_of(s.you).map(Entity::Object).collect(),
            // Only as long as they are in exile. [CR 702.167c]
            Ref::CraftedWith => {
                let used = self.links(s).and_then(|l| l.things.get("#crafted"));
                let there = |e: &&Entity| {
                    e.object()
                        .is_some_and(|o| self.present(o).is_some_and(|o| o.zone == Zone::Exile))
                };
                used.into_iter().flatten().filter(there).copied().collect()
            }
            Ref::PaidWith(name) => {
                let announced = self.obj(s.source).announced.as_ref();
                // Not if it was the cost of another ability with that name. [CR 607.5]
                let costs = announced.iter().flat_map(|a| a.paid.keys()).chain(&s.assumed);
                let costs: Vec<_> = costs.filter(|p| is_paid_as(p, name)).collect();
                if !costs.is_empty() && !costs.contains(&&paid_as(name, s.given)) {
                    return vec![];
                }
                let paid = announced.and_then(|a| a.slots.get(name));
                paid.or_else(|| s.slots.get(name)).cloned().unwrap_or_default()
            }
            Ref::Defender => self.defender_of(s).map(Entity::Player).into_iter().collect(),
            Ref::AttackingPlayer => s.attacker.map(Entity::Player).into_iter().collect(),
            Ref::TriggeringPlayer => s.cause.player.map(Entity::Player).into_iter().collect(),
            Ref::Slot(name) => s.slots.get(name).cloned().unwrap_or_default(),
        }
    }
    /// What the source knows from abilities linked to this one. [CR 607.1, 607.1b, 607.5, 406.6]
    pub(crate) fn links(&self, s: &Scope) -> Option<&Links> {
        self.obj(s.source).linked.get(&s.given)
    }
    /// The word chosen, if there is one. [CR 607.2d, 607.5a]
    pub(crate) fn chosen<'a>(&'a self, slot: &Slot, s: &'a Scope) -> Option<&'a Chosen> {
        s.words.get(slot).or_else(|| self.links(s)?.words.get(slot))
    }
    pub(crate) fn has_chosen(&self, s: &Scope) -> bool {
        !s.words.is_empty() || self.links(s).is_some_and(|l| !l.words.is_empty())
    }
    /// What has the chosen quality. Nothing has it if there is none. [CR 607.5a]
    pub(crate) fn chosen_quality(&self, slot: &Slot, s: &Scope) -> Filter {
        match self.chosen(slot, s) {
            Some(Chosen::Word(Word::Subtype(t))) => Filter::Subtype(*t),
            Some(Chosen::Word(Word::Color(c))) => Filter::Color(*c),
            Some(Chosen::Named(name)) => Filter::Named(name.clone()),
            Some(Chosen::Copy(_) | Chosen::Sector(_)) | None => Filter::OneOf(vec![]),
        }
    }
    pub(crate) fn ref_players(&self, r: &Ref, s: &Scope) -> Vec<PlayerId> {
        self.refs(r, s).into_iter().filter_map(Entity::player).collect()
    }
    /// The objects referred to that are still where they were.
    pub(crate) fn ref_objects(&self, r: &Ref, s: &Scope) -> Vec<ObjId> {
        let objects = self.refs(r, s).into_iter().filter_map(Entity::object);
        objects.filter(|o| self.present(*o).is_some()).collect()
    }

    /// `it` is the recipient, for amounts that differ between recipients. What can't be
    /// determined is 0.
    // [CR 608.2h, 107.1b, 107.2]
    pub(crate) fn value(&self, v: &Value, s: &Scope, it: Option<Entity>) -> i32 {
        let objects = |r: &Ref, f: &dyn Fn(ObjId) -> i32| {
            self.refs(r, s).into_iter().filter_map(Entity::object).map(f).sum()
        };
        let players = |r: &Ref, f: &dyn Fn(&Player) -> i32| {
            self.ref_players(r, s).into_iter().map(|p| f(self.player(p))).sum()
        };
        match v {
            Value::N(n) => *n,
            Value::StartingLife => self.starting_life(s.you),
            Value::OrMore(n) => self.value(n, s, it),
            Value::CommanderColors => self.identity(s.you).map_or(0, |c| c.len() as i32),
            Value::CommanderCasts => self.player(s.you).casts.values().sum::<u32>() as i32,
            Value::Given => unreachable!("only in templates"),
            // One value for the whole object. [CR 107.3i, 107.3k]
            Value::X => s.x,
            Value::CardsIn(zone, r) => {
                let owners = self.ref_players(r, s);
                owners.into_iter().map(|p| self.zone(*zone, p).len() as i32).sum()
            }
            Value::Targets => self.object(s.source).map_or(0, |o| targets_of(o).count() as i32),
            Value::XOf(r) => objects(r, &|o| self.x_of(o)),
            // Whatever has become of them. [CR 608.2i]
            Value::AttackedWith(r) => {
                let who = self.ref_players(r, s);
                let theirs = self.turn.attacked.iter().filter(|a| who.contains(&a.by));
                let mut all: Vec<_> = theirs.map(|a| a.obj).collect();
                all.sort();
                all.dedup();
                all.len() as i32
            }
            Value::Half { of, up } => {
                let n = self.value(of, s, it);
                (n + i32::from(*up)).div_euclid(2)
            }
            // "Double the amount of mana" adds as much as there is. [CR 701.10f]
            Value::Unspent(kind, r) => {
                players(r, &|p| p.mana.iter().filter(|m| m.kind == *kind).count() as i32)
            }
            Value::Count(r) => {
                let mut all = self.refs(r, s);
                // [CR 800.4i]
                if let Ref::All(what) = r {
                    let had = self.had_by_the_departed(what, s).into_iter().map(Entity::Object);
                    all.extend(had.filter(|o| !all.contains(o)).collect::<Vec<_>>());
                }
                all.len() as i32
            }
            Value::DifferentNames(r) => {
                let all = self.refs(r, s).into_iter().filter_map(Entity::object);
                let names = all.map(|o| self.chars(o).names().collect::<Vec<_>>());
                crate::names::different(&names.filter(|n| !n.is_empty()).collect::<Vec<_>>())
            }
            Value::Power(r) => objects(r, &|o| self.chars(o).power.unwrap_or(0)),
            Value::Toughness(r) => objects(r, &|o| self.chars(o).toughness.unwrap_or(0)),
            Value::ManaValue(r) => objects(r, &|o| self.mana_value(o)),
            Value::ColorsAmong(r) => {
                let all = self.refs(r, s).into_iter().filter_map(Entity::object);
                let mut colors = crate::types::ColorSet::EMPTY;
                colors.extend(all.flat_map(|o| self.chars(o).colors.iter()));
                colors.len() as i32
            }
            Value::TypesAmong(r) => {
                let all = self.refs(r, s).into_iter().filter_map(Entity::object);
                let types = all.map(|o| self.chars(o).types);
                types.fold(CardTypes::EMPTY, CardTypes::union).len() as i32
            }
            Value::Highest(stat, r) => self.stats(*stat, r, s).max().unwrap_or(0),
            Value::Lowest(stat, r) => self.stats(*stat, r, s).min().unwrap_or(0),
            Value::ColorCount(r) => objects(r, &|o| self.chars(o).colors.len() as i32),
            Value::Life(r) => players(r, &|p| p.life),
            Value::HandSize(r) => players(r, &|p| self.hand_size(p) as i32),
            // Those that a team shares count once. [CR 810.10a]
            Value::Counters(kind, r) if self.config.shares_poison() && *kind == *POISON => {
                let teams = self.pools(&self.ref_players(r, s));
                teams.iter().map(|v| self.counters_on(v[0].into(), kind) as i32).sum()
            }
            Value::Counters(kind, r) => {
                let all = self.refs(r, s).into_iter();
                all.map(|e| self.counters_on(e, kind) as i32).sum()
            }
            Value::AllCounters(r) => {
                let all = self.refs(r, s).into_iter();
                let of = |e| match e {
                    Entity::Object(o) => &self.obj(o).counters,
                    Entity::Player(p) => &self.player(p).counters,
                };
                all.map(|e| of(e).values().sum::<u32>() as i32).sum()
            }
            Value::Stickers { kind, on } => objects(on, &|o| {
                let of =
                    |k: &StickerKind| self.stickers_on(o).filter(|s| s.what.kind() == *k).count();
                kind.as_ref().map_or(self.obj(o).stickers.len(), of) as i32
            }),
            Value::StickerLetters { letters, on } => objects(on, &|o| self.letters_on(o, letters)),
            Value::UniqueVowels(slot) => {
                s.numbers.get(slot).map_or(0, |n| self.unique_vowels(s.you, *n as usize))
            }
            Value::StickerPower(on) => objects(on, &|o| self.sticker_size(o).0),
            Value::StickerToughness(on) => objects(on, &|o| self.sticker_size(o).1),
            Value::Noted(card) => self.highest_noted(s.you, card),
            Value::Visited(r) => {
                let who = self.ref_players(r, s);
                let theirs = self.turn.visited.iter().filter(|(p, _)| who.contains(p));
                theirs.map(|(_, o)| o).collect::<std::collections::BTreeSet<_>>().len() as i32
            }
            // [CR 607.2e, 706.8c]
            Value::MostStoredAlike => {
                let dice = self.links(s).map_or(&[][..], |l| &l.dice);
                let alike = |n: i32| dice.iter().filter(|d| d.1 == n).count();
                dice.iter().map(|d| alike(d.1)).max().unwrap_or(0) as i32
            }
            Value::Stored(name) => {
                let linked = || self.links(s)?.numbers.get(name);
                s.numbers.get(name).or_else(linked).copied().unwrap_or(0)
            }
            Value::TimesPaid(name) => self.times_paid(name, s),
            Value::ManaSpent(kind) => self
                .paid_costs(s, |a| Some(a.spent.iter().filter(|m| m.kind == *kind).count() as u32)),
            Value::SpentOn(r) => {
                let of = self.refs(r, s).into_iter().filter_map(Entity::object);
                let spent = |o| self.obj(o).announced.as_ref().map_or(0, |a| a.spent.len());
                of.map(spent).sum::<usize>() as i32
            }
            // [CR 702.179f]
            Value::Level(r) => {
                let all = self.ref_objects(r, s).into_iter();
                all.map(|o| self.obj(o).level.max(1) as i32).sum()
            }
            Value::FinalChapter(r) => {
                // Also of one that is just entering.
                let all = self.refs(r, s).into_iter().filter_map(Entity::object);
                all.map(|o| self.chars(o).final_chapter() as i32).sum()
            }
            Value::Speed(who) => {
                let who = self.ref_players(who, s).into_iter();
                who.map(|p| self.player(p).speed.unwrap_or(0) as i32).sum()
            }
            Value::TimesTempted(who) => {
                let who = self.ref_players(who, s).into_iter();
                who.map(|p| self.player(p).tempted as i32).sum()
            }
            Value::DungeonsCompleted(who) => {
                let who = self.ref_players(who, s).into_iter();
                let names = who.flat_map(|p| &self.player(p).completed);
                names.collect::<std::collections::BTreeSet<_>>().len() as i32
            }
            Value::TimesResolved => {
                let all = &self.turn.resolutions;
                let this =
                    |(o, a, _): &&(ObjId, AbilityId, u32)| (*o, Some(*a)) == (s.source, s.this);
                all.iter().find(this).map_or(0, |(_, _, n)| *n as i32)
            }
            Value::PaidWithLife => self.paid_costs(s, |a| Some(a.for_life)),
            Value::ColorsSpent => self.paid_costs(s, |a| {
                let spent = |c: &Color| a.spent.iter().any(|m| m.kind == (*c).into());
                Some(Color::ALL.iter().filter(|c| spent(c)).count() as u32)
            }),
            Value::DamageTaken(who) => {
                self.ref_players(who, s).iter().map(|p| self.player(*p).hurt as i32).sum()
            }
            Value::LifeLost(who) => {
                self.ref_players(who, s).iter().map(|p| self.player(*p).life_lost as i32).sum()
            }
            Value::CastBefore(r) => {
                let place = |o| self.turn.cast.iter().position(|(_, c)| *c == o);
                let of = self.refs(r, s).into_iter().filter_map(Entity::object);
                of.filter_map(place).sum::<usize>() as i32
            }
            Value::ModesChosen => {
                let chosen = || self.paid_costs(s, |a| Some(a.modes.len() as u32));
                s.modes.map_or_else(chosen, |n| n as i32)
            }
            Value::StationPower(r) => objects(r, &|o| self.strength(o, PowerUse::Station)),
            Value::Devotion { to, chosen, who } => {
                let of = match chosen.as_ref().and_then(|slot| self.chosen(slot, s)) {
                    Some(Chosen::Word(Word::Color(c))) => vec![*c],
                    _ => to.clone(),
                };
                let of = crate::types::EnumSet::of(&of);
                self.ref_players(who, s).iter().map(|p| self.devotion(*p, of)).sum()
            }
            Value::Party(who) => self.ref_players(who, s).iter().map(|p| self.party(*p)).sum(),
            Value::Descended(who) => {
                self.ref_players(who, s).iter().map(|p| self.player(*p).descended as i32).sum()
            }
            Value::Dilemmas(who) => {
                self.ref_players(who, s).iter().map(|p| self.player(*p).dilemmas as i32).sum()
            }
            Value::Buried => self.turn.buried as i32,
            Value::TurnNumber => self.turn.number as i32,
            Value::TriggeringAmount => s.cause.amount,
            Value::LifeOtherwise => s.cause.life,
            Value::Divided => it.map_or(0, |it| s.share(it)),
            Value::Sum(v) => v.iter().map(|v| self.value(v, s, it)).sum(),
            Value::Times(n, v) => n * self.value(v, s, it),
            Value::Product(all) => all.iter().map(|v| self.value(v, s, it)).product(),
        }
    }
    fn times_paid(&self, name: &Slot, s: &Scope) -> i32 {
        let name = paid_as(name, s.given);
        let more = s.assumed.iter().filter(|n| **n == name).count() as i32;
        self.paid_costs(s, |a| a.paid.get(&name).copied()) + more
    }
    /// Something about how the source was cast. [CR 607.2i, 607.2j, 400.7d]
    fn paid_costs(&self, s: &Scope, f: impl Fn(&Announced) -> Option<u32>) -> i32 {
        self.obj(s.source).announced.as_deref().and_then(f).unwrap_or(0) as i32
    }
    /// The game with this source as it was when it dealt damage.
    fn with_past(&self, h: &Hit) -> Game {
        let mut g = self.clone();
        let it = g.objects.get_mut(h.source);
        it.departed = None;
        it.controller = Some(h.by);
        it.current = Some(h.chars.clone());
        g
    }
    /// A number of things, which can't be negative. [CR 107.1b]
    pub(crate) fn count(&self, v: &Value, s: &Scope) -> usize {
        self.value(v, s, None).max(0) as usize
    }

    /// Counters on a player or object; with last-known information if it has left.
    pub fn counters(&self, on: Entity) -> &Counters {
        match on {
            Entity::Player(p) => &self.player(p).counters,
            Entity::Object(o) => &self.obj(o).counters,
        }
    }
    pub(crate) fn counters_on(&self, on: Entity, kind: &CounterKind) -> u32 {
        self.counters(on).get(kind).copied().unwrap_or(0)
    }

    /// Whether it entered the battlefield this turn.
    pub(crate) fn entered_now(&self, o: &Object) -> bool {
        o.zone == Zone::Battlefield && o.arrived >= self.player(self.turn.active).turn_began
    }
    /// The value of X of something on the stack. Anywhere else it is 0.
    /// [CR 107.3e, 107.3g]
    pub(crate) fn x_of(&self, id: ObjId) -> i32 {
        let on_stack = |o: &&Object| o.zone == Zone::Stack;
        let announced = Some(self.obj(id)).filter(on_stack).and_then(|o| o.announced.as_ref());
        announced.and_then(|a| a.x).unwrap_or(0)
    }
    /// [CR 202.3e, 107.3g]
    pub fn mana_value(&self, id: ObjId) -> i32 {
        // Of its front face, unless it is a copy of something. [CR 202.3b, 712.6d]
        let o = self.obj(id);
        // [CR 202.3c, 713.5c, 731.2a]
        if let ObjKind::Merged(m) = &o.kind
            && o.face_down.is_none()
            && o.copiable.is_none()
        {
            return self.merged_mana_value(m) as i32;
        }
        if o.face_down.is_none()
            && o.copiable.is_none()
            && let Some(front) = self.front_of_back(o)
        {
            return front.mana_value(self.x_of(id) as u32) as i32;
        }
        self.chars(id).mana_value(self.x_of(id) as u32) as i32
    }

    // ---- Mana ----

    // [CR 106.3, 107.4h]
    pub(crate) fn mana_from(&self, kind: ManaType, source: ObjId) -> Mana {
        let snow = self.chars(source).supertypes.contains(Supertype::Snow);
        Mana { kind, source, snow, rider: None, keep: None }
    }

    /// With "the chosen type" filled in, since the mana can outlast its source. [CR 106.6]
    pub(crate) fn settled_spending(&self, on: &[Spending], s: &Scope) -> Vec<Spending> {
        let settle = |f: &Filter| match f {
            Filter::Chosen(slot) => self.chosen_quality(slot, s),
            f => f.clone(),
        };
        let all = |v: &Vec<Filter>| v.iter().map(settle).collect();
        on.iter()
            .map(|on| match on {
                Spending::Cast(v) => Spending::Cast(all(v)),
                Spending::Activate(v) => Spending::Activate(all(v)),
                Spending::Except(e) => {
                    let one = self.settled_spending(std::slice::from_ref(e), s);
                    Spending::Except(Box::new(one.into_iter().next().expect("there is one")))
                }
            })
            .collect()
    }
    /// Whether this is what mana from `source` is about. [CR 106.6]
    pub(crate) fn is_spent_on(&self, on: &Spending, m: &Mana, s: &Scope) -> bool {
        let filters = match (on, s.paying) {
            (Spending::Except(not), _) => return !self.is_spent_on(not, m, s),
            (Spending::Cast(f), Paying::Cast)
            | (Spending::Activate(f), Paying::Activate { .. }) => f,
            _ => return false,
        };
        self.has_qualities(s.source.into(), filters, &Scope::new(m.source, s.you))
    }
    /// Whether it may be spent on this. [CR 106.6]
    pub(crate) fn may_spend(&self, m: &Mana, s: &Scope) -> bool {
        m.rider
            .as_ref()
            .is_none_or(|r| r.only.is_empty() || r.only.iter().any(|on| self.is_spent_on(on, m, s)))
    }

    /// The types there are to choose among. [CR 106.5]
    pub(crate) fn palette(&self, p: &Palette, s: &Scope) -> Vec<ManaType> {
        self.palette_with(p, s, &mut Producers::new())
    }
    /// The same, going on from what has been worked out before in this state.
    pub(crate) fn palette_with(
        &self,
        p: &Palette,
        s: &Scope,
        known: &mut Producers,
    ) -> Vec<ManaType> {
        let colors = || <Color as Flag>::ALL.iter().copied();
        match p {
            Palette::These(v) => v.clone(),
            Palette::AnyColor => colors().map(ManaType::from).collect(),
            Palette::CommanderIdentity => {
                let all = self.identity(s.you).unwrap_or_default();
                all.iter().map(ManaType::from).collect()
            }
            Palette::Chosen(slot) => match self.chosen(slot, s) {
                Some(Chosen::Word(Word::Color(c))) => vec![(*c).into()],
                _ => vec![],
            },
            Palette::Circled => self.chars(s.source).circled.iter().map(|c| (*c).into()).collect(),
            Palette::Triggering => {
                let made = |k: &ManaType| s.cause.mana.contains(k);
                <ManaType as Flag>::ALL.iter().copied().filter(made).collect()
            }
            Palette::ColorsOf(r) => {
                let objects: Vec<_> =
                    self.refs(r, s).into_iter().filter_map(Entity::object).collect();
                let some = |c: &Color| objects.iter().any(|o| self.chars(*o).colors.contains(*c));
                colors().filter(some).map(ManaType::from).collect()
            }
            Palette::CouldProduce { what, colors_only } => {
                let from: Vec<_> =
                    self.refs(what, s).into_iter().filter_map(Entity::object).collect();
                self.find_producers(&from, known);
                could_be(&from, *colors_only, known).iter().collect()
            }
        }
    }

    /// Work out what these permanents could produce, and those they depend on. Begin
    /// with what each makes by itself, and go on until nothing changes, so that those
    /// that depend only on each other make nothing. [CR 106.7]
    fn find_producers(&self, ids: &[ObjId], known: &mut Producers) {
        let mut todo = ids.to_vec();
        let mut changed = false;
        while let Some(id) = todo.pop() {
            if !known.contains_key(&id) {
                let p = self.producer(id, known);
                todo.extend(p.from.iter().flat_map(|(from, _)| from));
                known.insert(id, p);
                changed = true;
            }
        }
        while changed {
            changed = false;
            for id in known.keys().copied().collect::<Vec<_>>() {
                let mut makes = known[&id].makes;
                for (from, colors_only) in &known[&id].from {
                    makes.extend(could_be(from, *colors_only, known).iter());
                }
                changed |= makes != known[&id].makes;
                known.get_mut(&id).expect("it is there").makes = makes;
            }
        }
    }
    /// The abilities of a permanent, whatever they cost.
    fn producer(&self, id: ObjId, known: &mut Producers) -> Producer {
        let c = self.chars(id);
        let o = self.obj(id);
        let s = Scope::new(id, o.controller.unwrap_or(o.owner));
        let mut out = Producer { makes: EnumSet::EMPTY, from: vec![] };
        let tapped = c.activated().map(|(_, a)| (&a.body, a.cost.contains(&Cost::Tap)));
        for (body, taps) in tapped.chain(c.triggered().map(|(_, a)| (&a.body, false))) {
            let (mut one, count) = self.produced_by(body, &s, known);
            if taps && count > 0 {
                self.replace_what_is_produced(&mut one, id, &s, count, known);
            }
            out.makes.extend(one.makes.iter());
            out.from.extend(one.from);
        }
        out
    }
    /// The effects that say what is produced instead when this is tapped for that much mana. All of
    /// them apply, in any order, and what the last one says is what is produced. [CR 106.7, 106.12b]
    fn replace_what_is_produced(
        &self,
        made: &mut Producer,
        id: ObjId,
        s: &Scope,
        mut count: usize,
        known: &mut Producers,
    ) {
        let mut all = vec![];
        for w in self.working(&[Has::Replace]) {
            let Ability::Replace(r) = w.ability else { continue };
            let Would::Mana { from, who, at_least } = &r.would else { continue };
            let scope = w.scope();
            let applies = self.ref_players(who, &scope).contains(&s.you)
                && self.has_qualities(id.into(), from, &scope)
                && r.only_if.as_ref().is_none_or(|c| self.holds(c, &scope));
            if applies {
                for does in &r.does {
                    if let Instead::ManaTimes(n) = does {
                        count *= *n as usize;
                    }
                }
                all.push((*at_least, &r.does, scope));
            }
        }
        let mut instead: Option<Producer> = None;
        for (_, does, scope) in all.iter().filter(|x| count >= x.0 as usize) {
            for (palette, chosen) in does.iter().flat_map(Instead::mana_instead) {
                let to = instead.get_or_insert(Producer { makes: EnumSet::EMPTY, from: vec![] });
                match palette {
                    _ if chosen => to.makes.extend(self.palette(&Palette::AnyColor, scope)),
                    Palette::CouldProduce { what, colors_only } => {
                        let from = self.refs(what, scope).into_iter().filter_map(Entity::object);
                        to.from.push((from.collect(), *colors_only));
                    }
                    _ => to.makes.extend(self.palette_with(palette, scope, known)),
                }
            }
        }
        if let Some(instead) = instead {
            *made = instead;
        }
    }
    /// What this adds and how much, before anything replaces it.
    fn produced_by(&self, body: &Body, s: &Scope, known: &mut Producers) -> (Producer, usize) {
        let mut todo: Vec<&Effect> = body.all_effects().collect();
        let mut out = Producer { makes: EnumSet::EMPTY, from: vec![] };
        let mut n = 0;
        while let Some(e) = todo.pop() {
            match e {
                Effect::AddMana(v) | Effect::AddManaTo { mana: v, .. } => {
                    n += v.len();
                    out.makes.extend(v.iter().copied());
                }
                Effect::AddManaOf { choices, count, .. } if self.count(count, s) > 0 => {
                    n += self.count(count, s);
                    if let Palette::CouldProduce { what, colors_only } = choices {
                        let from = self.refs(what, s).into_iter().filter_map(Entity::object);
                        out.from.push((from.collect(), *colors_only));
                    } else {
                        out.makes.extend(self.palette_with(choices, s, known));
                    }
                }
                Effect::If { cond, then, or_else } => {
                    todo.extend(if self.holds(cond, s) { &**then } else { &**or_else });
                }
                _ => todo.extend(e.nested()),
            }
        }
        (out, n)
    }

    pub(crate) fn holds(&self, c: &Condition, s: &Scope) -> bool {
        match c {
            Condition::Compare(a, cmp, b) => {
                cmp.holds(self.value(a, s, None), self.value(b, s, None))
            }
            Condition::Exists(f) => !self.find(f, s).is_empty(),
            Condition::Is(r, f) => {
                let v = self.refs(r, s);
                !v.is_empty() && v.iter().all(|e| self.has_qualities(*e, f, s))
            }
            Condition::HasActivated(r, word) => {
                let who = self.ref_players(r, s);
                self.turn.activated.iter().any(|(p, w)| who.contains(p) && w.is(*word))
            }
            Condition::Discarded(r) => {
                self.ref_players(r, s).into_iter().any(|p| self.player(p).discarded)
            }
            // [CR 607.2i, 607.4]
            Condition::Paid(name) => self.times_paid(name, s) > 0,
            Condition::IsResolving(what) => {
                let now = self.resolving.filter(|o| self.present(*o).is_some());
                now.is_some_and(|o| self.ref_objects(what, s).contains(&o))
            }
            Condition::WasCast(by) => {
                let by = self.ref_players(by, s);
                let of = self.obj(s.source).announced.as_deref().and_then(|a| a.cast_by);
                of.is_some_and(|p| by.contains(&p))
            }
            Condition::HasHit(what) => self.turn.hits.iter().any(|h| {
                h.by == s.you && self.with_past(h).has_qualities(h.source.into(), what, s)
            }),
            // [CR 307.5a]
            Condition::CastAtOwnTime => {
                self.obj(s.source).announced.as_ref().is_some_and(|a| a.own_time)
            }
            Condition::WasCastFrom(z) => {
                let o = self.obj(s.source);
                // It isn't a spell yet, but would be cast from there.
                let about_to = s.paying == Paying::Cast && o.zone != Zone::Stack;
                let from = o.announced.as_deref().and_then(|a| a.cast_from);
                from.or(about_to.then_some(o.zone)) == Some(*z)
            }
            Condition::Chose(slot, word) => {
                matches!(self.chosen(slot, s), Some(Chosen::Named(w)) if w == word)
            }
            Condition::TurnOf(r) => self.ref_players(r, s).into_iter().any(|p| self.has_turn(p)),
            Condition::During(step) => self.turn.step == *step,
            Condition::Combat { during, before, after } => {
                before.is_none_or(|step| self.is_before(step, *during))
                    && after.is_none_or(|step| self.is_after(step, *during))
                    && (!during || self.turn.step.is_combat())
            }
            Condition::SorceryTime(who) => {
                self.ref_players(who, s).into_iter().any(|p| self.is_sorcery_time(p))
            }
            Condition::Was(d) => {
                let a = self.obj(s.source).announced.as_deref();
                a.is_some_and(|a| a.was.contains(*d))
            }
            Condition::HasDone(who, acts) => {
                let who = self.ref_players(who, s);
                let done = |p, act: &Act| self.turn.done.contains(&(p, *act));
                who.into_iter().any(|p| acts.iter().all(|a| done(p, a)))
            }
            Condition::FirstOfItsName => {
                let c = self.chars(s.source);
                self.player(s.you).resolved.get(c.same_as.as_ref().unwrap_or(&c.name))
                    == Some(&false)
            }
            Condition::LeftNow { except } => {
                self.turn.left.iter().any(|t| except.iter().all(|x| !t.contains(x)))
            }
            Condition::CastNow(k) => self.turn.cast_for.iter().any(|w| w.is(*k)),
            Condition::After(step) => {
                let begun = &self.turn.begun;
                begun.iter().position(|s| s.step == *step).is_some_and(|i| i + 1 < begun.len())
            }
            Condition::Completed(r, name) => {
                self.ref_players(r, s).iter().any(|p| self.player(*p).completed.contains(name))
            }
            Condition::Time(t) => self.time == Some(*t),
            Condition::FirstCombat => {
                self.turn.step.is_combat() && self.first_combat() == Some(self.turn.phase)
            }
            Condition::AnyOf(v) => v.iter().any(|c| self.holds(c, s)),
            Condition::AllOf(v) => v.iter().all(|c| self.holds(c, s)),
            Condition::Not(c) => !self.holds(c, s),
        }
    }

    /// All players and objects matching, players first.
    /// This number of each of them that has it.
    fn stats(&self, stat: Stat, r: &Ref, s: &Scope) -> impl Iterator<Item = i32> {
        self.refs(r, s).into_iter().filter_map(move |e| match (stat, e) {
            (Stat::Life, Entity::Player(p)) => Some(self.player(p).life),
            (Stat::Power, Entity::Object(o)) => self.chars(o).power,
            (Stat::Toughness, Entity::Object(o)) => self.chars(o).toughness,
            (Stat::ManaValue, Entity::Object(o)) => Some(self.mana_value(o)),
            _ => None,
        })
    }

    pub(crate) fn find(&self, filters: &[Filter], s: &Scope) -> Vec<Entity> {
        let mut out: Vec<Entity> = self
            .apnap()
            .map(Entity::Player)
            .filter(|p| self.has_qualities(*p, filters, s))
            .collect();
        let mut look = vec![];
        zones(filters, &mut look);
        if look.is_empty() {
            look.push(Zone::Battlefield);
        }
        for z in look {
            let lists: Vec<&[ObjId]> = match z {
                Zone::Library
                | Zone::Hand
                | Zone::Graveyard
                | Zone::Outside
                | Zone::Attractions
                | Zone::Schemes => self.apnap().map(|p| self.zone(z, p)).collect(),
                // There may be only one. [CR 901.15c]
                Zone::Planes => {
                    let mut decks: Vec<_> = self.apnap().map(|p| self.planar_deck_of(p)).collect();
                    decks.dedup();
                    decks.into_iter().map(|p| self.zone(z, p)).collect()
                }
                _ => vec![self.zone(z, s.you)],
            };
            let ids = lists.into_iter().flatten().map(|o| Entity::Object(*o));
            out.extend(ids.filter(|e| self.has_qualities(*e, filters, s)));
        }
        out
    }

    /// Whether a present object or player matches, zone included.
    pub(crate) fn matches(&self, e: Entity, filters: &[Filter], s: &Scope) -> bool {
        if let Entity::Player(p) = e
            && !self.is_playing(p)
        {
            return false;
        }
        if let Entity::Object(o) = e {
            let mut ok = vec![];
            zones(filters, &mut ok);
            let Some(o) = self.present(o) else { return false };
            if ok.is_empty() && o.zone != Zone::Battlefield {
                return false;
            }
        }
        self.has_qualities(e, filters, s)
    }

    /// Whether it matches, whatever zone it is in unless one is named. Uses
    /// last-known information for objects that have left.
    pub(crate) fn has_qualities(&self, e: Entity, filters: &[Filter], s: &Scope) -> bool {
        // A player matches only filters that speak of players.
        fn about_players(f: &Filter) -> bool {
            match f {
                Filter::Player
                | Filter::Opponent
                | Filter::Teammate
                | Filter::ActivePlayer
                | Filter::Defending
                | Filter::AnyTarget
                | Filter::This
                | Filter::Among(..)
                | Filter::Life(..)
                | Filter::Controls(..)
                | Filter::AttackedBy(..)
                | Filter::Holds(..)
                | Filter::SpellsCast(..)
                | Filter::SpellsCastLastTurn(..)
                | Filter::Designated(
                    crate::types::Designation::CitysBlessing
                    | crate::types::Designation::EnduringStory,
                ) => true,
                Filter::OneOf(v) | Filter::AllOf(v) => v.iter().any(about_players),
                _ => false,
            }
        }
        if e.player().is_some() && !filters.iter().any(about_players) {
            return false;
        }
        // For targets, choices, effects, and what triggers or is replaced alike.
        // [CR 801.4, 801.5a, 801.7, 801.7a, 801.8, 801.9, 801.10, 801.11, 801.13b]
        if !s.beyond && !self.reaches(s.you, s.source, e) {
            return false;
        }
        filters.iter().all(|f| self.quality(e, f, s))
    }

    fn quality(&self, e: Entity, f: &Filter, s: &Scope) -> bool {
        match f {
            Filter::OneOf(v) => return v.iter().any(|f| self.quality(e, f, s)),
            Filter::AllOf(v) | Filter::Bracketed(v) => {
                return v.iter().all(|f| self.quality(e, f, s));
            }
            Filter::Not(f) => return !self.quality(e, f, s),
            Filter::Among(r) => return self.refs(r, s).contains(&e),
            _ => {}
        }
        let id = match e {
            Entity::Player(p) => {
                return match f {
                    Filter::Player | Filter::AnyTarget => true,
                    // It has the ability itself. [CR 702.11c]
                    Filter::This => s.bearer == Some(p),
                    Filter::Life(cmp, v) => cmp.holds(self.player(p).life, self.value(v, s, None)),
                    Filter::Controls(what, cmp, v) => {
                        let theirs = self.controlled_by(p);
                        let n = theirs.filter(|o| self.has_qualities((*o).into(), what, s)).count();
                        cmp.holds(n as i32, self.value(v, s, None))
                    }
                    Filter::HasCounter(None) => !self.player(p).counters.is_empty(),
                    Filter::HasCounter(Some(kind)) => self.player(p).counters.contains_key(kind),
                    Filter::Designated(d) => self.player(p).designations.contains(*d),
                    Filter::SpellsCast(cmp, n) => cmp.holds(self.spells_cast(p) as i32, *n),
                    Filter::SpellsCastLastTurn(cmp, n) => {
                        let theirs = self.turn.cast_before.iter().filter(|by| **by == p);
                        cmp.holds(theirs.count() as i32, *n)
                    }
                    // [CR 102.2, 102.3]
                    Filter::Opponent => self.are_opponents(s.you, p),
                    Filter::Teammate => self.are_teammates(s.you, p),
                    Filter::ActivePlayer => self.is_active(p),
                    // [CR 506.2, 802.2]
                    Filter::Defending => self.is_defending(p),
                    // [CR 726.5]
                    Filter::Holds(title) => self.titles.get(title) == Some(&p),
                    // [CR 702.121a]
                    Filter::AttackedBy(r) => {
                        let by = self.ref_players(r, s);
                        self.turn.attacked.iter().any(|a| {
                            a.phase == self.turn.phase
                                && a.target == Entity::Player(p)
                                && by.contains(&a.by)
                        })
                    }
                    _ => false,
                };
            }
            Entity::Object(id) => id,
        };
        let (o, c) = (self.obj(id), self.chars(id));
        let is_ability = matches!(o.kind, ObjKind::Ability(_));
        match f {
            Filter::OneOf(_)
            | Filter::AllOf(_)
            | Filter::Bracketed(_)
            | Filter::Not(_)
            | Filter::Among(_)
            | Filter::Player
            | Filter::Opponent
            | Filter::Teammate
            | Filter::ActivePlayer
            | Filter::Defending
            | Filter::Life(..)
            | Filter::Controls(..)
            | Filter::SpellsCast(..)
            | Filter::SpellsCastLastTurn(..)
            | Filter::AttackedBy(..)
            | Filter::Holds(..)
            | Filter::Spared => false,
            // [CR 115.4]
            Filter::AnyTarget => {
                o.zone == Zone::Battlefield
                    && [CardType::Creature, CardType::Planeswalker, CardType::Battle]
                        .into_iter()
                        .any(|t| c.is(t))
            }
            Filter::In(Zone::Outside) => o.zone == Zone::Outside && self.may_come_in(o),
            Filter::In(z) => o.zone == *z,
            // [CR 205.2b, 205.2c, 300.2]
            Filter::Type(t) => c.is(*t),
            // [CR 205.4c, 205.4g, 305.8]
            Filter::Supertype(t) => c.supertypes.contains(*t),
            Filter::Subtype(t) => c.subtypes.contains(t),
            // Other colors don't matter. [CR 608.2j]
            Filter::Color(x) => c.colors.contains(*x),
            Filter::Colorless => c.colors.is_empty(),
            Filter::SharesColor(r) => {
                let with = self.refs(r, s).into_iter().filter_map(Entity::object);
                let mut with = with.map(|o| self.chars(o).colors);
                with.any(|colors| colors.iter().any(|x| c.colors.contains(x)))
            }
            Filter::SharesCreatureType(r) => {
                let with = self.refs(r, s).into_iter().filter_map(Entity::object);
                let mut with = with.map(|o| self.chars(o));
                let mine = || c.subtypes.iter().filter(|t| t.kind() == SubtypeKind::Creature);
                with.any(|o| mine().any(|t| o.subtypes.contains(t)))
            }
            Filter::CanGetCounters => self.can_get(id.into()),
            Filter::Has(k) => {
                let though = s.as_though.iter().find(|(o, x, _)| (o, x) == (&id, k));
                though.map_or_else(|| c.with(*k), |t| t.2)
            }
            Filter::Multicolored => c.colors.len() > 1,
            // An object without a name shares it with nothing. [CR 201.2a]
            Filter::Named(name) => self.has_name(c, name),
            Filter::FirstPrintedIn(set) => c.names().any(|n| set.has(n)),
            Filter::HostFor(r) => {
                let mut what = self.refs(r, s).into_iter().filter_map(Entity::object);
                what.any(|o| self.can_attach(o, id.into(), s.you))
            }
            Filter::Chosen(slot) => match self.chosen(slot, s) {
                Some(Chosen::Word(Word::Color(x))) => c.colors.contains(*x),
                Some(Chosen::Word(Word::Subtype(t))) => c.subtypes.contains(t),
                Some(Chosen::Named(name)) => c.is_named(name),
                Some(Chosen::Copy(_) | Chosen::Sector(_)) | None => false,
            },
            Filter::OtherNameThan(r) => {
                let mut others = self.refs(r, s).into_iter().filter_map(Entity::object);
                let same = |o| self.chars(o).names().any(|n| c.names().any(|m| m == n));
                c.names().next().is_some() && !others.any(same)
            }
            Filter::NameOf(r) => {
                let names = self.refs(r, s).into_iter().filter_map(Entity::object);
                names.into_iter().any(|o| self.chars(o).names().any(|n| c.names().any(|m| m == n)))
            }
            Filter::ManaSpent(cmp, n) => {
                let spent = o.announced.as_ref().map_or(0, |a| a.spent.len());
                cmp.holds(spent as i32, *n)
            }
            Filter::Spell => o.zone == Zone::Stack && !is_ability,
            Filter::TriggeredAbility => matches!(&o.kind, ObjKind::Ability(a) if a.triggered),
            Filter::ActivatedAbility => matches!(&o.kind, ObjKind::Ability(a) if !a.triggered),
            Filter::ControlledBy(r) => {
                o.controller.is_some_and(|p| self.ref_players(r, s).contains(&p))
            }
            Filter::OwnedBy(r) => self.ref_players(r, s).contains(&o.owner),
            Filter::Tapped => o.tapped,
            Filter::Untapped => !o.tapped,
            Filter::Goaded => c.goaded_by != PlayerSet::NONE,
            Filter::EnteredNow => self.entered_now(o),
            Filter::Designated(d) => c.designations.contains(*d),
            Filter::BasePower(cmp, v) => {
                c.base_power_toughness().0.is_some_and(|p| cmp.holds(p, self.value(v, s, None)))
            }
            Filter::BaseToughness(cmp, v) => {
                c.base_power_toughness().1.is_some_and(|t| cmp.holds(t, self.value(v, s, None)))
            }
            Filter::FaceDown => o.face_down.is_some(),
            Filter::Bestowed => o.is_bestowed(),
            Filter::HasMorph => {
                c.abilities.iter().any(|a| matches!(a, Ability::Morph { disguise: false, .. }))
            }
            Filter::Printed(like) => self.like_with(id, self.own_chars(o).clone(), like, s),
            Filter::Copiable(like) => self.like_with(id, self.base_chars(o).clone(), like, s),
            Filter::BandedWith(r) => self
                .refs(r, s)
                .into_iter()
                .filter_map(Entity::object)
                .any(|o| o != id && self.band(o).contains(&id)),
            Filter::Attacking => self.turn.attackers.iter().any(|a| a.obj == id),
            Filter::Blocking => self.turn.blockers.contains(&id),
            Filter::ChosenToAttack => self.is_chosen_to_attack(id),
            Filter::SummoningSick => self.is_summoning_sick(id),
            Filter::Paired => o.paired.is_some(),
            Filter::AttackingWhom(r) => {
                let whom = self.refs(r, s);
                let at = |t: Entity| whom.contains(&t);
                self.turn.attackers.iter().any(|a| a.obj == id && a.target.is_some_and(at))
            }
            Filter::Blocked | Filter::Unblocked => {
                let blocked = Some(*f == Filter::Blocked);
                self.turn.attackers.iter().any(|a| a.obj == id && a.blocked == blocked)
            }
            Filter::BlockedByWhat(r) => {
                let what = self.refs(r, s);
                let mut all = self.turn.attackers.iter().filter(|a| a.obj == id);
                all.any(|a| a.blockers.iter().any(|b| what.contains(&(*b).into())))
            }
            Filter::MadeFor(r) => {
                let who = self.ref_players(r, s);
                self.turn.made_for.iter().any(|(o, p)| *o == id && who.contains(p))
            }
            Filter::BlockingWhat(r) => {
                let what = self.refs(r, s);
                let mut all = self.turn.attackers.iter();
                all.any(|a| a.blockers.contains(&id) && what.contains(&a.obj.into()))
            }
            Filter::Attacked => self.turn.attacked.iter().any(|a| a.obj == id),
            Filter::AttackedWhom(r) => {
                let whom = self.refs(r, s);
                self.turn.attacked.iter().any(|a| a.obj == id && whom.contains(&a.target))
            }
            Filter::ProtectedBy(r) => {
                o.protector.is_some_and(|p| self.ref_players(r, s).contains(&p))
            }
            Filter::Topmost(like) => {
                let last = self.zone(o.zone, o.owner).iter().rev().find(|x| {
                    self.matches(
                        Entity::Object(**x),
                        &[&[Filter::In(o.zone)][..], like].concat(),
                        s,
                    )
                });
                last == Some(&id)
            }
            Filter::NewSinceUpkeep => {
                o.controller.is_some_and(|p| o.controlled_since > self.player(p).last_upkeep_began)
            }
            Filter::Given => unreachable!("only in templates"),
            Filter::TappedFor(act, r) => {
                let to = self.refs(r, s);
                let mut all = self.turn.worked.iter();
                all.any(|(a, o, x)| {
                    a == act && *o == id && x.is_some_and(|x| to.contains(&x.into()))
                })
            }
            Filter::DiscardedNow => {
                let mut all = self.turn.discarded.iter();
                all.any(|d| self.follow(*d) == id)
            }
            Filter::HadToAttack => {
                let phase = self.turn.phase;
                self.turn.attacked.iter().any(|a| a.obj == id && a.had_to && a.phase == phase)
            }
            Filter::NoAbilities => c.abilities.is_empty(),
            Filter::Power(cmp, v) => c.power.is_some_and(|p| cmp.holds(p, self.value(v, s, None))),
            Filter::Toughness(cmp, v) => {
                c.toughness.is_some_and(|t| cmp.holds(t, self.value(v, s, None)))
            }
            Filter::WordsInName(cmp, v) => {
                cmp.holds(crate::stickers::words(&c.name) as i32, self.value(v, s, None))
            }
            Filter::TougherThanStrong => c.toughness.unwrap_or(0) > c.power.unwrap_or(0),
            Filter::InSector(slot) => match self.chosen(slot, s) {
                Some(Chosen::Sector(x)) => o.sector == Some(*x),
                _ => false,
            },
            Filter::Historic => c.is_historic(),
            Filter::Outlaw => c.is_outlaw(),
            Filter::SetAsideFor(name) => o.owner == s.you && o.set_aside.as_ref() == Some(name),
            Filter::NotedColor(card) => self
                .words_noted(s.you, card)
                .any(|w| c.colors.iter().any(|x| format!("{x:?}") == **w)),
            Filter::NotedName(card) => self.words_noted(s.you, card).any(|w| self.has_name(c, w)),
            Filter::NotedType(card) => {
                let is = |w: &std::sync::Arc<str>| c.subtypes.iter().any(|t| t.to_string() == **w);
                self.words_noted(s.you, card).any(is)
            }
            Filter::Worthy => c.is_worthy(),
            Filter::Modified => self.is_modified(id),
            Filter::ActivatedNow => self.turn.sources.contains(&id),
            Filter::Stickered(None) => !o.stickers.is_empty(),
            Filter::Stickered(Some(k)) => self.stickers_on(id).any(|s| s.what.kind() == *k),
            Filter::LitUp(v) => {
                let n = self.value(v, s, None);
                c.lights.iter().any(|l| i32::from(*l) == n)
            }
            Filter::ManaValue(cmp, v) => cmp.holds(self.mana_value(id), self.value(v, s, None)),
            Filter::EvenManaValue => self.mana_value(id) % 2 == 0,
            Filter::HasX => c.mana_cost.as_ref().is_some_and(|m| m.0.contains(&ManaSymbol::X)),
            Filter::HasCounter(None) => !o.counters.is_empty(),
            Filter::HasCounter(Some(kind)) => o.counters.contains_key(kind),
            Filter::Token => o.kind.is_token(),
            Filter::Commander => !self.commanders_in(o).is_empty(),
            Filter::CastFrom(z) => o.announced.as_deref().and_then(|a| a.cast_from) == Some(*z),
            Filter::HasAdventure => self.has_inset(o, c, Layout::Adventure, "Adventure"),
            Filter::HasOmen => self.has_inset(o, c, Layout::Omen, "Omen"),
            Filter::HasPrepareSpell => self.has_inset(o, c, Layout::Prepare, ""),
            Filter::PrepareSpell => o.zone == Zone::Stack && c.prepare,
            Filter::Prepared => o.zone == Zone::Battlefield && o.prepared.is_some(),
            Filter::Transformed => self.is_transformed(o),
            Filter::SpellCopy => matches!(o.kind, ObjKind::Copy(_)),
            Filter::TargetCount(cmp, n) => {
                o.zone == Zone::Stack && cmp.holds(targets_of(o).count() as i32, *n)
            }
            Filter::Targets(f) => {
                let there = |e: &Entity| e.object().is_none_or(|o| self.present(o).is_some());
                o.zone == Zone::Stack
                    && targets_of(o).any(|t| there(&t) && self.has_qualities(t, f, s))
            }
            // [CR 115.9c]
            Filter::TargetsOnly(f) => {
                let mut all: Vec<_> = targets_of(o).collect();
                all.sort();
                all.dedup();
                let there = |e: Entity| e.object().is_none_or(|o| self.present(o).is_some());
                o.zone == Zone::Stack
                    && matches!(all[..], [t] if there(t) && self.has_qualities(t, f, s))
            }
            Filter::AttachedTo(f) => o.attached.is_some_and(|h| self.has_qualities(h, f, s)),
            Filter::This => id == s.source && s.bearer.is_none(),
            // [CR 702.16k]
            Filter::BelongsTo(r) => {
                self.ref_players(r, s).contains(&o.controller.unwrap_or(o.owner))
            }
            // [CR 613.7e, 701.3c, 702.16p]
            Filter::OlderThan(r) => {
                let mut than = self.refs(r, s).into_iter().filter_map(Entity::object);
                than.any(|x| o.timestamp <= self.obj(x).timestamp)
            }
            Filter::Other => id != s.source,
        }
    }
}
