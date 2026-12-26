//! The layer system and the duration of continuous effects. CR 611, 613, 604.3, 205.1.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, Color},
};

/// Free instants, each with one effect on a creature or land.
const CARDS: &str = r#"[
    (name: "Newt", types: [Creature], power: 1, toughness: 3),
    (name: "Tough", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(toughness: N(1))])],
    )]),
    (name: "Tough for Combat", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(toughness: N(1))], until: EndOfCombat)],
    )]),
    (name: "Strong", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: N(5))])],
    )]),
    (name: "Flip", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Switch])],
    )]),
    (name: "Whiten", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Colors(colors: [White])])],
    )]),
    (name: "Redden", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Colors(colors: [Red])])],
    )]),
    (name: "Ground", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Lose([Flying])])],
    )]),
    (name: "Leaden Boots", mana_cost: "{0}", types: [Enchantment], subtypes: ["Aura"], abilities: [
        Enchant([Type(Creature)]),
        Static(what: [Among(Host(This))], does: [Lose([Flying])]),
    ]),
    (name: "White Paint", mana_cost: "{0}", types: [Enchantment], subtypes: ["Aura"], abilities: [
        Enchant([Type(Creature)]),
        Static(what: [Among(Host(This))], does: [Colors(colors: [White])]),
    ]),
    (name: "White Pride", types: [Enchantment], abilities: [
        Static(what: [Type(Creature), Color(White)], does: [Boost(power: N(1), toughness: N(1))]),
    ]),
    (name: "Wide Shields", types: [Enchantment], abilities: [
        Static(what: [Type(Creature), ControlledBy(You)], does: [Boost(toughness: N(2))]),
    ]),
    (name: "Great Growth", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: N(4), toughness: N(4))])],
    )]),
    (name: "Shrink", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Base(power: N(0), toughness: N(1))])],
    )]),
    (name: "Rise, Machines", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [Lasting(
        what: All([Type(Artifact), Not(Type(Creature))]),
        does: [CardTypes(types: [Artifact, Creature], keep: true), Base(power: N(2), toughness: N(2))],
    )])]),
    (name: "Walking Land", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Land)])],
        effects: [Lasting(what: Target(0), does: [
            CardTypes(types: [Creature], keep: true), Base(power: N(3), toughness: N(3)),
        ])],
    )]),
    (name: "Farewell", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Not(Player)])], effects: [Destroy(Target(0))]),
    ]),
    (name: "Reconversion", types: [Enchantment], abilities: [
        Static(what: [Subtype("Plains")], does: [Subtypes(types: ["Mountain"])]),
    ]),
    (name: "Drain", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Land)])],
        effects: [RemoveCounters(kind: "flood", from: Target(0))],
    )]),
]"#;

fn scene(mine: &str, theirs: &str) -> Scenario {
    Scenario::new().define(CARDS).battlefield(A, mine).battlefield(B, theirs)
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.expect("a creature"), c.toughness.expect("a creature"))
}
fn has(s: &Play, name: &str, k: Keyword) -> bool {
    s.game.chars(s.permanent(name)).has(k)
}
fn is(s: &Play, name: &str, t: CardType) -> bool {
    s.game.chars(s.permanent(name)).is(t)
}
fn subtypes(s: &Play, name: &str) -> Vec<String> {
    let c = s.game.chars(s.permanent(name));
    let mut v: Vec<_> = c.subtypes.iter().map(|t| t.to_string()).collect();
    v.sort();
    v
}
fn colors(s: &Play, name: &str) -> Vec<Color> {
    s.game.chars(s.permanent(name)).colors.iter().collect()
}

// ---- The examples of the CR ----

// [CR 613.1g, 613.4, 613.4d, 613.4d#1, 613.4d#2, 613.4d#3, 613.4c, 611.2a, 500.5, 500.5a, 511.2]
#[test]
fn switching_power_and_toughness() {
    let start = || {
        let hand = "Tough; Tough for Combat; Strong; 2 Flip";
        scene("Newt", "").hand(A, hand).start(A, PrecombatMain)
    };
    // The first and the third example.
    let mut s = start();
    s.cast_at(A, "Tough", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (1, 4));
    s.cast_at(A, "Flip", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (4, 1));
    let mut again = s.clone();
    s.cast_at(A, "Strong", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (4, 6));
    again.cast_at(A, "Flip", "Newt").resolve();
    assert_eq!(pt(&again, "Newt"), (1, 4));
    // The second one.
    let mut s = start();
    s.cast_at(A, "Tough for Combat", "Newt").resolve();
    s.cast_at(A, "Flip", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (4, 1));
    s.to(EndCombat);
    assert_eq!(pt(&s, "Newt"), (4, 1)); // Not at the beginning of that step. [CR 500.5a]
    s.to(PostcombatMain);
    assert_eq!(pt(&s, "Newt"), (3, 1));
}

// [CR 113.3d, 613.5, 613.1e, 105.3, 611.3, 611.3a, 611.3b]
#[test]
fn a_creature_becomes_white_and_then_red() {
    let mut s = scene("Honor of the Pure; Walking Corpse", "")
        .hand(A, "Whiten; Redden")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "Walking Corpse"), (2, 2));
    s.cast_at(A, "Whiten", "Walking Corpse").resolve();
    assert_eq!(pt(&s, "Walking Corpse"), (3, 3));
    s.cast_at(A, "Redden", "Walking Corpse").resolve();
    assert_eq!(pt(&s, "Walking Corpse"), (2, 2));
}

// [CR 613.5, 613.4b, 613.4c, 122.1a]
#[test]
fn setting_comes_before_adding() {
    let mut s =
        scene("Gray Ogre (1 +1/+1)", "").hand(A, "Great Growth; Shrink").start(A, PrecombatMain);
    assert_eq!(pt(&s, "Gray Ogre"), (3, 3));
    s.cast_at(A, "Great Growth", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (7, 7));
    s.cast_at(A, "Shrink", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 6));
    let mut s = scene("Gray Ogre (1 +1/+1); Wide Shields", "")
        .hand(A, "Great Growth; Shrink")
        .start(A, PrecombatMain);
    s.cast_at(A, "Great Growth", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (7, 9));
    s.cast_at(A, "Shrink", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 8));
}

// The later one wins, whether it comes from an Aura or a spell. [CR 613.9, 613.7, 613.7b, 113.10c]
#[test]
fn gaining_and_losing_flying() {
    let mut s = scene("Gray Ogre; Island; Leaden Boots (on Gray Ogre)", "")
        .hand(A, "Flight; Ground")
        .start(A, PrecombatMain);
    assert!(!has(&s, "Gray Ogre", Keyword::Flying));
    s.cast_at(A, "Flight", "Gray Ogre").pay().resolve();
    assert!(has(&s, "Gray Ogre", Keyword::Flying));
    s.cast_at(A, "Ground", "Gray Ogre").resolve();
    assert!(!has(&s, "Gray Ogre", Keyword::Flying));
    s.to_turn(B, Upkeep);
    assert!(has(&s, "Gray Ogre", Keyword::Flying));
}

// [CR 613.9]
#[test]
fn painted_white_for_a_bonus() {
    for list in [
        "Gray Ogre; White Pride; White Paint (on Gray Ogre)",
        "Gray Ogre; White Paint (on Gray Ogre); White Pride",
    ] {
        let s = scene(list, "").start(A, PrecombatMain);
        assert_eq!(pt(&s, "Gray Ogre"), (3, 3));
    }
}

// The effect goes on for the same objects although they are creatures by then, and doesn't
// apply to later ones. [CR 613.6, 611.2c, 613.6#3]
#[test]
fn noncreature_artifacts_become_creatures() {
    let mut s =
        scene("Sol Ring", "Memnite").hand(A, "Rise, Machines; Sol Ring").start(A, PrecombatMain);
    s.cast(A, "Rise, Machines").resolve();
    assert_eq!(pt(&s, "Sol Ring"), (2, 2));
    assert!(is(&s, "Sol Ring", CardType::Artifact));
    assert_eq!(pt(&s, "B's Memnite"), (1, 1));
    s.cast(A, "Sol Ring").pay().resolve();
    assert!(!is(&s, "Sol Ring#2", CardType::Creature));
}

// [CR 613.6, 613.4b, 604.3a]
#[test]
fn svogthos() {
    let mut s = scene("Svogthos, the Restless Tomb; 4 Swamp; Forest", "")
        .hand(A, "2 Walking Land; Giant Growth")
        .graveyard(A, "10 Gray Ogre")
        .graveyard(B, "Gray Ogre")
        .start(A, PrecombatMain);
    let it = "Svogthos, the Restless Tomb";
    s.cast_at(A, "Walking Land", it).resolve();
    assert_eq!(pt(&s, it), (3, 3));
    s.activate(it).pay().resolve();
    assert_eq!(pt(&s, it), (10, 10));
    assert_eq!(subtypes(&s, it), ["Plant", "Zombie"]);
    assert_eq!(colors(&s, it), [Color::Black, Color::Green]);
    assert!(is(&s, it, CardType::Land));
    s.cast_at(A, "Walking Land", it).resolve();
    assert_eq!(pt(&s, it), (3, 3));
    s.to_turn(B, Upkeep);
    assert!(!is(&s, it, CardType::Creature) && colors(&s, it).is_empty());
}

// ---- Dependency ----

// Opalescence makes Humility a creature before Humility takes effect, but not itself.
// [CR 613.6, 613.4b, 613.7a]
#[test]
fn humility_and_opalescence() {
    let s = scene("Humility; Opalescence; Glorious Anthem; Serra Angel", "").start(A, Upkeep);
    // The effect of Opalescence is later in layer 7b.
    assert_eq!(pt(&s, "Humility"), (4, 4));
    assert_eq!(pt(&s, "Glorious Anthem"), (3, 3)); // It has lost its ability.
    assert_eq!(pt(&s, "Serra Angel"), (1, 1));
    assert!(!has(&s, "Serra Angel", Keyword::Flying));
    assert!(!is(&s, "Opalescence", CardType::Creature));
    let s = scene("Opalescence; Humility; Glorious Anthem; Serra Angel", "").start(A, Upkeep);
    for name in ["Humility", "Glorious Anthem", "Serra Angel"] {
        assert_eq!(pt(&s, name), (1, 1), "{name}");
    }
    // With two of them, as in the rulings.
    let s = scene("Opalescence; Humility; Opalescence", "").start(A, Upkeep);
    assert_eq!(pt(&s, "Opalescence#2"), (1, 1));
    assert_eq!((pt(&s, "Humility"), pt(&s, "Opalescence")), ((4, 4), (4, 4)));
}

// Whichever came first. [CR 613.8, 613.8a, 613.8b, 305.7]
#[test]
fn blood_moon_and_urborg() {
    let urborg = "Urborg, Tomb of Yawgmoth";
    let s = scene(&format!("{urborg}; Forest; Mutavault"), "").start(A, Upkeep);
    assert_eq!(subtypes(&s, "Forest"), ["Forest", "Swamp"]);
    assert_eq!(subtypes(&s, "Mutavault"), ["Swamp"]);
    for (first, last) in [("Blood Moon; ", ""), ("", "; Blood Moon")] {
        let list = format!("{first}{urborg}; Forest; Mutavault{last}");
        let s = scene(&list, "").start(A, Upkeep);
        assert_eq!(subtypes(&s, urborg), ["Mountain"]);
        assert_eq!(subtypes(&s, "Forest"), ["Forest"]);
        assert_eq!(subtypes(&s, "Mutavault"), ["Mountain"]);
        assert_eq!(s.game.chars(s.permanent("Mutavault")).abilities.len(), 1);
    }
}

// Conversion depends on Blood Moon, which changes what it applies to. [CR 613.8a, 613.8b]
#[test]
fn blood_moon_and_conversion() {
    for list in ["Conversion; Blood Moon; Mutavault", "Blood Moon; Conversion; Mutavault"] {
        let s = scene(list, "").start(A, PrecombatMain);
        assert_eq!(subtypes(&s, "Mutavault"), ["Plains"]);
    }
}

// Each depends on the other, so the timestamps decide. [CR 613.8b]
#[test]
fn a_dependency_loop() {
    for (list, both) in [
        ("Conversion; Reconversion; Plains; Mountain", "Mountain"),
        ("Reconversion; Conversion; Plains; Mountain", "Plains"),
    ] {
        let s = scene(list, "").start(B, PrecombatMain);
        assert_eq!(subtypes(&s, "Plains"), [both]);
        assert_eq!(subtypes(&s, "Mountain"), [both]);
    }
}

// Goblins become Zombies "in addition to their other creature types", but black instead of
// their other colors. [CR 205.1b, 105.3, 613.6]
#[test]
fn dralnus_crusade() {
    let s = scene("Dralnu's Crusade; Raging Goblin", "Mistform Ultimus; Gray Ogre")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "Raging Goblin"), (2, 2));
    assert_eq!(subtypes(&s, "Raging Goblin"), ["Berserker", "Goblin", "Zombie"]);
    assert_eq!(colors(&s, "Raging Goblin"), [Color::Black]);
    assert_eq!(pt(&s, "B's Mistform Ultimus"), (4, 4));
    assert_eq!(pt(&s, "B's Gray Ogre"), (2, 2));
}

// ---- Characteristic-defining abilities ----

// They work in every zone.
// [CR 604.3, 604.3a, 113.6a, 613.1, 613.3, 613.4, 613.4a, 208.2a]
#[test]
fn abilities_that_define_characteristics() {
    let s = scene("Maro; Tarmogoyf; Nightmare; 2 Swamp; Gaea's Avenger", "3 Sol Ring; Swamp")
        .hand(A, "3 Forest; Tarmogoyf; Ghostfire; Mistform Ultimus; Transguild Courier")
        .hand(B, "Maro; Forest")
        .graveyard(B, "Gray Ogre; Memnite; Forest")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "Maro"), (7, 7));
    assert_eq!(pt(&s, "Tarmogoyf"), (3, 4)); // Artifact, creature, land.
    assert_eq!(pt(&s, "Nightmare"), (2, 2));
    assert_eq!(pt(&s, "Gaea's Avenger"), (4, 4));
    let chars = |p, name| s.game.chars(s.find(Zone::Hand, p, name));
    assert_eq!(chars(A, "Tarmogoyf").power, Some(3));
    assert_eq!(chars(B, "Maro").toughness, Some(2)); // Its owner's hand.
    assert!(chars(A, "Ghostfire").colors.is_empty());
    assert_eq!(chars(A, "Transguild Courier").colors.len(), 5);
    let goblin = "Goblin".parse().unwrap();
    assert!(chars(A, "Mistform Ultimus").subtypes.contains(&goblin));
}

// They apply before the others, whatever the timestamps say. [CR 613.3, 613.4a, 613.4b]
#[test]
fn defined_characteristics_come_first() {
    let mut s = scene("Tarmogoyf; Transguild Courier; 2 Island", "")
        .hand(A, "Shrink; Redden; Turn to Frog")
        .graveyard(B, "Gray Ogre")
        .start(A, PrecombatMain);
    s.cast_at(A, "Shrink", "Tarmogoyf").resolve();
    assert_eq!(pt(&s, "Tarmogoyf"), (0, 1));
    s.cast_at(A, "Redden", "Transguild Courier").resolve();
    assert_eq!(colors(&s, "Transguild Courier"), [Color::Red]);
    // An ability that is lost in layer 6 has done its work in layer 5, but not in 7a.
    s.cast_at(A, "Turn to Frog", "Tarmogoyf").pay().resolve();
    assert_eq!(pt(&s, "Tarmogoyf"), (1, 1));
}

// A star is 0 without the ability that says what it is. [CR 208.2a, 613.1f, 613.4a]
#[test]
fn a_star_without_its_ability() {
    let s = scene("Dress Down; Tarmogoyf (1 +1/+1)", "")
        .graveyard(B, "Gray Ogre")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "Tarmogoyf"), (1, 2));
}
// [CR 604.3, 613.1f]
#[test]
fn cards_in_graveyards_lose_their_abilities() {
    let s = scene("", "Yixlid Jailer")
        .graveyard(A, "Tarmogoyf; Mistform Ultimus")
        .start(A, PrecombatMain);
    let chars = |name| s.game.chars(s.find(Zone::Graveyard, A, name));
    assert_eq!((chars("Tarmogoyf").power, chars("Tarmogoyf").toughness), (Some(0), Some(1)));
    // It is still every creature type, since that applied in an earlier layer.
    assert!(chars("Mistform Ultimus").subtypes.contains(&"Goblin".parse().unwrap()));
}

// ---- Abilities ----

// [CR 613.1f, 113.10]
#[test]
fn losing_all_abilities() {
    let mut s = scene("Serra Angel; 2 Island; Glorious Anthem", "Gray Ogre")
        .hand(A, "Turn to Frog")
        .start(A, PrecombatMain);
    s.cast_at(A, "Turn to Frog", "Serra Angel").pay().resolve();
    assert_eq!(pt(&s, "Serra Angel"), (2, 2));
    assert_eq!(subtypes(&s, "Serra Angel"), ["Frog"]);
    assert_eq!(colors(&s, "Serra Angel"), [Color::Blue]);
    assert!(!has(&s, "Serra Angel", Keyword::Flying));
    assert!(!has(&s, "Serra Angel", Keyword::Vigilance));
    s.to_turn(B, Upkeep);
    assert_eq!(pt(&s, "Serra Angel"), (5, 5));
    assert!(has(&s, "Serra Angel", Keyword::Flying));
}

// Counters have timestamps too, and flying gained later is kept. [CR 613.1f, 613.7c, 122.1b]
#[test]
fn keyword_counters_and_losing_abilities() {
    let mut s = scene("Dress Down; Serra Angel; Island", "")
        .hand(A, "Flight")
        .library(A, "Forest")
        .start(A, PrecombatMain);
    assert!(!has(&s, "Serra Angel", Keyword::Flying));
    s.cast_at(A, "Flight", "Serra Angel").pay().resolve();
    assert!(has(&s, "Serra Angel", Keyword::Flying));
    assert!(!has(&s, "Serra Angel", Keyword::Vigilance));
}

// [CR 113.11]
#[test]
fn abilities_a_creature_cant_have() {
    let mut s = scene("Archetype of Imagination; Gray Ogre", "Serra Angel; Gray Ogre; Island")
        .hand(B, "Flight")
        .start(B, PrecombatMain);
    assert!(has(&s, "Gray Ogre", Keyword::Flying));
    assert!(!has(&s, "B's Serra Angel", Keyword::Flying));
    s.cast_at(B, "Flight", "B's Gray Ogre").pay().resolve();
    assert!(!has(&s, "B's Gray Ogre", Keyword::Flying));
    // The effect of the Aura is there when the Archetype is gone; that of a spell never
    // began.
    let mut s = scene("Archetype of Courage", "Gray Ogre; Gray Ogre; Flight (on B's Gray Ogre)")
        .define(
            r#"[(name: "Lend", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [Type(Creature)])],
            effects: [Lasting(what: Target(0), does: [
                Gain([Keyword(FirstStrike), Keyword(Haste)]), Boost(power: N(1)),
            ])],
        )])]"#,
        )
        .hand(B, "Lend; Farewell")
        .start(B, PrecombatMain);
    s.cast_at(B, "Lend", "B's Gray Ogre#2").resolve();
    s.cast_at(B, "Farewell", "Archetype of Courage").resolve();
    assert_eq!(pt(&s, "B's Gray Ogre#2"), (3, 2));
    assert!(has(&s, "B's Gray Ogre#2", Keyword::Haste));
    assert!(!has(&s, "B's Gray Ogre#2", Keyword::FirstStrike));
}

// It counts what is left of the abilities. [CR 613.4c, 613.9]
#[test]
fn creatures_with_no_abilities() {
    let s = scene("Muraganda Petroglyphs; Serra Angel; Gray Ogre", "").start(A, PrecombatMain);
    assert_eq!((pt(&s, "Serra Angel"), pt(&s, "Gray Ogre")), ((4, 4), (4, 4)));
    let s = scene("Muraganda Petroglyphs; Serra Angel; Gray Ogre; Dress Down", "")
        .start(A, PrecombatMain);
    assert_eq!((pt(&s, "Serra Angel"), pt(&s, "Gray Ogre")), ((6, 6), (4, 4)));
}

// ---- Types ----

// [CR 205.1a, 305.6, 305.7]
#[test]
fn a_creature_becomes_a_forest() {
    let mut s =
        scene("3 Forest", "Serra Angel").hand(A, "Song of the Dryads").start(A, PrecombatMain);
    s.cast_at(A, "Song of the Dryads", "B's Serra Angel").pay().resolve();
    let c = s.game.chars(s.permanent("B's Serra Angel"));
    assert!(c.is(CardType::Land) && !c.is(CardType::Creature));
    assert!(!c.has(Keyword::Flying) && c.power.is_none() && c.colors.is_empty());
    assert_eq!(subtypes(&s, "B's Serra Angel"), ["Forest"]);
    s.priority(B).activate("B's Serra Angel");
    assert_eq!(s.mana(B), [ManaType::Green]);
}

// It stays a creature and a Dryad, and keeps its color. [CR 205.1b, 305.7]
#[test]
fn a_land_creature_becomes_a_mountain() {
    let mut s = scene("Dryad Arbor; Blood Moon", "").start(A, PrecombatMain);
    assert_eq!(subtypes(&s, "Dryad Arbor"), ["Dryad", "Mountain"]);
    assert_eq!(colors(&s, "Dryad Arbor"), [Color::Green]);
    assert_eq!(pt(&s, "Dryad Arbor"), (1, 1));
    s.activate("Dryad Arbor");
    assert_eq!(s.mana(A), [ManaType::Red]);
}

// [CR 305.7, 604.4]
#[test]
fn a_land_gets_its_abilities_back() {
    let mut s = scene("2 Island", "Mutavault")
        .hand(A, "Spreading Seas; Farewell")
        .library(A, "3 Forest")
        .start(A, PrecombatMain);
    s.cast_at(A, "Spreading Seas", "B's Mutavault").pay().resolve();
    s.resolve(); // Draws a card.
    assert_eq!(subtypes(&s, "B's Mutavault"), ["Island"]);
    assert_eq!(s.game.chars(s.permanent("B's Mutavault")).abilities.len(), 1);
    s.cast_at(A, "Farewell", "Spreading Seas").resolve();
    assert!(subtypes(&s, "B's Mutavault").is_empty());
    assert_eq!(s.game.chars(s.permanent("B's Mutavault")).abilities.len(), 2);
}

// [CR 205.1a, 113.10]
#[test]
fn imprisoned_in_the_moon() {
    let mut s =
        scene("Serra Angel; Imprisoned in the Moon (on Serra Angel)", "").start(A, PrecombatMain);
    let c = s.game.chars(s.permanent("Serra Angel"));
    assert!(c.is(CardType::Land) && !c.is(CardType::Creature) && c.subtypes.is_empty());
    s.activate("Serra Angel");
    assert_eq!(s.mana(A), [ManaType::Colorless]);
}

// [CR 611.2a, 514.2, 205.1b, 613.4b]
#[test]
fn mutavault() {
    let mut s = scene("Mutavault; Swamp; Dralnu's Crusade", "").start(A, PrecombatMain);
    s.activate("Mutavault").pay().resolve();
    assert!(is(&s, "Mutavault", CardType::Land));
    assert_eq!(pt(&s, "Mutavault"), (3, 3)); // It is a Goblin.
    s.to(End);
    assert!(is(&s, "Mutavault", CardType::Creature));
    s.to_turn(B, Upkeep);
    assert!(!is(&s, "Mutavault", CardType::Creature));
}

// Lands that are creatures can be summoning sick. [CR 302.6, 613.1d]
#[test]
fn living_lands() {
    let mut s = scene("Living Lands; Kormus Bell; Forest; Swamp", "")
        .hand(A, "Forest")
        .start(A, PrecombatMain);
    assert_eq!((pt(&s, "Forest"), pt(&s, "Swamp")), ((1, 1), (1, 1)));
    assert_eq!(colors(&s, "Swamp"), [Color::Black]);
    assert!(colors(&s, "Forest").is_empty());
    s.play_land(A, "Forest");
    assert!(s.can_activate("Forest") && !s.can_activate("Forest#2"));
}

// ---- Durations and what is affected ----

// [CR 611.2c, 611.3a]
#[test]
fn creatures_that_come_later() {
    let mut s = scene("Glorious Anthem; Memnite; 5 Forest", "")
        .hand(A, "Overrun; Memnite")
        .start(A, PrecombatMain);
    s.cast(A, "Overrun").pay().resolve();
    s.cast(A, "Memnite").resolve();
    assert_eq!((pt(&s, "Memnite"), pt(&s, "Memnite#2")), ((5, 5), (2, 2)));
    assert!(has(&s, "Memnite", Keyword::Trample) && !has(&s, "Memnite#2", Keyword::Trample));
}

// The numbers stay as they were for an effect of a spell. [CR 611.2d, 613.4b]
#[test]
fn karn_animates_an_artifact() {
    let mut s =
        scene("Karn, Silver Golem; Sol Ring; Kormus Bell; Swamp", "").start(A, PrecombatMain);
    s.activate("Karn, Silver Golem").target(&["Kormus Bell"]).pay().resolve();
    assert_eq!(pt(&s, "Kormus Bell"), (4, 4));
    assert!(!is(&s, "Sol Ring", CardType::Creature));
}

// [CR 611.2b]
#[test]
fn an_island_while_it_has_a_counter() {
    let mut s = scene("Island", "Forest").hand(A, "Aquitect's Will; Drain").start(A, PrecombatMain);
    s.cast_at(A, "Aquitect's Will", "B's Forest").pay().resolve();
    assert_eq!(subtypes(&s, "B's Forest"), ["Forest", "Island"]);
    s.to_turn(B, Upkeep).priority(A);
    assert_eq!(subtypes(&s, "B's Forest"), ["Forest", "Island"]);
    s.cast_at(A, "Drain", "B's Forest").resolve();
    assert_eq!(subtypes(&s, "B's Forest"), ["Forest"]);
}

// ---- Control ----

// [CR 613.1b, 613.6, 611.2a, 302.6, 108.4, 613.6#2]
#[test]
fn act_of_treason() {
    let mut s = scene("3 Mountain", "Serra Angel (tapped)")
        .hand(A, "Act of Treason")
        .start(A, PrecombatMain);
    s.cast_at(A, "Act of Treason", "B's Serra Angel").pay().resolve();
    assert!(!s.tapped("Serra Angel") && has(&s, "Serra Angel", Keyword::Haste));
    s.to(BeginCombat).attack(&["Serra Angel"]).to(EndCombat);
    assert_eq!(s.life(B), 16);
    s.to_turn(B, Upkeep);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 3);
    assert!(!has(&s, "B's Serra Angel", Keyword::Haste));
}

// Its new controller hasn't controlled it continuously, nor has the old one later.
// [CR 302.6, 613.1b, 303.4e]
#[test]
fn control_magic() {
    let mut s = scene("4 Island", "Serra Angel; Honor of the Pure")
        .hand(A, "Control Magic; Farewell")
        .library(B, "Forest")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "B's Serra Angel"), (5, 5));
    s.cast_at(A, "Control Magic", "B's Serra Angel").pay().resolve();
    assert_eq!(pt(&s, "Serra Angel"), (4, 4));
    s.to(BeginCombat);
    assert!(s.can_attack().is_empty());
    s.to_turn(B, PrecombatMain).priority(A);
    s.cast_at(A, "Farewell", "Control Magic").resolve();
    assert_eq!(pt(&s, "B's Serra Angel"), (5, 5));
    s.to(BeginCombat);
    assert!(s.can_attack().is_empty());
}

// For as long as its controller controls Master Thief: it isn't enough to lose control only
// for a while. [CR 611.2b, 611.2b#1]
#[test]
fn master_thief() {
    let thief = || {
        scene("4 Island; 3 Mountain", "Sol Ring; 3 Mountain")
            .hand(A, "Master Thief; Farewell")
            .hand(B, "Farewell; Act of Treason")
            .library(A, "2 Forest")
            .library(B, "2 Forest")
            .start(A, PrecombatMain)
    };
    let mut s = thief();
    s.cast(A, "Master Thief").pay().resolve().target(&["B's Sol Ring"]);
    let mut gone = s.clone();
    s.resolve();
    assert!(s.names(A, Zone::Battlefield).contains(&"Sol Ring".into()));
    s.to_turn(B, PrecombatMain).cast_at(B, "Act of Treason", "A's Master Thief").pay().resolve();
    assert!(s.names(B, Zone::Battlefield).contains(&"Sol Ring".into()));
    s.to_turn(A, Upkeep);
    assert!(s.names(A, Zone::Battlefield).contains(&"Master Thief".into()));
    assert!(s.names(B, Zone::Battlefield).contains(&"Sol Ring".into()));
    // It is over before it began.
    gone.priority(B).cast_at(B, "Farewell", "A's Master Thief").resolve().resolve();
    assert!(gone.names(B, Zone::Battlefield).contains(&"Sol Ring".into()));
}

// [CR 506.4, 611.2b, 613.1b]
#[test]
fn control_changes_during_combat() {
    let mut s = scene("Serra Angel; Gray Ogre", "4 Island; 3 Mountain")
        .define(
            r#"[(name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [Type(Creature)])],
            effects: [Lasting(what: Target(0), does: [Control(You)], until: Forever)],
        )])]"#,
        )
        .hand(B, "Seize")
        .library(A, "2 Forest")
        .library(B, "2 Forest")
        .start(A, BeginCombat);
    s.attack(&["Serra Angel", "Gray Ogre"]).priority(B);
    s.cast_at(B, "Seize", "A's Serra Angel").resolve();
    assert_eq!(s.game.turn().attackers.len(), 1);
    s.to(EndCombat);
    assert_eq!(s.life(B), 18);
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    assert!(s.names(B, Zone::Battlefield).contains(&"Serra Angel".into()));
}

// ---- Timestamps ----

/// Free spells and abilities to move and change things.
const TOOLS: &str = r#"[
    (name: "Hammer", types: [Artifact], subtypes: ["Equipment"], abilities: [
        Static(what: [Among(Host(This))], does: [Boost(power: N(10), toughness: N(10)), Lose([Flying])]),
    ]),
    (name: "Mover", types: [Artifact], abilities: [Activated(cost: [Mana("{0}")], body: (
        targets: [(what: [Not(Player), OneOf([Subtype("Aura"), Subtype("Equipment")])]), (what: [Type(Creature)])],
        effects: [Attach(what: Target(0), to: Target(1))],
    ))]),
    (name: "Feathers", types: [Artifact], abilities: [Activated(cost: [Mana("{0}")], body: (
        targets: [(what: [Type(Creature)])],
        effects: [PutCounters(kind: "flying", on: Target(0))],
    ))]),
]"#;

// The example: the ability that the Rune gives is later than the Hammer's own, also after
// the Hammer has moved. [CR 613.7a, 613.7e, 604.4, 613.7a#1]
#[test]
fn rune_of_flight_on_a_hammer() {
    let mut s = scene("Memnite; Gray Ogre; 2 Island", "")
        .define(TOOLS)
        .battlefield(A, "Hammer (on Gray Ogre); Mover")
        .hand(A, "Rune of Flight")
        .library(A, "Forest")
        .start(A, PrecombatMain);
    assert_eq!(pt(&s, "Gray Ogre"), (12, 12));
    s.cast_at(A, "Rune of Flight", "Hammer").pay().resolve().resolve();
    assert!(has(&s, "Gray Ogre", Keyword::Flying));
    s.activate("Mover").target(&["Hammer"]).target(&["Memnite"]).resolve();
    assert_eq!((pt(&s, "Gray Ogre"), pt(&s, "Memnite")), ((2, 2), (11, 11)));
    assert!(!has(&s, "Gray Ogre", Keyword::Flying) && has(&s, "Memnite", Keyword::Flying));
}

// [CR 613.7e, 613.7d]
#[test]
fn an_aura_that_moves_is_the_latest() {
    let list = "Memnite; Gray Ogre; Flight (on Gray Ogre); Leaden Boots (on Gray Ogre)";
    let mut s = scene(list, "").define(TOOLS).battlefield(A, "Mover").start(A, PrecombatMain);
    assert!(!has(&s, "Gray Ogre", Keyword::Flying));
    for to in ["Memnite", "Gray Ogre"] {
        s.activate("Mover").target(&["Flight"]).target(&[to]).resolve();
        assert!(has(&s, to, Keyword::Flying));
    }
}

// A new counter gives all of its kind a new timestamp. [CR 613.7c, 113.10b]
#[test]
fn flying_counters() {
    let mut s = scene("Serra Angel (1 flying)", "")
        .define(TOOLS)
        .battlefield(A, "Feathers")
        .hand(A, "2 Ground")
        .start(A, PrecombatMain);
    s.cast_at(A, "Ground", "Serra Angel").resolve();
    assert!(!has(&s, "Serra Angel", Keyword::Flying));
    s.activate("Feathers").target(&["Serra Angel"]).resolve();
    assert!(has(&s, "Serra Angel", Keyword::Flying));
    s.cast_at(A, "Ground", "Serra Angel").resolve();
    assert!(!has(&s, "Serra Angel", Keyword::Flying));
}

// ---- More about durations ----

const LASTING: &str = r#"[
    (name: "Vigor", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: N(1))], until: NextTurn(You))],
    )]),
    (name: "Long Vigor", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: N(2))], until: EndOfNextTurn(You))],
    )]),
    (name: "Ideas", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: HandSize(You))])],
    )]),
    (name: "Oil", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Artifact)])],
        effects: [Lasting(what: Target(0), does: [Boost(power: N(1), toughness: N(1))])],
    )]),
    (name: "Greeter", types: [Artifact], abilities: [Triggered(
        when: Moves(what: [Type(Creature), Power(Le, N(2))], to: Battlefield),
        body: (effects: [GainLife(who: You, amount: N(1))]),
    )]),
]"#;

// [CR 500.4, 611.2, 611.2a]
#[test]
fn until_your_next_turn_and_until_its_end() {
    let mut s = scene("Gray Ogre", "")
        .define(LASTING)
        .hand(A, "Vigor; Long Vigor")
        .library(A, "2 Forest")
        .library(B, "2 Forest")
        .start(A, PrecombatMain);
    s.cast_at(A, "Vigor", "Gray Ogre").resolve();
    s.cast_at(A, "Long Vigor", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 2));
    s.to_turn(B, End);
    assert_eq!(pt(&s, "Gray Ogre"), (5, 2));
    s.to_turn(A, Upkeep);
    assert_eq!(pt(&s, "Gray Ogre"), (4, 2));
    s.to(End);
    assert_eq!(pt(&s, "Gray Ogre"), (4, 2));
    s.to_turn(B, Upkeep);
    assert_eq!(pt(&s, "Gray Ogre"), (2, 2));
}

// [CR 611.2d, 107.3a]
#[test]
fn numbers_are_settled_on_resolution() {
    let mut s = scene("Gray Ogre; 4 Forest", "")
        .define(LASTING)
        .hand(A, "Ideas; Untamed Might; Forest; Memnite")
        .start(A, PrecombatMain);
    s.cast_at(A, "Ideas", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 2));
    s.cast(A, "Memnite").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 2));
    s.begin_cast(A, "Untamed Might").x(3).target(&["Gray Ogre"]).pay().resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (8, 5));
}

// It is never a 2/2, so nothing sees that. [CR 611.3c]
#[test]
fn a_creature_enters_with_its_bonus() {
    for (list, life) in [("Greeter", 21), ("Greeter; 2 Glorious Anthem", 20)] {
        let mut s = scene("", "")
            .define(LASTING)
            .battlefield(A, list)
            .hand(A, "Memnite")
            .start(A, PrecombatMain);
        s.cast(A, "Memnite").resolve();
        if !s.stack().is_empty() {
            s.resolve();
        }
        assert_eq!(s.life(A), life);
    }
}

// [CR 208.3, 208.3a]
#[test]
fn a_bonus_waits_for_a_creature() {
    let mut s = scene("Sol Ring", "")
        .define(LASTING)
        .hand(A, "Oil; Rise, Machines")
        .start(A, PrecombatMain);
    s.cast_at(A, "Oil", "Sol Ring").resolve();
    assert_eq!(s.game.chars(s.permanent("Sol Ring")).power, None);
    s.cast(A, "Rise, Machines").resolve();
    assert_eq!(pt(&s, "Sol Ring"), (3, 3));
}

// ---- More about types ----

const TYPES: &str = r#"[
    (name: "Everything Is Brass", types: [Enchantment], abilities: [
        Static(what: [In(Stack)], does: [CardTypes(types: [Artifact])]),
    ]),
    (name: "Golem Day", types: [Enchantment], abilities: [
        Static(what: [Type(Artifact)], does: [
            CardTypes(types: [Artifact, Creature], keep: true), Base(power: N(1), toughness: N(1)),
        ]),
    ]),
    (name: "Shrine", types: [Artifact, Enchantment], subtypes: ["Shrine", "Clue"]),
    (name: "Elder", types: [Kindred, Creature], subtypes: ["Elf"], power: 1, toughness: 1),
    (name: "Spell of Rest", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
        Lasting(what: All([Type(Creature)]), does: [LoseCardTypes([Creature])]),
    ])]),
]"#;

// An instant stays an instant. [CR 205.1a]
#[test]
fn a_spell_gets_another_type() {
    let mut s = scene("", "")
        .define(TYPES)
        .battlefield(A, "Everything Is Brass")
        .hand(A, "Spell of Rest; Memnite")
        .start(A, PrecombatMain);
    s.cast(A, "Memnite");
    let c = s.game.chars(s.game.stack()[0]);
    assert!(c.is(CardType::Artifact) && !c.is(CardType::Creature) && c.subtypes.is_empty());
    s.resolve().cast(A, "Spell of Rest");
    let c = s.game.chars(s.game.stack()[0]);
    assert!(c.is(CardType::Artifact) && c.is(CardType::Instant));
}

// The second example. [CR 205.1b]
#[test]
fn an_artifact_enchantment_creature() {
    let s = scene("", "").define(TYPES).battlefield(A, "Golem Day; Shrine").start(A, PrecombatMain);
    for t in [CardType::Artifact, CardType::Enchantment, CardType::Creature] {
        assert!(is(&s, "Shrine", t));
    }
    assert_eq!(subtypes(&s, "Shrine"), ["Clue", "Shrine"]);
}

// Creature types go, unless the object is still kindred. Damage and counters stay.
// [CR 205.1a]
#[test]
fn a_creature_isnt_one_any_more() {
    let mut s = scene("", "")
        .define(TYPES)
        .battlefield(A, "Elder; Gray Ogre (damage 1, 1 +1/+1)")
        .hand(A, "Spell of Rest")
        .start(A, PrecombatMain);
    s.cast(A, "Spell of Rest").resolve();
    assert_eq!(subtypes(&s, "Elder"), ["Elf"]);
    assert!(subtypes(&s, "Gray Ogre").is_empty());
    let ogre = s.game.object(s.permanent("Gray Ogre")).unwrap();
    assert_eq!((ogre.damage, ogre.counters.len()), (1, 1));
}

// ---- Attaching ----

// [CR 301.5, 301.5b, 301.5c, 301.5d, 301.5f, 704.5n]
#[test]
fn equipment_and_what_it_can_equip() {
    let mut s = scene("Gray Ogre; Sol Ring", "Serra Angel")
        .define(TOOLS)
        .define(TYPES)
        .battlefield(A, "Hammer (on Gray Ogre); Mover")
        .hand(A, "Spell of Rest; Rise, Machines")
        .start(A, PrecombatMain);
    // Whoever controls the creature.
    s.activate("Mover").target(&["Hammer"]).target(&["B's Serra Angel"]).resolve();
    assert_eq!((pt(&s, "Gray Ogre"), pt(&s, "B's Serra Angel")), ((2, 2), (14, 14)));
    assert!(s.names(A, Zone::Battlefield).contains(&"Hammer".into()));
    // An Equipment that is a creature equips nothing, and can't be attached.
    let mut machine = s.clone();
    machine.cast(A, "Rise, Machines").resolve();
    assert_eq!((pt(&machine, "Hammer"), pt(&machine, "B's Serra Angel")), ((2, 2), (4, 4)));
    machine.activate("Mover").target(&["Hammer"]).target(&["Gray Ogre"]).resolve();
    assert_eq!(pt(&machine, "Gray Ogre"), (2, 2));
    // What isn't a creature can't be equipped.
    s.cast(A, "Spell of Rest").resolve();
    let hammer = s.game.object(s.permanent("Hammer")).unwrap();
    assert_eq!(hammer.attached, None);
}

// It becomes unattached if it stops being an Equipment. [CR 301.5c, 704.5p]
#[test]
fn no_longer_equipment() {
    let mut s = scene("Gray Ogre", "")
        .define(TOOLS)
        .define(
            r#"[(name: "Melt", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [Type(Artifact)])],
            effects: [Lasting(what: Target(0), does: [LoseSubtypes(Artifact)])],
        )])]"#,
        )
        .battlefield(A, "Hammer (on Gray Ogre)")
        .hand(A, "Melt")
        .start(A, PrecombatMain);
    s.cast_at(A, "Melt", "Hammer").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (2, 2));
}

// An Aura that becomes a creature goes to the graveyard. [CR 303.4d, 704.5m]
#[test]
fn an_aura_becomes_a_creature() {
    let mut s = scene("Gray Ogre; Holy Strength (on Gray Ogre)", "")
        .define(
            r#"[(name: "Awaken", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [Type(Enchantment)])],
            effects: [Lasting(what: Target(0), does: [
                CardTypes(types: [Creature], keep: true), Base(power: N(3), toughness: N(3)),
            ])],
        )])]"#,
        )
        .hand(A, "Awaken")
        .start(A, PrecombatMain);
    s.cast_at(A, "Awaken", "Holy Strength").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Gray Ogre"]);
    assert_eq!(pt(&s, "Gray Ogre"), (2, 2));
}

// Fortifications are for lands. [CR 301.6]
#[test]
fn a_fortification() {
    let mut s = scene("Forest; Gray Ogre", "")
        .define(
            r#"[
            (name: "Walls", types: [Artifact], subtypes: ["Fortification"], abilities: [
                Static(what: [Among(Host(This))], does: [CardTypes(types: [Artifact], keep: true)]),
            ]),
            (name: "Builder", types: [Artifact], abilities: [Activated(cost: [Mana("{0}")], body: (
                targets: [(what: [Subtype("Fortification")]), (what: [Not(Player)])],
                effects: [Attach(what: Target(0), to: Target(1))],
            ))]),
        ]"#,
        )
        .battlefield(A, "Walls; Builder")
        .start(A, PrecombatMain);
    s.activate("Builder").target(&["Walls"]).target(&["Forest"]).resolve();
    assert!(is(&s, "Forest", CardType::Artifact));
    s.activate("Builder").target(&["Walls"]).target(&["Gray Ogre"]).resolve();
    assert!(is(&s, "Forest", CardType::Artifact)); // It hasn't moved.
}
