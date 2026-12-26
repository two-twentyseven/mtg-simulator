//! The game state. Read it freely; only `event::commit` changes it.

use crate::{
    Shared,
    actions::Act,
    card::{
        Ability, Body, CardDef, Chosen, Condition, Filter, Keyword, Modify, Phase, Slot, Spending,
        Triggered, Value, WhenSpent,
    },
    commanders::{CommanderGame, LeaderId},
    decision::{Answer, Choice, Decision, Reason},
    dungeons::Marker,
    event::Event,
    frame::Frame,
    kinds::Known,
    layers::Lasting,
    markers::TurnMarker,
    new_games::MainGame,
    planes::PlanarDecks,
    repeat::{Quiet, Stir},
    replace::Aftermath,
    rng::Rng,
    types::{
        CardId, CardType, Color, ColorSet, CounterKind, Counters, Entity, ManaType, ObjId,
        PlayerId, Sector, TimeOfDay, Title,
    },
    view::{AbilityId, Chars, Layout, Sides},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    hash::{Hash, Hasher},
    sync::{Arc, LazyLock},
};

/// [CR 400.1]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Stack,
    Exile,
    /// [CR 408.1, 408.2]
    Command,
    /// The part of the command zone where a player's Attraction deck is, in a random order that
    /// nobody knows. Attraction cards that lie there face up are in `Command`. [CR 718.2, 718.6a]
    Attractions,
    /// The part of it where a player's scheme deck is. [CR 314.2, 904.4]
    Schemes,
    /// The part of it where a player's planar deck is, or the one that everybody uses. [CR 901.4]
    Planes,
    /// Only when playing for ante. [CR 400.1, 407.1]
    Ante,
    /// Outside the game, where sideboards are. No zone at all by the rules, but a place
    /// for cards that effects can bring in. [CR 400.11, 400.11a]
    Outside,
}

impl Zone {
    /// [CR 400.2]
    pub fn is_hidden(self) -> bool {
        matches!(
            self,
            Zone::Library
                | Zone::Hand
                | Zone::Outside
                | Zone::Attractions
                | Zone::Schemes
                | Zone::Planes
        )
    }
}

/// A set of players.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct PlayerSet(pub u16);

impl PlayerSet {
    pub const NONE: Self = PlayerSet(0);
    pub const ALL: Self = PlayerSet(u16::MAX);
    pub fn one(p: PlayerId) -> Self {
        PlayerSet(1 << p.0)
    }
    pub fn and(self, p: PlayerId) -> Self {
        PlayerSet(self.0 | 1 << p.0)
    }
    pub fn or(self, other: Self) -> Self {
        PlayerSet(self.0 | other.0)
    }
    /// Those in both.
    pub fn both(self, other: Self) -> Self {
        PlayerSet(self.0 & other.0)
    }
    pub fn contains(self, p: PlayerId) -> bool {
        self.0 & (1 << p.0) != 0
    }
}

/// A physical card taking part in the game.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Card {
    pub def: Arc<CardDef>,
    /// [CR 108.3]
    pub owner: PlayerId,
    pub(crate) printed: Arc<Chars>,
    /// Stands for `def` in state hashes.
    pub(crate) digest: u64,
    /// It began the game in a sideboard.
    pub(crate) from_outside: bool,
    /// It is a commander, whatever happens to it. [CR 903.3]
    #[serde(default)]
    pub(crate) leads: Option<LeaderId>,
    /// The color chosen for it before the game began. [CR 607.2p, 903.4b]
    #[serde(default)]
    pub(crate) color: Option<Color>,
    /// Its color identity. Only in Commander games. [CR 903.4a]
    #[serde(default)]
    pub(crate) identity: ColorSet,
    /// Nothing printed on it has a continuous effect while it is off the battlefield. Most cards in
    /// libraries can be passed over because of that.
    #[serde(default)]
    pub(crate) plain: bool,
}

impl Card {
    pub(crate) fn new(def: Arc<CardDef>, owner: PlayerId, from_outside: bool) -> Self {
        let mut h = StableHasher::default();
        def.hash(&mut h);
        let printed = Arc::new(Chars::of_card(&def));
        let sides = printed.other.iter().flat_map(|s| &s.each);
        let effects = sides.chain([&printed]).any(|c| c.has_effects_elsewhere());
        let (leads, color, identity) = (None, None, ColorSet::EMPTY);
        let digest = h.finish();
        let plain = !effects && !def.stays_in_command_zone();
        Card { plain, printed, digest, def, owner, from_outside, leads, color, identity }
    }
}

/// What an object is made of. [CR 109.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum ObjKind {
    Card(CardId),
    /// A copy of a spell, with the copied characteristics. [CR 707.10]
    Copy(Arc<Chars>),
    /// A permanent like any other, but not a card. [CR 108.2b, 111.1, 111.6]
    Token(Arc<Chars>),
    /// A permanent represented by several cards. [CR 713.5c]
    Merged(Arc<crate::merged::Merged>),
    /// Neither a card nor a permanent. [CR 114.1, 114.5]
    Emblem(Arc<Chars>),
    /// A dungeon card in the command zone, which isn't a permanent. [CR 309.2b, 309.2c]
    Dungeon(Arc<Chars>),
    /// An activated or triggered ability on the stack. [CR 113.1c]
    Ability(Arc<StackAbility>),
}

/// [CR 602.2a, 603.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct StackAbility {
    /// [CR 113.7]
    pub source: ObjId,
    pub body: Arc<Body>,
    /// The intervening "if", checked again on resolution. [CR 603.4]
    pub only_if: Option<Condition>,
    /// Triggered, as opposed to activated.
    pub triggered: bool,
    /// "Do this only once each turn." [CR 603.2h]
    pub do_once: bool,
    /// Which ability of the source it is, for state triggers and use limits.
    pub index: Option<AbilityId>,
    /// When a delayed triggered ability was created.
    pub created: Option<u64>,
    /// What X is, if the ability says that. [CR 107.3c]
    pub x: Option<Value>,
    /// See `Scope::given`.
    pub(crate) given: u64,
    /// The ability itself, as the source had it. [CR 707.9a]
    pub(crate) whole: Option<Ability>,
    pub(crate) chars: Arc<Chars>,
}

impl StackAbility {
    pub fn new(
        source: ObjId,
        body: Arc<Body>,
        only_if: Option<Condition>,
        index: Option<AbilityId>,
    ) -> Self {
        let chars = Arc::new(Chars::none());
        StackAbility {
            source,
            body,
            only_if,
            triggered: true,
            do_once: false,
            index,
            created: None,
            x: None,
            given: index.map_or(0, |i| i.link),
            whole: None,
            chars,
        }
    }
    pub fn triggered(source: ObjId, a: &Triggered, index: Option<AbilityId>) -> Self {
        // A state trigger's condition isn't an intervening "if".
        let ability = Self::new(source, a.body.clone(), a.only_if.clone(), index);
        let whole = Some(Ability::Triggered(Arc::new(a.clone())));
        StackAbility { do_once: a.do_once, whole, ..ability }
    }
}

/// What a cost is remembered as that belongs to an ability with this `AbilityId::link`: abilities
/// that an effect gives refer only to each other. [CR 607.1, 607.5, 702.157b]
pub(crate) fn paid_as(name: &Slot, link: u64) -> Slot {
    if link == 0 { name.clone() } else { format!("{name}@{link:x}").into() }
}
/// Whether that is one with this name, whichever ability it belongs to.
pub(crate) fn is_paid_as(paid: &Slot, name: &Slot) -> bool {
    paid.strip_prefix(&**name).is_some_and(|rest| rest.is_empty() || rest.starts_with('@'))
}

/// What was announced for a spell or ability on the stack. [CR 601.2b, 601.2c, 601.2d]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Announced {
    /// Positions of the chosen modes; empty if it isn't modal.
    pub modes: Vec<usize>,
    /// What it will do: one part, or one for each chosen mode.
    pub parts: Vec<Part>,
    pub x: Option<i32>,
    /// Who has cast it, if it was cast. A copy wasn't. [CR 707.10]
    pub cast_by: Option<PlayerId>,
    /// The zone it was cast from.
    pub cast_from: Option<Zone>,
    /// Nothing but its own ability let it be cast at that time. [CR 601.3b]
    #[serde(default)]
    pub own_time: bool,
    /// What the card was designated as before. [CR 702.143c]
    #[serde(default)]
    pub was: crate::types::Designations,
    /// Optional costs paid, and how often. [CR 118.8b]
    pub paid: std::collections::BTreeMap<Slot, u32>,
    /// It is an Aura because of bestow. [CR 702.103b, 702.103c]
    #[serde(default)]
    pub bestowed: bool,
    /// The text that has been spliced onto it. [CR 702.47c]
    #[serde(default)]
    pub spliced: Vec<Ability>,
    /// Phyrexian mana symbols in its cost that life was paid for. [CR 107.4f]
    #[serde(default)]
    pub for_life: u32,
    /// Mana spent on it.
    pub spent: Vec<Mana>,
    /// Information the ability was created with.
    pub cause: Option<Cause>,
    pub slots: Slots,
}

/// What was used to pay a cost.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Receipt {
    pub spent: Vec<Mana>,
    /// How much of that another player spent. [CR 702.132a]
    #[serde(default)]
    pub helped: u32,
    /// Objects used, by the name the cost gives them. [CR 608.2k]
    pub slots: Slots,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Part {
    pub body: Arc<Body>,
    /// For each instance of the word "target", the targets chosen.
    pub targets: Vec<Vec<Entity>>,
    /// For each of those, how much each target gets of a divided amount.
    pub divided: Vec<Vec<u32>>,
    /// Instances of "target" with a target that has become illegal. [CR 608.2b]
    pub lost: Vec<usize>,
}

pub type Slots = std::collections::BTreeMap<Slot, Vec<Entity>>;

/// What the abilities of an object know from each other. [CR 607.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Links {
    pub things: Slots,
    pub numbers: std::collections::BTreeMap<Slot, i32>,
    /// The last chosen. [CR 607.2d]
    pub words: std::collections::BTreeMap<Slot, Chosen>,
    /// Stored results: how many sides each die had, and its result. [CR 706.8a]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dice: Vec<(u32, i32)>,
}

/// What made an ability trigger.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct Cause {
    /// Several for "one or more", otherwise at most one.
    pub objects: Vec<ObjId>,
    pub player: Option<PlayerId>,
    pub other: Option<Entity>,
    pub amount: i32,
    /// See `Value::LifeOtherwise`.
    pub life: i32,
    /// The types of mana a permanent was tapped for.
    pub mana: Vec<ManaType>,
}

/// An ability that has triggered and waits to go on the stack. [CR 603.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Pending {
    /// What it will be on the stack. Settled now, so that abilities that trigger
    /// from its triggering can refer to it.
    pub id: ObjId,
    /// Its trigger condition is another ability triggering. [CR 603.3b]
    pub second: bool,
    pub controller: PlayerId,
    pub ability: StackAbility,
    pub cause: Cause,
    /// Other simultaneous events its controller may pick instead. [CR 603.7b]
    pub or: Vec<Cause>,
    pub slots: Slots,
    pub x: Option<i32>,
}

impl Pending {
    /// The id still has to be given.
    pub(crate) fn new(controller: PlayerId, ability: StackAbility, cause: Cause) -> Self {
        Pending {
            id: ObjId(0),
            second: false,
            controller,
            ability,
            cause,
            or: vec![],
            slots: Slots::new(),
            x: None,
        }
    }
}

/// A delayed triggered ability waiting for its event. [CR 603.7]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Delayed {
    pub created: u64,
    pub source: ObjId,
    pub controller: PlayerId,
    pub ability: Arc<Triggered>,
    pub given: u64,
    pub slots: Slots,
    pub x: Option<i32>,
    /// Lasts until cleanup, however often it triggers. [CR 603.7b]
    pub this_turn: bool,
    /// For the rest of the game.
    pub always: bool,
    /// Of which marker "this turn" is. [CR 807.4]
    #[serde(default)]
    pub marker: u8,
    /// Only once even so: "when you next".
    pub next: bool,
}

/// Objects that were moved "until" something leaves the battlefield. [CR 610.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Return {
    pub host: ObjId,
    /// Each with where it was before.
    pub objects: Vec<(ObjId, Zone)>,
    /// Those that phased out instead, with when they did. [CR 610.4]
    pub phased: Vec<(ObjId, u64)>,
    /// "Tap it as it phases in this way".
    pub tapped: bool,
}

/// [CR 109.1]
/// How an object is face down.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct FaceDown {
    /// The characteristics listed by what allowed it: its copiable values. [CR 708.2]
    pub(crate) chars: Arc<Chars>,
    /// It was cast with a morph or disguise ability, so there is one on the card.
    /// [CR 702.37c, 702.168b]
    pub cast: bool,
    /// It may be turned face up for its mana cost if it is a creature card.
    /// [CR 701.40a, 701.40b, 701.58a, 701.58b]
    pub manifested: bool,
}
impl FaceDown {
    /// Whether what it is like comes from a disguise ability, or a morph ability, if it was
    /// cast face down.
    pub(crate) fn cast_with(&self) -> Option<Keyword> {
        let ward = !self.chars.abilities.is_empty();
        self.cast.then_some(if ward { Keyword::Disguise } else { Keyword::Morph })
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjId,
    pub kind: ObjKind,
    pub zone: Zone,
    pub owner: PlayerId,
    /// Only permanents and spells have one. [CR 108.4, 109.4]
    pub controller: Option<PlayerId>,
    /// Who controls it without effects that change that. [CR 110.2]
    pub(crate) first_controller: Option<PlayerId>,
    /// [CR 613.7d]
    pub timestamp: u64,
    /// When the current controller's unbroken control began. [CR 302.6]
    pub controlled_since: u64,
    /// Since when it has been a world permanent. [CR 704.5k]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) world_since: Option<u64>,
    /// When it came to where it is.
    pub(crate) arrived: u64,
    /// A commander that was put there since state-based actions were last performed.
    /// [CR 903.9a]
    #[serde(default, skip_serializing_if = "crate::card::is_false")]
    pub(crate) fallen: bool,
    pub tapped: bool,
    /// What it is attached to, even if that has left. [CR 303.4b, 701.3a]
    pub attached: Option<Entity>,
    /// [CR 702.95b]
    pub paired: Option<ObjId>,
    /// The creature that this card in exile haunts or is encoded on, even if that has left.
    /// [CR 702.55b, 702.99b]
    pub tied: Option<ObjId>,
    /// A card in exile was set aside before the game for cards with this name. [CR 607.2n]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<Arc<str>>,
    /// The player who protects a battle, whatever else it is now. [CR 310.9, 310.9g]
    pub protector: Option<PlayerId>,
    /// [CR 120.6]
    pub damage: u32,
    /// A source with deathtouch has dealt damage to it since the last check of
    /// state-based actions. [CR 702.2b]
    pub(crate) touched: bool,
    /// [CR 122.1]
    pub counters: Counters,
    /// When counters that give an ability were last put on it. [CR 613.7c]
    pub(crate) stamps: Vec<(CounterKind, u64)>,
    /// Its characteristics if they differ from its own, worked out after each
    /// batch of events.
    pub(crate) current: Option<Arc<Chars>>,
    /// Its copiable values if they differ from its own, because of copy effects. Kept
    /// when it leaves. [CR 613.2c, 707.2]
    pub(crate) copiable: Option<Arc<Chars>>,
    /// Set while it is face down, a status and not a characteristic; `copiable` and what is
    /// printed wait underneath. In exile, it only means that the card is hidden.
    /// [CR 110.5a, 110.5d, 708.2]
    pub(crate) face_down: Option<FaceDown>,
    /// Which of its sets of characteristics it has: 0 for the ordinary one, or n for the nth of
    /// `Chars::other`, such as its back face. Only on the stack and the battlefield.
    /// [CR 709.3b, 712.6a, 712.6d, 716.3b]
    pub side: u8,
    /// [CR 110.5, 110.5c, 710.2]
    pub flipped: bool,
    /// Which halves of a Room are unlocked: 1 for the left one and 2 for the right one.
    /// [CR 709.5c]
    pub doors: u8,
    /// Outside a subgame: the object that this card is in a main game. [CR 730.4, 730.4a]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) in_main: Option<ObjId>,
    /// It is prepared, and this is the copy of its prepare spell in exile, once that has been
    /// created. [CR 723.3a, 723.3c]
    pub prepared: Option<Option<ObjId>>,
    /// Its class level, or 0 if it has none. It isn't copied. [CR 717.2b]
    pub level: u32,
    /// When it last transformed. [CR 701.27g]
    pub(crate) turned_at: u64,
    /// Who knows which card this is, apart from what its zone reveals.
    pub known_by: PlayerSet,
    /// Uses this turn of abilities that count them. [CR 602.5b]
    pub(crate) used: Vec<(AbilityId, u32)>,
    /// Abilities it has used that can be activated only once. [CR 702.177a]
    pub(crate) spent: Vec<AbilityId>,
    /// Set while on the stack, and kept by the permanent a spell becomes.
    /// [CR 400.7d, 607.2i, 607.2q]
    pub announced: Option<Arc<Announced>>,
    /// The stickers on it, those put there first first. Its owner has them. [CR 123.1]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stickers: Vec<crate::stickers::Stuck>,
    /// Its sector designation. It isn't copied. [CR 702.158b]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sector: Option<Sector>,
    /// What its abilities have put aside for abilities linked to them. [CR 607.1]
    pub linked: std::collections::BTreeMap<u64, Links>,
    /// Set while it is phased out. [CR 110.5, 702.26b]
    pub phased: Option<crate::phasing::Phased>,
    /// Set once it has left its zone; from then on this is last-known information.
    pub departed: Option<Departed>,
}

impl Object {
    /// Stands in for the source of abilities that have none, but belong to the rules. It is
    /// nowhere, just like an object that has left. [CR 702.179d]
    pub(crate) const RULES: ObjId = ObjId(0);
    pub(crate) fn rules() -> Self {
        static ABILITIES: std::sync::LazyLock<Arc<Chars>> = std::sync::LazyLock::new(|| {
            let read = ron::Options::default()
                .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
                .with_default_extension(ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES)
                .from_str(include_str!("rules.ron"));
            let abilities = read.unwrap_or_else(|e| panic!("rules.ron: {e}"));
            Arc::new(Chars { abilities, ..Chars::none() })
        });
        let chars = ABILITIES.clone();
        let kind = ObjKind::Emblem(chars.clone());
        Object {
            departed: Some(Departed {
                chars,
                became: None,
                also: vec![],
                followed: false,
                modified: false,
            }),
            ..Object::new(Self::RULES, kind, Zone::Command, PlayerId(0), 0)
        }
    }
    /// [CR 702.103b]
    pub fn is_bestowed(&self) -> bool {
        self.announced.as_ref().is_some_and(|a| a.bestowed)
    }
    /// What it is because of how it was cast. [CR 702.47c, 702.47e, 702.103b]
    pub(crate) fn cast_as(&self) -> Option<Arc<Vec<Modify>>> {
        static BESTOWED: LazyLock<Arc<Vec<Modify>>> = LazyLock::new(|| {
            let aura = "Aura".parse().expect("it is a subtype");
            Arc::new(vec![
                Modify::CardTypes { types: vec![CardType::Enchantment], keep: false },
                Modify::Subtypes { types: vec![aura], keep: true },
                Modify::Gain(vec![Ability::Enchant(vec![Filter::Type(CardType::Creature)])]),
            ])
        });
        let a = self.announced.as_ref()?;
        if a.bestowed {
            return Some(BESTOWED.clone());
        }
        let spliced = self.zone == Zone::Stack && !a.spliced.is_empty();
        spliced.then(|| Arc::new(vec![Modify::AddText(a.spliced.clone())]))
    }
    /// It is no Aura any more. [CR 702.103e, 702.103f, 702.103g]
    pub(crate) fn end_bestowed(&mut self) {
        if let Some(a) = self.announced.as_mut().filter(|a| a.bestowed) {
            Arc::make_mut(a).bestowed = false;
        }
    }
    pub fn is_face_down(&self) -> bool {
        self.face_down.is_some()
    }
    pub(crate) fn new(id: ObjId, kind: ObjKind, zone: Zone, owner: PlayerId, now: u64) -> Self {
        Object {
            id,
            kind,
            zone,
            owner,
            controller: None,
            first_controller: None,
            timestamp: now,
            controlled_since: now,
            world_since: None,
            arrived: now,
            fallen: false,
            tapped: false,
            attached: None,
            paired: None,
            tied: None,
            set_aside: None,
            protector: None,
            damage: 0,
            touched: false,
            counters: Counters::new(),
            stamps: vec![],
            stickers: vec![],
            sector: None,
            current: None,
            copiable: None,
            face_down: None,
            side: 0,
            flipped: false,
            prepared: None,
            in_main: None,
            doors: 0,
            level: 0,
            turned_at: 0,
            known_by: PlayerSet::NONE,
            used: vec![],
            spent: vec![],
            announced: None,
            linked: Default::default(),
            phased: None,
            departed: None,
        }
    }
}

impl Object {
    /// Whether abilities that work in `zone` do now. Those of dungeons and of what somebody
    /// controls in the command zone work there: emblems, planes, vanguards, schemes, conspiracies.
    /// [CR 113.6, 113.6p, 114.4, 309.4c, 311.4, 313.4, 314.4, 315.5, 901.7, 902.7, 904.8]
    // [CR 113.6j, 113.6m]
    pub(crate) fn works_in(&self, zone: Zone) -> bool {
        let commands = self.zone == Zone::Command && self.controller.is_some();
        self.zone == zone || commands || matches!(self.kind, ObjKind::Dungeon(_))
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Departed {
    pub chars: Arc<Chars>,
    /// The object it became, unless it ceased to exist. [CR 400.7]
    pub became: Option<ObjId>,
    /// The others, if several cards represented it. [CR 713.8]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<ObjId>,
    /// Effects that refer to this find what it became instead. [CR 400.7k]
    pub followed: bool,
    /// It was a modified permanent. [CR 700.9]
    #[serde(default)]
    pub modified: bool,
}

/// Objects sorted by id. New ids are nearly always the largest.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Arc<Object>>", into = "Vec<Arc<Object>>")]
pub(crate) struct Objects {
    list: Vec<Arc<Object>>,
    /// For each id, one more than its place in the list, or 0.
    index: Vec<u32>,
    /// For each in the list, whether the layers can pass over it. Any change makes that open
    /// again.
    settled: Vec<bool>,
    /// For each in the list, what kinds of abilities it has, once that has been asked. Any change
    /// makes that unknown again.
    known: Vec<Known>,
    /// See `Game::kinds_at_work`.
    pub(crate) at_work: Known,
}

impl PartialEq for Objects {
    fn eq(&self, other: &Self) -> bool {
        self.list == other.list
    }
}
impl Eq for Objects {}
impl std::hash::Hash for Objects {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.list.hash(state);
    }
}
impl std::fmt::Debug for Objects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.list.fmt(f)
    }
}
impl From<Objects> for Vec<Arc<Object>> {
    fn from(all: Objects) -> Self {
        all.list
    }
}
impl From<Vec<Arc<Object>>> for Objects {
    fn from(list: Vec<Arc<Object>>) -> Self {
        let mut all = Objects {
            settled: vec![false; list.len()],
            known: vec![Known::default(); list.len()],
            list,
            index: vec![],
            at_work: Known::default(),
        };
        all.reindex(0);
        all
    }
}

impl Objects {
    /// Those from this place on have moved.
    fn reindex(&mut self, from: usize) {
        let end = self.list.last().map_or(0, |o| o.id.0 as usize + 1);
        let first = self.list.get(from).map_or(end, |o| o.id.0 as usize);
        self.index.truncate(first);
        self.index.resize(end, 0);
        for (i, o) in self.list.iter().enumerate().skip(from) {
            self.index[o.id.0 as usize] = i as u32 + 1;
        }
    }
    fn position(&self, id: ObjId) -> Option<usize> {
        (*self.index.get(id.0 as usize)? as usize).checked_sub(1)
    }
    pub fn get(&self, id: ObjId) -> Option<&Object> {
        self.position(id).map(|i| &*self.list[i])
    }
    pub fn get_mut(&mut self, id: ObjId) -> &mut Object {
        let i = self.position(id).expect("no such object");
        self.settled[i] = false;
        self.known[i] = Known::default();
        self.at_work = Known::default();
        Arc::make_mut(&mut self.list[i])
    }
    pub fn insert(&mut self, mut o: Object) {
        o.first_controller = o.first_controller.or(o.controller);
        self.at_work = Known::default();
        let i = self.list.partition_point(|x| x.id < o.id);
        if let Some(x) = self.list.get_mut(i).filter(|x| x.id == o.id) {
            debug_assert!(x.departed.is_some());
            *x = Arc::new(o); // Until now it was only expected.
            self.settled[i] = false;
            self.known[i] = Known::default();
            return;
        }
        self.list.insert(i, Arc::new(o));
        self.settled.insert(i, false);
        self.known.insert(i, Known::default());
        self.reindex(i);
    }
    pub fn iter(&self) -> impl Iterator<Item = &Object> {
        self.list.iter().map(|o| &**o)
    }
    /// Settle those of which this is so.
    pub fn settle(&mut self, is: impl Fn(&Object) -> bool) {
        for (o, settled) in self.list.iter().zip(&mut self.settled) {
            *settled = *settled || is(o);
        }
    }
    pub fn unsettled(&self) -> impl Iterator<Item = &Object> {
        self.list.iter().zip(&self.settled).filter(|(_, s)| !**s).map(|(o, _)| &**o)
    }
    pub fn unsettle(&mut self) {
        self.settled.fill(false);
        self.known.fill(Known::default());
        self.at_work = Known::default();
    }
    pub(crate) fn known(&self, id: ObjId) -> Option<&Known> {
        self.position(id).map(|i| &self.known[i])
    }
    pub fn retain(&mut self, mut f: impl FnMut(&Object) -> bool) {
        let before = self.list.len();
        let kept: Vec<_> = self.list.iter().map(|o| f(o)).collect();
        let mut keep = kept.iter();
        self.list.retain(|_| *keep.next().expect("one for each"));
        let mut keep = kept.iter();
        self.settled.retain(|_| *keep.next().expect("one for each"));
        let mut keep = kept.iter();
        self.known.retain(|_| *keep.next().expect("one for each"));
        // Ids of those that are gone have to be cleared too.
        if self.list.len() < before {
            self.at_work = Known::default();
            self.index.clear();
            self.reindex(0);
        }
    }
}

/// One mana in a pool. [CR 106.4]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Mana {
    pub kind: ManaType,
    /// [CR 106.3]
    pub source: ObjId,
    /// Its source was snow. [CR 107.4h]
    pub snow: bool,
    /// [CR 106.6]
    pub rider: Option<Arc<Rider>>,
    /// It isn't lost before then.
    pub keep: Option<crate::card::Keep>,
}
impl Mana {
    /// Whether it is lost as this step ends. [CR 106.4, 500.5, 511.3, 514.2]
    pub(crate) fn wears_off(&self, step: Step) -> bool {
        use crate::card::Keep;
        match self.keep {
            None => true,
            Some(Keep::EndOfCombat) => step < Step::BeginCombat || step >= Step::EndCombat,
            Some(Keep::EndOfTurn) => step == Step::Cleanup,
        }
    }
}

/// What comes with mana. [CR 106.6]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Rider {
    /// Who controlled the ability that made it. [CR 603.7d]
    pub controller: PlayerId,
    /// What it can be spent on, if there is anything here.
    pub only: Vec<Spending>,
    pub when_spent: Option<Arc<WhenSpent>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum LossReason {
    /// An effect says so. [CR 104.3e]
    Effect,
    /// [CR 104.3b]
    Life,
    /// [CR 104.3c]
    EmptyLibrary,
    /// [CR 104.3d]
    Poison,
    /// [CR 104.3a]
    Conceded,
    /// Too much combat damage from one commander. [CR 104.3j]
    CommanderDamage,
    /// They haven't lost: the game was a draw for them, but goes on for others out of range.
    /// [CR 801.15, 801.16]
    Drawn,
    /// The emperor of their team has. [CR 809.5b]
    Emperor,
    /// Somebody else on their team has, and they lose together. [CR 810.8a]
    Teammate,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Player {
    /// Who is within their range of influence this turn. [CR 801.2]
    pub(crate) reach: PlayerSet,
    /// [CR 107.1, 119.1]
    pub life: i32,
    /// Poison, energy, and so on. [CR 122.1]
    pub counters: Counters,
    /// Bottom card first, top card last. [CR 401.1, 401.2]
    pub library: Vec<ObjId>,
    pub hand: Vec<ObjId>,
    /// Oldest first; the last is on top. [CR 400.5, 404.1, 404.2]
    pub graveyard: Vec<ObjId>,
    /// The cards they own outside the game, which only they may look at.
    /// Effects apply to them only if they look for cards in `Zone::Outside`.
    /// [CR 100.4, 108.3b, 400.11a, 400.11c]
    pub outside: Vec<ObjId>,
    /// The cards of their library that have been revealed on top of it by an effect, and whether
    /// they no longer are. [CR 401.6]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tops: Vec<(ObjId, bool)>,
    /// Their Attraction deck, the top card last. Nobody knows the order. [CR 718.2]
    pub attractions: Vec<ObjId>,
    /// Their scheme deck, the top one last. [CR 904.3]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schemes: Vec<ObjId>,
    /// Their planar deck, the top one last. If everybody uses the same one, the first player has it
    /// here. [CR 901.3, 901.15a]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planes: Vec<ObjId>,
    /// How often they have taken the special action of rolling the planar die this turn.
    /// [CR 116.2i]
    #[serde(default, skip_serializing_if = "crate::card::is_zero")]
    pub planar_rolls: u32,
    /// The stickers they have access to, which everybody knows. [CR 123.2c]
    pub stickers: Vec<Arc<crate::stickers::Sticker>>,
    pub mana: Vec<Mana>,
    pub lands_played: u32,
    /// Their chosen companion, while it is outside the game or even after that. [CR 702.139a]
    pub companion: Option<ObjId>,
    /// None until something sets it. [CR 702.179b]
    pub speed: Option<u32>,
    /// How often the Ring has tempted them. [CR 701.54c]
    pub tempted: u32,
    /// Where they are in the dungeon they own in the command zone. [CR 309.4]
    pub marker: Option<Marker>,
    /// The names of the dungeons they have completed. [CR 309.7]
    pub completed: Vec<Arc<str>>,
    /// The city's blessing and an enduring story. [CR 702.131c, 702.195b]
    pub designations: crate::types::Designations,
    /// The names of the spells they controlled that have resolved, with whether that happened
    /// more than once.
    pub(crate) resolved: std::collections::BTreeMap<Arc<str>, bool>,
    /// Whether they discarded a card this turn.
    pub(crate) discarded: bool,
    /// How much mana they have spent this turn to cast spells. [CR 700.14]
    pub(crate) expended: u32,
    /// How many permanent cards have been put into their graveyard this turn. [CR 700.11]
    pub(crate) descended: u32,
    /// For how many spells and abilities they have chosen modes this turn. [CR 700.17]
    pub(crate) dilemmas: u32,
    /// Whether they flipped a coin this turn.
    pub(crate) flipped: bool,
    /// Cards drawn this turn.
    pub(crate) drawn: u32,
    /// How much damage has been dealt to them this turn.
    pub(crate) hurt: u32,
    /// Life they have lost this turn.
    pub(crate) life_lost: u32,
    /// Cards drawn since the current step began.
    pub(crate) drawn_in_step: u32,
    pub mulligans: u32,
    /// When this player's most recent turn began; 0 before the first. [CR 302.6]
    pub(crate) turn_began: u64,
    /// When their most recent upkeep began, and the one before that; 0 if there was none.
    /// [CR 702.30a]
    pub(crate) upkeep_began: u64,
    pub(crate) last_upkeep_began: u64,
    /// How often they have cast each commander from the command zone. [CR 903.8]
    pub(crate) casts: BTreeMap<LeaderId, u32>,
    /// How much combat damage each commander has dealt to them. [CR 903.10a]
    pub(crate) dealt_by: BTreeMap<LeaderId, u32>,
    /// What they noted while they drafted, which everybody may look at. [CR 905.2b]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<crate::drafts::DraftNote>,
    /// Tried to draw from an empty library since the last SBA check. [CR 704.5b]
    pub(crate) drew_from_empty: bool,
    pub lost: Option<LossReason>,
    /// Set once they and what they own have left the game. [CR 800.4a]
    pub(crate) left: Option<crate::leaving::Left>,
}

/// Steps, with each main phase counted as one. [CR 500.1]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Step {
    Untap,
    Upkeep,
    Draw,
    PrecombatMain,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    CombatDamage,
    EndCombat,
    PostcombatMain,
    End,
    Cleanup,
}

impl Step {
    /// [CR 500.1, 501.1, 506.1, 512.1]
    pub const TURN: [Step; 12] = [
        Step::Untap,
        Step::Upkeep,
        Step::Draw,
        Step::PrecombatMain,
        Step::BeginCombat,
        Step::DeclareAttackers,
        Step::DeclareBlockers,
        Step::CombatDamage,
        Step::EndCombat,
        Step::PostcombatMain,
        Step::End,
        Step::Cleanup,
    ];
    pub fn is_main(self) -> bool {
        matches!(self, Step::PrecombatMain | Step::PostcombatMain)
    }
    pub const COMBAT: [Step; 5] = [
        Step::BeginCombat,
        Step::DeclareAttackers,
        Step::DeclareBlockers,
        Step::CombatDamage,
        Step::EndCombat,
    ];
    pub fn is_combat(self) -> bool {
        Step::COMBAT.contains(&self)
    }
    /// The kind of phase it is a part of.
    pub(crate) fn kind(self) -> Phase {
        match self {
            Step::Untap | Step::Upkeep | Step::Draw => Phase::Beginning,
            Step::PrecombatMain | Step::PostcombatMain => Phase::Main,
            s if s.is_combat() => Phase::Combat,
            _ => Phase::Ending,
        }
    }
    /// The steps of a turn from this one on, in their phases. [CR 500.1]
    pub(crate) fn plan(self) -> VecDeque<Planned> {
        let phase = |s: Step| match s {
            Step::Untap | Step::Upkeep | Step::Draw => 1,
            Step::PrecombatMain => 2,
            s if s.is_combat() => 3,
            Step::PostcombatMain => 4,
            _ => 5,
        };
        let steps = Step::TURN.into_iter().filter(|s| *s >= self);
        steps.map(|step| Planned { step, phase: phase(step) }).collect()
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Turn {
    /// The opponent who was chosen to be attacked. [CR 507.1]
    pub(crate) defending: Option<PlayerId>,
    /// 1 for the first turn of the game; 0 while the game is being set up.
    pub number: u32,
    /// [CR 102.1]
    pub active: PlayerId,
    /// Who took the first turn of the game.
    pub starting: PlayerId,
    pub step: Step,
    /// The tokens created "for each" of several players, with the player each is for.
    #[serde(default)]
    pub(crate) made_for: Vec<(ObjId, PlayerId)>,
    /// Whether state-based actions have been performed while it was checked if there are any.
    /// [CR 514.3a]
    #[serde(default)]
    pub(crate) acted: bool,
    /// Whose turn the one before this one was. [CR 502.2]
    pub(crate) active_before: Option<PlayerId>,
    /// Who cast each of the spells of the turn before this one.
    pub(crate) cast_before: Vec<PlayerId>,
    /// Who took the last turn that wasn't an extra one.
    pub(crate) regular: PlayerId,
    /// Extra turns to come, the next one last. [CR 500.7]
    pub(crate) extra: Vec<ExtraTurn>,
    /// Which phase of the turn `step` is in.
    pub(crate) phase: u32,
    /// The last phase that has begun: not one that was skipped. [CR 614.10]
    pub(crate) entered: Option<u32>,
    /// What happens first in the next turn, phase, or step that isn't skipped. [CR 614.10b]
    pub(crate) postponed: Vec<(Span, Aftermath)>,
    /// Steps still to come this turn. Effects that add or skip steps edit this.
    pub(crate) queue: VecDeque<Planned>,
    /// The steps that have begun this turn, the current one last.
    pub(crate) begun: Vec<Planned>,
    pub attackers: Vec<Attacker>,
    /// Blocking creatures, even if they aren't blocking anything any more. [CR 509.1g]
    pub(crate) blockers: Vec<ObjId>,
    /// The attacks declared this turn. [CR 508.6, 608.2i]
    pub(crate) attacked: Vec<Attacked>,
    /// Who is, or last was, the defending player for creatures that attack or attacked
    /// this turn, and what they attack. [CR 508.5, 702.49c]
    pub(crate) defenders: Vec<(ObjId, PlayerId, Entity)>,
    /// Whether any creature has attacked in this combat phase. [CR 508.8]
    pub(crate) fought: bool,
    /// Between the two combat damage steps of a phase: the creatures that had first or
    /// double strike as the first one began. [CR 510.4]
    pub(crate) struck: Option<Vec<ObjId>>,
    /// The spells cast this turn, in order, and by whom.
    pub(crate) cast: Vec<(PlayerId, ObjId)>,
    /// The cards discarded this turn, as what they became.
    pub(crate) discarded: Vec<ObjId>,
    /// What was tapped to crew or saddle something this turn, or became crewed.
    /// [CR 702.122c, 702.171c]
    pub(crate) worked: Vec<(Act, ObjId, Option<ObjId>)>,
    /// The Attractions that players have visited this turn. [CR 701.52a]
    pub(crate) visited: Vec<(PlayerId, ObjId)>,
    /// The keyword actions that players have done this turn. [CR 603.1b]
    pub(crate) done: Vec<(PlayerId, Act)>,
    /// How many times abilities have resolved this turn. [CR 603.7h]
    pub(crate) resolutions: Vec<(ObjId, AbilityId, u32)>,
    /// The abilities for whose costs spells were cast this turn. [CR 702.185c]
    pub(crate) cast_for: Vec<Keyword>,
    /// Who has begun to activate which keyword abilities this turn. [CR 702.177b]
    pub(crate) activated: Vec<(PlayerId, Keyword)>,
    /// The sources of the abilities activated this turn. [CR 700.10]
    pub(crate) sources: Vec<ObjId>,
    /// The permissions used this turn that work only once each turn: whose abilities they are.
    pub(crate) used: Vec<(ObjId, AbilityId)>,
    /// Who has done what an ability says to do only once each turn. [CR 603.2h]
    #[serde(default)]
    pub(crate) done_once: Vec<(ObjId, AbilityId, PlayerId)>,
    /// How many permanents have been put into a graveyard this turn.
    pub(crate) buried: u32,
    /// The types of the permanents that have left the battlefield this turn, each only once.
    pub(crate) left: Vec<crate::types::CardTypes>,
    /// The sources that dealt combat damage to players this turn, as they were then, and who
    /// controlled them. [CR 702.76a]
    pub(crate) hits: Vec<Hit>,
    /// Effects of static abilities that players ignore this turn. [CR 116.2d]
    pub(crate) ignored: Vec<(PlayerId, ObjId, AbilityId)>,
}

impl Turn {
    /// Before the first turn, which this player will have.
    pub(crate) fn before(player: PlayerId) -> Turn {
        Turn {
            made_for: vec![],
            acted: false,
            done_once: vec![],
            defending: None,
            entered: None,
            postponed: vec![],
            ignored: vec![],
            number: 0,
            active: player,
            starting: player,
            step: Step::Untap,
            active_before: None,
            cast_before: vec![],
            regular: player,
            extra: vec![],
            queue: VecDeque::new(),
            attackers: vec![],
            defenders: vec![],
            phase: 0,
            begun: vec![],
            blockers: vec![],
            attacked: vec![],
            fought: false,
            struck: None,
            cast: vec![],
            buried: 0,
            sources: vec![],
            used: vec![],
            left: vec![],
            hits: vec![],
            discarded: vec![],
            worked: vec![],
            visited: vec![],
            done: vec![],
            resolutions: vec![],
            activated: vec![],
            cast_for: vec![],
        }
    }
}

/// An extra turn to come.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct ExtraTurn {
    pub player: PlayerId,
    /// Steps of it that are to be skipped.
    pub skips: Vec<Step>,
}

/// What can be skipped. [CR 614.10]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Span {
    Turn,
    Phase,
    Step,
}

/// A step to come, or that was, and which phase of the turn it belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Planned {
    pub step: Step,
    pub phase: u32,
}

/// A source of combat damage to a player, as it was then.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Hit {
    pub source: ObjId,
    pub by: PlayerId,
    pub chars: Arc<Chars>,
}

/// A creature that was declared as an attacker.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Attacked {
    pub obj: ObjId,
    pub by: PlayerId,
    /// What it was declared as attacking. [CR 508.6, 508.7a]
    pub target: Entity,
    /// The combat phase in which it did.
    pub phase: u32,
    /// Something required it to. [CR 506.7]
    pub had_to: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Attacker {
    pub obj: ObjId,
    /// The player, planeswalker, or battle it attacks; `None` if that has been removed
    /// from combat. [CR 506.4c]
    pub target: Option<Entity>,
    /// [CR 508.5]
    pub defender: PlayerId,
    /// Whether what it attacks is a planeswalker, or was one. [CR 702.19e]
    #[serde(default)]
    pub(crate) walker: bool,
    /// `None` until blockers are declared. Stays true if the blockers leave. [CR 509.1h]
    pub blocked: Option<bool>,
    pub blockers: Vec<ObjId>,
    /// Which band it is in. That lasts until it is removed from combat.
    /// They stay creatures of their own. [CR 702.22e, 702.22f, 702.22g]
    pub band: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum GameResult {
    Win(PlayerId),
    /// All players of a team have won. [CR 104.2c]
    TeamWin(Vec<PlayerId>),
    /// All remaining players lost at once, or nothing can stop a loop.
    /// [CR 104.4a, 104.4b]
    Draw,
    /// Not a game result under the rules: the simulation was cut short.
    Aborted(AbortReason),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum AbortReason {
    DecisionLimit,
}

/// Whom a player can attack in a game with more than two players. [CR 506.2a, 806.2b]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Attacks {
    /// All opponents at once. [CR 802.2]
    #[default]
    Several,
    /// One opponent, chosen as combat begins. [CR 507.1, 703.4h]
    One,
    /// Only the opponent next to them on the left, who also has the next turn. [CR 803.1a]
    Left,
    /// Only the opponent next to them on the right. [CR 803.1b]
    Right,
    /// Every opponent next to them. [CR 809.3c, 811.4]
    Neighbors,
}

/// Who takes the first turn. [CR 103.1]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum First {
    /// A random player gets to choose.
    RandomChooser,
    /// This player gets to choose, e.g. the loser of the previous game.
    Chooser(PlayerId),
    /// Already settled.
    Player(PlayerId),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub seed: u64,
    pub first: First,
    /// Unless the kind of game says how much: see `Config::life`. [CR 103.4, 119.1]
    pub starting_life: Option<i32>,
    pub hand_size: u32,
    /// Whether decks have commanders. What follows is by default as those games have it: players
    /// can attack several others, whose distance doesn't matter. [CR 903.2]
    pub commander: Option<CommanderGame>,
    pub attacks: Attacks,
    /// How many seats away the range of influence of each player reaches. One number counts for
    /// all of them, and none means that it isn't limited.
    /// [CR 801.2, 801.2a, 806.2, 806.2a]
    pub ranges: Vec<u8>,
    /// The team of each player, in the order of the seats, or nothing if all play for themselves.
    /// See `Config::team_vs_team` and so on for how the usual variants are played. [CR 102.3]
    pub teams: Vec<u8>,
    /// Whether each team has an emperor, who sits in the middle. [CR 809.2]
    pub emperors: bool,
    /// Whether players can give their creatures to teammates. [CR 804.1]
    pub deploy_creatures: bool,
    /// Whether the players of a team take their turns together. [CR 805.1]
    pub shared_turns: bool,
    /// Whether they have one life total and share their poison counters. [CR 810.4, 810.10]
    pub shared_life: bool,
    /// Whether several players take their turns at the same time, one for every four players.
    /// [CR 807.4]
    pub turn_markers: bool,
    /// Those who have schemes: one player against a team, or everybody.
    /// See `Config::archenemy` and `Config::supervillain_rumble`. [CR 904.2a, 904.12b]
    pub archenemies: Vec<PlayerId>,
    /// Whether it is played for ante, and cards about that can be in the decks. [CR 407.1]
    pub ante: bool,
    /// Whether it is a Planechase game, and whether each player has a planar deck. [CR 901.1]
    pub planechase: Option<PlanarDecks>,
    /// Take choices with a single legal answer without asking. They are logged.
    pub auto_forced: bool,
    /// Ask owners to order cards put into a graveyard together [CR 404.3].
    /// Off, they go in an arbitrary fixed order.
    pub ask_graveyard_order: bool,
    /// Let players choose the order of permanents with continuous effects that enter the
    /// battlefield under their control at the same time. Otherwise it is arbitrary.
    /// [CR 613.7m]
    pub ask_timestamp_order: bool,
    /// Ask in which order to pay the parts of a cost [CR 601.2h]. Off, they are
    /// paid in the order they are written, mana first; it hardly ever matters.
    pub ask_payment_order: bool,
    /// End the game as `Aborted` after this many decisions.
    pub decision_limit: u64,
    pub record_log: bool,
    /// Keep how things were at the end of each turn, for `Game::turn_ends`.
    pub record_turns: bool,
    /// Keep what players play, cast, and activate, for `Game::plays`.
    pub record_plays: bool,
    /// Check structural invariants after every event and panic if one fails.
    pub check_invariants: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            seed: 0,
            first: First::RandomChooser,
            starting_life: None,
            hand_size: 7,
            commander: None,
            attacks: Attacks::Several,
            ranges: vec![],
            teams: vec![],
            emperors: false,
            deploy_creatures: false,
            shared_turns: false,
            shared_life: false,
            turn_markers: false,
            archenemies: vec![],
            ante: false,
            planechase: None,
            auto_forced: true,
            ask_graveyard_order: true,
            ask_timestamp_order: true,
            ask_payment_order: false,
            decision_limit: 50_000,
            record_log: false,
            record_turns: false,
            record_plays: false,
            check_invariants: false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LogEntry {
    Decision {
        player: PlayerId,
        decider: PlayerId,
        reason: Reason,
        answer: Answer,
        auto: bool,
    },
    /// Simultaneous events.
    Events(Vec<Event>),
}

/// A complete game, including any work in progress. Cloning gives an independent
/// game that continues identically.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub(crate) config: Arc<Config>,
    pub(crate) cards: Arc<Vec<Card>>,
    pub(crate) players: Shared<Player>,
    pub(crate) objects: Objects,
    /// Without those that are phased out.
    /// Shared by all players, and empty as the game begins. [CR 403.1]
    pub(crate) battlefield: Vec<ObjId>,
    pub(crate) phased_out: Vec<ObjId>,
    /// [CR 732.1]
    pub(crate) time: Option<TimeOfDay>,
    /// The Oracle card reference, if a card of this game has a player choose a card name or
    /// creates a token by the name of a card.
    /// [CR 108.1, 201.4]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reference: Option<Arc<Vec<Arc<CardDef>>>>,
    /// The dungeon cards that each player owns outside the game. [CR 309.2]
    pub(crate) dungeons: Arc<Vec<Arc<Chars>>>,
    /// [CR 201.3a]
    pub(crate) synonyms: crate::names::Synonyms,
    /// Those of all nonlegendary creature cards, if something needs them. [CR 612.7]
    #[serde(default)]
    pub(crate) creature_names: Arc<crate::names::Names>,
    /// The main game, if this is a subgame. [CR 730.1a]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) main: Option<Box<MainGame>>,
    /// Who controls the player whose turn it is, if somebody else or an effect does. [CR 724.1]
    /// Since when that has been settled goes along with it.
    pub(crate) in_control: Option<(PlayerId, u64)>,
    /// Who will control whom during that player's next turn, in the order of the effects: first
    /// the player who is controlled. [CR 724.1, 724.1a, 724.1b]
    /// The last number says when the effect was created.
    pub(crate) to_control: Vec<(PlayerId, PlayerId, u64)>,
    /// The spell or ability that began to resolve last. It has finished once it isn't there.
    pub(crate) resolving: Option<ObjId>,
    /// Who the monarch is and who has the initiative. [CR 726.1, 727.1]
    pub(crate) titles: BTreeMap<Title, PlayerId>,
    /// Bottom first; the last resolves next.
    pub(crate) stack: Vec<ObjId>,
    pub(crate) exile: Vec<ObjId>,
    /// [CR 407.1]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) ante: Vec<ObjId>,
    pub(crate) command: Vec<ObjId>,
    pub(crate) turn: Turn,
    /// Those of a Grand Melee game, by their numbers, and with which of them it goes on now.
    /// [CR 807.4]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) markers: Vec<TurnMarker>,
    #[serde(default)]
    pub(crate) at_marker: usize,
    /// Extra turns that players take before their next one. [CR 807.4i, 807.4j]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) owed: Vec<ExtraTurn>,
    pub(crate) next_obj: u32,
    pub(crate) clock: u64,
    pub(crate) rng: Rng,
    /// One per player, for their library.
    pub(crate) shufflers: Vec<Rng>,
    pub(crate) frames: Vec<Frame>,
    pub(crate) pending: Option<Decision>,
    pub(crate) answer: Option<Answer>,
    /// The action the answer stands for, if it is about what to do with priority.
    pub(crate) chosen: Option<Choice>,
    /// The batch most recently committed, for the frame that proposed it.
    pub(crate) committed: Vec<Event>,
    /// Whether the payment a frame just made on behalf of its parent succeeded.
    /// How the last payment was made; `None` if it wasn't.
    pub(crate) paid: Option<Receipt>,
    /// Abilities that have triggered but are not on the stack yet. [CR 603.3]
    pub(crate) triggered: Vec<Pending>,
    pub(crate) delayed: Vec<Delayed>,
    pub(crate) returns: Vec<Return>,
    /// Cards drawn while something was being cast, which nobody has seen yet. [CR 121.8]
    pub(crate) unseen: Vec<ObjId>,
    /// Cards that were just drawn as the first of a turn, until it is settled whether they are
    /// revealed. [CR 121.9]
    pub(crate) first_drawn: Vec<ObjId>,
    /// Effects of spells and abilities that have resolved. [CR 611.2]
    pub(crate) lasting: Shared<Lasting>,
    pub(crate) quiet: Quiet,
    pub(crate) stir: Stir,
    /// Who answers instead of a player who has left. [CR 800.4g]
    pub(crate) stand_in: Option<crate::leaving::StandIn>,
    pub(crate) result: Option<GameResult>,
    pub(crate) decisions: u64,
    pub(crate) log: Shared<LogEntry>,
    #[serde(default)]
    pub(crate) history: Arc<crate::history::History>,
}

/// Everything that affects how the game continues; not the log or the history, the config, or the card
/// reference.
impl Hash for Game {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let Game {
            config: _,
            reference: _,
            dungeons: _,
            synonyms: _,
            creature_names: _,
            titles,
            main,
            in_control,
            to_control,
            resolving,
            cards,
            players,
            objects,
            battlefield,
            phased_out,
            time,
            stack,
            exile,
            ante,
            command,
            turn,
            markers,
            at_marker,
            owed,
            next_obj,
            clock,
            rng,
            shufflers,
            frames,
            pending,
            answer,
            chosen,
            committed,
            paid,
            triggered,
            delayed,
            returns,
            lasting,
            unseen,
            first_drawn,
            quiet,
            stir,
            stand_in,
            result,
            decisions: _,
            log: _,
            history: _,
        } = self;
        cards.iter().for_each(|c| (c.digest, c.owner).hash(h));
        (players, objects, battlefield, phased_out, stack, exile, ante, command, turn).hash(h);
        (next_obj, clock, rng, shufflers, frames, pending, answer, committed, paid, result).hash(h);
        (chosen, triggered, delayed, returns, lasting, unseen, first_drawn, quiet, stir).hash(h);
        stand_in.hash(h);
        (time, titles, in_control, to_control, resolving, main).hash(h);
        (markers, at_marker, owed).hash(h);
    }
}

/// FNV-1a. Unlike the standard hasher it is not randomly keyed.
pub(crate) struct StableHasher(u64);

impl Default for StableHasher {
    fn default() -> Self {
        StableHasher(FNV_BASIS)
    }
}

const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

impl Hasher for StableHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

impl Game {
    pub fn config(&self) -> &Config {
        &self.config
    }
    pub fn players(&self) -> &[Player] {
        &self.players
    }
    pub fn player(&self, p: PlayerId) -> &Player {
        &self.players[p.index()]
    }
    pub fn turn(&self) -> &Turn {
        &self.turn
    }
    /// The players whose turn the first one was: several if they share their turns. [CR 805.4a]
    /// Also those who have left since.
    pub fn first_players(&self) -> Vec<PlayerId> {
        let first = self.turn.starting;
        let all = (0..self.players.len()).map(|i| PlayerId(i as u8));
        all.filter(|p| self.same_side(first, *p)).collect()
    }
    /// Who took the first turn. Settled once the opening hands are drawn.
    pub fn first_player(&self) -> PlayerId {
        self.turn.starting
    }
    pub fn battlefield(&self) -> &[ObjId] {
        &self.battlefield
    }
    pub fn stack(&self) -> &[ObjId] {
        &self.stack
    }
    pub fn exile(&self) -> &[ObjId] {
        &self.exile
    }
    pub fn command(&self) -> &[ObjId] {
        &self.command
    }
    pub fn result(&self) -> Option<&GameResult> {
        self.result.as_ref().filter(|_| self.main.is_none())
    }
    pub fn log(&self) -> &[LogEntry] {
        &self.log
    }
    /// Decisions made so far, automatic ones included.
    pub fn decisions(&self) -> u64 {
        self.decisions
    }

    /// The object, or its last-known information if it has left its zone.
    pub fn object(&self, id: ObjId) -> Option<&Object> {
        self.objects.get(id)
    }
    pub(crate) fn obj(&self, id: ObjId) -> &Object {
        self.objects.get(id).expect("no such object")
    }

    /// Current characteristics, or last-known ones if it has left.
    pub fn chars(&self, id: ObjId) -> &Chars {
        let o = self.obj(id);
        match &o.departed {
            Some(d) => &d.chars,
            None => o.current.as_ref().unwrap_or_else(|| self.base_chars(o)),
        }
    }
    pub(crate) fn chars_arc(&self, id: ObjId) -> Arc<Chars> {
        let o = self.obj(id);
        let now = || o.current.as_ref().unwrap_or_else(|| self.base_chars(o)).clone();
        o.departed.as_ref().map_or_else(now, |d| d.chars.clone())
    }
    /// Its copiable values, where the layers after the first one begin.
    /// [CR 613.2b, 613.2c, 708.2, 708.10]
    pub(crate) fn base_chars<'a>(&'a self, o: &'a Object) -> &'a Arc<Chars> {
        o.face_down.as_ref().map_or_else(|| self.face_up_chars(o), |f| &f.chars)
    }
    /// The same if it were face up. [CR 708.8]
    pub(crate) fn face_up_chars<'a>(&'a self, o: &'a Object) -> &'a Arc<Chars> {
        let c = self.before_status(o);
        if o.zone != Zone::Battlefield {
            return c;
        }
        match c.other.as_deref() {
            Some(Sides { layout: Layout::Flip, each, .. }) if o.flipped => &each[0],
            Some(Sides { layout: Layout::Room, each, .. }) => match o.doors {
                0 => &each[2],
                3 => c,
                one => &each[one as usize - 1],
            },
            _ => c,
        }
    }
    /// The same as if it weren't flipped and all of it were unlocked. Copies are made of this, but
    /// what they are depends on their own status. [CR 707.3, 709.5b, 710.2]
    pub(crate) fn before_status<'a>(&'a self, o: &'a Object) -> &'a Arc<Chars> {
        o.copiable.as_ref().unwrap_or_else(|| self.own_chars(o))
    }
    /// Without any effects or counters. Only one face of a card counts.
    /// [CR 709.3b, 712.6, 712.6a, 712.6c, 712.6d, 712.6e, 716.3b, 716.4, 719.3b, 719.4]
    /// [CR 721.3b, 721.4]
    pub(crate) fn own_chars<'a>(&'a self, o: &'a Object) -> &'a Arc<Chars> {
        self.side_chars(o, o.side).unwrap_or_else(|| self.ordinary_chars(o))
    }
    /// What it is with side 0, and everything else it could be.
    pub(crate) fn ordinary_chars<'a>(&'a self, o: &'a Object) -> &'a Arc<Chars> {
        match &o.kind {
            ObjKind::Card(c) => &self.cards[c.index()].printed,
            ObjKind::Merged(m) => &m.chars,
            ObjKind::Copy(c) | ObjKind::Token(c) | ObjKind::Emblem(c) | ObjKind::Dungeon(c) => c,
            ObjKind::Ability(a) => &a.chars,
        }
    }
    /// The nth of its other sets of characteristics.
    fn side_chars<'a>(&'a self, o: &'a Object, n: u8) -> Option<&'a Arc<Chars>> {
        self.ordinary_chars(o).other.as_ref()?.each.get((n as usize).checked_sub(1)?)
    }
    /// The object, unless it has left its zone or is phased out.
    pub(crate) fn present(&self, id: ObjId) -> Option<&Object> {
        self.objects.get(id).filter(|o| o.is_there())
    }

    /// What is printed on an object, whatever happens to it now.
    pub fn printed(&self, id: ObjId) -> &Chars {
        self.own_chars(self.obj(id))
    }
    pub fn card(&self, id: CardId) -> &Card {
        &self.cards[id.index()]
    }

    /// Players still in the game, in turn order starting with `from`.
    pub fn players_from(&self, from: PlayerId) -> impl Iterator<Item = PlayerId> + use<'_> {
        let n = self.players.len();
        (0..n)
            .map(move |i| PlayerId(((from.index() + i) % n) as u8))
            .filter(|p| self.is_playing(*p))
    }
    /// Everybody, whether or not they are still playing.
    pub(crate) fn each_seat(&self) -> impl Iterator<Item = PlayerId> + use<> {
        (0..self.players.len()).map(|i| PlayerId(i as u8))
    }
    /// Active player, then the others in turn order. [CR 101.4]
    pub fn apnap(&self) -> impl Iterator<Item = PlayerId> + use<'_> {
        self.players_from(self.turn.active)
    }
    /// The nth seat from the starting player's, as the game is set up. It stays the same if somebody
    /// leaves meanwhile, and nothing is found to do for them then. [CR 103.2]
    pub(crate) fn setup_seat(&self, n: usize) -> Option<PlayerId> {
        let all = self.players.len();
        (n < all).then(|| PlayerId(((self.turn.active.index() + n) % all) as u8))
    }
    pub fn next_player(&self, after: PlayerId) -> PlayerId {
        self.players_from(after).find(|p| *p != after).unwrap_or(after)
    }
    pub fn controlled_by(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + use<'_> {
        self.battlefield.iter().copied().filter(move |o| self.obj(*o).controller == Some(p))
    }

    /// Whether the "summoning sickness" rule stops it attacking or using {T}.
    /// [CR 302.6, 702.10b, 702.10c]
    pub fn is_summoning_sick(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        !self.chars(id).has(Keyword::Haste)
            && o.controller.is_none_or(|p| {
                let began = self.player(p).turn_began;
                began == 0 || o.controlled_since > began
            })
    }

    /// The same for two games exactly when they will continue identically.
    pub fn state_hash(&self) -> u64 {
        let mut h = StableHasher::default();
        self.hash(&mut h);
        h.finish()
    }

    /// The zone's list of object ids. Per-player zones belong to `owner`.
    pub fn zone(&self, zone: Zone, owner: PlayerId) -> &[ObjId] {
        let p = &self.players[owner.index()];
        match zone {
            Zone::Library => &p.library,
            Zone::Hand => &p.hand,
            Zone::Graveyard => &p.graveyard,
            Zone::Outside => &p.outside,
            Zone::Attractions => &p.attractions,
            Zone::Schemes => &p.schemes,
            Zone::Planes => &self.players[self.planar_deck_of(owner).index()].planes,
            Zone::Battlefield => &self.battlefield,
            Zone::Stack => &self.stack,
            Zone::Exile => &self.exile,
            Zone::Ante => &self.ante,
            Zone::Command => &self.command,
        }
    }
    pub(crate) fn zone_mut(&mut self, zone: Zone, owner: PlayerId) -> &mut Vec<ObjId> {
        let owner = if zone == Zone::Planes { self.planar_deck_of(owner) } else { owner };
        let p = &mut self.players[owner.index()];
        match zone {
            Zone::Library => &mut p.library,
            Zone::Hand => &mut p.hand,
            Zone::Graveyard => &mut p.graveyard,
            Zone::Outside => &mut p.outside,
            Zone::Attractions => &mut p.attractions,
            Zone::Schemes => &mut p.schemes,
            Zone::Planes => &mut p.planes,
            Zone::Battlefield => &mut self.battlefield,
            Zone::Stack => &mut self.stack,
            Zone::Exile => &mut self.exile,
            Zone::Ante => &mut self.ante,
            Zone::Command => &mut self.command,
        }
    }

    /// Structural invariants, for tests. Describes the first violation found.
    pub fn check_invariants(&self) -> Result<(), String> {
        let mut seen = vec![false; self.cards.len()];
        // Objects that aren't cards, and cards that share an object with another one.
        let (mut extra, mut inside, mut elsewhere) = (0, 0, 0);
        // Those in the main game aren't in this one. [CR 730.2]
        for game in self.with_main_games().skip(1) {
            for (card, _) in game.cards_there() {
                elsewhere += 1;
                if std::mem::replace(&mut seen[card.index()], true) {
                    return Err(format!("card {card:?} is in two games"));
                }
            }
        }
        // Those of players who have left. [CR 800.4a]
        for (card, _) in self.players.iter().flat_map(|p| &p.left).flat_map(|l| &l.cards) {
            elsewhere += 1;
            if std::mem::replace(&mut seen[card.index()], true) {
                return Err(format!("card {card:?} hasn't left"));
            }
        }
        for o in self.objects.iter().filter(|o| o.departed.is_none()) {
            match o.kind {
                // It stands for one that is in the main game. [CR 730.4]
                ObjKind::Card(c) if o.in_main.is_some() => {
                    if o.zone != Zone::Outside || !seen[c.index()] {
                        return Err(format!("{:?} stands for nothing", o.id));
                    }
                    extra += 1;
                }
                ObjKind::Card(c) if std::mem::replace(&mut seen[c.index()], true) => {
                    return Err(format!("card {c:?} is in two places"));
                }
                ObjKind::Card(_) => {}
                ObjKind::Merged(ref m) => {
                    if o.zone != Zone::Battlefield || m.parts.len() < 2 {
                        return Err(format!("{:?} can't be merged in {:?}", o.id, o.zone));
                    }
                    let parts = self.parts(o);
                    inside += parts.len() - 1;
                    for p in &parts {
                        match p.kind {
                            ObjKind::Card(c) if std::mem::replace(&mut seen[c.index()], true) => {
                                return Err(format!("card {c:?} is in two places"));
                            }
                            ObjKind::Card(_) => {}
                            _ => extra += 1,
                        }
                    }
                }
                ObjKind::Copy(_) if o.zone == Zone::Battlefield => {
                    return Err(format!("{:?} should have become a token", o.id));
                }
                ObjKind::Copy(_) | ObjKind::Token(_) | ObjKind::Emblem(_) => extra += 1,
                // [CR 309.3]
                ObjKind::Dungeon(_) => {
                    let marker = self.player(o.owner).marker;
                    if o.zone != Zone::Command || marker.is_none_or(|m| m.dungeon != o.id) {
                        return Err(format!("{:?} is no dungeon that anyone is in", o.id));
                    }
                    extra += 1;
                }
                ObjKind::Ability(_) if o.zone != Zone::Stack => {
                    return Err(format!("{:?} outlived its time on the stack", o.id));
                }
                ObjKind::Ability(_) => extra += 1,
            }
            if o.zone == Zone::Stack && o.announced.is_none() {
                return Err(format!("{:?} in {:?} has the wrong kind of data", o.id, o.zone));
            }
            let commands = matches!(o.kind, ObjKind::Emblem(_))
                || o.zone == Zone::Command && self.stays_in_command_zone(&o.kind);
            let controlled = matches!(o.zone, Zone::Battlefield | Zone::Stack) || commands;
            if controlled != o.controller.is_some() {
                return Err(format!(
                    "{:?} in {:?} has controller {:?}",
                    o.id, o.zone, o.controller
                ));
            }
            if o.counters.values().any(|n| *n == 0) {
                return Err(format!("{:?} has zero counters of some kind", o.id));
            }
            if o.zone != Zone::Battlefield && (o.tapped || o.damage > 0) {
                return Err(format!("{:?} has status outside the battlefield", o.id));
            }
        }
        if let Some(id) = self.misremembered() {
            return Err(format!("the kinds of abilities of {id:?} are out of date"));
        }
        let mut fresh = self.clone();
        fresh.objects.unsettle(); // Don't take anything for granted.
        fresh.apply_layers();
        for (o, now) in self.objects.iter().zip(fresh.objects.iter()) {
            if (&o.current, o.controller) != (&now.current, now.controller) {
                return Err(format!("the characteristics of {:?} are out of date", o.id));
            }
        }
        if let Some(i) = seen.iter().position(|s| !s) {
            return Err(format!("card {i} is lost"));
        }
        // Every object is in the list of its zone, once, and nothing else is.
        let mut listed = vec![];
        let shared = [Zone::Battlefield, Zone::Stack, Zone::Exile, Zone::Command, Zone::Ante];
        for z in shared {
            listed.extend(self.zone(z, PlayerId(0)).iter().map(|o| (*o, z, None)));
        }
        for (_, a) in self.turns_away() {
            listed.extend(a.stack.iter().map(|o| (*o, Zone::Stack, None)));
        }
        listed.extend(self.phased_out.iter().map(|o| (*o, Zone::Battlefield, None)));
        for (i, p) in self.players.iter().enumerate() {
            let owner = Some(PlayerId(i as u8));
            listed.extend(p.library.iter().map(|o| (*o, Zone::Library, owner)));
            listed.extend(p.hand.iter().map(|o| (*o, Zone::Hand, owner)));
            listed.extend(p.graveyard.iter().map(|o| (*o, Zone::Graveyard, owner)));
            listed.extend(p.outside.iter().map(|o| (*o, Zone::Outside, owner)));
            listed.extend(p.attractions.iter().map(|o| (*o, Zone::Attractions, owner)));
            listed.extend(p.schemes.iter().map(|o| (*o, Zone::Schemes, owner)));
            // The owner of a deck that everybody uses changes. [CR 901.15b]
            let one = self.config.planechase == Some(PlanarDecks::One);
            let owner = |o: &ObjId| if one { Some(self.obj(*o).owner) } else { owner };
            listed.extend(p.planes.iter().map(|o| (*o, Zone::Planes, owner(o))));
        }
        listed.sort_unstable();
        let private = |z| !shared.contains(&z);
        let present = self.objects.iter().filter(|o| o.departed.is_none());
        let expected = present.map(|o| (o.id, o.zone, private(o.zone).then_some(o.owner)));
        if !expected.eq(listed.iter().copied()) {
            return Err(format!("the zones' lists disagree with the objects: {listed:?}"));
        }
        if listed.len() + inside + elsewhere != self.cards.len() + extra {
            let (n, cards) = (listed.len(), self.cards.len());
            return Err(format!("{n} objects for {cards} cards and {extra} others"));
        }
        let away = self.turns_away().flat_map(|(_, a)| &a.turn.attackers);
        for a in self.turn.attackers.iter().chain(away) {
            for id in std::iter::once(&a.obj).chain(&a.blockers) {
                if self.present(*id).is_none() {
                    return Err(format!("{id:?} is in combat but not on the battlefield"));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finding_objects_by_id() {
        let mut all = Objects::default();
        let there = |all: &Objects, ids: &[u32]| {
            for n in 0..50 {
                let at = ids.iter().position(|i| *i == n);
                assert_eq!(all.position(ObjId(n)), at, "{n}");
            }
        };
        there(&all, &[]);
        for n in [3, 4, 5, 9, 40, 41, 43, 42, 12, 10] {
            let kind = ObjKind::Card(CardId(0));
            all.insert(Object::new(ObjId(n), kind, Zone::Hand, PlayerId(0), 0));
        }
        there(&all, &[3, 4, 5, 9, 10, 12, 40, 41, 42, 43]);
        all.retain(|o| !o.id.0.is_multiple_of(3) && o.id.0 != 43);
        there(&all, &[4, 5, 10, 40, 41]);
    }
}
