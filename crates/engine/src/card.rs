//! Card definitions: what is printed on a card, and the ability language.
//!
//! These types *are* the card file format (see docs/CARD_FORMAT.md). Everything
//! here is immutable data; nothing refers to a running game.

pub use crate::keywords::{Keyword, Named};
use crate::stickers::StickerKind;
use crate::{
    actions::Act,
    state::{Step, Zone},
    token::Token,
    types::{
        CardType, CardTypes, Color, ColorSet, CounterKind, Designation, ManaCost, ManaType,
        Subtype, SubtypeKind, Supertype, Supertypes, TimeOfDay, Title,
    },
    view::AbilityId,
    words::{Word, WordKind},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// One card as printed. Fields that are absent on the card are left out.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardDef {
    pub name: Arc<str>,
    /// Absent means "no mana cost", which is unpayable. [CR 118.6, 202.1b]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_cost: Option<ManaCost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_indicator: Option<ColorSet>,
    #[serde(default, skip_serializing_if = "Supertypes::is_empty")]
    pub supertypes: Supertypes,
    pub types: CardTypes,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtypes: Vec<Subtype>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Ability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toughness: Option<i32>,
    /// [CR 306.5a, 209.1]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<i32>,
    /// [CR 310.4a, 210.1]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense: Option<i32>,
    /// What else is printed on it, if it is more than one ordinary face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<Box<Other>>,
    /// The name of the original printing, if this one's name is interchangeable with that.
    /// [CR 201.3, 201.3c]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<Arc<str>>,
    /// The numbers that are lit up on an Attraction card. Cards with the same name can have
    /// different ones: this lists what there is, and the card has the first of them. [CR 718.1]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<Vec<u8>>,
    /// How many colors are to be circled on it as a deck is made. [CR 207.5]
    #[serde(default)]
    pub circles: usize,
    /// Those that have been, for a card in a deck: "Cryptic Spires (W U)". [CR 207.5]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub circled: Vec<Color>,
    /// Of a vanguard. [CR 211.1]
    #[serde(default, skip_serializing_if = "is_unmodified")]
    pub hand_modifier: i32,
    /// [CR 212.1]
    #[serde(default, skip_serializing_if = "is_unmodified")]
    pub life_modifier: i32,
}
impl CardDef {
    /// It has an Astrotorium card back. [CR 718.1, 718.6]
    pub fn is_attraction(&self) -> bool {
        self.subtypes.iter().any(|s| s.name() == "Attraction")
    }
}

/// Another set of characteristics on the same card.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Other {
    /// The back face of a nonmodal double-faced card. [CR 712.2]
    Back(CardDef),
    /// The back face of a modal double-faced card. [CR 712.3]
    Modal(CardDef),
    /// The Adventure of an adventurer card: subtype and all. [CR 716.2]
    Adventure(CardDef),
    /// The Omen of an omen card. [CR 721.2]
    Omen(CardDef),
    /// The prepare spell of a preparation card. [CR 723.2]
    Prepare(CardDef),
    /// The right half of a split card. The rest of the definition is the left half. [CR 709.1]
    Split(CardDef),
    /// One card of a meld pair, with the name of its counterpart. One of the two also says what they
    /// are together. [CR 713.1, 713.1a]
    Meld {
        with: Arc<str>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        into: Option<CardDef>,
    },
    /// The bottom half of a flip card, without its color and mana cost. [CR 710.1b, 710.1c]
    Flip(CardDef),
    /// The right half of a split card with a shared type line, such as a Room. [CR 709.5]
    Room(CardDef),
    /// What a prototype card has instead if it is cast prototyped. [CR 719.2, 702.160a]
    Prototype { mana_cost: ManaCost, power: i32, toughness: i32 },
}
impl Other {
    /// The other face, half, or inset frame. A prototype is not a card in itself.
    pub fn def(&self) -> Option<&CardDef> {
        match self {
            Other::Back(c)
            | Other::Modal(c)
            | Other::Adventure(c)
            | Other::Omen(c)
            | Other::Prepare(c)
            | Other::Split(c)
            | Other::Flip(c)
            | Other::Room(c) => Some(c),
            Other::Meld { into, .. } => into.as_ref(),
            Other::Prototype { .. } => None,
        }
    }
}

/// The general categories of abilities. [CR 113.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Ability {
    /// What an instant or sorcery does when it resolves. [CR 113.3a]
    Spell(Arc<Body>),
    /// "[what] is a copy of the chosen creature", as that was when it was chosen: `slot` is
    /// linked to this by `Effect::RememberCopy` and `Link`. [CR 707.2c, 613.2a]
    IsCopy {
        what: Ref,
        slot: Slot,
    },
    /// A continuous effect on objects. [CR 604.2, 611.3]
    Static(Arc<Static>),
    /// A characteristic-defining ability: "[This]'s power is equal to". It works in every
    /// zone. [CR 604.3]
    Defines(Arc<Vec<Modify>>),
    /// "Enchant [what]", for an Aura. With several, all of them count.
    /// [CR 303.4, 702.5a, 702.5c]
    Enchant(Vec<Filter>),
    /// "For each generic mana in this spell's total cost, you may [tap one of these] rather
    /// than pay that mana." Applies once the total cost is known. [CR 702.51b, 702.126b, 702.66b]
    PayInstead {
        /// Exile them rather than tap them.
        #[serde(default)]
        exile: bool,
        what: Vec<Filter>,
        /// For each colored mana one of that color as well.
        #[serde(default)]
        colored: bool,
        /// Those used are stored in this slot of the spell. [CR 702.51c]
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// "As an additional cost to cast this spell, ..." [CR 118.8, 202.4]
    AdditionalCost(Vec<Cost>),
    /// "You may pay [cost] as you cast this spell"; whether that was done is asked
    /// with `Condition::Paid(name)`. [CR 118.8b]
    OptionalCost {
        name: Slot,
        cost: Vec<Cost>,
        /// It may be paid any number of times.
        #[serde(default)]
        repeat: bool,
    },
    /// "Splice onto [onto] [cost]": it may be revealed from the hand to add its text to a spell
    /// like this. It can't have modes. [CR 702.47a]
    Splice {
        onto: Vec<Filter>,
        cost: Vec<Cost>,
    },
    /// "You may choose all modes of this spell instead of just the number specified." Whether
    /// that was done is asked with `Condition::Paid(name)`. [CR 702.42a]
    AllModes {
        name: Slot,
    },
    /// "[If only_if,] you may [cost] rather than pay this spell's mana cost." An
    /// empty cost is "without paying its mana cost". [CR 118.9]
    AlternativeCost {
        cost: Vec<Cost>,
        /// Whether it was paid is asked with `Condition::Paid(name)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<Slot>,
        #[serde(default)]
        only_if: Option<Condition>,
        /// "You may cast this card converted": with its back face up, and only for this.
        /// [CR 702.162a, 712.8a]
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
    },
    /// "Any time [only_if] and you don't have [this], you get it for the rest of the game."
    /// [CR 702.131b, 702.195a]
    AnyTime {
        only_if: Condition,
        get: Designation,
    },
    /// "You can't enter this dungeon unless you 'venture into [its type]'."
    OnlyByType,
    /// Only in the definition of a keyword: what the card says after it.
    Given,
    /// Only in the definition of a keyword: all abilities printed below it.
    Below,
    /// "Morph [cost]", or if `mega`, "megamorph [cost]": you may cast this card face down
    /// as a 2/2 creature for {3}, and turn it face up for its morph cost. If `disguise`,
    /// "disguise [cost]": the same, but it has ward {2} face down.
    /// [CR 702.37a, 702.37b, 702.168a]
    Morph {
        cost: Vec<Cost>,
        #[serde(default)]
        mega: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        disguise: bool,
    },
    /// "[Those] cost {1} less to cast." [CR 601.2f]
    CostChange(Arc<CostChange>),
    /// "[If only_if,] [something] can't [happen]." It says nothing about gaining
    /// and losing abilities. [CR 101.2, 101.2a, 614.17]
    Cant {
        what: Cant,
        #[serde(default)]
        only_if: Option<Condition>,
        /// "Any player may pay [cost] for that player to ignore this effect until end
        /// of turn." [CR 116.2d]
        #[serde(default)]
        unless_paid: Option<Vec<Cost>>,
        /// `Stack` if it only works while this is a spell. [CR 702.61a]
        #[serde(default = "battlefield", skip_serializing_if = "is_battlefield")]
        zone: Zone,
    },
    /// "If [something] would [happen], [something else] instead", "prevent all damage that
    /// would be dealt to". [CR 614.1, 615.1]
    Replace(Arc<Replace>),
    /// "[Something] attacks or blocks if able [if only_if]." [CR 508.1d, 509.1c]
    Must {
        what: Must,
        #[serde(default)]
        only_if: Option<Condition>,
    },
    /// "[what] can't attack [whom] unless their controller pays [cost] [for each of
    /// `times`]." [CR 508.1d, 508.1h]
    AttackCost {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Option<Ref>,
        cost: Vec<Cost>,
        #[serde(default = "value_one")]
        times: Value,
        #[serde(default)]
        only_if: Option<Condition>,
    },
    /// "You may [cost] as [this] attacks. When you do, [body]", such as "you may exert this
    /// creature as it attacks". [CR 508.1g, 603.11, 607.2h, 701.43d]
    MayAsAttacks {
        cost: Vec<Cost>,
        #[serde(default)]
        body: Arc<Body>,
    },
    /// "You may reveal this card from your hand as you draw it if it's the first card you've
    /// drawn this turn. When you reveal this card this way, [body]". [CR 121.9, 702.94a]
    MayRevealAsDrawn(Arc<Body>),
    /// "Reveal the first card you draw each turn. Whenever you reveal a [what] card this way,
    /// [body]". That card is `Triggering`. [CR 603.11, 607.2h]
    RevealsFirstDrawn {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        body: Arc<Body>,
    },
    /// "After you roll a die, you may [cost]. If you do, increase or decrease the result by 1",
    /// or reroll it, and others with it. [CR 706.2, 706.2a, 706.2b]
    AfterRoll {
        cost: Vec<Cost>,
        #[serde(default, skip_serializing_if = "is_false")]
        reroll: bool,
        /// "Only once each turn".
        #[serde(default, skip_serializing_if = "is_false")]
        once: bool,
    },
    /// "[what] can't block [whom] unless their controller pays [cost]."
    /// [CR 509.1c, 509.1d]
    BlockCost {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Vec<Filter>,
        cost: Vec<Cost>,
        #[serde(default = "value_one")]
        times: Value,
        #[serde(default)]
        only_if: Option<Condition>,
    },
    /// "[what] can block an additional [n] creatures", or any number of them if there is
    /// no `n`. [CR 509.1a]
    MoreBlocks {
        what: Vec<Filter>,
        #[serde(default)]
        n: Option<u32>,
    },
    /// "[what] can attack as though they didn't have defender." [CR 609.4]
    AttackAsThough {
        what: Vec<Filter>,
        lacks: Keyword,
    },
    /// "[what] can block [whom] as though [they] had [keyword]". [CR 609.4]
    BlockAsThough {
        what: Vec<Filter>,
        whom: Vec<Filter>,
        /// Whether that is about the attackers and not the blockers.
        #[serde(default)]
        attackers: bool,
        keyword: Keyword,
        /// False for "didn't have".
        has: bool,
    },
    /// "Damage [by these sources] is dealt as though its source had [has]". [CR 609.4]
    DamageAsThough {
        #[serde(default)]
        by: Vec<Filter>,
        has: Keyword,
    },
    /// "[what] with [lacks] can be the targets of spells and abilities you control as though they
    /// didn't have [lacks]", hexproof or shroud. [CR 609.4, 702.11e]
    TargetAsThough {
        what: Vec<Filter>,
        lacks: Keyword,
    },
    /// "[who] has [these abilities]", such as "you have hexproof". `This` in them is that player.
    /// [CR 702.11c, 702.16b, 702.18a]
    PlayersHave {
        #[serde(default = "you")]
        who: Ref,
        have: Vec<Ability>,
        #[serde(default)]
        only_if: Option<Condition>,
    },
    /// "You may have [what] assign its combat damage as though it weren't blocked."
    /// [CR 510.1c]
    AssignsAsUnblocked(Vec<Filter>),
    /// "[what] assigns combat damage equal to its toughness rather than its power", and
    /// "stations permanents using its toughness rather than its power". [CR 510.1a, 702.184c]
    UsesToughness {
        what: Vec<Filter>,
        to: Vec<PowerUse>,
    },
    /// "[Type]walk": it can't be blocked as long as the defending player controls a land
    /// like this. [CR 702.14a, 702.14c]
    Landwalk(Vec<Filter>),
    /// "If [when] causes a triggered ability of [of] to trigger, that ability triggers an
    /// additional time." Any cause will do if `when` is absent. [CR 603.2d]
    TriggersAgain {
        #[serde(default)]
        when: Option<When>,
        of: Vec<Filter>,
    },
    /// "[who] has no maximum hand size", or one that is larger, smaller, or some number.
    /// [CR 402.2]
    HandSize {
        who: Ref,
        to: HandSize,
    },
    /// "You may choose not to untap [what] during your untap step." [CR 502.3]
    MayStayTapped(Vec<Filter>),
    /// "You may play an additional land on each of your turns." [CR 305.2]
    MoreLands(u32),
    /// "You may activate the loyalty abilities of [what] twice each turn rather than only once."
    /// [CR 606.3]
    LoyaltyTwice(Vec<Filter>),
    /// "While voting, you get an additional vote", or "you may vote an additional time".
    /// [CR 701.38d]
    MoreVotes {
        #[serde(default)]
        may: bool,
    },
    /// "You may spend mana as though it were mana of any color to [of]", or of any type
    /// unless `colors_only`. For anything if `of` is absent. [CR 609.4b]
    AnyMana {
        #[serde(default)]
        of: Option<Affected>,
        #[serde(default)]
        colors_only: bool,
    },
    /// "You may play lands from your graveyard", "You may cast creature spells from the
    /// top of your library": cards like this from this zone of yours. From a library,
    /// that is only the top card. [CR 601.3]
    MayPlayFrom {
        from: Zone,
        what: Vec<Filter>,
        /// "Once during each of your turns".
        #[serde(default, skip_serializing_if = "is_false")]
        once: bool,
        /// "If you do, it gains [...]": the land, or the spell and the permanent it becomes. It
        /// lasts whatever happens to this. [CR 400.7b, 400.7i, 611.3d]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        gains: Vec<Modify>,
    },
    /// "You may play lands and cast spells from other players' [graveyards] as though those cards
    /// were in your [graveyard]": they still need something that says so there. [CR 609.4a]
    AsThoughOwn(Zone),
    /// "Elemental spells you cast from your hand gain [evoke {4}] as you cast them." They keep it
    /// whatever happens to this. [CR 610.5, 601.2a]
    AsCast {
        of: Affected,
        gain: Vec<Modify>,
    },
    /// "You may play [these cards]", which something has exiled. [CR 601.3]
    MayPlay(Arc<MayPlay>),
    /// "You control [who]", as long as something is so, or only "while they're searching their
    /// libraries". [CR 724.2]
    ControlPlayers {
        who: Ref,
        #[serde(default, skip_serializing_if = "is_false")]
        searching: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only_if: Option<Condition>,
    },
    /// "[This] can't have more than N [kind] counters on it." [CR 122.4]
    MaxCounters {
        kind: CounterKind,
        n: u32,
    },
    /// "You may cast this card from your graveyard [as long as ...]. Its owner may.
    /// [CR 113.6f, 604.6]
    MayCastFrom {
        zones: Vec<Zone>,
        /// "You may play this card": it can be a land. [CR 701.18b]
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
        #[serde(default)]
        only_if: Option<Condition>,
        /// "By paying [cost] rather than its mana cost": only this way. [CR 118.9, 118.9a]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paying: Option<Vec<Cost>>,
        /// "By [cost] in addition to paying its other costs". [CR 118.8]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        plus: Vec<Cost>,
        /// Whether it was cast like this is asked with `Condition::Paid(name)`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<Slot>,
        /// "You may cast this card transformed". [CR 702.146a, 712.8a]
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
    },
    /// "While you're searching your library, you may cast this card from your library."
    /// [CR 608.2g, 113.6e]
    CastWhileSearching,
    /// "Your devotion to each color and each combination of colors is increased by one."
    /// [CR 700.5a]
    MoreDevotion,
    /// "Play with the top card of your library revealed", "your opponents play with
    /// their hands revealed", or `to: You` for "you may look at ... any time".
    /// [CR 401.5]
    Shows {
        what: Ref,
        #[serde(default = "everybody")]
        to: Ref,
    },
    /// "If this card is in your opening hand, you may ..." [CR 103.6, 113.6b]
    OpeningHand(Arc<Body>),
    /// "Any time you could mulligan and this card is in your hand, you may ..." [CR 103.5b]
    CouldMulligan(Arc<Body>),
    /// "[As long as only_if,] you may activate [exhaust] abilities as though they haven't been
    /// activated." [CR 609.4, 702.177b]
    AsThoughUnused {
        word: Keyword,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only_if: Option<Condition>,
    },
    /// "Any time you have priority, you may [pay cost and do this]", without using the stack.
    /// [CR 116.2]
    Special(Arc<Special>),
    /// "You may [plot] these cards from [the top of your library]", as though they were in your
    /// hand. [CR 702.170f]
    SpecialFrom {
        word: Keyword,
        zone: Zone,
        what: Vec<Filter>,
    },
    /// It changes the rules for making decks, and does nothing in a game. [CR 113.6n]
    DeckRule(crate::decks::DeckRule),
    /// "Each blank roll of the planar die is a {CHAOS} roll." [CR 901.3a]
    BlankIsChaos,
    /// "You are the starting player." [CR 103.1c]
    StartingPlayer,
    /// "Hidden agenda", or "double agenda". What is chosen is `Chosen("name")`, and for the second one
    /// `Chosen("other name")`. [CR 702.106]
    HiddenAgenda {
        #[serde(default)]
        double: bool,
    },
    /// "Companion — Each [each] card in your starting deck is [is]." [CR 702.139a]
    Companion {
        each: Vec<Filter>,
        is: Vec<Filter>,
    },
    /// "Before you shuffle your deck to start the game, you may reveal this card from your deck and
    /// exile" so many of these "you drafted that aren't in your deck." [CR 607.2n]
    SetsAside {
        what: Vec<Filter>,
        #[serde(default = "one", skip_serializing_if = "is_one")]
        min: u32,
        /// Any number if it is `None`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<u32>,
    },
    /// "Cast this spell only [if ...]." [CR 601.3]
    CastOnlyIf(Condition),
    /// "[You] may cast [something] as though it had flash." [CR 601.3b]
    AsThoughFlash(Arc<AsThoughFlash>),
    Activated(Arc<Activated>),
    Triggered(Arc<Triggered>),
    /// An ability named by a word. [CR 702.1]
    Keyword(Keyword),
    /// One with a cost, a number, or a quality: "cycling {2}". [CR 702.1a]
    Named(Arc<Named>),
}

/// A replacement or prevention effect. In everything but `would`, `Triggering` is the object
/// that the event is about, `TriggeringPlayer` the player, `TriggeringOther` the other party,
/// and `TriggeringAmount` the amount, as for triggered abilities. [CR 614.1, 615.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replace {
    pub would: Would,
    #[serde(default)]
    pub only_if: Option<Condition>,
    /// What happens to the event. Several things are done in this order.
    pub does: Vec<Instead>,
    /// "You may".
    #[serde(default)]
    pub may: bool,
    /// It is used up by this. Only if a resolving spell or ability creates it.
    #[serde(default)]
    pub next: Option<Next>,
    /// It works from every zone, not only from the battlefield: "put into a graveyard from
    /// anywhere". [CR 113.6]
    #[serde(default)]
    pub anywhere: bool,
    /// Where it works: also in a graveyard or on the stack, and then only there. [CR 113.6b]
    #[serde(default = "battlefield")]
    pub zone: Zone,
}

/// [CR 500.1]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Phase {
    Beginning,
    /// Either of them.
    Main,
    Combat,
    Ending,
}

/// How much a shield can take. [CR 614.3, 615.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Next {
    /// "The next time". [CR 615.8]
    Time,
    /// "The next [N] damage". [CR 615.7]
    Damage(Value),
}

/// An event that would happen.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Would {
    /// [what] would change zones: "die", "be put into a graveyard from anywhere".
    Move {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        from: Option<Zone>,
        #[serde(default)]
        to: Option<Zone>,
        /// "As it resolves", of an instant or sorcery. [CR 608.2n]
        #[serde(default)]
        resolving: bool,
        /// "If a player would discard [what]". [CR 701.9a]
        #[serde(default)]
        discard: bool,
    },
    /// [what] would be destroyed. [CR 701.8]
    Destroy {
        what: Vec<Filter>,
        /// "As the result of an effect": not by a state-based action.
        #[serde(default)]
        by_effect: bool,
    },
    /// [by], or any source, would deal damage to [to], or to anything. [CR 609.7]
    Damage {
        #[serde(default)]
        by: Vec<Filter>,
        #[serde(default)]
        to: Vec<Filter>,
        /// "Combat damage", or "noncombat damage" if it is false.
        #[serde(default)]
        combat: Option<bool>,
        /// "If damage would be dealt to [to]" is about all that is dealt to it at the same
        /// time, and "if a source would deal damage" about that of each source. It matters if
        /// what happens doesn't depend on the amount. [CR 122.1c]
        #[serde(default)]
        whole: bool,
    },
    /// One card. [CR 614.11]
    Draw {
        who: Ref,
        /// "Except the first one they draw in each of their draw steps".
        #[serde(default)]
        but_first: bool,
    },
    /// [who], or one of [what] that they control, would do this keyword action.
    Act {
        act: Act,
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    GainLife {
        who: Ref,
    },
    LoseLife {
        who: Ref,
        /// "Damage that would reduce [their] life total". [CR 120.4c]
        #[serde(default)]
        from_damage: bool,
        /// "Lose life from radiation". [CR 729.1a]
        #[serde(default, skip_serializing_if = "is_false")]
        radiation: bool,
    },
    /// "If you would pay life". The amount is `Value::TriggeringAmount`. What happens instead
    /// still pays the cost. [CR 118.11, 119.4]
    PayLife {
        who: Ref,
    },
    /// "If you would lose the game". It doesn't apply to conceding. [CR 104.3a, 704.7]
    LoseGame {
        who: Ref,
    },
    /// Counters would be put on [on]. [CR 614.16]
    PutCounters {
        on: Vec<Filter>,
        #[serde(default)]
        kind: Option<CounterKind>,
        /// "If an effect would": not to pay a cost.
        #[serde(default)]
        by_effect: bool,
        /// "If it would enter with counters on it". [CR 122.6, 702.150a]
        #[serde(default, skip_serializing_if = "is_false")]
        entering: bool,
    },
    /// One or more tokens would be created under the control of [who]. [CR 614.16]
    CreateTokens {
        who: Ref,
        /// "Creature tokens", as they are created: what continuous effects will do to them
        /// doesn't matter. [CR 701.7b]
        #[serde(default)]
        types: Vec<CardType>,
    },
    /// [who] would draw at least that many cards at once: "two or more". Before any of the
    /// single draws. [CR 121.2a]
    DrawCards {
        who: Ref,
        at_least: u32,
    },
    /// [CR 701.17]
    Mill {
        who: Ref,
    },
    /// [who] would flip a coin, or with `first`, flip any for the first time in a turn. Of several
    /// flipped at once, each is such an event. [CR 705.1]
    FlipCoin {
        who: Ref,
        #[serde(default)]
        first: bool,
    },
    /// [who] would roll one or more dice. [CR 706.1]
    RollDice {
        who: Ref,
    },
    /// [who] would find a card while searching their library, there or in another zone.
    /// [CR 701.23]
    Find {
        who: Ref,
    },
    /// [who] would search a library. [CR 701.23f]
    Search {
        who: Ref,
    },
    /// Mana would be produced as [who] taps [from] for mana. [CR 106.12b]
    Mana {
        #[serde(default)]
        from: Vec<Filter>,
        #[serde(default = "players")]
        who: Ref,
        /// "For two or more mana".
        #[serde(default = "one")]
        at_least: u32,
    },
    /// [who] would begin a turn. Doing nothing instead is skipping it. [CR 614.10]
    Turn {
        who: Ref,
    },
    /// A phase of [whose] turn would begin.
    Phase {
        phase: Phase,
        whose: Ref,
    },
    Step {
        step: Step,
        whose: Ref,
    },
    /// [what] would become untapped.
    Untap {
        what: Vec<Filter>,
    },
    /// [what] would enter the battlefield, as it would be there. An ability about how its own
    /// source enters has `This`; one about others never applies to its source.
    /// [CR 614.1c, 614.1d, 614.12]
    Enter {
        #[serde(default = "itself")]
        what: Vec<Filter>,
        /// From one of these zones, if there are any.
        #[serde(default)]
        from: Vec<Zone>,
        /// Whether it was cast.
        #[serde(default)]
        cast: Option<bool>,
    },
    /// "As [this] is turned face up". [CR 614.1e]
    TurnFaceUp {
        #[serde(default = "itself")]
        what: Vec<Filter>,
    },
    /// "As [this] transforms". [CR 701.27i]
    Transform {
        #[serde(default = "itself")]
        what: Vec<Filter>,
    },
}

/// What happens to an event that would happen.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Instead {
    /// It doesn't happen. This does, which may be nothing.
    Do(Effects),
    /// It happens, and this directly afterwards. In a prevention effect, the damage that was
    /// prevented is the number "prevented". [CR 615.5]
    Also(Effects),
    /// It is this much damage or life, or this many counters or tokens.
    Amount(Value),
    /// Prevent the damage, or this much of it. [CR 615.1a]
    Prevent(Option<Value>),
    /// The damage is dealt to this instead. [CR 614.9]
    Redirect(Ref),
    /// It goes to this zone.
    To {
        zone: Zone,
        /// "Reveal it".
        #[serde(default)]
        reveal: bool,
        /// "On the bottom".
        #[serde(default)]
        bottom: bool,
        /// "Shuffle it into its owner's library".
        #[serde(default)]
        shuffle: bool,
    },
    /// Remove all damage from it, tap it, and remove it from combat instead of destroying it.
    /// [CR 614.8, 701.19]
    Regenerate,
    /// "Flip two coins and ignore one", for each that would be flipped. [CR 705.2]
    TwoCoins,
    /// The coin comes up heads, and they win the flip. [CR 705.3]
    Heads,
    /// "Roll that many dice plus one and ignore the lowest roll". [CR 706.6]
    ExtraDie,
    /// It enters tapped.
    Tapped,
    /// It enters prepared, if it has a prepare spell. [CR 723.3a]
    Prepared,
    /// It enters transformed, if it is a nonmodal double-faced card. [CR 616.1d, 702.145b]
    Transformed,
    /// It enters, or is turned face up, with these counters. [CR 122.6]
    Counters {
        kind: CounterKind,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// It enters under the control of this player.
    Under(Ref),
    /// It enters as a copy of this. If there is nothing to copy, nothing changes.
    /// [CR 707.5]
    CopyOf {
        of: Ref,
        #[serde(default)]
        except: Vec<Except>,
        /// "When you do", or what else happens after it has entered, unless it became a copy
        /// of something else after that. [CR 603.11, 707.9g]
        #[serde(default)]
        then: Effects,
    },
    /// It is this as well: a part of its copiable values. [CR 208.2b, 707.2]
    Being(Vec<Modify>),
    /// It enters attacking or blocking as well, unless something else says how. [CR 508.4e]
    Joins(InCombat),
    /// "That many [these] tokens are created instead".
    Tokens(Arc<crate::token::TokenDef>),
    /// Only this many cards from the top of the library are searched. [CR 701.23f]
    TopOnly(u32),
    /// "Twice as much of that mana": that many times as much.
    ManaTimes(u32),
    /// "[of] instead of any other type", the first type if there are several, and
    /// "[count] mana" if it says so. [CR 106.12b]
    ManaOf {
        of: Palette,
        #[serde(default)]
        count: Option<Value>,
    },
    /// Do this before it happens: "as [this] enters, ...". `Effect::Change` in it is about the
    /// event, and `Effect::Link` remembers something for the abilities of what enters.
    /// [CR 614.12a]
    First(Effects),
}
impl Instead {
    /// What types of mana this produces instead, and whether that is a color of somebody's choice.
    pub(crate) fn mana_instead(&self) -> Vec<(&Palette, bool)> {
        fn within<'a>(e: &'a Effect, picks: &[&Slot], out: &mut Vec<(&'a Palette, bool)>) {
            if let Effect::Change(all) = e {
                for (p, _) in all.iter().flat_map(Instead::mana_instead) {
                    let picked = matches!(p, Palette::Chosen(s) if picks.contains(&s));
                    out.push((p, picked));
                }
            }
            e.nested().for_each(|e| within(e, picks, out));
        }
        let mut out = vec![];
        match self {
            Instead::ManaOf { of, .. } => out.push((of, false)),
            Instead::First(effects) => {
                let picks = effects.iter().filter_map(|e| match e {
                    Effect::ChooseWord { from: Words::Any(WordKind::Color), slot, .. } => {
                        Some(slot)
                    }
                    _ => None,
                });
                let picks: Vec<_> = picks.collect();
                effects.iter().for_each(|e| within(e, &picks, &mut out));
            }
            _ => {}
        }
        out
    }
    /// Whether it does this somewhere.
    pub(crate) fn includes(&self, what: &dyn Fn(&Instead) -> bool) -> bool {
        fn within(e: &Effect, what: &dyn Fn(&Instead) -> bool) -> bool {
            match e {
                Effect::Change(v) => v.iter().any(|i| i.includes(what)),
                e => e.nested().any(|e| within(e, what)),
            }
        }
        what(self) || matches!(self, Instead::First(does) if does.iter().any(|e| within(e, what)))
    }
}

/// "[If only_if,] [of] cost [by] [for each of `times`]." [CR 118.7, 601.2f]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostChange {
    pub of: Affected,
    pub by: Adjust,
    #[serde(default = "value_one")]
    pub times: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum HandSize {
    Is(Value),
    /// Increased by this, or reduced if it is negative.
    Change(Value),
    Unlimited,
}

/// The spells or abilities that something is about. The player casting or activating
/// them is `Ref::TriggeringPlayer`.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Affected {
    /// "This spell". [CR 113.6d]
    This,
    /// "[what] spells [cast_by] casts", or anybody. Targets are asked about with
    /// `Filter::Targets`.
    Spells {
        #[serde(default)]
        cast_by: Option<Ref>,
        #[serde(default)]
        what: Vec<Filter>,
        /// "Cast from graveyards or from exile": from any zone if it doesn't say.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        from: Vec<Zone>,
    },
    /// The spell that `Effect::NextSpell` is about: any that it could be, until one has
    /// been cast. [CR 611.2f]
    Next {
        /// The effect's own `what`, filled in when it begins.
        #[serde(default)]
        like: Vec<Filter>,
    },
    /// "Activated abilities of [of] that [activated_by] activates", of anything if `of`
    /// is empty.
    Abilities {
        #[serde(default)]
        activated_by: Option<Ref>,
        #[serde(default)]
        of: Vec<Filter>,
        /// False if it says "unless they're mana abilities".
        #[serde(default = "yes")]
        mana: bool,
        /// Only loyalty abilities.
        #[serde(default)]
        loyalty: bool,
        /// "Cycling abilities", "equip costs". [CR 702.29f]
        #[serde(default)]
        word: Option<Keyword>,
    },
}
impl Affected {
    /// What spells have to be like.
    pub(crate) fn like(&self) -> &[Filter] {
        match self {
            Affected::Spells { what, .. } | Affected::Next { like: what } => what,
            _ => &[],
        }
    }
}
fn yes() -> bool {
    true
}
fn everybody() -> Ref {
    Ref::Players
}

/// "[what] [does this] as long as [only_if]". [CR 113.3d, 604.1, 611.3, 405.6b]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Static {
    /// Permanents, unless another zone is named.
    #[serde(default = "itself")]
    pub what: Vec<Filter>,
    pub does: Vec<Modify>,
    #[serde(default)]
    pub only_if: Option<Condition>,
    /// Where the ability works from.
    #[serde(default = "battlefield")]
    pub zone: Zone,
    /// "As long as this isn't on the battlefield": it works everywhere but in `zone`.
    /// [CR 113.6c]
    #[serde(default, skip_serializing_if = "is_false")]
    pub elsewhere: bool,
}
fn itself() -> Vec<Filter> {
    vec![Filter::This]
}

/// What comes after "except" when something is copied. It becomes part of what copies of
/// the copy will have. [CR 707.9]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Except {
    /// "It's 7/7", "it's an artifact in addition to its other types", "it has haste".
    /// [CR 707.9a, 707.9b]
    Is(Vec<Modify>),
    /// "It has this ability": the one that is resolving. [CR 707.9a]
    ThisAbility,
    /// "It has no mana cost". [CR 707.9b]
    NoManaCost,
    /// "It doesn't copy that creature's color", but keeps its own. [CR 707.9c]
    KeepsColor,
    /// "It enters with [count] additional [kind] counters on it." Only for something that
    /// enters as a copy. [CR 707.9e]
    Counters {
        kind: CounterKind,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// "If it's [what], ...". Only for something that enters as a copy. [CR 707.9f]
    IfIs { what: Vec<Filter>, then: Vec<Except> },
}

/// One thing that a continuous effect does. Each kind has its place in the layers, so an
/// effect that does several things is a list of these. In the numbers, and in
/// `Control`, `Slot("it")` is the object being changed. [CR 613.1, 613.6]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Modify {
    /// This player controls it. [CR 613.1b]
    Control(Ref),
    /// It has only this name. [CR 612.8]
    Name(Arc<str>),
    /// "Has all names of nonlegendary creature cards in addition to its name." [CR 612.7]
    CreatureNames,
    /// Each `from` in its own text is `to` instead. [CR 612.2]
    Reword {
        from: Word,
        to: Word,
    },
    /// It says "each" where it says "target". [CR 702.96a, 702.96c]
    EachTarget,
    /// Without what is in square brackets: `Filter::Bracketed`. [CR 702.148a]
    NoBrackets,
    /// Its rules text says this as well, after what it says already. [CR 702.47c]
    AddText(Vec<Ability>),
    /// Its rules text is this. [CR 612.5]
    Text(Vec<Ability>),
    /// "It has the full text of [of] and has the text [and]". [CR 612.6]
    FullText {
        of: Ref,
        #[serde(default)]
        and: Vec<Ability>,
    },
    /// Its card types are these, or it has them in addition if `keep`. "It's still a
    /// land" and "becomes an artifact creature" are `keep`. [CR 205.1a, 205.1b]
    CardTypes {
        types: Vec<CardType>,
        #[serde(default)]
        keep: bool,
    },
    LoseCardTypes(Vec<CardType>),
    /// These replace the subtypes from the same set, or are added if `keep`. A land that
    /// gets a basic land type loses its own abilities. [CR 205.1a, 305.7]
    Subtypes {
        types: Vec<Subtype>,
        #[serde(default)]
        keep: bool,
    },
    /// Its subtypes are the chosen one, or it has that in addition if `keep`. Nothing if none
    /// was chosen. [CR 607.2d, 607.5a]
    ChosenType {
        slot: Slot,
        #[serde(default)]
        keep: bool,
    },
    /// "If [this] is your commander, choose a color before the game begins. [This] is the chosen
    /// color." It stays that wherever it goes. [CR 607.2p, 903.4b]
    CommanderColor,
    /// Its color is the chosen one, or it has that in addition.
    ChosenColor {
        slot: Slot,
        #[serde(default)]
        keep: bool,
    },
    /// It is every creature type, for example.
    EverySubtype(SubtypeKind),
    /// It loses all creature types, for example.
    LoseSubtypes(SubtypeKind),
    /// [CR 205.4b]
    Supertypes {
        #[serde(default)]
        add: Vec<Supertype>,
        #[serde(default)]
        lose: Vec<Supertype>,
    },
    /// Its colors are these, or it has them in addition if `keep`; with an empty list it is
    /// colorless. [CR 105.3]
    Colors {
        colors: Vec<Color>,
        #[serde(default)]
        keep: bool,
    },
    /// The word of a name sticker, after so many of the words of its name. [CR 123.6, 612.9]
    AddWord {
        word: Arc<str>,
        after: usize,
    },
    /// "It has all abilities of ability stickers on [these]". [CR 123.7a]
    GainStickers(Ref),
    /// It has or gains these abilities. [CR 113.10]
    Gain(Vec<Ability>),
    /// "It has flying if [one of from] has flying. The same is true for" these keywords: all
    /// that any of those have, with their costs and qualities. [CR 702.1c]
    GainLike {
        words: Vec<Keyword>,
        from: Ref,
    },
    /// "Gains all activated abilities of [these]", those they have when the effect begins. If
    /// they are linked, those it gains are too. [CR 607.5]
    GainActivated(Ref),
    LoseAbilities,
    /// "Loses this ability": the one that says so.
    LoseThis,
    /// The same, once it is known which one that is.
    LoseAbility(AbilityId),
    /// "It gets +X/+0, where X is its power": 2 is "double", and 3 is "triple". What that adds is
    /// settled when the effect begins. [CR 701.10a, 701.10b, 701.10c, 701.11a, 701.11b, 701.11c]
    Multiply {
        #[serde(default = "one")]
        power: u32,
        #[serde(default = "one")]
        toughness: u32,
    },
    /// It is goaded by the controller of this effect. "Goad [that]" lasts `NextTurn(You)`.
    /// [CR 701.15a, 701.15b]
    Goaded,
    /// "It becomes monstrous" and the like. [CR 701.37b, 701.60b, 701.64b]
    Become(Designation),
    /// It loses all instances of these. [CR 113.10b]
    Lose(Vec<Keyword>),
    /// It loses them, and nothing can give it any. [CR 113.11]
    CantHave(Vec<Keyword>),
    /// Its base power and toughness are these, or one of them is. [CR 613.4a, 613.4b]
    Base {
        #[serde(default)]
        power: Option<Value>,
        #[serde(default)]
        toughness: Option<Value>,
    },
    /// It gets +N/+N. [CR 613.4c]
    Boost {
        #[serde(default = "zero")]
        power: Value,
        #[serde(default = "zero")]
        toughness: Value,
    },
    /// Its power and toughness are switched. [CR 613.4d]
    Switch,
}
fn zero() -> Value {
    Value::N(0)
}

/// How long an effect lasts. [CR 611.2a]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Until {
    /// "Until end of turn" or "this turn". [CR 514.2]
    #[default]
    EndOfTurn,
    /// [CR 500.5a]
    EndOfCombat,
    /// "Until [their] next turn". [CR 500.4]
    NextTurn(Ref),
    /// "Until the next end step". [CR 500.4]
    NextStep(Step),
    /// "Until [their] next upkeep". [CR 500.4]
    NextStepOf(Step, Ref),
    /// Until [their] next untap step has ended. Together with `Cant::UntapInStep` and
    /// `TurnOf` that is "it doesn't untap during your next untap step". [CR 701.43a]
    AfterUntap(Ref),
    /// "Until the end of [their] next turn".
    EndOfNextTurn(Ref),
    /// "For as long as". What the effect affects is `Slot("#those")`, be it a spell or the
    /// permanent it becomes. [CR 611.2b]
    While(Condition),
    /// "Until another player gains control of it", which this one controls now. [CR 701.54a]
    TakenFrom(Ref),
    /// "Until a player planeswalks". [CR 901.11]
    Planeswalk,
    /// "Until a player planeswalks away from a plane", not only from a phenomenon. [CR 901.11]
    LeavesPlane,
    /// It says nothing about that. [CR 611.2a]
    Forever,
}

/// What can't happen.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cant {
    /// "Creatures in each sector can be blocked only by creatures in the same sector".
    /// [CR 702.158e]
    BlockAcrossSectors,
    /// These spells can't be cast, or these abilities can't be activated.
    Use(Affected),
    /// "[who] can't cast more than one spell each turn."
    CastMoreThan {
        who: Ref,
        each_turn: u32,
    },
    /// "[who] can't draw more than one card each turn", or 0 for none. [CR 121.2b]
    DrawMoreThan {
        who: Ref,
        each_turn: u32,
    },
    /// [CR 119.7]
    GainLife(Ref),
    /// [CR 119.8]
    LoseLife(Ref),
    LoseGame(Ref),
    /// "[who] don't lose the game for having 0 or less life." [CR 104.3b]
    LoseForLife(Ref),
    WinGame(Ref),
    /// Spells or abilities like this can't be countered.
    BeCountered(Vec<Filter>),
    /// Damage dealt by [by], or any damage, can't be prevented. [CR 615.12]
    PreventDamage {
        #[serde(default)]
        by: Vec<Filter>,
        #[serde(default)]
        combat: Option<bool>,
    },
    /// [CR 701.19c]
    BeRegenerated(Vec<Filter>),
    /// "[what] can't transform", which goes for converting as well. [CR 701.28g]
    Transform(Vec<Filter>),
    /// "[what] can't crew Vehicles" or "be beamed up": that can't be paid for with it.
    /// [CR 702.122d, 702.196b]
    BeUsedFor {
        what: Vec<Filter>,
        act: Act,
    },
    /// Nobody can do this keyword action: "schemes can't be set in motion".
    Do(Act),
    /// "[what] can't phase out".
    PhaseOut(Vec<Filter>),
    /// "[what] can't be destroyed". [CR 702.12b]
    BeDestroyed(Vec<Filter>),
    /// "[what] can't be the target of [from] spells or abilities from [from] sources [that [of]
    /// control]". `This` can be a player who has the ability. [CR 702.11b, 702.11d, 702.16b]
    BeTargeted {
        what: Vec<Filter>,
        #[serde(default)]
        from: Vec<Filter>,
        #[serde(default)]
        of: Option<Ref>,
    },
    /// "[to] can't be enchanted, equipped, or fortified by [what]". What is attached already
    /// and is like `spares`, if that says anything, stays. [CR 702.16c, 702.16d, 702.16n]
    BeAttached {
        what: Vec<Filter>,
        to: Vec<Filter>,
        #[serde(default)]
        spares: Vec<Filter>,
    },
    /// "[what] can't enter the battlefield [from these zones]." [CR 614.17d]
    Enter {
        what: Vec<Filter>,
        #[serde(default)]
        from: Vec<Zone>,
    },
    /// "Counters can't be put on [what]." [CR 113.6i]
    PutCounters(Vec<Filter>),
    /// "[who] can't play lands."
    PlayLands(Ref),
    /// "Players can't play lands" like this.
    PlayLandsLike(Vec<Filter>),
    /// "[who] can't play lands from their [graveyards]."
    PlayLandsFrom(Ref, Zone),
    /// "[what] doesn't untap during its controller's untap step." [CR 502.3]
    UntapInStep(Vec<Filter>),
    /// "Players can't untap more than [n] [what] during their untap steps."
    UntapMoreThan {
        n: u32,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// "[They] can't search libraries."
    Search(Ref),
    /// "[what] can't attack [whom]": players, planeswalkers, or battles, or anything if
    /// it doesn't say. A condition may speak of the `Ref::Defender`. [CR 508.1c]
    Attack {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Option<Ref>,
    },
    /// "No more than [n] [what] can attack [whom] each combat", or "each turn".
    AttackMoreThan {
        n: u32,
        #[serde(default, skip_serializing_if = "is_false")]
        each_turn: bool,
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Option<Ref>,
    },
    /// "[what] can't attack unless at least [n] [others] also attack". "Can't attack
    /// alone" is one of any.
    AttackWithout {
        what: Vec<Filter>,
        #[serde(default)]
        others: Vec<Filter>,
        #[serde(default = "one")]
        n: u32,
    },
    /// "[what] can't block [whom]". "[This] can't be blocked by [what]" is the same.
    /// [CR 509.1b]
    Block {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Vec<Filter>,
    },
    /// "No more than [n] [what] can block each combat."
    BlockMoreThan {
        n: u32,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// The same as `AttackWithout`, for blocking.
    BlockWithout {
        what: Vec<Filter>,
        #[serde(default)]
        others: Vec<Filter>,
        #[serde(default = "one")]
        n: u32,
    },
    /// "[what] can't be blocked by more than [n] creatures."
    BeBlockedByMoreThan {
        n: u32,
        what: Vec<Filter>,
    },
    /// "[what] can't be blocked except by [n] or more creatures."
    BeBlockedByFewerThan {
        n: u32,
        what: Vec<Filter>,
    },
}

/// Requirements for attacking and blocking: each is "if able". [CR 508.1d, 509.1c]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Must {
    /// "[what] attacks [whom] each combat": one requirement for each of them.
    Attack {
        what: Vec<Filter>,
        #[serde(default)]
        whom: Option<Ref>,
    },
    /// "[who] must attack [whom] with at least one creature each combat."
    AttackWithOne {
        who: Ref,
        #[serde(default)]
        whom: Option<Ref>,
    },
    /// "[what] blocks [whom] each combat", or "all creatures able to block [whom] do so".
    Block {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Vec<Filter>,
    },
    /// "[what] must be blocked."
    BeBlocked { what: Vec<Filter> },
    /// "While choosing targets as part of casting a spell or activating an ability, [who] must
    /// choose at least one [what] if able." [CR 601.2c]
    Target {
        who: Ref,
        what: Vec<Filter>,
        /// Also as part of putting a triggered ability on the stack. [CR 603.3d]
        #[serde(default, skip_serializing_if = "is_false")]
        triggers: bool,
    },
}

/// "You may cast [of] as though it had flash [if only_if / if you pay {2} more]."
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsThoughFlash {
    pub of: Affected,
    /// An additional cost, if it is cast when only this allows it. [CR 601.3c]
    #[serde(default)]
    pub cost: Vec<Cost>,
    /// May be about choices, such as X or the targets. [CR 601.3b]
    #[serde(default)]
    pub only_if: Option<Condition>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Adjust {
    /// "Cost {1} more", or "cost an additional ...".
    More(Vec<Cost>),
    /// "Cost {1} less". [CR 118.7a, 118.7b, 118.7c, 118.7d]
    Less {
        mana: ManaCost,
        /// "This effect reduces only the amount of colored mana you pay."
        #[serde(default)]
        colored_only: bool,
        /// "This effect can't reduce the mana in that cost to less than one mana."
        #[serde(default)]
        leaves_one: bool,
    },
    /// "Its total cost is reduced by [that]'s mana cost". [CR 118.7, 702.48a]
    LessLike(Ref),
    /// "Each spell that would cost less than N mana to cast costs N mana to cast."
    AtLeast(u32),
}

/// Phases and steps that effects add to a turn.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Extra {
    /// A combat phase.
    Combat,
    /// A main phase, which is a postcombat one. [CR 505.1a]
    Main,
    /// A step, in a phase without any others if it comes after a phase. [CR 500.10]
    Step(Step),
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum After {
    #[default]
    ThisPhase,
    ThisStep,
    /// Directly before the next one of these this turn. [CR 500.9]
    Before(Step),
}

/// How something enters combat by an effect. Its controller chooses what it attacks or
/// blocks if the effect doesn't say. [CR 508.4, 509.4]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum InCombat {
    Attacking {
        #[serde(default)]
        whom: Option<Ref>,
    },
    /// For tokens: that many for each of these players, attacking "that player or a planeswalker
    /// they control". [CR 702.116a]
    AttackingEach(Ref),
    Blocking {
        #[serde(default)]
        what: Option<Ref>,
    },
}

/// The part of a spell or ability that is announced and then carried out.
/// `Target(n)` in the effects means the `n`th entry of `targets`.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// For a mode: "[cost] — [effects]", an additional cost if it is chosen. [CR 700.2h]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Vec<Cost>,
    /// For a mode: how many pawprint symbols it has. [CR 107.18, 700.2i]
    #[serde(default, skip_serializing_if = "is_zero")]
    pub paws: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Target>,
    #[serde(default)]
    pub effects: Effects,
    /// "Choose one —". Each mode has its own targets and effects. [CR 700.2]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<Modes>,
    /// "This ability can't be countered." It isn't part of the effect. [CR 603.1a]
    #[serde(default, skip_serializing_if = "is_false")]
    pub uncounterable: bool,
    /// "This effect always happens before any other spell abilities of the card." [CR 702.174j]
    #[serde(default, skip_serializing_if = "is_false")]
    pub first: bool,
    /// See `AbilityId::link`, for a spell ability that something gave the spell. Not for cards.
    #[serde(default, skip_serializing_if = "is_none_given")]
    pub given: u64,
}
impl Body {
    /// Of an ability with this `AbilityId::link`.
    pub(crate) fn given_with(self: &Arc<Self>, link: u64) -> Arc<Self> {
        if link == self.given {
            return self.clone();
        }
        let mut b = (**self).clone();
        b.given = link;
        for m in b.modes.iter_mut().flat_map(|m| &mut m.options) {
            *m = m.given_with(link);
        }
        Arc::new(b)
    }
}
fn is_you(r: &Ref) -> bool {
    *r == Ref::You
}
fn is_none_given(n: &u64) -> bool {
    *n == 0
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modes {
    #[serde(default = "one")]
    pub min: u32,
    #[serde(default = "one")]
    pub max: u32,
    /// "You may choose the same mode more than once." [CR 700.2d]
    #[serde(default)]
    pub repeat: bool,
    /// "Choose up to N {P} worth of modes": the pawprints of the chosen ones together.
    /// [CR 700.2i]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paws: Option<u32>,
    /// "An opponent chooses one": that player is then in the slot `chooser`. [CR 700.2e]
    #[serde(default = "you", skip_serializing_if = "is_you")]
    pub by: Ref,
    /// "If this spell was kicked, choose [another number] instead." [CR 601.4]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_paid: Option<OtherNumber>,
    pub options: Vec<Arc<Body>>,
}
/// How many modes are chosen if an optional cost of the spell is paid.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherNumber {
    /// The name of that cost.
    pub name: Slot,
    pub min: u32,
    pub max: u32,
}

fn a_player() -> Vec<Filter> {
    vec![Filter::Player]
}
fn players() -> Ref {
    Ref::Players
}
fn one() -> u32 {
    1
}
fn is_one(n: &u32) -> bool {
    *n == 1
}

/// One instance of the word "target". [CR 115.1, 601.2c]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub what: Vec<Filter>,
    #[serde(default = "value_one")]
    pub min: Value,
    #[serde(default = "value_one")]
    pub max: Value,
    /// An amount divided among these targets on announcement. [CR 601.2d]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divide: Option<Value>,
    /// "Of an opponent's choice": who chooses, if that isn't the controller.
    /// [CR 601.7, 602.3]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Ref>,
    /// "For each opponent, ... target ... that player controls": this many for each of these
    /// players, at most one. All of them are `Target(n)`. [CR 608.2f]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Ref>,
}

fn library() -> Vec<Zone> {
    vec![Zone::Library]
}
fn forever() -> Until {
    Until::Forever
}
fn value_one() -> Value {
    Value::N(1)
}
fn only_this() -> Vec<Filter> {
    vec![Filter::This]
}

impl Target {
    /// "Target [what]".
    pub fn one(what: Vec<Filter>) -> Self {
        Target { what, min: value_one(), max: value_one(), divide: None, by: None, each: None }
    }
}

/// A special action that an ability allows. [CR 116.2, 405.6d]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Special {
    #[serde(default)]
    pub cost: Vec<Cost>,
    pub when: SpecialTime,
    /// Where the card has to be.
    #[serde(default = "hand")]
    pub zone: Zone,
    #[serde(default)]
    pub effects: Effects,
}
fn hand() -> Zone {
    Zone::Hand
}

/// When a player who has priority can take a special action.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SpecialTime {
    /// [CR 116.2e]
    AnyTime,
    /// During their turn. [CR 116.2h]
    YourTurn,
    /// In a main phase of theirs while the stack is empty. [CR 116.2g, 116.2k]
    Sorcery,
    /// If they could begin to cast this card. [CR 116.2f]
    ToCast,
}

/// "[Until ...,] you may play [these exiled cards]". [CR 601.3]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MayPlay {
    pub what: Ref,
    /// "Its owner may", whoever says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_owner: bool,
    /// Only after the turn in which this effect began. [CR 702.143a, 702.170d, 702.185a]
    #[serde(default, skip_serializing_if = "is_false")]
    pub later: bool,
    /// With the player who would play it as `You`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
    /// "By paying [cost] rather than its mana cost": only this way. [CR 118.9]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paying: Option<Vec<Cost>>,
    /// "For any [foretell] cost it has". [CR 702.143d]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<Keyword>,
    /// Whether it was cast like this is asked with `Condition::Paid(name)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Slot>,
}

/// "[Cost]: [Effect.]" [CR 113.3b, 602.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activated {
    pub cost: Vec<Cost>,
    pub body: Arc<Body>,
    /// "Activate only as a sorcery." [CR 602.1b, 602.5d]
    #[serde(default)]
    pub sorcery_speed: bool,
    /// "Activate only as an instant." This matters for mana abilities, which could
    /// otherwise be activated without priority. [CR 602.5e]
    #[serde(default)]
    pub as_instant: bool,
    /// "Any player may activate this ability." [CR 602.2]
    #[serde(default, skip_serializing_if = "is_false")]
    pub anybody: bool,
    /// "Activate only once each turn" and the like. [CR 602.5b]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_turn: Option<u32>,
    /// "Activate only once." [CR 602.5b, 702.177a]
    #[serde(default, skip_serializing_if = "is_false")]
    pub once: bool,
    /// "Activate only [if ...]." [CR 602.1b, 602.5]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
    /// Where it can be activated from. [CR 113.6, 113.6b, 113.6j]
    #[serde(default = "battlefield")]
    pub zone: Zone,
    /// "X is ...", which its controller then doesn't choose. It can depend on the first
    /// targets. [CR 107.3c]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<Value>,
    /// "An opponent", chosen as it is activated, and referred to as this slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<Slot>,
}

fn is_battlefield(z: &Zone) -> bool {
    *z == Zone::Battlefield
}
fn battlefield() -> Zone {
    Zone::Battlefield
}

/// "When/Whenever/At [event], if [condition], [effect]." [CR 113.3c, 603.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Triggered {
    pub when: When,
    /// The intervening "if". [CR 603.4]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_if: Option<Condition>,
    pub body: Arc<Body>,
    #[serde(default = "battlefield")]
    pub zone: Zone,
    /// "One or more": simultaneous events make it trigger once. [CR 603.2c]
    #[serde(default)]
    pub together: bool,
    /// "One or more [creatures] a player controls": once for each of these players.
    #[serde(default, skip_serializing_if = "is_false")]
    pub by_controller: bool,
    /// "This ability triggers only once each turn."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_turn: Option<u32>,
    /// "Do this only once each turn", of something its controller may do. [CR 603.2h]
    #[serde(default)]
    pub do_once: bool,
}

/// A trigger event. Filters are matched with the ability's controller as "you". What happens
/// can be one event for one ability and several for another. [CR 700.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum When {
    /// "Whenever [this] or [that]": a single ability that any of these triggers. Not for
    /// state triggers, mana abilities, and those that trigger on other abilities.
    AnyOf(Vec<When>),
    /// An object changes zones: enters, dies, leaves. [CR 603.6, 700.4, 700.15]
    Moves {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        from: Option<Zone>,
        #[serde(default)]
        to: Option<Zone>,
        /// "During its resolution", of an instant or sorcery. [CR 702.55a]
        #[serde(default, skip_serializing_if = "is_false")]
        resolving: bool,
    },
    /// "At the beginning of [whose] [step]". [CR 603.2b, 703.1a]
    Step {
        step: Step,
        whose: Ref,
        /// "The first [step] each turn".
        #[serde(default)]
        first: bool,
    },
    /// "At the beginning of [whose] [second] main phase", counting those of this turn, whatever
    /// kind they are. [CR 505.1b]
    MainPhase {
        whose: Ref,
        nth: usize,
    },
    /// "Whenever [who] casts [what]". [CR 601.2i]
    Casts {
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// "Whenever a player loses the game." [CR 603.9]
    Loses {
        #[serde(default = "a_player")]
        who: Vec<Filter>,
    },
    /// "Whenever [who] discards [what]", which is where it was put by then. Cycling one is
    /// discarding it. [CR 701.9, 702.29d]
    Discards {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// "Whenever [who] mills [what]", which is where it was put by then. [CR 701.17]
    Mills {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// "Whenever [who] sacrifices [what]". [CR 603.10a, 701.21]
    Sacrifices {
        who: Ref,
        what: Vec<Filter>,
    },
    /// "Whenever [what] is countered". [CR 603.10e, 701.6]
    Countered {
        what: Vec<Filter>,
    },
    /// "Whenever [what] becomes unattached from a permanent", also because one of them leaves
    /// the battlefield. The other party is what it was attached to. [CR 603.10c, 701.3d]
    Unattached {
        what: Vec<Filter>,
    },
    /// "Whenever [what] attacks". [CR 508.3a]
    ///
    /// The player this is about is the defending player, the other party what is attacked.
    Attacks {
        what: Vec<Filter>,
        /// "Attacks [whom]": players, planeswalkers, or battles.
        #[serde(default)]
        whom: Vec<Filter>,
        /// "Attacks alone", or if it says whom, "attacks [a player] alone".
        /// [CR 506.5, 506.6]
        #[serde(default)]
        alone: bool,
        /// "For the first time each turn".
        #[serde(default)]
        first: bool,
        /// "[It] and at least one other [with] attack".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<Filter>,
    },
    /// "Whenever [who] attacks [with n or more [what]]", or with `whom`, "[who] attacks
    /// [whom]" and "[whom] is attacked", once for each of those. The player this is about
    /// is the attacking one, the other party what is attacked, the amount the number of
    /// creatures. [CR 508.3b, 508.3d, 508.3e]
    AttacksWith {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        whom: Vec<Filter>,
        #[serde(default = "one")]
        least: u32,
    },
    /// "Whenever [what] blocks [n or more creatures]", or if `each`, "blocks a [whom]",
    /// once for each of those, which are the other party. [CR 509.3a, 509.3b, 509.3e]
    Blocks {
        what: Vec<Filter>,
        #[serde(default)]
        whom: Vec<Filter>,
        #[serde(default)]
        each: bool,
        #[serde(default = "one")]
        least: u32,
        /// "Blocks exactly [n] creatures", instead of `least`. That can also come about because
        /// one is removed. [CR 509.3e]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exactly: Option<u32>,
        /// "Blocks alone": no other creature was declared as a blocker. [CR 506.5]
        #[serde(default)]
        alone: bool,
    },
    /// "Whenever [what] becomes blocked [by n or more creatures]", or if `each`, "becomes
    /// blocked by a [by]". [CR 509.3c, 509.3d, 509.3e]
    BecomesBlocked {
        what: Vec<Filter>,
        #[serde(default)]
        by: Vec<Filter>,
        #[serde(default)]
        each: bool,
        #[serde(default = "one")]
        least: u32,
        /// "By exactly [n] creatures", instead of `least`. That can also come about because one
        /// is removed. [CR 509.3e]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exactly: Option<u32>,
    },
    /// "Whenever [what] attacks and isn't blocked". [CR 508.3f, 509.3g]
    Unblocked {
        what: Vec<Filter>,
    },
    /// "Whenever [what] becomes the target of [by]". [CR 601.2c]
    Targeted {
        what: Vec<Filter>,
        #[serde(default)]
        by: Vec<Filter>,
    },
    /// "When [who] loses control of [what]", also because it leaves the battlefield. The
    /// player this is about is the one who lost it. [CR 603.10d]
    LosesControl {
        who: Ref,
        what: Vec<Filter>,
    },
    /// "Whenever [what] is turned face up". [CR 708.8]
    TurnedFaceUp {
        what: Vec<Filter>,
    },
    /// "Whenever [what] mutates". [CR 702.140d]
    Mutates {
        what: Vec<Filter>,
    },
    /// "Whenever [what] transforms", or "transforms into [what]": what it is afterwards.
    /// [CR 701.27f]
    Transforms {
        what: Vec<Filter>,
    },
    /// "Whenever [what] is tapped for mana". [CR 106.12a]
    TappedForMana {
        what: Vec<Filter>,
        /// "For {U}", if it says so.
        #[serde(default)]
        kind: Option<ManaType>,
    },
    /// "Whenever a spell or ability of [what] causes [who] to add mana", whether or not anything
    /// was tapped for it. [CR 605.1b]
    AddsMana {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
        /// "Of the chosen color", "one or more {U}", if it says so.
        #[serde(default)]
        kind: Option<ManaType>,
    },
    /// "Whenever [source] deals [combat] damage to [to]", or to anything if it is empty.
    /// The amount is `Value::TriggeringAmount`. [CR 120.9]
    Damage {
        source: Vec<Filter>,
        #[serde(default)]
        to: Vec<Filter>,
        #[serde(default)]
        combat_only: bool,
    },
    /// "Whenever [what] is dealt excess [combat] damage". The amount is the excess.
    /// [CR 120.10]
    Excess {
        what: Vec<Filter>,
        #[serde(default)]
        combat: Option<bool>,
    },
    /// "Whenever damage that would be dealt to [to] is prevented". [CR 615.13]
    Prevented {
        to: Vec<Filter>,
    },
    GainsLife {
        who: Ref,
    },
    LosesLife {
        who: Ref,
    },
    Draws {
        who: Ref,
    },
    /// "Whenever [who] searches their library".
    Searches {
        who: Ref,
    },
    /// "Whenever [who] flips a coin", or wins or loses a flip. [CR 705.2]
    Flips {
        who: Ref,
        #[serde(default)]
        won: Option<bool>,
    },
    /// "Whenever [who] rolls a die", or with `together`, one or more dice; or whenever the result
    /// is this. The result is `TriggeringAmount`, all together if there are several. [CR 706.2]
    Rolls {
        who: Ref,
        #[serde(default)]
        result: Option<i32>,
    },
    /// "Whenever [who] rolls [face] on the planar die". [CR 901.8]
    RollsPlanarDie {
        who: Ref,
        #[serde(default)]
        face: Option<crate::planes::PlanarFace>,
    },
    /// "Whenever [who] expends [n]". [CR 700.14]
    Expends {
        who: Ref,
        n: u32,
    },
    /// "Whenever [who] puts a sticker on [that]", of this kind if it says so. [CR 123.3]
    PutsSticker {
        who: Ref,
        #[serde(default)]
        kind: Option<StickerKind>,
        #[serde(default)]
        on: Vec<Filter>,
    },
    /// "Whenever [who] shuffles their library". [CR 701.24e]
    Shuffles {
        who: Ref,
    },
    /// "Whenever [what] phases out". [CR 603.10b]
    PhasesOut {
        what: Vec<Filter>,
    },
    /// "Whenever [what] phases in".
    PhasesIn {
        what: Vec<Filter>,
    },
    /// "Whenever [what] becomes tapped". [CR 603.2e]
    Tapped {
        what: Vec<Filter>,
    },
    /// "Whenever [what] becomes untapped", which is what inspired abilities are about.
    /// [CR 207.2c, 603.2e]
    Untapped {
        what: Vec<Filter>,
    },
    /// "Whenever one or more [kind] counters are put on [what]", or on a player.
    /// [CR 122.6]
    CountersPut {
        #[serde(default)]
        kind: Option<CounterKind>,
        what: Vec<Filter>,
        /// Who puts them there, if that matters.
        #[serde(default)]
        by: Option<Ref>,
        /// "When the nth counter is put". [CR 122.7]
        #[serde(default)]
        nth: Option<u32>,
    },
    /// "When you unlock this door": the half that this ability is on. [CR 709.5h]
    UnlocksThis {
        /// Which half that is, from 0. Filled in when the card is read.
        #[serde(default)]
        half: u8,
    },
    /// "Whenever [who] unlocks a door". [CR 709.5h]
    UnlocksDoor {
        #[serde(default = "you")]
        who: Ref,
    },
    /// "Whenever [who] fully unlocks [what]". [CR 709.5i]
    FullyUnlocks {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// "Whenever day becomes night or night becomes day". [CR 732.1a]
    TimeChanges,
    /// "Whenever [who] becomes the monarch", "whenever [who] takes the initiative".
    Takes {
        who: Ref,
        title: Title,
    },
    /// What a room of a dungeon has: "when you move your venture marker into this room". The
    /// first one is the topmost room. [CR 309.4, 309.4c]
    Room {
        name: Arc<str>,
        #[serde(default)]
        leads_to: Vec<Arc<str>>,
    },
    /// "Whenever [who] completes a dungeon". [CR 309.7]
    CompletesDungeon {
        who: Ref,
    },
    /// "When [what] becomes level N". [CR 717.2a]
    BecomesLevel {
        what: Vec<Filter>,
        n: u32,
    },
    /// "When [by] removes the last [kind] counter from [what]".
    LastCounterRemoved {
        kind: CounterKind,
        what: Vec<Filter>,
        #[serde(default)]
        by: Option<Ref>,
    },
    /// "Whenever [who] [does a keyword action]", or "whenever [what] explores". The amount is
    /// the number. (CR 701)
    Does {
        act: Act,
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
        /// What it was done to, or, for championing, by.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        to: Vec<Filter>,
        /// "For the first time each turn", of crewing and saddling.
        #[serde(default, skip_serializing_if = "is_false")]
        first: bool,
    },
    /// "Whenever [who] activates a [boast] ability", or "whenever [what] boasts". The object is
    /// its source. Without a `word`, "an ability that isn't a mana ability".
    /// [CR 602.1c, 602.2b, 702.142b]
    Activates {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        word: Option<Keyword>,
        /// "A loyalty ability". [CR 606.1]
        #[serde(default)]
        loyalty: bool,
    },
    /// "Whenever [who] plays [a land that is what]". Together with `Casts` that is "plays a
    /// card". [CR 305.1, 601.1a]
    PlaysLand {
        #[serde(default = "players")]
        who: Ref,
        #[serde(default)]
        what: Vec<Filter>,
    },
    /// A state trigger. [CR 603.8, 704.1a]
    State(Condition),
    /// "Whenever [event] causes a triggered ability to trigger". [CR 603.3b]
    Triggers(Box<When>),
}

/// One component of a cost. [CR 118.1]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cost {
    Mana(ManaCost),
    /// "Its mana cost", reduced by this much generic mana. {X} counts as 0. Only for
    /// `Effect::MayPay`. [CR 107.3h]
    ManaCostOf {
        of: Ref,
        #[serde(default)]
        less: u32,
    },
    /// "{X}, where X is" this. Only for `Effect::MayPay`. [CR 702.1b]
    Generic(Value),
    /// `{T}` [CR 107.5]
    Tap,
    /// `{Q}` [CR 107.6]
    Untap,
    /// `[+N]`, or `[-N]` if negative. [CR 107.7]
    Loyalty(Value),
    /// `{E}`, this many times. [CR 107.14]
    Energy(Value),
    /// "You get a ticket counter and you may put a sticker on this spell." [CR 702.33h]
    StickerOnThis,
    /// "Put a -1/-1 counter on this creature", or on one of `on`, which is chosen while paying.
    PutCounters {
        kind: CounterKind,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Pick>,
    },
    /// "Blight N": put N -1/-1 counters on a creature they control, which can be referred to as
    /// `slot`. [CR 701.68a, 701.68b]
    Blight {
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<Slot>,
    },
    /// "Exert this creature". [CR 701.43a]
    Exert,
    /// "Waterbend [cost]": artifacts and creatures can be tapped for its generic mana.
    /// [CR 701.67a, 701.67b]
    Waterbend(ManaCost),
    /// "Collect evidence N". [CR 701.59a, 701.59b]
    CollectEvidence(Value),
    /// "Forage". [CR 701.61a]
    Forage,
    /// "[This] or [that]". Which one is announced along with how hybrid mana is paid for.
    /// [CR 601.2b]
    OneOf(Vec<Vec<Cost>>),
    /// Remove counters of one of these kinds, or of any one kind if there are none
    /// here, from one permanent: this one, if nothing else is said.
    RemoveCounters {
        #[serde(default)]
        kinds: Vec<CounterKind>,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default = "only_this")]
        from: Vec<Filter>,
    },
    /// "Mill a card". [CR 701.17b]
    Mill(Value),
    /// Pay life. [CR 118.3b]
    Life(Value),
    /// "Have each other player gain 6 life". [CR 119.7]
    GainLife {
        who: Ref,
        amount: Value,
    },
    Sacrifice(Pick),
    Discard(Pick),
    Exile(Pick),
    /// "Put a card exiled with this into its owner's graveyard".
    PutInGraveyard(Pick),
    TapUntapped(Pick),
    /// "Return [what] to its owner's hand".
    Return(Pick),
    /// "Reveal this card from your hand". [CR 701.20a]
    Reveal(Pick),
    /// "Behold a [quality]": choose a permanent they control or reveal a card from their hand.
    /// [CR 701.4a]
    /// It is only asked whether it was paid, not what the card or permanent is later.
    /// [CR 701.4b]
    Behold(Pick),
    /// Only in `keywords.ron`: the cost that a card gives.
    Given,
    /// "Draw a card" as a cost.
    Draw(Value),
    /// "Add {R}" as a cost.
    AddMana(Vec<ManaType>),
    /// "Choose an opponent". [CR 702.174a]
    ChooseOpponent(Slot),
    /// "[cost] for each ...": all of it that many times. [CR 702.24a]
    Repeat(Value, Vec<Cost>),
}

impl Cost {
    /// Whether it involves cards with a stated quality in a hidden zone. [CR 118.8c]
    pub(crate) fn asks_for_hidden_quality(&self) -> bool {
        let states = |p: &Pick| {
            let quality =
                |f: &Filter| !matches!(f, Filter::In(_) | Filter::OwnedBy(_) | Filter::Other);
            p.what.iter().any(quality)
        };
        let hidden = |p: &Pick| p.what.iter().any(|f| matches!(f, Filter::In(z) if z.is_hidden()));
        match self {
            Cost::Discard(p) | Cost::Reveal(p) => states(p),
            Cost::Exile(p) => hidden(p) && states(p),
            Cost::OneOf(ways) => ways.iter().all(|w| w.iter().any(Cost::asks_for_hidden_quality)),
            Cost::Repeat(_, all) => all.iter().any(Cost::asks_for_hidden_quality),
            _ => false,
        }
    }
    /// What objects it is paid with.
    pub(crate) fn pick(&self) -> Option<&Pick> {
        match self {
            Cost::Sacrifice(p)
            | Cost::Discard(p)
            | Cost::Exile(p)
            | Cost::PutInGraveyard(p)
            | Cost::TapUntapped(p)
            | Cost::Return(p)
            | Cost::Reveal(p)
            | Cost::Behold(p) => Some(p),
            _ => None,
        }
    }
    pub(crate) fn pick_mut(&mut self) -> Option<&mut Pick> {
        match self {
            Cost::Sacrifice(p)
            | Cost::Discard(p)
            | Cost::Exile(p)
            | Cost::PutInGraveyard(p)
            | Cost::TapUntapped(p)
            | Cost::Return(p)
            | Cost::Reveal(p)
            | Cost::Behold(p) => Some(p),
            _ => None,
        }
    }
    /// What a cost that is a keyword action consists of. [CR 701.59a, 701.61a]
    pub(crate) fn meaning(&self) -> Option<Cost> {
        let graveyard = || vec![Filter::In(Zone::Graveyard), Filter::OwnedBy(Ref::You)];
        let pick =
            |what, count, total, act| Pick { what, count, total, act: Some(act), ..Pick::any() };
        match self {
            Cost::CollectEvidence(n) => {
                let total = Some((Stat::ManaValue, n.clone()));
                Some(Cost::Exile(pick(graveyard(), Value::N(0), total, Act::CollectEvidence)))
            }
            Cost::Forage => {
                let food = vec![Filter::Subtype("Food".parse().expect("the CR lists it"))];
                let three = pick(graveyard(), Value::N(3), None, Act::Forage);
                let one = pick(food, Value::N(1), None, Act::Forage);
                Some(Cost::OneOf(vec![vec![Cost::Exile(three)], vec![Cost::Sacrifice(one)]]))
            }
            _ => None,
        }
    }
    /// Whether it is paid after the others: it involves chance, or cards from a library.
    /// [CR 601.2h]
    pub(crate) fn comes_last(&self) -> bool {
        let random = match self {
            Cost::OneOf(v) => v.iter().flatten().any(Cost::comes_last),
            Cost::Repeat(_, all) => all.iter().any(Cost::comes_last),
            c => c.pick().is_some_and(|p| p.random),
        };
        random || self.moves_library_cards()
    }
    /// Whether paying it moves cards from a library. [CR 601.2h, 605.1a]
    pub(crate) fn moves_library_cards(&self) -> bool {
        match self {
            Cost::Exile(pick) => pick.what.contains(&Filter::In(Zone::Library)),
            Cost::Mill(_) | Cost::Draw(_) => true,
            Cost::OneOf(v) => v.iter().flatten().any(Cost::moves_library_cards),
            Cost::Repeat(_, all) => all.iter().any(Cost::moves_library_cards),
            _ => false,
        }
    }
}

/// Part of a results table: for "10", "10-19", or "10+". [CR 706.3a]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    #[serde(default = "lowest", skip_serializing_if = "is_lowest")]
    pub from: i32,
    #[serde(default = "highest", skip_serializing_if = "is_highest")]
    pub to: i32,
    pub does: Effects,
}
fn lowest() -> i32 {
    i32::MIN
}
fn highest() -> i32 {
    i32::MAX
}
fn is_lowest(n: &i32) -> bool {
    *n == lowest()
}
fn is_highest(n: &i32) -> bool {
    *n == highest()
}

/// What players vote for. [CR 701.38b]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Ballot {
    /// `Value::Stored("death")` is the number of death votes, and `Slot("death")` who cast them.
    Words(Vec<Slot>),
    /// "Votes for a [what]": those with the most votes, or tied for most, are in `slot`.
    Objects { what: Vec<Filter>, slot: Slot },
}

/// "[count] [what]", chosen while paying. They can be referred to as `slot`.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub what: Vec<Filter>,
    /// "Any number of [what] with total [power] N or greater", instead of `count`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<(Stat, Value)>,
    /// The keyword action that this is. [CR 701.59a, 701.61a]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<Act>,
    #[serde(default = "value_one")]
    pub count: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<Slot>,
    /// Which one is chosen as the spell is announced, though it is paid with later. What the
    /// spell costs can depend on it: it is `PaidWith(slot)`. [CR 702.48b, 702.119c]
    #[serde(default, skip_serializing_if = "is_false")]
    pub early: bool,
    /// "Up to" that many.
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// "At random". Such a cost is paid after the others. [CR 601.2h]
    #[serde(default, skip_serializing_if = "is_false")]
    pub random: bool,
}

impl Pick {
    /// The permanent itself.
    pub fn this() -> Self {
        Pick { what: only_this(), ..Self::any() }
    }
    /// One, no matter which.
    pub fn any() -> Self {
        Pick {
            what: vec![],
            count: value_one(),
            total: None,
            act: None,
            slot: None,
            early: false,
            optional: false,
            random: false,
        }
    }
}

/// What there is to choose among.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Words {
    /// "Choose a color", "choose a creature type".
    Any(WordKind),
    /// "Choose Island or Swamp".
    These(Vec<Word>),
    /// Words without a meaning of their own, such as anchor words.
    /// [CR 607.2f, 607.2m, 614.12c]
    Named(Vec<Arc<str>>),
    /// "That hasn't been chosen" by this ability before. [CR 607.2d]
    Fresh(Vec<Arc<str>>),
    /// One of the three sectors. [CR 702.158d]
    AnySector,
    /// "Choose a [nonland] card name": of a card like this. [CR 201.4, 201.4a]
    CardNames(Vec<Filter>),
}

/// What a creature's power is used for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum PowerUse {
    AssignDamage,
    Station,
}

/// What somebody has chosen. [CR 607.2d]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Chosen {
    Word(Word),
    Named(Arc<str>),
    /// What copies of an object had at that time. [CR 707.2c]
    Copy(Arc<crate::view::Chars>),
    Sector(crate::types::Sector),
}

/// Names something an effect stores for later instructions.
pub type Slot = Arc<str>;

pub type Effects = Arc<[Effect]>;

/// One instruction of a spell or ability. `who` is a set of players, `what` a set
/// of objects; each instruction affects all of them at once.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Effect {
    /// "Add ..." [CR 106.4]
    AddMana(Vec<ManaType>),
    /// "[who] adds ..."
    AddManaTo {
        who: Ref,
        mana: Vec<ManaType>,
    },
    /// "Add mana equal to [of]'s mana cost". [CR 106.8, 106.9, 106.10, 106.11]
    AddManaCost {
        of: Ref,
    },
    /// "Add [count] mana" of types to choose among, in any combination, or all of one
    /// type if `same`.
    AddManaOf {
        #[serde(default = "you")]
        who: Ref,
        choices: Palette,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        same: bool,
        /// "Spend this mana only to". Anything goes if there is nothing here.
        /// [CR 106.6]
        #[serde(default)]
        only: Vec<Spending>,
        /// "When that mana is spent to". [CR 106.6]
        #[serde(default)]
        when_spent: Option<Arc<WhenSpent>>,
        /// "Until [then], you don't lose this mana as steps and phases end."
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keep: Option<Keep>,
    },
    /// [by] separates these into two piles, and [chooser] chooses one of them, which goes into
    /// `slot`. The other goes into `other`. [CR 700.3, 700.3a, 700.3b, 700.3c, 700.3d]
    Piles {
        what: Ref,
        #[serde(default = "you")]
        by: Ref,
        #[serde(default = "you")]
        chooser: Ref,
        slot: Slot,
        other: Slot,
    },
    /// "Put a sticker on" one of these that you own, which you choose, and "you may". `slot` is then
    /// what it was put on, and for `UniqueVowels` the sticker. [CR 123.3, 123.3b, 123.3c]
    PutSticker {
        on: Ref,
        /// All kinds if there are none here.
        #[serde(default)]
        kinds: Vec<StickerKind>,
        #[serde(default)]
        optional: bool,
        /// "With ticket cost N or less, without paying that sticker's ticket cost."
        #[serde(default)]
        free: Option<Value>,
        #[serde(default)]
        slot: Option<Slot>,
        /// "Move a sticker from [that] onto [on]". Nothing is paid for it. [CR 123.3d]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Ref>,
    },
    /// "[who] gets the city's blessing", if they don't have it. [CR 702.131a]
    Get {
        #[serde(default = "you")]
        who: Ref,
        what: Designation,
    },
    /// Only for the Ring: it has tempted them once more. [CR 701.54c]
    CountTempting {
        who: Ref,
    },
    /// "[who] becomes the monarch", "[who] takes the initiative". [CR 726.1, 727.1]
    Take {
        #[serde(default = "you")]
        who: Ref,
        title: Title,
    },
    /// "Restart the game, leaving in exile" these. The instructions after it are followed just
    /// before the first turn. [CR 104.6, 728.1, 728.4, 728.5]
    Restart {
        leaving: Ref,
    },
    /// "Players play a Magic subgame, using their libraries as their decks." Who wins it is
    /// put in the slot. [CR 730.1]
    Subgame {
        winners: Slot,
    },
    /// "End the turn", or "end the combat phase". [CR 725.1, 725.2]
    EndTurn,
    EndCombatPhase,
    /// "You control [who] during that player's next turn." [CR 724.1]
    ControlNextTurn {
        who: Ref,
    },
    /// "Venture into the dungeon", or "into [type]". [CR 701.49]
    Venture {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        into: Option<Subtype>,
    },
    /// "It becomes night." [CR 732.1]
    BecomeTime(TimeOfDay),
    /// "Flip [this]." [CR 710.4]
    Flip(Ref),
    /// This spell merges with [what], on top of it or under it. [CR 702.140c, 731.2]
    Merge(Ref),
    /// "Meld them", and perhaps "it enters tapped and attacking". [CR 701.42a, 508.4]
    Meld {
        what: Ref,
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        combat: Option<InCombat>,
    },
    /// "[What] becomes prepared." [CR 723.3a]
    Prepare(Ref),
    /// "[What] becomes unprepared." [CR 723.3b]
    Unprepare(Ref),
    /// "Unlock" or "lock a door of [what]", or whichever they like: half of a Room.
    /// [CR 709.5f, 709.5g, 709.5j]
    Door {
        what: Ref,
        #[serde(default, skip_serializing_if = "is_false")]
        unlock: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        lock: bool,
    },
    /// "[This]'s level becomes N." It isn't what level counters count.
    /// [CR 702.87c, 717.2a, 717.2b]
    BecomeLevel {
        #[serde(default = "this")]
        what: Ref,
        to: Value,
    },
    /// "Increase [who]'s speed by [by]". [CR 702.179c]
    IncreaseSpeed {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default = "value_one")]
        by: Value,
    },
    /// Only in the definition of a keyword: what the card says the effect is. It takes its place
    /// among the others.
    Given,
    /// "[who] activates a mana ability of each [what] they control."
    ActivateMana {
        who: Ref,
        what: Vec<Filter>,
    },
    /// "[from] loses all unspent mana and [to] adds the mana lost this way."
    /// [CR 106.13]
    TakeMana {
        from: Ref,
        #[serde(default = "you")]
        to: Ref,
    },
    /// The source deals damage. If "each of them deals damage equal to its power", `amount` is
    /// `Power(Slot("source"))`. [CR 120.2b]
    Damage {
        #[serde(default = "this")]
        source: Ref,
        to: Ref,
        amount: Value,
        /// "Excess damage is dealt to [that] instead." [CR 120.4a]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excess_to: Option<Ref>,
        /// Remember "the excess damage dealt this way" as a number. [CR 120.10]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excess: Option<Slot>,
        /// Remember what was "dealt damage this way".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dealt: Option<Slot>,
    },
    GainLife {
        who: Ref,
        amount: Value,
    },
    LoseLife {
        who: Ref,
        amount: Value,
        /// "From radiation": because of the ability that comes with rad counters. [CR 729.1a]
        #[serde(default, skip_serializing_if = "is_false")]
        radiation: bool,
        /// How much life is lost this way in all.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<Slot>,
    },
    /// "[who]'s life total becomes [to]." [CR 119.5]
    SetLife {
        who: Ref,
        to: Value,
    },
    /// "[who] owns [what]" from now on, as cards for ante say. [CR 407.3]
    Own {
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
    },
    /// "Those creatures fight each other". [CR 701.14]
    Fight(Ref, Ref),
    /// "Exchange your life total with this creature's power". [CR 701.12g]
    ExchangeNumbers(Number, Number),
    /// Exchange cards in one zone with cards in another, which works even if there are none in
    /// one of them, unless it is a permanent that is exchanged. If that is attached to
    /// something, the other card will be. [CR 701.12d, 701.12e, 701.12f]
    ExchangeCards {
        what: Ref,
        from: Zone,
        with: Ref,
        in_zone: Zone,
    },
    /// "Double the number of each kind of counter on [that]", or of one kind. [CR 701.10e]
    DoubleCounters {
        on: Ref,
        #[serde(default)]
        kind: Option<CounterKind>,
    },
    /// Two players exchange life totals. [CR 119.7, 119.8]
    ExchangeLife(Ref),
    /// "Redistribute any number of [these] players' life totals": each of them gets one of those.
    /// [CR 119.7, 119.8]
    RedistributeLife(Ref),
    Draw {
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// The cards drawn by this, not those drawn instead. [CR 121.6c]
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// Each player chooses that many cards of theirs. [CR 701.9b]
    Discard {
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// Only cards like this. Anything if there is nothing here.
        #[serde(default)]
        what: Vec<Filter>,
        /// "At random".
        #[serde(default)]
        random: bool,
        /// "That player discards that card": these, which somebody else has chosen.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        these: Option<Ref>,
        /// The cards discarded, where they are now. Not those nobody can see there: what they
        /// are is undefined. [CR 701.9c]
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// They flip so many coins. How many they win is `Stored(slot)`, and `Slot(slot)` is those who
    /// won any. [CR 705.1, 705.2]
    FlipCoin {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// "Until you lose a flip".
        #[serde(default, skip_serializing_if = "is_false")]
        until_lost: bool,
        /// Only about heads and tails: nobody wins or loses, and heads are counted.
        #[serde(default, skip_serializing_if = "is_false")]
        uncalled: bool,
        slot: Slot,
    },
    /// They roll so many dice at once. The result is `Stored("[slot]")`; of several, that is their
    /// sum, and they are `Stored("[slot] 1")` and so on, which can be compared: "doubles".
    /// [CR 706.1, 706.1a, 706.2, 706.4, 706.5]
    RollDice {
        #[serde(default = "you")]
        who: Ref,
        sides: u32,
        #[serde(default = "value_one")]
        count: Value,
        /// "And add [this]", to each of them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plus: Option<Value>,
        /// "And store those results on it". [CR 706.8, 706.8a]
        #[serde(default, skip_serializing_if = "is_false")]
        store: bool,
        slot: Slot,
    },
    /// "Roll the planar die." As the special action, the next one costs more. [CR 901.9]
    RollPlanarDie {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default, skip_serializing_if = "is_false")]
        special: bool,
    },
    /// "Reroll any number of this creature's stored results". [CR 706.8b]
    RerollStored,
    /// A results table: do what is said for this result. "Roll again" is `Process`, around all of
    /// it. [CR 706.3, 706.3a, 706.3b, 706.3c]
    Table {
        of: Value,
        rows: Vec<Row>,
    },
    /// Put that many cards from the top of their library into their graveyard.
    /// [CR 701.17]
    Mill {
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// "The milled cards", if everybody can see where they went. [CR 701.17c]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<Slot>,
    },
    /// Show cards to everybody, or to `to`: "look at". [CR 701.20]
    Reveal {
        what: Ref,
        #[serde(default = "everybody")]
        to: Ref,
    },
    /// "[who] searches [of]'s [zones] for [up to max] [what]". The cards found are
    /// stored in `slot`. Without a quality in `what`, as many as possible have to be
    /// found; otherwise those in hidden zones need not be. "Outside the game" can be
    /// among the zones. [CR 701.23, 701.23j]
    Search {
        #[serde(default = "you")]
        who: Ref,
        /// Their own, unless it says otherwise.
        #[serde(default)]
        of: Option<Ref>,
        /// "May search". Those who do are stored in this slot.
        #[serde(default)]
        optional: Option<Slot>,
        #[serde(default = "library")]
        zones: Vec<Zone>,
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default = "value_one")]
        max: Value,
        /// "Reveal it". [CR 701.23e]
        #[serde(default)]
        reveal: bool,
        /// Another part of the same search: "for a Forest card and a Plains card". The card
        /// found first can't be found again. [CR 701.23h]
        #[serde(default)]
        again: bool,
        slot: Slot,
    },
    /// "[who] exiles cards from the top of their library until they exile a [until]": one after
    /// another. The last one is in `slot` if it is like that, and all of them are in `all`.
    ExileUntil {
        #[serde(default = "you")]
        who: Ref,
        until: Vec<Filter>,
        slot: Slot,
        all: Slot,
    },
    /// "Unattach [this]." [CR 701.3d]
    Unattach(Ref),
    /// "All damage already dealt to it is healed." [CR 701.69a]
    Heal(Ref),
    /// "Starting with you, each player votes for". No other choice is a vote.
    /// [CR 701.38a, 701.38b, 701.38c]
    Vote(Ballot),
    /// "[who] faces a villainous choice — [this], or [that]". That player is in `slot` then.
    /// [CR 701.55a]
    VillainousChoice {
        who: Ref,
        slot: Slot,
        options: Vec<Effects>,
        /// This one player has begun to face it, and chooses now.
        #[serde(default, skip_serializing_if = "is_false")]
        now: bool,
    },
    /// "[who] shuffles", all of their library but `except`. [CR 701.24a, 701.24b]
    Shuffle {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default)]
        except: Option<Ref>,
    },
    /// "Put them back in any order": these cards, first to last, go on top of the
    /// library they are in, the first on top. [CR 401.4]
    Arrange(Ref),
    Destroy(Ref),
    /// "Destroy [that]. It can't be regenerated." [CR 701.19c]
    DestroyForGood(Ref),
    /// [CR 701.19a]
    Regenerate(Ref),
    /// "[A source like this] of your choice". [CR 609.7a, 120.7]
    ChooseSource {
        #[serde(default)]
        what: Vec<Filter>,
        slot: Slot,
    },
    /// What was sacrificed is stored in `slot`, as it was on the battlefield.
    /// [CR 701.21]
    Sacrifice {
        who: Ref,
        what: Vec<Filter>,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        slot: Option<Slot>,
        /// "Exploits": what this is, done by the source of the ability.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        act: Option<Act>,
    },
    /// Move objects. New objects are stored in `slot`.
    Move {
        what: Ref,
        to: Zone,
        /// Effects that refer to what moves find it where this puts it, unless that is a hidden
        /// zone. [CR 400.7k]
        #[serde(default, skip_serializing_if = "is_false")]
        still: bool,
        #[serde(default)]
        bottom: bool,
        /// "Third from the top" is 3. [CR 401.7]
        #[serde(default, skip_serializing_if = "is_zero")]
        nth: u32,
        /// In a random order.
        #[serde(default)]
        random: bool,
        /// Whose control they enter the battlefield under.
        #[serde(default)]
        under: Under,
        /// "Exile it haunting [that]", or "encoded on [that]". [CR 702.55a, 702.99a]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tied_to: Option<Ref>,
        /// They enter the battlefield tapped.
        #[serde(default)]
        tapped: bool,
        /// They enter the battlefield with these counters. [CR 122.6]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(CounterKind, Value)>,
        /// They enter the battlefield attacking or blocking.
        #[serde(default)]
        combat: Option<InCombat>,
        /// "It's a black Zombie in addition to its other colors and types": it enters the
        /// battlefield that way. Not for "becomes" or "gains", which is another effect
        /// after this one. [CR 611.2e]
        #[serde(default)]
        being: Vec<Modify>,
        /// They enter the battlefield face down, or are exiled face down.
        /// [CR 406.3, 708.3]
        #[serde(default)]
        face_down: Option<PutFaceDown>,
        /// They enter the battlefield transformed, or converted. [CR 712.11a]
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
        /// What is stored in these slots is `Linked` to the permanent, before it enters:
        /// a copy of it is made from what it was in the graveyard. [CR 607.2, 707.14]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remembers: Vec<Slot>,
        /// What an Aura enters the battlefield attached to. If that is missing or
        /// can't be enchanted, the Aura stays where it is. [CR 303.4i]
        #[serde(default)]
        attached: Option<Ref>,
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// These get a continuous effect. What it applies to and all numbers are settled now.
    /// [CR 611.2, 611.2c, 611.2d]
    Lasting {
        #[serde(default = "this")]
        what: Ref,
        does: Vec<Modify>,
        #[serde(default)]
        until: Until,
        /// "You may pay [cost] to end this effect", any time you have priority.
        /// [CR 116.2c]
        #[serde(default)]
        end: Option<Vec<Cost>>,
    },
    /// Turn permanents face down, or face up. [CR 708.2a, 708.8]
    TurnFaceDown(Ref),
    TurnFaceUp(Ref),
    /// "Transform [that]", or "convert [that]". [CR 701.27a, 701.28a]
    Transform(Ref),
    /// "Creatures can't block this turn", "your opponents can't cast spells this turn",
    /// "you may play an additional land this turn": for that time, it is as though an
    /// ability of yours said so, about anything it applies to by then. [CR 611.2c, 613.11]
    Rules {
        rules: Vec<Ability>,
        #[serde(default)]
        until: Until,
        /// A separate effect for each of these, which is `Slot("it")` in the rules: "to each of
        /// any number of creatures". [CR 615.11]
        #[serde(default)]
        each: Option<Ref>,
    },
    /// "The next [what] spell you cast this turn": when you put one on the stack, it gets
    /// a continuous effect. In `rules`, it is `Affected::Next` or `Slot("it")`.
    /// [CR 611.2f]
    NextSpell {
        #[serde(default)]
        what: Vec<Filter>,
        #[serde(default)]
        does: Vec<Modify>,
        #[serde(default)]
        rules: Vec<Ability>,
        #[serde(default)]
        until: Until,
    },
    /// "Change the text of [what] by replacing all instances of one [kind] with another."
    /// `You` choose both words now, unless it says which the new one is. [CR 612.1, 612.2]
    ChangeText {
        what: Ref,
        kinds: Vec<WordKind>,
        #[serde(default)]
        to: Option<Word>,
        /// The new word can't be one of these.
        #[serde(default)]
        not: Vec<Word>,
        #[serde(default)]
        until: Until,
    },
    /// "Exchange the text boxes of" two objects. [CR 612.5, 701.12h]
    ExchangeText {
        what: Ref,
        #[serde(default)]
        until: Until,
    },
    /// "[what] becomes a copy of [of]", except for some things. What is copied is settled
    /// now. [CR 707.2, 707.2a, 707.2b, 707.4]
    BecomeCopy {
        #[serde(default = "this")]
        what: Ref,
        of: Ref,
        #[serde(default)]
        except: Vec<Except>,
        #[serde(default = "forever")]
        until: Until,
    },
    /// "Exchange control of" two permanents or spells: all of it, or nothing. Those
    /// exchanged are in `slot`. [CR 701.12a, 701.12b]
    ExchangeControl {
        what: Ref,
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// "Copy [cards]", to cast the copies while this resolves. They are where the cards
    /// are, and in `slot`. [CR 707.12]
    CopyCard {
        what: Ref,
        /// "In exile": where the object is if it doesn't say.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Zone>,
        slot: Slot,
    },
    /// "Create a copy of the card with the chosen name", which the card reference knows. The copy is
    /// outside the game. [CR 707.13]
    CopyNamedCard {
        name: Slot,
        slot: Slot,
    },
    /// "Attach [what] to [to]". [CR 701.3a]
    Attach {
        #[serde(default = "this")]
        what: Ref,
        to: Ref,
        /// "As though that were a creature". [CR 702.6e]
        #[serde(default)]
        as_creature: bool,
    },
    /// [CR 701.6]
    Counter(Ref),
    /// "Counter [what]. If that spell is countered this way, put it [to] instead of into its
    /// owner's graveyard." [CR 614.15, 701.6a]
    CounterTo {
        what: Ref,
        to: Zone,
        #[serde(default)]
        bottom: bool,
        #[serde(default)]
        under: Under,
    },
    Tap(Ref),
    Untap(Ref),
    /// "Put [count] [kind] counters on", or "[on] gets" for players. [CR 122.1]
    /// "Support N" is this for up to N targets. [CR 701.41a]
    PutCounters {
        kind: CounterKind,
        #[serde(default = "value_one")]
        count: Value,
        on: Ref,
        /// How many are put this way in all.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<Slot>,
    },
    /// All of them if there is no count, and of every kind if none is named.
    RemoveCounters {
        #[serde(default)]
        kind: Option<CounterKind>,
        #[serde(default)]
        count: Option<Value>,
        from: Ref,
    },
    /// The same, putting them somewhere else at the same time. [CR 122.5]
    MoveCounters {
        #[serde(default)]
        kind: Option<CounterKind>,
        #[serde(default)]
        count: Option<Value>,
        from: Ref,
        onto: Ref,
    },
    /// "Put its counters on": as many as something has, or had when it left.
    /// [CR 122.8, 122.9]
    SameCounters {
        #[serde(default)]
        kind: Option<CounterKind>,
        of: Ref,
        on: Ref,
    },
    /// "[who] creates [count] [token] tokens". They are stored in `slot`. [CR 111.1]
    Create {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        token: Token,
        #[serde(default)]
        tapped: bool,
        /// "Attached to [this]". For each of several, a token of its own. [CR 303.4i]
        #[serde(default)]
        attached: Option<Ref>,
        #[serde(default)]
        combat: Option<InCombat>,
        /// "For each [opponent]": that many for each of these players. `Filter::MadeFor` tells
        /// them apart. [CR 702.141a]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        for_each: Option<Ref>,
        /// "With [N] [kind] counters on it." [CR 122.6, 701.53a]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(CounterKind, Value)>,
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// "[who] gets an emblem with [abilities]." [CR 114.2]
    Emblem {
        #[serde(default = "you")]
        who: Ref,
        /// Few have one. [CR 701.54c]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<Arc<str>>,
        abilities: Vec<Ability>,
    },
    /// "Each player ...", "for each of them ...": all of this for the first, then for the next.
    /// Players come in turn order. Of several objects, the first player in turn order who
    /// controls any chooses the next. [CR 101.4, 701.44d]
    ForEach {
        what: Ref,
        slot: Slot,
        #[serde(rename = "do")]
        does: Effects,
    },
    /// A keyword action: "scry 2" is `Act(act: Scry, count: N(2))`. If something does it or if
    /// it is done to something, as in "this creature explores", that is `what`. (CR 701)
    Act {
        act: Act,
        #[serde(default = "you")]
        who: Ref,
        #[serde(default = "this")]
        what: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// "Amass [subtype] N".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<Subtype>,
        /// Who won a clash, the creature chosen, or the like.
        #[serde(default)]
        slot: Option<Slot>,
    },
    /// "It's no longer suspected". [CR 701.60a]
    NoLonger {
        #[serde(default = "this")]
        what: Ref,
        is: Designation,
    },
    /// The keyword action has been done, for `When::Does`. [CR 701.22d]
    Did {
        act: Act,
        who: Ref,
        #[serde(default)]
        what: Option<Ref>,
        #[serde(default = "value_one")]
        count: Value,
        /// The other object it is about: what it was done to by `what`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Ref>,
    },
    /// "Give each one additional counter of each kind already there." [CR 701.34a]
    OneMoreOfEach(Ref),
    /// Refer to what `what` is now as `Ref::Slot(slot)` later: "those cards".
    Note {
        what: Ref,
        slot: Slot,
    },
    /// Remember what a copy of this would be, for `Ability::IsCopy`. [CR 707.2c]
    RememberCopy {
        of: Ref,
        slot: Slot,
    },
    /// Work out a number and remember it as `Value::Stored(slot)`: "that much".
    Remember {
        slot: Slot,
        value: Value,
    },
    /// Choose a number and remember it. [CR 107.1c]
    ChooseNumber {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default)]
        min: u32,
        max: Value,
        slot: Slot,
    },
    /// "Copy [spell or ability]. You may choose new targets." [CR 707.10, 700.2g]
    Copy {
        /// Who copies it, and controls the copy.
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        new_targets: bool,
        /// "For each [of these] it could target": each of its targets is that one, or there is
        /// no such copy. [CR 707.10d]
        #[serde(default)]
        each: Option<Ref>,
        /// "The copy targets [this]". If there are several, one of them is chosen. [CR 707.10e]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Ref>,
        #[serde(default)]
        except: Vec<Except>,
    },
    /// "Change the target(s) of" or "choose new targets for". [CR 115.7, 700.2f]
    ChangeTargets {
        what: Ref,
        how: Change,
        /// What the new target has to be, if the effect says so.
        #[serde(default)]
        to: Option<Ref>,
    },
    If {
        cond: Condition,
        then: Effects,
        #[serde(default)]
        or_else: Effects,
    },
    /// "[does]. If [again], repeat this process."
    Process {
        does: Effects,
        again: Condition,
    },
    /// "[who] may [then]. If they don't, [or_else]." [CR 603.5]
    May {
        #[serde(default = "you")]
        who: Ref,
        then: Effects,
        #[serde(default)]
        or_else: Effects,
    },
    /// "[who] may pay [cost]. If they do, [then]. If they don't, [or_else]."
    /// "Counter it unless its controller pays" is `or_else: [Counter(...)]`.
    /// With `must`, "[pay]. If they do, [then]": they pay if they can. [CR 118.12]
    MayPay {
        #[serde(default)]
        must: bool,
        #[serde(default = "you")]
        who: Ref,
        cost: Vec<Cost>,
        /// "You may pay {X}", without saying what X is: they choose it now.
        /// [CR 107.3f]
        #[serde(default)]
        choose_x: bool,
        /// "Any number of times": how often is X, and it isn't paid at all if that is 0. So
        /// "when you pay this cost one or more times" is `then`, with X. [CR 603.12a]
        #[serde(default, skip_serializing_if = "is_false")]
        any_number: bool,
        /// "where X is less than or equal to", or "up to [three] times".
        #[serde(default)]
        max_x: Option<Value>,
        #[serde(default)]
        then: Effects,
        #[serde(default)]
        or_else: Effects,
    },
    /// Choose objects without targeting; store them in `slot`. [CR 608.2d, 700.8d]
    Choose {
        #[serde(default = "you")]
        who: Ref,
        from: Vec<Filter>,
        #[serde(default = "value_one")]
        min: Value,
        #[serde(default = "value_one")]
        max: Value,
        /// The order of the choices matters, first to last.
        #[serde(default)]
        ordered: bool,
        /// "At random": nobody chooses.
        #[serde(default, skip_serializing_if = "is_false")]
        random: bool,
        slot: Slot,
    },
    /// Choose a color, a creature type, or one of some words, and remember it for
    /// `Filter::Chosen` and the like. [CR 607.2d, 607.2f]
    ChooseWord {
        #[serde(default = "you")]
        who: Ref,
        from: Words,
        slot: Slot,
    },
    /// Remember what is in a slot, be it objects, players, a number, or a word, for the
    /// source's linked abilities: "assimilated with [this]" too. [CR 701.72c]
    /// They find it with `Ref::Linked`, `Value::Stored`,
    /// `Filter::Chosen`, and so on. [CR 607.1, 607.2e]
    Link(Slot),
    /// Change the event that an `Instead::First` is about.
    Change(Vec<Instead>),
    /// "Exile [what] until [host] leaves the battlefield." If it already has, nothing
    /// happens. No ability triggers to return them. [CR 610.3]
    ExileUntilLeaves {
        what: Ref,
        #[serde(default = "this")]
        host: Ref,
    },
    /// Create a delayed triggered ability. [CR 603.7]
    Delayed {
        ability: Arc<Triggered>,
        /// "This turn": it can trigger more than once until then. [CR 603.7b]
        #[serde(default)]
        this_turn: bool,
        /// "When you next": only once even so.
        #[serde(default)]
        next: bool,
        /// "For the rest of the game", every time.
        #[serde(default, skip_serializing_if = "is_false")]
        always: bool,
    },
    /// "[who] may cast one of [what]" (or `any_number`) "without paying its mana cost" while this
    /// resolves. [CR 608.2g]
    CastFree {
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
        /// "They cast it if able", so they don't choose whether to, unless the spell costs
        /// something that they don't have to pay or show. [CR 118.8c]
        #[serde(default, skip_serializing_if = "is_false")]
        must: bool,
        /// "Any number of" them, one after the other in the order they choose. [CR 707.12a]
        #[serde(default)]
        any_number: bool,
        /// "Play" rather than "cast", so it can be a land if they could play one now, whatever
        /// the time. [CR 305.2a, 305.2b, 305.3]
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
        /// "If the resulting spell is [like this]", for cards that can be cast as several things.
        /// [CR 701.57a, 702.85a]
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        only: Vec<Filter>,
        /// "Cast it transformed". [CR 310.12b, 712.8a]
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
    },
    /// "You may cast [what] by paying [cost] rather than paying its mana cost" while this
    /// resolves. Whether it was cast like this is asked with `Paid(name)`. [CR 608.2g, 118.9]
    CastFor {
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
        cost: Vec<Cost>,
        #[serde(default)]
        name: Option<Slot>,
        /// "Play" rather than "cast", as for `CastFree`.
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
    },
    /// "[who] may cast [what]" now, for what it costs. [CR 608.2g]
    CastPaying {
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
        /// "Play" rather than "cast", as for `CastFree`.
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
        /// "If able", they have to. If it proves illegal, they need not try again.
        #[serde(default, skip_serializing_if = "is_false")]
        must: bool,
        /// They can activate mana abilities "only if mana they produce is spent" on it, or on
        /// others of those. [CR 724.7]
        #[serde(default, skip_serializing_if = "is_false")]
        spend_all: bool,
    },
    /// "After this phase, there is an additional ...". With `who`, "[who] gets", which
    /// does nothing in the turn of another player. [CR 500.8, 500.9, 500.10a]
    Extra {
        what: Vec<Extra>,
        #[serde(default)]
        after: After,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        who: Option<Ref>,
    },
    /// "[who] takes an extra turn after this one." [CR 500.7]
    ExtraTurn {
        #[serde(default = "you")]
        who: Ref,
        #[serde(default = "value_one")]
        count: Value,
        /// "Skip the untap step of that turn." [CR 614.10]
        #[serde(default)]
        skips: Vec<Step>,
    },
    /// "[what] is attacking" or "blocks [that creature]". [CR 508.4, 509.1g]
    Join {
        what: Ref,
        combat: InCombat,
    },
    /// "Target creature becomes blocked." [CR 509.1h]
    BecomeBlocked(Ref),
    /// [CR 506.4]
    RemoveFromCombat(Ref),
    /// "[out] phase out", and at the same time all phased-out permanents like `back` phase in.
    /// [CR 702.26]
    Phase {
        #[serde(default)]
        out: Option<Ref>,
        #[serde(default)]
        back: Option<Vec<Filter>>,
    },
    /// "[what] phases out until [host] leaves the battlefield". [CR 610.4]
    PhaseOutUntilLeaves {
        what: Ref,
        #[serde(default = "this")]
        host: Ref,
        /// "Tap it as it phases in this way".
        #[serde(default)]
        tapped: bool,
    },
    /// "[who] reselects which player or permanent [what] is attacking." [CR 508.7]
    Reselect {
        #[serde(default = "you")]
        who: Ref,
        what: Ref,
    },
    /// "The game is a draw." [CR 104.4c]
    DrawGame,
    /// [CR 104.2b]
    WinGame(Ref),
    /// [CR 104.3e]
    LoseGame(Ref),
    /// Pair these two creatures, as long as both are creatures that you control. Nothing
    /// happens if that isn't so now, or if one is paired. [CR 702.95a, 702.95c, 702.95d]
    Pair(Ref, Ref),
    /// "When you do, ..." [CR 603.12]
    Reflexive {
        body: Arc<Body>,
        /// "Where X is [value]", as it is now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<Value>,
    },
}

/// Types of mana to choose among. If there are none, no mana is made. [CR 106.5]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Palette {
    These(Vec<ManaType>),
    /// One of the five. [CR 105.4]
    AnyColor,
    /// "The chosen color". Nothing if none was chosen. [CR 607.5a]
    Chosen(Slot),
    /// "Either of the circled colors": those on this card, or whatever it copies. [CR 207.5]
    Circled,
    /// "Any type that land produced", in an ability that triggers on that.
    Triggering,
    /// "A color of a permanent you control".
    ColorsOf(Ref),
    /// "Any color in your commander's color identity". Nothing without one. [CR 903.4f]
    CommanderIdentity,
    /// "Any type that a land you control could produce", or only "any color".
    /// [CR 106.7]
    CouldProduce {
        what: Ref,
        #[serde(default)]
        colors_only: bool,
    },
}

/// What mana is spent on. [CR 106.6]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Spending {
    /// "To cast [filters] spells".
    Cast(Vec<Filter>),
    /// "To activate abilities of [filters]".
    Activate(Vec<Filter>),
    /// Anything else: "this mana can't be spent to ...".
    Except(Box<Spending>),
}

/// How long mana isn't lost. [CR 106.4, 500.5]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Keep {
    EndOfCombat,
    EndOfTurn,
}

/// "When that mana is spent to [on], [body]." The spell, or the source of the
/// ability, is `Ref::Triggering`. [CR 106.6]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WhenSpent {
    pub on: Spending,
    pub body: Arc<Body>,
    /// "If that mana is spent on": at once, without a trigger.
    #[serde(default)]
    pub at_once: bool,
}

/// Whose control permanents enter under. [CR 110.2, 110.2a]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Under {
    #[default]
    You,
    Owner,
}

/// How the targets of something are changed. [CR 115.7]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Change {
    /// "Change the target(s)": all of them to others, or none. [CR 115.7a]
    All,
    /// "Change a target". [CR 115.7b]
    One,
    /// "Change any targets" or "choose new targets". [CR 115.7c, 115.7d]
    New,
}

fn this() -> Ref {
    Ref::This
}
fn one_boxed() -> Box<Value> {
    Box::new(Value::N(1))
}
fn you_boxed() -> Box<Ref> {
    Box::new(Ref::You)
}
pub(crate) fn is_unmodified(n: &i32) -> bool {
    *n == 0
}
pub(crate) fn is_zero(n: &u32) -> bool {
    *n == 0
}
pub(crate) fn is_false(b: &bool) -> bool {
    !b
}
fn you() -> Ref {
    Ref::You
}

/// A set of objects and players. An object found earlier is meant whatever it has become.
/// [CR 700.7]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Ref {
    /// The spell, or the source of the ability, which can be a scheme.
    /// [CR 109.2d, 113.7, 201.5, 201.5b, 314.7, 707.11]
    This,
    #[default]
    You,
    Opponents,
    /// "Your team": you and your teammates. [CR 102.4]
    Team,
    /// "That player's opponents".
    OpponentsOf(Box<Ref>),
    Players,
    /// "Your commander", wherever it is and as it is there. [CR 702.124e, 903.3e]
    Commanders,
    /// "The exiled cards used to craft" this. [CR 702.167c]
    CraftedWith,
    /// Those that are still legal. [CR 608.2b]
    Target(usize),
    Controller(Box<Ref>),
    Owner(Box<Ref>),
    /// Everything matching. "Your hand" and "your graveyard" are all cards in it. [CR 400.12]
    All(Vec<Filter>),
    /// The top cards of their libraries, highest first.
    Top {
        #[serde(default)]
        of: Box<Ref>,
        #[serde(default)]
        count: Box<Value>,
    },
    /// The cards from the top of their library down to the first one like this, or all of them:
    /// "until you reveal a creature card".
    TopUntil {
        #[serde(default = "you_boxed")]
        of: Box<Ref>,
        what: Vec<Filter>,
    },
    /// All of these together, each once.
    Each(Vec<Ref>),
    /// Those of them that are like this, wherever they are.
    Those(Box<Ref>, Vec<Filter>),
    /// The object the trigger event was about, as it was then.
    Triggering,
    /// What these are now, if they have changed zones since. "Return that card" is
    /// about `Now(Triggering)`. [CR 400.7e, 603.6e]
    Now(Box<Ref>),
    /// What these are attached to: "enchanted creature" is `Host(This)`. For an Aura
    /// that has left, what it was attached to. [CR 303.4b]
    Host(Box<Ref>),
    /// What this spell was paid for with, or the spell that this permanent was, as far as it is
    /// there still: "each creature that convoked it" is `PaidWith("Convoke")`. [CR 702.51c]
    PaidWith(Slot),
    /// The top card of their supplementary deck in this part of the command zone.
    /// [CR 701.32b, 701.51b]
    TopOf(Zone, Box<Ref>),
    /// So many from the top of such a deck, or if it says so, from there down to the last of so many
    /// that are like this: "until you reveal five plane cards".
    TopCards {
        deck: Zone,
        #[serde(default = "you_boxed")]
        of: Box<Ref>,
        #[serde(default = "one_boxed")]
        count: Box<Value>,
        #[serde(default)]
        until: Vec<Filter>,
    },
    /// The player the trigger event was about.
    TriggeringPlayer,
    /// The defending player: whom the attacking creature that this is about attacks, or
    /// whose planeswalker, or who protects the battle. [CR 508.5, 508.5a]
    Defender,
    /// The attacking player, for abilities about who can block: whoever controls the creature that
    /// would be blocked. [CR 805.10c]
    AttackingPlayer,
    /// The other party to the trigger event: what was dealt damage, or the spell
    /// or ability doing the targeting.
    TriggeringOther,
    /// What this attacks, or attacked last this turn. [CR 702.49c]
    WhomAttacked(Box<Ref>),
    /// The creatures paired with these. [CR 702.95b]
    PairedWith(Box<Ref>),
    /// What these cards haunt or are encoded on: "the creature it haunts".
    /// [CR 702.55b, 702.99b]
    TiedTo(Box<Ref>),
    /// What gave its source this ability: "enchanted creature has "... [this Aura]"".
    /// [CR 201.5a]
    Giver,
    /// What created the token, which is what `Giver` is in the abilities of a token. Only the
    /// engine writes this. [CR 607.1d]
    Maker(crate::types::ObjId),
    /// What the source's other ability put aside. [CR 607.2a, 607.2c, 607.2k]
    Linked(Slot),
    Slot(Slot),
}

/// A number computed from the game. [CR 608.2h]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Value {
    N(i32),
    /// "The highest number you noted for cards named [this]" as you drafted them. [CR 905.2b]
    Noted(Arc<str>),
    /// The announced value of X. An X or Y that the text defines isn't this but what it
    /// is defined as. [CR 107.3a, 107.3p]
    X,
    /// The value of X of another spell or ability. [CR 107.3e]
    XOf(Ref),
    /// Half of it, rounded down unless `up`. [CR 107.1a]
    Half {
        of: Box<Value>,
        #[serde(default)]
        up: bool,
    },
    /// How much unspent mana of this type they have.
    Unspent(ManaType, Ref),
    /// How many objects or players there are.
    Count(Ref),
    /// How many of them can be picked so that all have different names. [CR 201.2b]
    DifferentNames(Ref),
    /// Added up, if there are several objects.
    Power(Ref),
    Toughness(Ref),
    ManaValue(Ref),
    Life(Ref),
    HandSize(Ref),
    /// How many counters of this kind they have, together.
    Counters(CounterKind, Ref),
    /// How many counters of all kinds.
    AllCounters(Ref),
    /// A number remembered earlier while resolving.
    Stored(Slot),
    /// The number of stickers on them, of this kind if it says so. [CR 123.1]
    Stickers {
        #[serde(default)]
        kind: Option<StickerKind>,
        on: Ref,
    },
    /// "The number of o's in name stickers on [that]". Give the letters in lower case.
    /// [CR 123.6d]
    StickerLetters {
        letters: String,
        on: Ref,
    },
    /// "The number of unique vowels on that sticker": the one that the instruction with this slot
    /// put on something. [CR 123.6e]
    UniqueVowels(Slot),
    /// The total power, or toughness, of the stickers on them. [CR 123.8a]
    StickerPower(Ref),
    StickerToughness(Ref),
    /// "The number of Attractions [they] have visited this turn". [CR 701.52a]
    Visited(Ref),
    /// "The greatest number of stored results on it of the same value". [CR 706.8a, 706.8c]
    MostStoredAlike,
    /// Only in `keywords.ron`: the number that a card gives.
    Given,
    /// How many times an optional cost was paid for this. [CR 118.8b]
    TimesPaid(Slot),
    /// How many modes were chosen for this.
    ModesChosen,
    /// "One or more", as the count of a cost: that many or any greater number. [CR 702.167a]
    OrMore(Box<Value>),
    /// "Your starting life total". [CR 103.4]
    StartingLife,
    /// "The number of colors in your commander's color identity". What refers to it can't be
    /// paid without one. [CR 903.4f]
    CommanderColors,
    /// "The number of times you've cast your commander from the command zone this game".
    CommanderCasts,
    /// Their total power, or toughness for those that station with it. [CR 702.184a, 702.184c]
    StationPower(Ref),
    /// Their devotion to these colors, or to the color chosen as `chosen`. [CR 700.5]
    Devotion {
        #[serde(default)]
        to: Vec<Color>,
        #[serde(default)]
        chosen: Option<Slot>,
        #[serde(default = "you")]
        who: Ref,
    },
    /// "The number of creatures in [their] party"; four is a full party. [CR 700.8, 700.8c]
    Party(Ref),
    /// "The number of times [they] descended this turn". [CR 700.11]
    Descended(Ref),
    /// "The number of dilemmas [they've] faced this turn". [CR 700.17]
    Dilemmas(Ref),
    /// How many cards are in their graveyards, libraries, and so on.
    CardsIn(Zone, Ref),
    /// How many targets this spell has, as chosen.
    Targets,
    /// How many colors it is, added up. [CR 105.2]
    ColorCount(Ref),
    /// How many different colors there are among them.
    ColorsAmong(Ref),
    /// How many different card types there are among them.
    TypesAmong(Ref),
    /// How much of this mana was spent to cast this. [CR 601.2h]
    ManaSpent(ManaType),
    /// "The amount of mana spent to cast [that]", or activate it.
    SpentOn(Ref),
    /// How many Phyrexian mana symbols in the cost of the source were paid for with life.
    /// [CR 702.150a]
    PaidWithLife,
    /// How many times this ability has resolved this turn, including now. [CR 603.7h]
    TimesResolved,
    /// 0 without any. [CR 702.179f]
    /// Of a Class. Whatever has none is level 1. [CR 717.2b, 717.2d]
    Level(Ref),
    /// Of a Saga: the greatest number among its chapter abilities, or 0. [CR 715.2d]
    FinalChapter(Ref),
    Speed(Ref),
    /// "[N] times" of "the Ring has tempted you [N] times this game". [CR 701.54c]
    TimesTempted(Ref),
    /// How many differently named dungeons they have completed. [CR 309.7]
    DungeonsCompleted(Ref),
    /// How many spells anybody cast before this one this turn. [CR 702.40a]
    CastBefore(Ref),
    /// How many permanents were put into graveyards this turn. [CR 702.69a]
    Buried,
    /// How many colors of mana were spent to cast the source. [CR 702.44a, 702.44c]
    ColorsSpent,
    /// How much damage these players have been dealt this turn, all together. [CR 702.54b]
    DamageTaken(Ref),
    /// How much life they have lost this turn, all together. [CR 702.137a]
    LifeLost(Ref),
    /// "The greatest power among them", or the least. 0 if there are none.
    Highest(Stat, Ref),
    Lowest(Stat, Ref),
    /// How many turns have begun in this game.
    TurnNumber,
    /// The amount of the trigger event: damage dealt, life gained.
    TriggeringAmount,
    /// In a replacement effect about losing life: what that player's life total would be after
    /// everything else that happens at the same time. [CR 120.4d]
    LifeOtherwise,
    /// How many creatures they attacked with this turn. [CR 608.2i]
    AttackedWith(Ref),
    /// This recipient's share of the amount divided on announcement. [CR 601.2d]
    Divided,
    Sum(Vec<Value>),
    Times(i32, Box<Value>),
    Product(Vec<Value>),
}

/// A number that can be exchanged with another. [CR 701.12g]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Number {
    Life(Ref),
    Power(Ref),
    Toughness(Ref),
}

/// A number that something has.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Stat {
    Power,
    Toughness,
    ManaValue,
    Life,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cmp {
    Eq,
    Le,
    Ge,
    /// Less than.
    Lt,
    /// More than.
    Gt,
}

impl Cmp {
    pub fn holds(self, a: i32, b: i32) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Le => a <= b,
            Cmp::Lt => a < b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Condition {
    Compare(Value, Cmp, Value),
    /// Something matches.
    Exists(Vec<Filter>),
    /// The object matches; with last-known information if it has left.
    Is(Ref, Vec<Filter>),
    /// An optional cost was paid for this, such as collecting evidence. [CR 118.8b, 701.59c]
    Paid(Slot),
    /// "If you cast it", of this object or the spell it was: it was cast, by them. [CR 400.7d]
    WasCast(Ref),
    /// "If a player was dealt combat damage this turn by a source that, at the time it dealt
    /// that damage, was under your control and" like this. [CR 702.76a, 702.173a]
    HasHit(Vec<Filter>),
    /// This was cast from this zone.
    WasCastFrom(Zone),
    /// This word was chosen. [CR 607.2m, 614.12c]
    Chose(Slot, Arc<str>),
    /// It is this player's turn.
    TurnOf(Ref),
    /// "You've completed [name]", a dungeon. [CR 309.7]
    Completed(Ref, Arc<str>),
    /// They have discarded a card this turn.
    Discarded(Ref),
    /// It was cast "any time a sorcery couldn't have been cast", as its own ability allowed.
    /// [CR 603.7g]
    CastAtOwnTime,
    /// This spell or ability is resolving now.
    IsResolving(Ref),
    /// They could cast a sorcery now if they had priority. [CR 307.5]
    SorceryTime(Ref),
    /// The card that this spell was, or that became this permanent, was "foretold" and the
    /// like before it was cast. A copy never was. [CR 702.143c]
    Was(Designation),
    /// "If this is the first time a spell you control with this spell's name has resolved this
    /// game", while it does. [CR 702.192a]
    FirstOfItsName,
    /// They have done all of this this turn: "if you've done all four this turn".
    /// [CR 603.1b]
    HasDone(Ref, Vec<Act>),
    /// "If a permanent left the battlefield this turn" that was none of these types:
    /// "nonland".
    LeftNow {
        #[serde(default)]
        except: CardTypes,
    },
    /// "If a spell was [warped] this turn": it was cast for the cost of an ability like this.
    /// [CR 702.185c]
    CastNow(Keyword),
    /// They have begun to activate an ability like this this turn. [CR 702.177b]
    HasActivated(Ref, Keyword),
    /// It is this step.
    During(Step),
    /// "[During combat] [before] [after]" the beginning of these steps: "before attackers
    /// are declared" is `before: Some(DeclareAttackers)`, "after combat" is
    /// `after: Some(PostcombatMain)`. [CR 506.8]
    Combat {
        #[serde(default)]
        during: bool,
        #[serde(default)]
        before: Option<Step>,
        #[serde(default)]
        after: Option<Step>,
    },
    /// The first such step of the turn has ended: "after [a player's] upkeep step".
    /// [CR 503.2]
    After(Step),
    /// "It's night." [CR 732.1]
    Time(TimeOfDay),
    /// It is the first combat phase of the turn.
    FirstCombat,
    Not(Box<Condition>),
    AnyOf(Vec<Condition>),
    AllOf(Vec<Condition>),
}

/// How something is put somewhere face down.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PutFaceDown {
    /// All characteristics it has on the battlefield, such as "it's a Forest land". A 2/2
    /// creature if there are none. [CR 708.2, 708.2a]
    #[serde(default)]
    pub being: Vec<Modify>,
    /// "Manifest": it can be turned face up for its mana cost if it is a creature card.
    /// [CR 701.40a]
    #[serde(default)]
    pub manifest: bool,
    /// "Cloak": the same, but it has ward {2}. [CR 701.58a]
    #[serde(default, skip_serializing_if = "is_false")]
    pub cloak: bool,
}

/// A quality an object or player may have. A list means all of them.
///
/// Objects are looked for on the battlefield unless `In` names another zone.
/// [CR 109.2, 115.2]
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Filter {
    /// Players match only filters that mention them.
    Player,
    Opponent,
    /// [CR 102.3]
    Teammate,
    /// "The active player": if several players share a turn, `Choose` one of them first.
    /// [CR 805.9]
    ActivePlayer,
    /// "Defending player", where it could be any of several: `Choose` one of them first, or name
    /// what they control with `ControlledBy(All([Defending]))`. `Ref::Defender` is the one that a
    /// creature attacks. [CR 508.5a, 802.2a]
    Defending,
    /// "Any target": a creature, player, planeswalker, or battle. [CR 115.4]
    AnyTarget,
    /// A player with that much life.
    Life(Cmp, Value),
    /// A player who controls so many permanents like that: "an opponent who controls more lands
    /// than you" is `Controls([Type(Land)], Gt, Count(..))`.
    Controls(Vec<Filter>, Cmp, Value),
    /// A player who has cast that many spells this turn.
    SpellsCast(Cmp, i32),
    /// The same for the turn before this one.
    SpellsCastLastTurn(Cmp, i32),
    /// "[Something] card in [zone]". Without this, it is a permanent. [CR 109.2, 109.2a]
    In(Zone),
    /// A spell that was cast from there.
    CastFrom(Zone),
    Type(CardType),
    Supertype(Supertype),
    Subtype(Subtype),
    Color(Color),
    Colorless,
    /// "That shares a color with [it]".
    SharesColor(Ref),
    /// It has a creature type that one of these has as well.
    SharesCreatureType(Ref),
    /// Counters can be put on it.
    CanGetCounters,
    /// [CR 105.2b]
    Multicolored,
    /// "With [keyword]".
    Has(Keyword),
    /// A spell, as opposed to an ability on the stack. [CR 109.2b, 113.9]
    Spell,
    /// An ability on the stack.
    TriggeredAbility,
    ActivatedAbility,
    ControlledBy(Ref),
    /// A battle that one of these players protects. [CR 310.9e]
    ProtectedBy(Ref),
    OwnedBy(Ref),
    /// The top one of its zone that is like this, such as "the top creature card of your
    /// graveyard".
    Topmost(Vec<Filter>),
    /// It has no abilities.
    NoAbilities,
    Tapped,
    Untapped,
    /// [CR 701.15b]
    Goaded,
    /// "Monstrous", "suspected".
    /// "Is your Ring-bearer" is this and under your control. [CR 701.54e]
    Designated(Designation),
    FaceDown,
    /// It is a bestowed Aura or Aura spell. [CR 702.103b]
    Bestowed,
    /// "With a morph ability".
    HasMorph,
    /// The card itself is like this, whatever effects say and even if it is face down.
    /// [CR 708.12]
    Printed(Vec<Filter>),
    /// It is like this with only copy effects, "ignoring any type-changing effects".
    /// [CR 613.2c, 702.44a]
    Copiable(Vec<Filter>),
    Attacking,
    /// In an attacking band with this, which isn't one of them itself. [CR 702.22c]
    BandedWith(Ref),
    /// "That entered this turn".
    EnteredNow,
    /// A player has just chosen to attack with it, and pays what that costs. [CR 508.1g]
    ChosenToAttack,
    /// It can't attack because its controller hasn't controlled it since their turn began.
    /// [CR 302.6]
    SummoningSick,
    /// [CR 702.95b]
    Paired,
    /// Attacking one of these: "attacking you".
    AttackingWhom(Ref),
    /// An attacking creature that is, or isn't, blocked. [CR 509.1h]
    Blocked,
    Unblocked,
    /// Blocking one of these.
    BlockingWhat(Ref),
    /// "Blocked by [these]". [CR 509.1g]
    BlockedByWhat(Ref),
    /// It was declared as an attacker this turn.
    Attacked,
    /// The same, as attacking one of these, whatever it attacks now. [CR 508.6, 508.7a]
    AttackedWhom(Ref),
    /// The player who has this. [CR 726.1, 727.1]
    Holds(Title),
    /// It is a commander: "your commander" is that and `OwnedBy(You)`. [CR 903.3d]
    Commander,
    /// A player whom this player attacked with a creature this combat.
    AttackedBy(Ref),
    /// The same in this combat phase, and it had to. [CR 506.7]
    HadToAttack,
    /// It came under its controller's control since the beginning of their last upkeep, asked in
    /// their upkeep. [CR 702.30a]
    NewSinceUpkeep,
    /// It crewed this, or saddled it, this turn. [CR 702.122c, 702.171c]
    TappedFor(Act, Ref),
    /// A card that its owner discarded this turn. [CR 702.187b]
    DiscardedNow,
    /// "[with mana value 2 or less]": all of these, unless the text in square brackets has been
    /// removed. Not for the zone something is in. [CR 702.148a]
    Bracketed(Vec<Filter>),
    /// Only in `keywords.ron`: the filters that a card gives.
    Given,
    /// Only in `keywords.ron`: what the card says the ability doesn't remove. [CR 702.16n]
    Spared,
    /// One of these players controls it, or owns it and nobody controls it. [CR 702.16k]
    BelongsTo(Ref),
    /// It has been where it is, or attached to what it is, for as long as this or longer.
    /// [CR 613.7, 702.16p]
    OlderThan(Ref),
    Blocking,
    Power(Cmp, Value),
    Toughness(Cmp, Value),
    /// "With base power": without counters and effects that add to it. [CR 208.4b]
    BasePower(Cmp, Value),
    BaseToughness(Cmp, Value),
    ManaValue(Cmp, Value),
    /// "With an even mana value". Zero is even.
    EvenManaValue,
    /// A spell that this much mana was spent to cast.
    ManaSpent(Cmp, i32),
    /// "Named [name]".
    Named(Arc<str>),
    /// "With a name originally printed in the [name] expansion". [CR 206.3]
    FirstPrintedIn(crate::expansions::Expansion),
    /// What this could be attached to. [CR 303.4k]
    HostFor(Ref),
    /// "With toughness greater than its power".
    TougherThanStrong,
    /// It is in the sector chosen as this. [CR 702.158d, 702.158e]
    InSector(Slot),
    /// It is legendary, an artifact, or a Saga. [CR 700.6]
    Historic,
    /// It has counters, is equipped, or is enchanted by an Aura of its controller's. [CR 700.9]
    Modified,
    /// "That was activated this turn". [CR 700.10]
    ActivatedNow,
    /// It is an Assassin, Mercenary, Pirate, Rogue, or Warlock. [CR 700.12, 700.12a]
    Outlaw,
    /// "Exiled with cards named [this]" by you, before the game began. [CR 607.2n]
    SetAsideFor(Arc<str>),
    /// Of a color, with a name, or of a creature type that you noted as you drafted cards named
    /// [this]. [CR 905.2b]
    NotedColor(Arc<str>),
    NotedName(Arc<str>),
    NotedType(Arc<str>),
    /// A creature that is legendary, isn't a Villain, and is red or white. [CR 700.16]
    Worthy,
    /// It is "stickered", or has a sticker of this kind on it. [CR 123.4]
    Stickered(Option<StickerKind>),
    /// "With three or more words in its name". [CR 123.6a]
    WordsInName(Cmp, Value),
    /// This number is lit up on it. [CR 718.1, 702.159a]
    LitUp(Value),
    /// With the same name as this. [CR 201.2]
    NameOf(Ref),
    /// With a different name than each of these. Something without a name has none that is
    /// different. [CR 201.2c]
    OtherNameThan(Ref),
    /// It is the chosen color, has the chosen subtype, or has the chosen name.
    /// [CR 607.2d]
    Chosen(Slot),
    /// "With {X} in its mana cost".
    HasX,
    /// "With a [kind] counter on it", or with any counter.
    HasCounter(Option<CounterKind>),
    Token,
    /// "That has an Adventure". [CR 716.2a]
    HasAdventure,
    /// "That has an Omen". [CR 721.2a]
    HasOmen,
    /// "That has a prepare spell". [CR 723.2a]
    HasPrepareSpell,
    /// A spell cast as a prepare spell, or a copy of one. [CR 723.3d]
    PrepareSpell,
    /// "Prepared creature". [CR 723.3a]
    Prepared,
    /// "Transformed permanent": its back face is up. [CR 701.27h]
    Transformed,
    /// A copy of a spell, which nobody cast.
    SpellCopy,
    /// Something on the stack with this many targets, as chosen. [CR 115.9a]
    TargetCount(Cmp, i32),
    /// Something on the stack that targets one of these. [CR 115.9b]
    Targets(Vec<Filter>),
    /// Targets only one object or player, which is this. [CR 115.9c]
    TargetsOnly(Vec<Filter>),
    /// The source itself.
    This,
    /// "Another": anything but the source.
    Other,
    /// A token that was created "for each" of these players this turn: the one that is for them.
    /// [CR 702.141a]
    MadeFor(Ref),
    /// Attached to something like this. [CR 303.4b]
    AttachedTo(Vec<Filter>),
    /// One of these. "Any other target" is `Not(Among(Target(0)))`.
    Among(Ref),
    Not(Box<Filter>),
    OneOf(Vec<Filter>),
    /// Within `OneOf` or `Not`: all of these.
    AllOf(Vec<Filter>),
}

impl Default for Value {
    fn default() -> Self {
        Value::N(1)
    }
}

impl Ref {
    /// Whether it depends on what the targets are.
    fn about_targets(&self) -> bool {
        match self {
            Ref::Target(_) => true,
            Ref::Controller(r)
            | Ref::Owner(r)
            | Ref::OpponentsOf(r)
            | Ref::Now(r)
            | Ref::PairedWith(r)
            | Ref::TiedTo(r)
            | Ref::Host(r) => r.about_targets(),
            Ref::All(f) => f.iter().any(Filter::about_targets),
            Ref::Top { of, count } => of.about_targets() || count.about_targets(),
            Ref::Those(r, f) => r.about_targets() || f.iter().any(Filter::about_targets),
            Ref::Each(v) => v.iter().any(Ref::about_targets),
            _ => false,
        }
    }
}

impl Value {
    fn about_targets(&self) -> bool {
        match self {
            Value::Count(r)
            | Value::DifferentNames(r)
            | Value::Power(r)
            | Value::Toughness(r)
            | Value::ManaValue(r)
            | Value::Life(r)
            | Value::HandSize(r)
            | Value::CardsIn(_, r)
            | Value::Counters(_, r)
            | Value::AllCounters(r)
            | Value::XOf(r)
            | Value::Unspent(_, r)
            | Value::ColorCount(r)
            | Value::Highest(_, r)
            | Value::Lowest(_, r)
            | Value::ColorsAmong(r) => r.about_targets(),
            Value::Sum(v) => v.iter().any(Value::about_targets),
            Value::Times(_, v) | Value::Half { of: v, .. } => v.about_targets(),
            Value::Product(all) => all.iter().any(Value::about_targets),
            _ => false,
        }
    }
}

impl Filter {
    fn about_targets(&self) -> bool {
        match self {
            Filter::ControlledBy(r)
            | Filter::OwnedBy(r)
            | Filter::NameOf(r)
            | Filter::OtherNameThan(r)
            | Filter::Among(r)
            | Filter::BelongsTo(r)
            | Filter::OlderThan(r) => r.about_targets(),
            Filter::Power(_, v) | Filter::Toughness(_, v) | Filter::ManaValue(_, v) => {
                v.about_targets()
            }
            Filter::Not(f) => f.about_targets(),
            Filter::OneOf(v)
            | Filter::AllOf(v)
            | Filter::Targets(v)
            | Filter::TargetsOnly(v)
            | Filter::AttachedTo(v) => v.iter().any(Filter::about_targets),
            _ => false,
        }
    }
}

impl Target {
    /// Whether what is legal depends on the targets chosen before.
    pub(crate) fn depends(&self) -> bool {
        self.what.iter().any(Filter::about_targets)
            || self.min.about_targets()
            || self.max.about_targets()
    }
}

impl Body {
    pub fn all_effects(&self) -> impl Iterator<Item = &Effect> {
        let modes = self.modes.iter().flat_map(|m| &m.options);
        self.effects.iter().chain(modes.flat_map(|b| b.effects.iter()))
    }
    /// Whether it uses the word "target". [CR 115.6]
    pub fn requires_target(&self) -> bool {
        let modes = self.modes.iter().flat_map(|m| &m.options);
        !self.targets.is_empty() || modes.into_iter().any(|b| !b.targets.is_empty())
    }
    /// How much mana it adds, if that is always the same.
    pub fn mana_added(&self) -> Option<usize> {
        let mut n = 0;
        for e in &*self.effects {
            n += match e {
                Effect::AddMana(v) | Effect::AddManaTo { mana: v, .. } => v.len(),
                Effect::AddManaOf { count: Value::N(n), .. } => *n as usize,
                Effect::AddManaOf { .. } => return None,
                _ if e.any(&Effect::is_mana) => return None,
                _ => 0,
            };
        }
        self.modes.is_none().then_some(n)
    }
    /// [CR 113.4, 605.1, 605.1a, 605.2, 605.5, 605.5a, 605.5b]
    pub(crate) fn adds_mana(&self) -> bool {
        self.all_effects().any(|e| e.any(&Effect::is_mana))
    }
    /// Whether an instruction could move a card to or from a library. [CR 605.1a]
    fn moves_library_cards(&self) -> bool {
        let moves = |e: &Effect| match e {
            Effect::Draw { .. }
            | Effect::Mill { .. }
            | Effect::Search { .. }
            | Effect::Shuffle { .. }
            | Effect::Arrange(_)
            | Effect::ExileUntil { .. }
            | Effect::CounterTo { to: Zone::Library, .. }
            | Effect::Move { to: Zone::Library, .. } => true,
            Effect::Move { what, .. } | Effect::ExileUntilLeaves { what, .. } => {
                what.is_in_library()
            }
            Effect::Choose { from, .. } => from.contains(&Filter::In(Zone::Library)),
            _ => false,
        };
        self.all_effects().any(|e| e.any(&moves))
    }
}

impl Ref {
    /// Whether it can be about cards in a library.
    fn is_in_library(&self) -> bool {
        match self {
            Ref::Top { .. } | Ref::TopUntil { .. } | Ref::TopCards { .. } => true,
            Ref::All(what) => what.contains(&Filter::In(Zone::Library)),
            Ref::Each(v) => v.iter().any(Ref::is_in_library),
            Ref::Now(r) | Ref::Those(r, _) => r.is_in_library(),
            _ => false,
        }
    }
}

impl Effect {
    /// The numbers this instruction itself needs, before anything nested in it.
    pub(crate) fn numbers(&self) -> Vec<&Value> {
        match self {
            Effect::Damage { amount, .. }
            | Effect::GainLife { amount, .. }
            | Effect::LoseLife { amount, .. }
            | Effect::SetLife { to: amount, .. } => vec![amount],
            Effect::Draw { count, .. }
            | Effect::Mill { count, .. }
            | Effect::FlipCoin { count, .. }
            | Effect::RollDice { count, .. }
            | Effect::Discard { count, .. }
            | Effect::Sacrifice { count, .. }
            | Effect::PutCounters { count, .. }
            | Effect::RemoveCounters { count: Some(count), .. }
            | Effect::MoveCounters { count: Some(count), .. }
            | Effect::Create { count, .. }
            | Effect::Copy { count, .. }
            | Effect::AddManaOf { count, .. }
            | Effect::Act { count, .. }
            | Effect::Remember { value: count, .. }
            | Effect::ChooseNumber { max: count, .. }
            | Effect::PutSticker { free: Some(count), .. }
            | Effect::Search { max: count, .. } => vec![count],
            Effect::Choose { min, max, .. } => vec![min, max],
            Effect::If { cond: Condition::Compare(a, _, b), .. } => vec![a, b],
            Effect::Table { of, .. } => vec![of],
            _ => vec![],
        }
    }
    /// Whether `f` holds for this instruction or one nested in it.
    pub(crate) fn any(&self, f: &impl Fn(&Effect) -> bool) -> bool {
        f(self) || self.nested().any(|e| e.any(f))
    }
    /// Whether a player may have to choose something as this is carried out.
    pub(crate) fn asks(&self) -> bool {
        self.any(&|e| {
            matches!(
                e,
                Effect::May { .. }
                    | Effect::MayPay { .. }
                    | Effect::Choose { .. }
                    | Effect::ChooseWord { .. }
                    | Effect::ChooseNumber { .. }
                    | Effect::Search { .. }
                    | Effect::Discard { .. }
                    | Effect::Sacrifice { .. }
                    | Effect::Piles { .. }
                    | Effect::CastFree { .. }
                    | Effect::CastFor { .. }
                    | Effect::CastPaying { .. }
                    | Effect::VillainousChoice { .. }
            )
        })
    }
    /// Instructions that may be carried out as part of this one.
    pub(crate) fn nested(&self) -> impl Iterator<Item = &Effect> {
        let rows = if let Effect::Table { rows, .. } = self { &rows[..] } else { &[] };
        let (a, b): (&[Effect], &[Effect]) = match self {
            Effect::If { then, or_else, .. }
            | Effect::May { then, or_else, .. }
            | Effect::MayPay { then, or_else, .. } => (then, or_else),
            Effect::ForEach { does, .. } | Effect::Process { does, .. } => (does, &[]),
            Effect::Act { act, .. } => (act.meaning(), &[]),
            _ => (&[], &[]),
        };
        a.iter().chain(b).chain(rows.iter().flat_map(|r| &*r.does))
    }
    fn is_mana(&self) -> bool {
        matches!(
            self,
            Effect::AddMana(_)
                | Effect::AddManaTo { .. }
                | Effect::AddManaOf { .. }
                | Effect::AddManaCost { .. }
        )
    }
}

impl Activated {
    pub fn new(cost: Vec<Cost>, body: Arc<Body>) -> Self {
        let zone = battlefield();
        Activated {
            anybody: false,
            cost,
            body,
            sorcery_speed: false,
            as_instant: false,
            per_turn: None,
            once: false,
            only_if: None,
            zone,
            x: None,
            opponent: None,
        }
    }
    /// [CR 606.2]
    pub fn is_loyalty(&self) -> bool {
        self.cost.iter().any(|c| matches!(c, Cost::Loyalty(_)))
    }
    /// [CR 605.1, 605.1a, 605.2, 605.5, 605.5a, 605.5b]
    pub fn is_mana_ability(&self) -> bool {
        !self.body.requires_target()
            && self.body.adds_mana()
            && !self.is_loyalty()
            && !self.body.moves_library_cards()
            && !self.cost.iter().any(Cost::moves_library_cards)
    }
}

impl Triggered {
    /// [CR 605.1b, 605.5a]
    pub fn is_mana_ability(&self) -> bool {
        matches!(self.when, When::TappedForMana { .. } | When::AddsMana { .. })
            && !self.body.requires_target()
            && self.body.adds_mana()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // [CR 601.2c, 601.5]
    #[test]
    fn targets_that_depend_on_other_targets() {
        let target = || Ref::Target(0);
        let of = |v: Value| Filter::Power(Cmp::Le, v);
        let depends = |f: Filter| Target::one(vec![f]).depends();
        let refs = [
            target(),
            Ref::Controller(Box::new(target())),
            Ref::All(vec![Filter::Among(target())]),
            Ref::Top { of: Box::new(target()), count: Box::new(Value::N(1)) },
            Ref::Top { of: Box::new(Ref::You), count: Box::new(Value::Power(target())) },
            Ref::Each(vec![Ref::You, target()]),
        ];
        for r in refs {
            assert!(depends(Filter::ControlledBy(r.clone())), "{r:?}");
        }
        let power = || Value::Power(target());
        for v in [
            power(),
            Value::Sum(vec![Value::X, power()]),
            Value::Times(2, Box::new(power())),
            Value::Half { of: Box::new(power()), up: true },
        ] {
            assert!(depends(of(v.clone())), "{v:?}");
        }
        assert!(depends(Filter::Not(Box::new(Filter::Among(target())))));
        assert!(depends(Filter::OneOf(vec![Filter::Player, Filter::Among(target())])));
        for f in [Filter::Player, Filter::ControlledBy(Ref::You), of(Value::X), Filter::This] {
            assert!(!depends(f.clone()), "{f:?}");
        }
        let count = Target { max: power(), ..Target::one(vec![]) };
        assert!(count.depends());
    }

    // [CR 118.8c]
    #[test]
    fn costs_that_ask_for_a_hidden_quality() {
        let creature: Cost = ron::from_str("Discard((what: [In(Hand), Type(Creature)]))").unwrap();
        let any: Cost = ron::from_str("Discard((what: [In(Hand)]))").unwrap();
        let twice = |c: &Cost| Cost::Repeat(Value::N(2), vec![Cost::Tap, c.clone()]);
        for (cost, asks) in [(creature, true), (any, false)] {
            assert_eq!(cost.asks_for_hidden_quality(), asks);
            assert_eq!(twice(&cost).asks_for_hidden_quality(), asks);
        }
    }
}
