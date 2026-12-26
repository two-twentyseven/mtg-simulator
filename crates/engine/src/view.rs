//! Characteristics as the game currently sees them (CR 109.3, 613).
//!
//! These start from the printed values and what the rules grant, such as the mana
//! abilities of basic land types; `layers` applies the continuous effects.

use crate::{
    card::{
        Ability, Activated, Body, CardDef, Cost, Effect, Filter, Keyword, Other, Target, Triggered,
        When,
    },
    keywords::{self, Named},
    names::Names,
    shared::Shared,
    state::PlayerSet,
    types::{
        CardType, CardTypes, Color, ColorSet, Designations, ManaCost, ObjId, Subtype, Supertypes,
    },
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock};

/// Tells the abilities of an object apart while effects add and remove some.
/// Each instance is one of its own. [CR 113.2c]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct AbilityId {
    /// The timestamp of the effect that gave it, or 0 if it is its own. [CR 613.7a]
    pub at: u64,
    pub n: u16,
    /// The source of that effect: several objects can have the same timestamp.
    pub by: ObjId,
    /// Abilities of an object with the same number here were given to it together, and can
    /// be linked. [CR 607.1, 607.1a, 607.5]
    pub link: u64,
}

impl AbilityId {
    /// Of an ability that an effect gives. The two numbers make one that no other effect has.
    pub(crate) fn given(at: u64, n: u16, by: ObjId) -> Self {
        AbilityId { at, n, by, link: at << 32 | u64::from(by.0) }
    }
    pub const fn new(at: u64, n: u16) -> Self {
        AbilityId { at, n, by: ObjId(0), link: at }
    }
    /// Where the mana abilities of basic land types begin. [CR 305.6]
    /// Where rules text given by a text-changing effect begins. [CR 612.5]
    pub(crate) const TEXT: u16 = 0x4000;
    /// Where the effects of counters begin.
    pub(crate) const COUNTERS: u16 = 0xc000;
    pub(crate) const INTRINSIC: u16 = 0x8000;
}

/// "{T}: Add one mana of this color." [CR 305.6]
pub(crate) fn tap_for(color: Color) -> Ability {
    let effects = [Effect::AddMana(vec![color.into()])].into();
    let body = Body { effects, ..Body::default() };
    Ability::Activated(Arc::new(Activated::new(vec![Cost::Tap], Arc::new(body))))
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Chars {
    pub name: Arc<str>,
    /// Another name that counts as the same one. [CR 201.3]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<Arc<str>>,
    /// Names that it has as well. [CR 612.7]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) more_names: Option<Arc<Names>>,
    /// These are the characteristics of a prepare spell. [CR 723.2a, 723.3d]
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub prepare: bool,
    /// The numbers that are lit up on an Attraction. [CR 718.1]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<u8>,
    /// The colors circled on it. [CR 207.5]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circled: Vec<Color>,
    pub mana_cost: Option<ManaCost>,
    pub colors: ColorSet,
    pub supertypes: Supertypes,
    pub types: CardTypes,
    pub subtypes: Shared<Subtype>,
    pub abilities: Shared<Ability>,
    /// Which each of the abilities is, if effects have changed them.
    pub(crate) ids: Option<Vec<AbilityId>>,
    /// When it began to be a copy, or 0. Its own abilities are from then. [CR 613.7a]
    pub(crate) since: u64,
    /// Abilities that nothing can give it. [CR 113.11]
    pub(crate) cant_have: Vec<Keyword>,
    /// Who has goaded it. [CR 701.15b, 701.15c]
    pub goaded_by: PlayerSet,
    pub designations: Designations,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    /// Before anything was added to them or they were switched, if that has happened.
    /// [CR 208.4a, 208.4b]
    pub(crate) base: Option<(Option<i32>, Option<i32>)>,
    /// [CR 306.5]
    pub loyalty: Option<i32>,
    pub defense: Option<i32>,
    /// Of a vanguard. [CR 211.1, 212.1]
    #[serde(default, skip_serializing_if = "crate::card::is_unmodified")]
    pub hand_modifier: i32,
    #[serde(default, skip_serializing_if = "crate::card::is_unmodified")]
    pub life_modifier: i32,
    /// What else this object could be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<Arc<Sides>>,
}

/// How the sets of characteristics of one object belong together.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Layout {
    /// The faces of a nonmodal double-faced object. [CR 712.2]
    Back,
    /// The faces of a modal one. [CR 712.3]
    Modal,
    /// [CR 716.2]
    Adventure,
    /// [CR 721.2]
    Omen,
    /// [CR 723.2]
    Prepare,
    /// The halves, each by itself. The object's own characteristics are both combined.
    /// [CR 709.4]
    Split,
    /// [CR 719.2]
    Prototype,
    /// The one that a flipped permanent has. [CR 710.1b, 710.2]
    Flip,
    /// The halves by themselves, and what a permanent has while both are locked. [CR 709.5]
    Room,
}
impl Layout {
    /// Whether it is double-faced. That isn't something that a copy has, unless it is made as one.
    /// [CR 707.8, 712.1]
    pub fn is_double_faced(self) -> bool {
        matches!(self, Layout::Back | Layout::Modal)
    }
    /// Whether the status or the designations of a permanent say which of them it has. Then all of
    /// them are among the copiable values. [CR 707.3, 709.5, 709.5b, 710.2]
    pub(crate) fn goes_by_status(self) -> bool {
        matches!(self, Layout::Flip | Layout::Room)
    }
    /// Whether what a spell was cast as is what the permanent will be. [CR 712.10, 719.3b]
    pub(crate) fn lasts(self) -> bool {
        self.is_double_faced() || self == Layout::Prototype
    }
}

/// The sets of characteristics besides the ordinary one: a back face, an Adventure, or the two
/// halves of a split card. `Object::side` says which is in use: 0 for the ordinary one, or n
/// for the nth of these.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Sides {
    pub layout: Layout,
    pub each: Vec<Arc<Chars>>,
    /// Of a token or a copy of a spell: its ordinary characteristics are those of the back face,
    /// which was up when it was made, and this is its front face. [CR 707.8a, 707.10g]
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub reversed: bool,
}
impl Sides {
    /// How many of them, from the first one, the object can be cast as.
    pub(crate) fn castable(&self) -> u8 {
        match self.layout {
            Layout::Flip | Layout::Prepare => 0, // [CR 723.3]
            Layout::Room => 2,
            _ => self.each.len() as u8,
        }
    }
    /// Give the abilities of the right half of a Room other numbers than those of the left half
    /// have, so that they stay the same ones whatever is unlocked.
    pub(crate) fn numbered(mut self) -> Self {
        if self.layout == Layout::Room {
            let first = self.each[0].abilities.len() as u16;
            let right = Arc::make_mut(&mut self.each[1]);
            let n = right.abilities.len() as u16;
            right.ids = Some((first..first + n).map(|n| AbilityId::new(right.since, n)).collect());
        }
        self
    }
}

impl Chars {
    /// Whether it is that of a nonmodal double-faced card. [CR 712.2]
    pub(crate) fn is_nonmodal(&self) -> bool {
        self.other.as_ref().is_some_and(|s| s.layout == Layout::Back)
    }
    /// The same as copiable values that something has since then.
    pub(crate) fn begun(mut self, since: u64) -> Self {
        self.since = since;
        // Abilities of several components are still linked only to those of the same one.
        // [CR 607.5, 702.140e]
        for (n, id) in self.ids.iter_mut().flatten().enumerate() {
            *id = AbilityId { at: since, n: n as u16, ..AbilityId::given(since, 0, id.by) };
        }
        if let Some(s) = self.other.as_ref().filter(|s| s.layout.goes_by_status()) {
            let each = s.each.iter().map(|c| Arc::new(Chars { since, ..(**c).clone() })).collect();
            self.other = Some(Arc::new(Sides { each, ..(**s).clone() }.numbered()));
        }
        self
    }
    /// With everything that is printed on the card, which is one card. [CR 709.2, 716.2c, 721.2c]
    /// [CR 709.4, 712.6, 716.2, 719.2, 721.2]
    pub fn of_card(def: &CardDef) -> Self {
        let own = Self::printed(def);
        let Some(other) = &def.other else { return own };
        let one = |d: &CardDef| vec![Arc::new(Self::printed(d))];
        let (layout, each) = match &**other {
            // Only the front face counts, unless they are melded, so there is nothing to turn to.
            // [CR 713.1b, 713.1c, 713.5, 713.5a, 713.5b]
            Other::Meld { .. } => return own,
            Other::Back(d) => (Layout::Back, one(d)),
            Other::Modal(d) => (Layout::Modal, one(d)),
            Other::Adventure(d) => (Layout::Adventure, one(d)),
            Other::Omen(d) => (Layout::Omen, one(d)),
            // [CR 723.2, 723.2b, 723.2c, 723.4]
            Other::Prepare(d) => {
                let spell = Chars { prepare: true, ..Self::printed(d) };
                (Layout::Prepare, vec![Arc::new(spell)])
            }
            Other::Split(d) => {
                let right = Self::printed(d);
                let both = own.combined(&right);
                let each = vec![Arc::new(own), Arc::new(right)];
                let sides = Sides { layout: Layout::Split, each, reversed: false };
                return Chars { other: Some(Arc::new(sides)), ..both };
            }
            // [CR 710.1a, 710.1b, 710.1c]
            Other::Flip(d) => {
                let bottom = Self::printed(d);
                let (mana_cost, colors) = (own.mana_cost.clone(), own.colors);
                (Layout::Flip, vec![Arc::new(Chars { mana_cost, colors, ..bottom })])
            }
            // [CR 709.5, 709.5a, 709.5b]
            Other::Room(d) => {
                let halves = [own.on_half(0), Self::printed(d).on_half(1)];
                let both = halves[0].combined(&halves[1]);
                let neither = Chars {
                    types: both.types,
                    supertypes: both.supertypes,
                    subtypes: both.subtypes.clone(),
                    ..Chars::none()
                };
                let each = halves.into_iter().chain([neither]).map(Arc::new).collect();
                let sides = Sides { layout: Layout::Room, each, reversed: false };
                return Chars { other: Some(Arc::new(sides.numbered())), ..both };
            }
            // [CR 719.3b, 719.5, 105.2]
            Other::Prototype { mana_cost, power, toughness } => {
                let def = CardDef {
                    mana_cost: Some(mana_cost.clone()),
                    power: Some(*power),
                    toughness: Some(*toughness),
                    ..def.clone()
                };
                (Layout::Prototype, one(&def))
            }
        };
        Chars { other: Some(Arc::new(Sides { layout, each, reversed: false })), ..own }
    }
    /// This half of a Room, with abilities that know which one they are on. [CR 709.5h]
    fn on_half(mut self, n: u8) -> Self {
        for a in &mut self.abilities {
            if let Ability::Triggered(t) = a
                && let When::UnlocksThis { half } = &mut Arc::make_mut(t).when
            {
                *half = n;
            }
        }
        self
    }
    /// Both halves of a split card together, this one the left. It has two names, which are
    /// told apart by " // ". A fused spell is this too, so that it does what the left half says first.
    /// [CR 702.102b, 702.102c, 702.102d, 709.4d]
    /// [CR 202.3d, 709.4, 709.4a, 709.4b, 709.4c]
    fn combined(&self, right: &Chars) -> Self {
        let costs = [&self.mana_cost, &right.mana_cost].into_iter().flatten();
        let symbols: Vec<_> = costs.flat_map(|c| c.0.iter().copied()).collect();
        let more = right.subtypes.iter().filter(|s| !self.subtypes.contains(s));
        Chars {
            name: format!("{} // {}", self.name, right.name).into(),
            mana_cost: (!symbols.is_empty()).then_some(ManaCost(symbols)),
            colors: self.colors.union(right.colors),
            types: self.types.union(right.types),
            supertypes: self.supertypes.union(right.supertypes),
            subtypes: self.subtypes.iter().chain(more).copied().collect(),
            abilities: [&self.abilities[..], &right.abilities[..]].concat().into(),
            ..self.clone()
        }
    }
    /// Whether this is one of its names. [CR 201.2, 709.4a]
    pub fn is_named(&self, name: &str) -> bool {
        let own = self.same_as.as_ref().unwrap_or(&self.name);
        !name.is_empty()
            && (&*self.name == name
                || own.split(" // ").any(|n| n == name)
                || self.more_names.as_ref().is_some_and(|all| all.contains(name)))
    }
    /// Its names; of those that are interchangeable, always the same one. [CR 201.2a, 201.3a, 709.4a]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let own = self.same_as.as_ref().unwrap_or(&self.name);
        let more = self.more_names.iter().flat_map(|all| all.iter().map(|n| &**n));
        own.split(" // ").filter(|n| !n.is_empty()).chain(more)
    }
    /// [CR 107.13]
    pub fn printed(def: &CardDef) -> Self {
        let mut abilities = keywords::printed(&def.abilities);
        // A land with a basic land type has a mana ability for it. [CR 305.6]
        if def.types.contains(CardType::Land) {
            let colors = def.subtypes.iter().filter_map(|s| s.basic_land_color());
            abilities.extend(colors.map(tap_for));
        }
        // [CR 310.12b]
        if def.subtypes.iter().any(|s| s.name() == "Siege") {
            static DEFEATED: LazyLock<Ability> = LazyLock::new(|| {
                ron::from_str(
                    "Triggered((when: LastCounterRemoved(kind: \"defense\", what: [This]), body: (
                        effects: [
                            Move(what: This, to: Exile, slot: Some(\"it\")),
                            CastFree(what: Slot(\"it\"), transformed: true),
                        ],
                    )))",
                )
                .expect("valid")
            });
            abilities.push(DEFEATED.clone());
        }
        Chars {
            name: def.name.clone(),
            same_as: def.same_as.clone(),
            more_names: None,
            lights: def.lights.first().cloned().unwrap_or_default(),
            circled: def.circled.clone(),
            prepare: false,
            mana_cost: def.mana_cost.clone(),
            // [CR 105.2, 105.2a, 105.2c, 202.2, 202.2a, 202.2b, 202.2c, 202.2d, 202.2e, 204.2]
            colors: def
                .mana_cost
                .as_ref()
                .map_or(ColorSet::EMPTY, ManaCost::colors)
                .union(def.color_indicator.unwrap_or_default()),
            supertypes: def.supertypes,
            types: def.types,
            subtypes: def.subtypes.clone().into(),
            abilities: abilities.into(),
            ids: None,
            since: 0,
            cant_have: vec![],
            goaded_by: PlayerSet::NONE,
            designations: Designations::EMPTY,
            power: def.power,
            toughness: def.toughness,
            base: None,
            loyalty: def.loyalty,
            defense: def.defense,
            hand_modifier: def.hand_modifier,
            life_modifier: def.life_modifier,
            other: None,
        }
    }

    pub(crate) fn keep_base(&mut self) {
        self.base.get_or_insert((self.power, self.toughness));
    }
    /// Base power and toughness. [CR 208.4b]
    pub fn base_power_toughness(&self) -> (Option<i32>, Option<i32>) {
        self.base.unwrap_or((self.power, self.toughness))
    }

    pub fn is(&self, t: CardType) -> bool {
        self.types.contains(t)
    }

    /// Of an ability on the stack: "no other characteristics". [CR 602.2a, 603.3]
    pub fn none() -> Self {
        Chars {
            name: "".into(),
            same_as: None,
            more_names: None,
            lights: vec![],
            circled: vec![],
            prepare: false,
            mana_cost: None,
            colors: ColorSet::EMPTY,
            supertypes: Supertypes::EMPTY,
            types: CardTypes::EMPTY,
            subtypes: vec![].into(),
            abilities: vec![].into(),
            ids: None,
            since: 0,
            cant_have: vec![],
            goaded_by: PlayerSet::NONE,
            designations: Designations::EMPTY,
            power: None,
            toughness: None,
            base: None,
            loyalty: None,
            defense: None,
            hand_modifier: 0,
            life_modifier: 0,
            other: None,
        }
    }

    /// Of something face down for which nothing else is listed: a 2/2 creature with no
    /// text, no name, no subtypes, and no mana cost. [CR 708.2a]
    pub fn face_down() -> Self {
        let types = [CardType::Creature].into_iter().collect();
        Chars { types, power: Some(2), toughness: Some(2), ..Self::none() }
    }

    /// The same with ward {2}: disguised or cloaked. [CR 701.58a, 702.168a]
    pub fn disguised() -> Self {
        static WARD: LazyLock<Vec<Ability>> =
            LazyLock::new(|| keywords::spelled_out(&[Named::ward(2)]));
        Chars { abilities: WARD.clone().into(), ..Self::face_down() }
    }

    /// Of an emblem. [CR 114.3]
    pub fn emblem(name: Option<Arc<str>>, abilities: &[Ability]) -> Self {
        Chars {
            name: name.unwrap_or_default(),
            abilities: keywords::spelled_out(abilities).into(),
            ..Self::none()
        }
    }

    pub(crate) fn ability_id(&self, i: usize) -> AbilityId {
        self.ids.as_ref().map_or(AbilityId::new(self.since, i as u16), |ids| ids[i])
    }
    /// Where the ability is now, if it still has it.
    pub(crate) fn position(&self, id: AbilityId) -> Option<usize> {
        (0..self.abilities.len()).find(|i| self.ability_id(*i) == id)
    }
    fn ids_mut(&mut self) -> &mut Vec<AbilityId> {
        let (n, at) = (self.abilities.len() as u16, self.since);
        self.ids.get_or_insert_with(|| (0..n).map(|n| AbilityId::new(at, n)).collect())
    }
    /// Unless it can't have it. [CR 113.11]
    pub(crate) fn gain(&mut self, a: Ability, id: AbilityId) {
        if self.cant_have.iter().any(|k| a.is(*k)) {
            return;
        }
        let means = a.means().to_vec();
        for (n, a) in (id.n..).zip(std::iter::once(a).chain(means)) {
            self.ids_mut().push(AbilityId { n, ..id });
            self.abilities.push(a);
        }
    }
    /// A keyword ability and what it means are lost together.
    pub(crate) fn lose(&mut self, which: impl Fn(AbilityId, &Ability) -> bool) {
        let ids = std::mem::take(self.ids_mut());
        let all = std::mem::take(&mut self.abilities);
        let (mut abilities, mut left) = (vec![], vec![]);
        for i in keywords::places(&all) {
            if !i.clone().any(|i| which(ids[i], &all[i])) {
                abilities.extend_from_slice(&all[i.clone()]);
                left.extend_from_slice(&ids[i]);
            }
        }
        (self.abilities, self.ids) = (abilities.into(), Some(left));
    }
    /// The keyword ability that the one here is what is meant by. [CR 702.29f]
    pub(crate) fn keyword_of(&self, i: usize) -> Option<Keyword> {
        let place = keywords::places(&self.abilities).find(|p| p.contains(&i))?;
        self.abilities[place.start].word()
    }

    /// Whether it has continuous effects on what is on the battlefield.
    pub(crate) fn has_statics(&self) -> bool {
        self.abilities.iter().any(|a| matches!(a, Ability::Static(_)))
    }

    /// Having it twice is the same.
    /// [CR 702.8b, 702.10d, 702.15f, 702.17c, 702.20c, 702.80d, 702.90f]
    pub fn has(&self, k: Keyword) -> bool {
        self.abilities.contains(&Ability::Keyword(k))
    }
    /// "With [keyword]": that or a variant of it. [CR 702.1d]
    pub fn with(&self, k: Keyword) -> bool {
        self.abilities.iter().any(|a| a.is(k))
    }

    /// [CR 202.3]
    pub fn mana_value(&self, x: u32) -> u32 {
        self.mana_cost.as_ref().map_or(0, |c| c.mana_value(x))
    }

    /// Activated abilities with their positions in the list of all abilities.
    pub fn activated(&self) -> impl Iterator<Item = (usize, &Arc<Activated>)> {
        self.abilities.iter().enumerate().filter_map(|(i, a)| match a {
            Ability::Activated(a) => Some((i, a)),
            _ => None,
        })
    }
    pub fn triggered(&self) -> impl Iterator<Item = (usize, &Arc<Triggered>)> {
        self.abilities.iter().enumerate().filter_map(|(i, a)| match a {
            Ability::Triggered(a) => Some((i, a)),
            _ => None,
        })
    }
    /// The instructions of an instant or sorcery, or the target of an Aura spell.
    /// [CR 113.3a, 115.1b, 303.4a]
    /// What it is announced with and does as it resolves, in this order.
    pub fn spells(&self) -> Vec<Arc<Body>> {
        let written = self.abilities.iter().enumerate().filter_map(|(i, a)| match a {
            Ability::Spell(b) => Some(b.given_with(self.ability_id(i).link)),
            _ => None,
        });
        let mut written: Vec<_> = written.collect();
        written.sort_by_key(|b| !b.first); // [CR 702.174j]
        if self.is_aura() {
            let what = self.enchants();
            let target = Target::one(what);
            let aura = Arc::new(Body { targets: vec![target], ..Body::default() });
            return std::iter::once(aura).chain(written).collect();
        }
        written
    }
    pub fn is_aura(&self) -> bool {
        self.types.contains(CardType::Enchantment) && self.subtypes.iter().any(|s| s.is_aura())
    }
    /// Whether it has this subtype.
    pub(crate) fn is_a(&self, subtype: &str) -> bool {
        self.subtypes.iter().any(|s| s.name() == subtype)
    }
    /// [CR 310.12]
    pub fn is_siege(&self) -> bool {
        self.is(CardType::Battle) && self.is_a("Siege")
    }
    /// All that its enchant abilities ask for. [CR 702.5c]
    pub(crate) fn enchants(&self) -> Vec<Filter> {
        let each = self.abilities.iter().filter_map(|a| match a {
            Ability::Enchant(f) => Some(&f[..]),
            _ => None,
        });
        each.flatten().cloned().collect()
    }
}
