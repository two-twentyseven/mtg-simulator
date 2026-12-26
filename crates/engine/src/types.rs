//! Vocabulary types: colors, mana, card types, and sets of them.

use crate::subtypes::SUBTYPES;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    hash::Hash,
    marker::PhantomData,
    str::FromStr,
    sync::{Arc, LazyLock},
};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        pub struct $name(pub $inner);
        impl $name {
            pub fn index(self) -> usize { self.0 as usize }
        }
    )*};
}

ids! {
    /// A seat in the game, in turn order.
    PlayerId(u8);
    /// A physical card. Fixed for the whole game.
    CardId(u32);
    /// An object. A card gets a new one whenever it changes zones (CR 400.7).
    ObjId(u32);
}

/// Something that can be targeted, dealt damage, and so on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Entity {
    Object(ObjId),
    Player(PlayerId),
}

impl Entity {
    pub fn object(self) -> Option<ObjId> {
        if let Entity::Object(o) = self { Some(o) } else { None }
    }
    pub fn player(self) -> Option<PlayerId> {
        if let Entity::Player(p) = self { Some(p) } else { None }
    }
}

impl From<PlayerId> for Entity {
    fn from(p: PlayerId) -> Self {
        Entity::Player(p)
    }
}
impl From<ObjId> for Entity {
    fn from(o: ObjId) -> Self {
        Entity::Object(o)
    }
}

/// An enum usable in an [`EnumSet`].
pub trait Flag: Copy + 'static {
    const ALL: &'static [Self];
    fn bit(self) -> u32;
}

/// A small set of enum values, stored as bits and serialised as a list.
pub struct EnumSet<T>(u32, PhantomData<T>);

impl<T: Flag> EnumSet<T> {
    pub const EMPTY: Self = EnumSet(0, PhantomData);

    pub fn of(items: &[T]) -> Self {
        items.iter().copied().collect()
    }
    pub fn insert(&mut self, item: T) {
        self.0 |= item.bit();
    }
    pub fn remove(&mut self, item: T) {
        self.0 &= !item.bit();
    }
    pub fn contains(self, item: T) -> bool {
        self.0 & item.bit() != 0
    }
    pub fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
    pub fn union(self, other: Self) -> Self {
        EnumSet(self.0 | other.0, PhantomData)
    }
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
    pub fn len(&self) -> usize {
        self.0.count_ones() as usize
    }
    pub fn iter(self) -> impl Iterator<Item = T> {
        T::ALL.iter().copied().filter(move |t| self.contains(*t))
    }
}

impl<T> Clone for EnumSet<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for EnumSet<T> {}
impl<T> PartialEq for EnumSet<T> {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0
    }
}
impl<T> Eq for EnumSet<T> {}
impl<T> Hash for EnumSet<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.hash(h);
    }
}
impl<T> Default for EnumSet<T> {
    fn default() -> Self {
        EnumSet(0, PhantomData)
    }
}
impl<T: Flag> FromIterator<T> for EnumSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(it: I) -> Self {
        let mut s = Self::EMPTY;
        it.into_iter().for_each(|t| s.insert(t));
        s
    }
}
impl<T: Flag> Extend<T> for EnumSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, it: I) {
        it.into_iter().for_each(|t| self.insert(t));
    }
}
impl<T: Flag + fmt::Debug> fmt::Debug for EnumSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}
impl<T: Flag + Serialize> Serialize for EnumSet<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}
impl<'de, T: Flag + Deserialize<'de>> Deserialize<'de> for EnumSet<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Vec::<T>::deserialize(d)?.into_iter().collect())
    }
}

macro_rules! flags {
    ($($(#[$doc:meta])* $name:ident { $($v:ident),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
        pub enum $name { $($v),* }
        impl Flag for $name {
            const ALL: &'static [Self] = &[$($name::$v),*];
            fn bit(self) -> u32 { 1 << self as u32 }
        }
    )*};
}

flags! {
    /// The five colors, in WUBRG order. [CR 105.1]
    Color { White, Blue, Black, Red, Green }

    /// The six types of mana. [CR 106.1b]
    ManaType { White, Blue, Black, Red, Green, Colorless }

    /// [CR 205.2a, 300.1]
    CardType {
        Artifact, Battle, Conspiracy, Creature, Dungeon, Enchantment, Instant, Kindred, Land,
        Phenomenon, Plane, Planeswalker, Scheme, Sorcery, Vanguard,
    }

    /// [CR 205.4a]
    Supertype { Basic, Legendary, Ongoing, Snow, World }

    /// Something a permanent can be that isn't a characteristic, and that isn't copied.
    /// [CR 701.37b, 701.54b, 701.60b, 701.64b, 702.112b, 702.171b, 720.3b]
    Designation { Monstrous, Suspected, Harnessed, Renowned, Embalmed, Saddled, Foretold, Plotted, Warped, RingBearer, Solved, CitysBlessing, EnduringStory }
}

pub type ColorSet = EnumSet<Color>;
pub type CardTypes = EnumSet<CardType>;
pub type Supertypes = EnumSet<Supertype>;
pub type Designations = EnumSet<Designation>;

impl Color {
    pub fn letter(self) -> char {
        ['W', 'U', 'B', 'R', 'G'][self as usize]
    }
    fn from_letter(c: &str) -> Option<Color> {
        Color::ALL.iter().copied().find(|x| c.len() == 1 && c.starts_with(x.letter()))
    }
}

impl From<Color> for ManaType {
    fn from(c: Color) -> Self {
        ManaType::ALL[c as usize]
    }
}

impl CardTypes {
    /// The types a permanent can have. [CR 110.4, 110.4a, 110.4b, 300.2b, 301.2, 302.2, 308.1, 403.3]
    pub fn is_permanent(self) -> bool {
        use CardType::*;
        self.intersects(EnumSet::of(&[Artifact, Battle, Creature, Enchantment, Land, Planeswalker]))
    }
}

/// What a creature is assigned to while there is a space sculptor. [CR 702.158b]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sector {
    Alpha,
    Beta,
    Gamma,
}

/// Which card type a subtype belongs to. Instants and sorceries share `Spell`,
/// creatures and kindreds share `Creature`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum SubtypeKind {
    Artifact,
    Enchantment,
    Land,
    Planeswalker,
    Spell,
    Creature,
    Plane,
    Dungeon,
    Battle,
}

impl SubtypeKind {
    /// Whether an object with these card types can have such subtypes. Vanguards, schemes, and
    /// conspiracies have none at all. [CR 205.1a, 205.3d, 205.3r, 311.3, 312.3, 313.3, 314.3, 315.4]
    pub(crate) fn fits(self, types: CardTypes) -> bool {
        let one = |t| types.contains(t);
        match self {
            SubtypeKind::Artifact => one(CardType::Artifact),
            SubtypeKind::Enchantment => one(CardType::Enchantment),
            SubtypeKind::Land => one(CardType::Land),
            SubtypeKind::Planeswalker => one(CardType::Planeswalker),
            SubtypeKind::Battle => one(CardType::Battle),
            SubtypeKind::Spell => one(CardType::Instant) || one(CardType::Sorcery),
            SubtypeKind::Creature => one(CardType::Creature) || one(CardType::Kindred),
            SubtypeKind::Plane => one(CardType::Plane),
            SubtypeKind::Dungeon => one(CardType::Dungeon),
        }
    }
}

/// An entry in the CR's subtype lists. Written as its name.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subtype(u16);

/// A designation that the game has, or neither of them. [CR 732.1]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum TimeOfDay {
    Day,
    Night,
}

/// What only one player at a time can have. [CR 726.1, 726.3, 727.1, 727.3]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Title {
    Monarch,
    Initiative,
}

/// "Spacecraft" is both an artifact type and a planar type; planar types that
/// collide are written with this prefix.
const PLANE_PREFIX: &str = "Plane: ";

static SUBTYPE_INDEX: LazyLock<HashMap<String, u16>> =
    LazyLock::new(|| (0..SUBTYPES.len() as u16).map(|i| (Subtype(i).to_string(), i)).collect());

impl Subtype {
    pub fn name(self) -> &'static str {
        SUBTYPES[self.0 as usize].0
    }
    pub fn kind(self) -> SubtypeKind {
        SUBTYPES[self.0 as usize].1
    }
    pub fn all(kind: SubtypeKind) -> impl Iterator<Item = Subtype> {
        (0..SUBTYPES.len() as u16).map(Subtype).filter(move |s| s.kind() == kind)
    }
    /// [CR 303.4]
    pub fn is_aura(self) -> bool {
        self.name() == "Aura"
    }
    /// The color of mana a basic land type taps for. [CR 305.6]
    pub fn basic_land_color(self) -> Option<Color> {
        match self.name() {
            "Plains" => Some(Color::White),
            "Island" => Some(Color::Blue),
            "Swamp" => Some(Color::Black),
            "Mountain" => Some(Color::Red),
            "Forest" => Some(Color::Green),
            _ => None,
        }
    }
}

impl fmt::Display for Subtype {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let clash = self.kind() == SubtypeKind::Plane
            && SUBTYPES.iter().filter(|(n, _)| *n == self.name()).count() > 1;
        write!(f, "{}{}", if clash { PLANE_PREFIX } else { "" }, self.name())
    }
}
impl fmt::Debug for Subtype {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl FromStr for Subtype {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        SUBTYPE_INDEX.get(s).map(|&i| Subtype(i)).ok_or_else(|| format!("unknown subtype {s:?}"))
    }
}

/// A kind of counter, by name: "+1/+1", "charge", "poison". [CR 122.1]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CounterKind(Arc<str>);

/// Counters on an object or player.
pub type Counters = BTreeMap<CounterKind, u32>;

impl CounterKind {
    pub fn new(name: &str) -> Self {
        CounterKind(name.into())
    }
    pub fn name(&self) -> &str {
        &self.0
    }
    /// What it adds to power and toughness, if that is its name. [CR 122.1a]
    pub fn power_toughness(&self) -> Option<(i32, i32)> {
        let signed = |s: &str| s.starts_with(['+', '-']).then(|| s.parse().ok()).flatten();
        let (p, t) = self.0.split_once('/')?;
        Some((signed(p)?, signed(t)?))
    }
}

/// The kinds the rules themselves use.
/// [CR 715.3]
pub(crate) static LORE: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("lore"));
pub(crate) static LOYALTY: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("loyalty"));
pub(crate) static DEFENSE: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("defense"));
pub(crate) static SHIELD: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("shield"));
pub(crate) static STUN: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("stun"));
pub(crate) static FINALITY: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("finality"));
pub(crate) static HONE: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("hone"));
pub(crate) static POISON: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("poison"));
pub(crate) static ENERGY: LazyLock<CounterKind> = LazyLock::new(|| CounterKind::new("energy"));

/// One mana symbol in a cost; {0} is a cost without any. [CR 107.4, 107.4d]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ManaSymbol {
    /// `{3}`
    Generic(u32),
    /// `{X}`
    X,
    /// `{G}`
    Colored(Color),
    /// `{C}`
    Colorless,
    /// `{W/U}`
    Hybrid(Color, Color),
    /// `{2/W}`
    MonoHybrid(u32, Color),
    /// `{C/W}`
    ColorlessHybrid(Color),
    /// `{W/P}`
    Phyrexian(Color),
    /// `{W/U/P}`
    HybridPhyrexian(Color, Color),
    /// `{S}`
    Snow,
}

impl ManaSymbol {
    /// [CR 107.4e, 107.4f]
    pub fn colors(self) -> ColorSet {
        use ManaSymbol::*;
        match self {
            Colored(c) | MonoHybrid(_, c) | ColorlessHybrid(c) | Phyrexian(c) => EnumSet::of(&[c]),
            Hybrid(a, b) | HybridPhyrexian(a, b) => EnumSet::of(&[a, b]),
            Generic(_) | X | Colorless | Snow => EnumSet::EMPTY,
        }
    }

    /// What it takes off a cost: one of these, which the player chooses. [CR 118.7e, 118.7f, 118.7g]
    pub(crate) fn as_reduction(self) -> Vec<ManaSymbol> {
        use ManaSymbol::*;
        match self {
            Hybrid(a, b) | HybridPhyrexian(a, b) => vec![Colored(a), Colored(b)],
            MonoHybrid(n, c) => vec![Colored(c), Generic(n)],
            ColorlessHybrid(c) => vec![Colorless, Colored(c)],
            Phyrexian(c) => vec![Colored(c)],
            Snow => vec![Generic(1)],
            X => vec![Generic(0)],
            Generic(_) | Colored(_) | Colorless => vec![self],
        }
    }

    // [CR 202.3f, 202.3g]
    fn mana_value(self, x: u32) -> u32 {
        match self {
            ManaSymbol::Generic(n) => n,
            ManaSymbol::X => x,
            ManaSymbol::MonoHybrid(n, _) => n.max(1),
            _ => 1,
        }
    }
}

impl fmt::Display for ManaSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ManaSymbol::*;
        match self {
            Generic(n) => write!(f, "{{{n}}}"),
            X => write!(f, "{{X}}"),
            Colored(c) => write!(f, "{{{}}}", c.letter()),
            Colorless => write!(f, "{{C}}"),
            Hybrid(a, b) => write!(f, "{{{}/{}}}", a.letter(), b.letter()),
            MonoHybrid(n, c) => write!(f, "{{{n}/{}}}", c.letter()),
            ColorlessHybrid(c) => write!(f, "{{C/{}}}", c.letter()),
            Phyrexian(c) => write!(f, "{{{}/P}}", c.letter()),
            HybridPhyrexian(a, b) => write!(f, "{{{}/{}/P}}", a.letter(), b.letter()),
            Snow => write!(f, "{{S}}"),
        }
    }
}

impl FromStr for ManaSymbol {
    type Err = String;
    /// Parses the inside of the braces.
    fn from_str(s: &str) -> Result<Self, String> {
        let color =
            |c: &str| Color::from_letter(c).ok_or_else(|| format!("bad mana symbol {{{s}}}"));
        let parts: Vec<&str> = s.split('/').collect();
        Ok(match parts[..] {
            ["X"] => ManaSymbol::X,
            ["C"] => ManaSymbol::Colorless,
            ["S"] => ManaSymbol::Snow,
            [n] if n.parse::<u32>().is_ok() => ManaSymbol::Generic(n.parse().unwrap()),
            [c] => ManaSymbol::Colored(color(c)?),
            [c, "P"] => ManaSymbol::Phyrexian(color(c)?),
            ["C", c] => ManaSymbol::ColorlessHybrid(color(c)?),
            [n, c] if n.parse::<u32>().is_ok() => {
                ManaSymbol::MonoHybrid(n.parse().unwrap(), color(c)?)
            }
            [a, b] => ManaSymbol::Hybrid(color(a)?, color(b)?),
            [a, b, "P"] => ManaSymbol::HybridPhyrexian(color(a)?, color(b)?),
            _ => return Err(format!("bad mana symbol {{{s}}}")),
        })
    }
}

impl From<ManaType> for ManaSymbol {
    fn from(t: ManaType) -> Self {
        let mut colors = Color::ALL.iter().copied();
        colors.find(|c| ManaType::from(*c) == t).map_or(ManaSymbol::Colorless, ManaSymbol::Colored)
    }
}

/// A mana cost, written like `{2}{G}{G}`. An object with *no* mana cost is
/// `Option::None`, which is different from `{0}`. [CR 202.1b, 202.3a]
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct ManaCost(pub Vec<ManaSymbol>);

impl ManaCost {
    pub fn colors(&self) -> ColorSet {
        self.0.iter().fold(EnumSet::EMPTY, |s, m| s.union(m.colors()))
    }
    /// `x` is the value chosen for X on the stack and 0 anywhere else. [CR 202.3, 202.3e]
    pub fn mana_value(&self, x: u32) -> u32 {
        self.0.iter().map(|m| m.mana_value(x)).sum()
    }
}

impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|s| s.fmt(f))
    }
}
impl FromStr for ManaCost {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let inner = s
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .ok_or_else(|| format!("bad mana cost {s:?}"))?;
        inner.split("}{").map(str::parse).collect::<Result<_, _>>().map(ManaCost)
    }
}

macro_rules! serde_as_string {
    ($($t:ty),*) => {$(
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                String::deserialize(d)?.parse().map_err(D::Error::custom)
            }
        }
    )*};
}
serde_as_string!(Subtype, ManaCost);

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(s: &str) -> ManaCost {
        s.parse().unwrap()
    }

    #[test]
    fn every_mana_symbol_round_trips() {
        let all = "{3}{X}{G}{C}{W/U}{2/W}{C/B}{R/P}{G/W/P}{S}";
        assert_eq!(cost(all).to_string(), all);
        for bad in ["", "G", "{Q}", "{W/U/B}", "{}", "{WU}"] {
            assert!(bad.parse::<ManaCost>().is_err(), "{bad}");
        }
    }

    // [CR 202.3, 202.3#1, 202.3e, 202.3f, 202.3f#1, 202.3f#2, 202.3g, 202.3g#1]
    #[test]
    fn mana_value() {
        assert_eq!(cost("{2}{G}{G}").mana_value(0), 4);
        assert_eq!(cost("{0}").mana_value(0), 0);
        assert_eq!(cost("{3}{U}{U}").mana_value(0), 5);
        assert_eq!(cost("{1}{W/U}{W/U}").mana_value(0), 3);
        assert_eq!(cost("{2/B}{2/B}{2/B}").mana_value(0), 6);
        assert_eq!(cost("{1}{W/P}{W/P}").mana_value(0), 3);
        assert_eq!(cost("{X}{R}{R}").mana_value(0), 2, "X is 0 off the stack");
        assert_eq!(cost("{X}{X}{R}").mana_value(3), 7, "X is the chosen value on the stack");
        assert_eq!(cost("{2/W}{2/W}").mana_value(0), 4, "largest component");
        assert_eq!(cost("{W/U}{C/G}").mana_value(0), 2);
        assert_eq!(cost("{1}{G/P}{R/G/P}").mana_value(0), 3);
        assert_eq!(cost("{S}{S}").mana_value(0), 2);
    }

    // [CR 105.2, 107.4e, 107.4f, 202.2]
    #[test]
    fn colors_come_from_mana_symbols() {
        use Color::*;
        assert_eq!(cost("{2}{G}{W}").colors(), EnumSet::of(&[Green, White]));
        assert_eq!(cost("{2/B}{C/R}").colors(), EnumSet::of(&[Black, Red]));
        assert_eq!(cost("{U/P}{G/W/P}").colors(), EnumSet::of(&[Blue, Green, White]));
        assert_eq!(cost("{4}{C}{S}{X}").colors(), EnumSet::EMPTY);
    }

    // [CR 122.1a]
    #[test]
    fn counters_with_power_and_toughness() {
        let of = |s| CounterKind::new(s).power_toughness();
        assert_eq!(of("+1/+1"), Some((1, 1)));
        assert_eq!(of("-2/-1"), Some((-2, -1)));
        assert_eq!(of("+0/+1"), Some((0, 1)));
        assert_eq!((of("charge"), of("1/1")), (None, None));
    }

    #[test]
    fn subtypes_round_trip_and_are_distinct() {
        for i in 0..SUBTYPES.len() as u16 {
            assert_eq!(Subtype(i).to_string().parse(), Ok(Subtype(i)));
        }
        assert_eq!("Spacecraft".parse::<Subtype>().unwrap().kind(), SubtypeKind::Artifact);
        assert!("Nonsense".parse::<Subtype>().is_err());
    }
}
