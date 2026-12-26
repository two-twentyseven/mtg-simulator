//! What is printed on cards, and card types. CR 2, 3.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    types::{CardType, Color, Flag, Supertype},
    words::Word,
};

const CARDS: &str = r#"[
  (name: "Bleach", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [Colors(colors: [])])])]),
  (name: "Paint", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [Colors(colors: [Blue])])])]),
  (name: "Smash", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Destroy(Target(0))])]),
  (name: "Slay", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Mint", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Create(token: New(types: [Artifact, Creature], subtypes: ["Golem"],
      power: N(3), toughness: N(3)))])]),
  (name: "Elven Rite", mana_cost: "{1}", types: [Kindred, Sorcery], subtypes: ["Elf"], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(2))])]),
  (name: "Raise All", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Graveyard)]), to: Battlefield)])]),
  (name: "Name a Tribe", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [ChooseWord(from: Any(CreatureType), slot: "type")])]),
  (name: "Tame", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [CardTypes(types: [Land])])])]),
  (name: "Colored Relic", mana_cost: "{1}{R}", types: [Artifact]),
  (name: "Clinger", types: [Enchantment], subtypes: ["Aura"], abilities: [Enchant([Type(Creature)])]),
  (name: "Militarize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Enchantment)])],
      effects: [Lasting(what: Target(0), does: [CardTypes(types: [Battle], keep: true)])])]),
  (name: "Absorber", types: [Creature], power: 3, toughness: 4, abilities: [
    Activated(cost: [Mana("{0}")], body: (targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: This, does: [GainActivated(Target(0))])]))]),
  (name: "Martyr", types: [Creature], power: 1, toughness: 1, abilities: [
    Activated(cost: [Sacrifice(what: [This])], body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Hush", types: [Enchantment], abilities: [
    Cant(what: Use(Spells(what: [OneOf([Type(Instant), Type(Sorcery)])])))]),
  (name: "Trinket", types: [Artifact], abilities: [
    Activated(cost: [Tap], sorcery_speed: true, body: (effects: [GainLife(who: You, amount: N(1))])),
    Activated(cost: [Tap], as_instant: true, body: (effects: [AddMana([Red])]))]),
  (name: "Sword", types: [Artifact], subtypes: ["Equipment"], abilities: [
    Static(what: [Among(Host(This))], does: [Boost(power: N(2), toughness: N(2))])]),
  (name: "Besiege", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Subtype("Equipment")])], effects: [
      PutCounters(kind: "defense", count: N(3), on: Target(0)),
      Lasting(what: Target(0), does: [CardTypes(types: [Battle], keep: true)])])]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}
fn colors(s: &Play, name: &str) -> Vec<Color> {
    s.game.chars(s.permanent(name)).colors.iter().collect()
}

/// Take the first choice until somebody can act again.
fn first_choices(s: &mut Play) {
    while s.decision().reason != Reason::Priority {
        let a = match &s.decision().kind {
            Kind::Select { from, min, .. } => Answer::Select(from[..*min].to_vec()),
            _ => Answer::Choose(0),
        };
        s.answer(a);
    }
}

// ---- Colors and mana costs ----

// Of hybrid symbols both colors count, and effects can change them.
// [CR 202.2, 202.2d, 202.2e, 202.2f, 204.2, 105.3]
#[test]
fn colors_of_hybrid_mana_and_of_effects() {
    let s = scene().battlefield(A, "Boggart Ram-Gang; Memnite; Dryad Arbor");
    let mut s = s.hand(A, "2 Bleach; Paint").start(A, PrecombatMain);
    assert_eq!(colors(&s, "Boggart Ram-Gang"), [Color::Red, Color::Green]);
    assert!(colors(&s, "Memnite").is_empty());
    // Its color indicator, without a mana cost.
    assert_eq!(colors(&s, "Dryad Arbor"), [Color::Green]);
    s.cast_at(A, "Bleach", "Boggart Ram-Gang").resolve();
    s.cast_at(A, "Paint", "Memnite").resolve();
    assert!(colors(&s, "Boggart Ram-Gang").is_empty());
    assert_eq!(colors(&s, "Memnite"), [Color::Blue]);
}
// A kicker cost isn't part of the mana cost. [CR 202.4]
#[test]
fn additional_costs_and_mana_value() {
    let s = scene().define(
        r#"[(name: "Kicked", mana_cost: "{1}{G}", types: [Creature], power: 2, toughness: 2,
             abilities: [Named(word: Kicker, cost: [Mana("{4}")])]),
            (name: "Cheap Shot", mana_cost: "{0}", types: [Instant], abilities: [
              Spell(targets: [(what: [In(Stack), Spell, ManaValue(Le, N(2))])], effects: [Counter(Target(0))])])]"#,
    );
    let s = s.battlefield(A, "6 Forest").hand(A, "Kicked").hand(B, "Cheap Shot");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Kicked");
    let kick = s.options().iter().position(|c| !matches!(c, Choice::Done)).unwrap();
    s.answer(Answer::Choose(kick)).pay();
    let tapped = |o: &&ObjId| s.game.object(**o).unwrap().tapped;
    assert_eq!(s.game.battlefield().iter().filter(tapped).count(), 6);
    s.cast_at(B, "Cheap Shot", "Kicked").resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Kicked"]);
}

// ---- Card types and subtypes ----

// An artifact creature is what either word means, also as a token. [CR 205.2b, 205.2c, 300.2]
#[test]
fn several_card_types() {
    for spell in ["Smash", "Slay"] {
        let s = scene().battlefield(A, "Memnite").hand(A, &format!("2 {spell}; Mint"));
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Mint").resolve();
        s.cast_at(A, spell, "Golem Token").resolve().cast_at(A, spell, "Memnite").resolve();
        assert!(s.names(A, Zone::Battlefield).is_empty(), "{spell}");
    }
}
// Forest is its land type and Dryad its creature type: if it is only a land, it is no Dryad.
// [CR 205.3a, 205.3b, 205.3c, 205.3c#1, 205.1a, 302.3, 305.5]
#[test]
fn subtypes_belong_to_card_types() {
    let s = scene().battlefield(A, "Dryad Arbor").hand(A, "Tame").start(A, PrecombatMain);
    let mut s = s;
    let subtypes = |s: &Play| {
        let id = s.permanent("Dryad Arbor");
        let c = s.game.chars(id).clone();
        c.subtypes.iter().map(|t| t.to_string()).collect::<Vec<_>>()
    };
    let mut both = subtypes(&s);
    both.sort();
    assert_eq!(both, ["Dryad", "Forest"]);
    s.cast_at(A, "Tame", "Dryad Arbor").resolve();
    assert_eq!(subtypes(&s), ["Forest"]);
}
// One of the creature types that there are, and nothing else. [CR 205.3e, 205.3e#1, 205.3m]
#[test]
fn choosing_a_creature_type() {
    let mut s = scene().hand(A, "Name a Tribe").start(A, PrecombatMain);
    s.cast(A, "Name a Tribe").pass().pass();
    let word = |c: &Choice| match c {
        Choice::Word(Word::Subtype(t)) => t.to_string(),
        c => panic!("{c:?}"),
    };
    let words: Vec<String> = s.options().iter().map(word).collect();
    for word in ["Merfolk", "Wizard", "Time Lord"] {
        assert!(words.contains(&word.to_string()), "{word}");
    }
    for word in ["Merfolk Wizard", "Artifact", "Opponent", "Swamp", "Truck", "Equipment"] {
        assert!(!words.contains(&word.to_string()), "{word}");
    }
}
// [CR 205.3b, 205.3g, 205.3h, 205.3i, 205.3j, 205.3k, 205.3m, 205.3n, 205.3q]
#[test]
fn the_lists_of_subtypes() {
    use mtg_engine::types::{Subtype, SubtypeKind as K};
    let all = |k| Subtype::all(k).map(|t| t.to_string()).collect::<Vec<_>>();
    // How many the rules list, counted in their text.
    for (kind, n, some) in [
        (K::Artifact, 24, "Infinity"),
        (K::Enchantment, 13, "Role"),
        (K::Land, 17, "Power-Plant"),
        (K::Spell, 5, "Omen"),
        (K::Battle, 1, "Siege"),
    ] {
        assert_eq!(all(kind).len(), n, "{kind:?}");
        assert!(all(kind).contains(&some.to_string()));
    }
    assert!(all(K::Planeswalker).contains(&"Zariel".to_string()));
    assert!(all(K::Plane).contains(&"Bolas's Meditation Realm".to_string()));
    // Only creature types and planar types can be several words.
    for kind in [K::Artifact, K::Enchantment, K::Land, K::Planeswalker, K::Spell, K::Battle] {
        assert!(all(kind).iter().all(|t| !t.contains(' ')), "{kind:?}");
    }
    assert_eq!(all(K::Creature).iter().filter(|t| t.contains(' ')).count(), 1);
}

// [CR 205.2a, 300.1]
#[test]
fn the_card_types() {
    let all: Vec<_> = CardType::ALL.iter().map(|t| format!("{t:?}").to_lowercase()).collect();
    let listed = "artifact, battle, conspiracy, creature, dungeon, enchantment, instant, kindred, \
                  land, phenomenon, plane, planeswalker, scheme, sorcery, vanguard";
    assert_eq!(all.join(", "), listed);
}
// A Vehicle has them printed, but only while it is a creature does it have them. The numbers
// start from what is printed. [CR 302.4, 302.4c, 306.5]
#[test]
fn numbers_of_creatures_and_planeswalkers() {
    let s = scene().battlefield(A, "Bomat Bazaar Barge; Memnite; Karn Liberated; Glorious Anthem");
    let s = s.start(A, PrecombatMain);
    let c = |n: &str| s.game.chars(s.permanent(n)).clone();
    let barge = c("Bomat Bazaar Barge");
    assert_eq!((barge.power, barge.toughness, barge.loyalty), (None, None, None));
    let memnite = c("Memnite");
    assert_eq!((memnite.power, memnite.toughness, memnite.loyalty), (Some(2), Some(2), None));
    let karn = c("Karn Liberated");
    assert_eq!((karn.power, karn.toughness, karn.loyalty), (None, None, Some(6)));
}

// ---- Supertypes ----

// Becoming a creature or a land without other types changes nothing about that.
// [CR 205.4a, 205.4b, 205.4b#1]
#[test]
fn supertypes_stay() {
    let s = scene().battlefield(A, "Living Plane; Urborg, Tomb of Yawgmoth");
    let s = s.hand(A, "Urza's Ruinous Blast").battlefield(A, "5 Plains");
    let s = s.start(A, PrecombatMain);
    let c = |s: &Play, n: &str| s.game.chars(s.permanent(n)).clone();
    let urborg = c(&s, "Urborg, Tomb of Yawgmoth");
    assert!(urborg.types.contains(CardType::Creature) && urborg.types.contains(CardType::Land));
    assert!(urborg.supertypes.contains(Supertype::Legendary));
    assert!(c(&s, "Plains").supertypes.contains(Supertype::Basic));
    // A legendary creature is enough for the legendary sorcery. [CR 205.4e]
    assert!(s.offers("Urza's Ruinous Blast"));
}
// [CR 205.4e]
#[test]
fn legendary_sorceries() {
    let offers = |mine: &str, theirs: &str| {
        let s = scene().battlefield(A, &format!("5 Plains; {mine}")).battlefield(B, theirs);
        s.hand(A, "Urza's Ruinous Blast").start(A, PrecombatMain).offers("Urza's Ruinous Blast")
    };
    assert!(!offers("Memnite", ""));
    assert!(!offers("Memnite", "Disa the Restless"));
    // Legendary, but a land. A legendary artifact wouldn't do either.
    assert!(!offers("Urborg, Tomb of Yawgmoth", ""));
    assert!(offers("Disa the Restless", ""));
    assert!(offers("Karn Liberated", ""));
}
// Only the word counts, not a basic land type. [CR 205.4c, 205.4g, 305.8]
#[test]
fn basic_and_snow_lands() {
    let s = scene().define(
        r#"[(name: "Thaw", mana_cost: "{0}", types: [Instant], abilities: [
              Spell(effects: [Destroy(All([Type(Land), Supertype(Snow)]))])]),
            (name: "Raze", mana_cost: "{0}", types: [Instant], abilities: [
              Spell(effects: [Destroy(All([Type(Land), Not(Supertype(Basic))]))])])]"#,
    );
    let s = s.battlefield(A, "Forest; Snow-Covered Forest; Breeding Pool").hand(A, "Thaw; Raze");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Raze").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Forest", "Snow-Covered Forest"]);
    s.cast(A, "Thaw").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Forest"]);
}

// ---- Names ----

// Of two with the same name, only the one whose ability it is. [CR 201.5]
#[test]
fn a_name_means_this_object() {
    let mut s = scene().battlefield(A, "2 Martyr").start(A, PrecombatMain);
    s.activate("Martyr").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Martyr"]);
    assert_eq!(s.life(A), 21);
}
// [CR 201.5b, 201.5b#1]
#[test]
fn a_gained_ability_means_what_has_it() {
    let s = scene().battlefield(A, "Absorber; Skithiryx, the Blight Dragon; 2 Swamp");
    let mut s = s.hand(A, "2 Slay").start(A, PrecombatMain);
    s.activate("Absorber").target(&["Skithiryx, the Blight Dragon"]).resolve();
    // After its own: haste, regenerate.
    s.activate_nth("Absorber", 2).pay().resolve();
    s.cast_at(A, "Slay", "Absorber").resolve();
    s.cast_at(A, "Slay", "Skithiryx, the Blight Dragon").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Absorber", "Swamp", "Swamp"]);
}
// The other half of the damage is the Reach's, too. [CR 201.5b, 201.5b#2, 702.47c]
#[test]
fn a_spliced_ability_means_the_spell() {
    let s = scene().battlefield(A, "4 Forest; Mountain").hand(A, "Kodama's Reach; Glacial Ray");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Kodama's Reach");
    let ray = s.find(Zone::Hand, A, "Glacial Ray");
    s.choose(Choice::Splice(ray)).target(&["B"]).pay().pass().pass();
    let Kind::Select { from, .. } = &s.decision().kind else { panic!() };
    let two = from[..2].to_vec();
    s.answer(Answer::Select(two.clone())).answer(Answer::Select(vec![two[0]]));
    let by = s.batches().flatten().find_map(|e| match e {
        Event::Damage { source, amount: 2, .. } => Some(s.name(*source)),
        _ => None,
    });
    assert_eq!((by.as_deref(), s.life(B)), (Some("Kodama's Reach"), 18));
    assert_eq!(s.names(A, Zone::Hand), ["Glacial Ray", "Forest"]);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 6);
}
// As a Runeclaw Bear it still has the ability, now about the Bear. [CR 201.5b, 201.5b#3]
#[test]
fn the_ever_changing_dane() {
    let s = scene().battlefield(A, "2 Swamp; The Ever-Changing 'Dane; Runeclaw Bear; Memnite");
    let mut s = s.start(A, PrecombatMain);
    let dane = s.permanent("The Ever-Changing 'Dane");
    s.activate("The Ever-Changing 'Dane").answer(Answer::Choose(0)).spend();
    s.select(&["Runeclaw Bear"]).resolve();
    assert_eq!(&*s.game.chars(dane).name, "Runeclaw Bear");
    s.activate("Runeclaw Bear").answer(Answer::Choose(0)).spend();
    // Memnite is the only other creature left.
    s.resolve();
    assert_eq!(&*s.game.chars(dane).name, "Memnite");
    assert_eq!(s.names(A, Zone::Battlefield), ["Swamp", "Swamp", "Memnite"]);
}

// The tokens look at the enchantment that made them. [CR 201.5a, 201.5a#1]
#[test]
fn gutter_grime() {
    let s = scene().battlefield(A, "2 Gutter Grime; 2 Memnite").hand(A, "2 Slay; Smash");
    let mut s = s.start(A, PrecombatMain);
    let sizes = |s: &Play| {
        let mut v = vec![];
        for o in s.game.battlefield() {
            let c = s.game.chars(*o);
            if &*c.name == "Ooze Token" {
                v.push((c.power.unwrap(), c.toughness.unwrap()));
            }
        }
        v.sort();
        v
    };
    s.cast_at(A, "Slay", "Memnite").pass().pass();
    first_choices(&mut s);
    s.resolve().resolve();
    assert_eq!(sizes(&s), [(1, 1), (1, 1)]);
    s.cast_at(A, "Slay", "Memnite").pass().pass();
    first_choices(&mut s);
    s.resolve().resolve();
    // Two counters on each: not four, though both have the same name.
    assert_eq!(sizes(&s), [(2, 2); 4]);
}
// Names, not where a card comes from. [CR 206.3, 206.3a]
#[test]
fn city_in_a_bottle() {
    let s = scene()
        .battlefield(A, "3 Plains; Sorceress Queen")
        .battlefield(B, "City of Brass; Memnite");
    let s = s.hand(A, "City in a Bottle; Shahrazad; City of Brass; Memnite");
    let mut s = s.start(A, PrecombatMain);
    assert!(s.offers("Shahrazad") && s.offers("City of Brass"));
    s.cast(A, "City in a Bottle").pay().resolve().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["City of Brass"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Sorceress Queen"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Memnite"]);
    assert!(!s.offers("Shahrazad") && !s.offers("City of Brass") && s.offers("Memnite"));
    // It doesn't trigger for itself.
    assert!(s.stack().is_empty());
}
// [CR 206.3b, 206.3c]
#[test]
fn antiquities_and_homelands() {
    let matron = r#"[(name: "Abbey Matron", types: [Creature], power: 1, toughness: 3)]"#;
    let scene = || scene().define(matron);
    let s = scene()
        .battlefield(A, "Forest; Golgothian Sylex; Memnite")
        .battlefield(B, "Millstone; Tetravus; Abbey Matron");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Golgothian Sylex").pay().pass().pass();
    first_choices(&mut s);
    // Itself too.
    assert_eq!(s.names(A, Zone::Battlefield), ["Forest", "Memnite"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Abbey Matron"]);
    let s = scene()
        .battlefield(A, "2 Forest; Apocalypse Chime")
        .battlefield(B, "Millstone; Abbey Matron");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Apocalypse Chime").pay().resolve();
    assert_eq!(s.names(B, Zone::Battlefield), ["Millstone"]);
}
// The token is what the card reference says, wherever that card is. [CR 111.11, 111.11#1]
#[test]
fn a_token_with_the_name_of_a_card() {
    let s = scene().battlefield(A, "Disa the Restless; Memnite").graveyard(B, "Shock; Forest");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Disa the Restless", "Memnite"]).to(CombatDamage).resolve();
    let c = s.game.chars(s.permanent("Tarmogoyf")).clone();
    assert_eq!((c.power, c.toughness), (Some(2), Some(3)));
    assert_eq!(c.mana_cost.as_ref().unwrap().to_string(), "{1}{G}");
    let kind = &s.game.object(s.permanent("Tarmogoyf")).unwrap().kind;
    assert!(matches!(kind, ObjKind::Token { .. }), "{kind:?}");
}

// ---- Types of cards ----

// [CR 300.2a, 301.1, 301.2, 301.4]
#[test]
fn artifacts() {
    let s = scene().battlefield(A, "2 Mountain").hand(A, "Seat of the Synod; Colored Relic");
    let mut s = s.start(A, Upkeep);
    assert!(!s.offers("Seat of the Synod") && !s.offers("Colored Relic"));
    s.to(PrecombatMain);
    // An artifact land is played, not cast.
    s.play_land(A, "Seat of the Synod");
    assert!(s.stack().is_empty());
    s.permanent("Seat of the Synod");
    s.cast(A, "Colored Relic").pay();
    assert_eq!(s.stack(), ["Colored Relic"]);
    s.resolve();
    assert_eq!(colors(&s, "Colored Relic"), [Color::Red]);
    assert_eq!(s.game.object(s.permanent("Colored Relic")).unwrap().controller, Some(A));
}
// As a sorcery: only then, and into the graveyard afterwards. [CR 300.2b, 307.1, 307.2, 308.1]
#[test]
fn kindred_sorceries() {
    let s = scene().battlefield(A, "Forest").hand(A, "Elven Rite").start(A, Upkeep);
    let mut s = s;
    assert!(!s.offers("Elven Rite"));
    s.to(PrecombatMain).cast(A, "Elven Rite").pay().resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Graveyard)), (22, vec!["Elven Rite".into()]));
}
// [CR 304.2, 304.4, 307.4, 400.4a]
#[test]
fn instants_and_sorceries_stay_where_they_are() {
    let s = scene().graveyard(A, "Shock; Elven Rite; Memnite").hand(A, "Raise All");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Raise All").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Memnite"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Shock", "Elven Rite", "Raise All"]);
}

// What can be done "only as a sorcery" or "only as an instant" is about the time, not about having
// such a card or being able to cast it. [CR 304.5, 307.5]
#[test]
fn as_a_sorcery_or_an_instant() {
    let mut s = scene().battlefield(A, "Trinket; Hush").hand(A, "Memnite").start(A, Upkeep);
    let can = |s: &Play, n: u32| {
        let is = |c: &Choice| matches!(c, Choice::Activate { ability, .. } if *ability == n);
        s.options().iter().any(is)
    };
    assert!(!can(&s, 0) && can(&s, 1));
    s.to(PrecombatMain);
    assert!(can(&s, 0) && can(&s, 1));
    s.cast(A, "Memnite");
    assert!(!can(&s, 0) && can(&s, 1));
}

// ---- Auras ----

// It can be attached only to what it could enchant as itself, or stays where it is.
// [CR 303.4k]
#[test]
fn gift_of_doom() {
    let s = scene().battlefield(A, "Gift of Doom (face down); Memnite; Runeclaw Bear");
    let s = s.battlefield(B, "Gray Ogre; White Knight");
    let mut s = s.start(A, PrecombatMain);
    s.turn_up("Gift of Doom").select(&["Memnite"]);
    // White Knight has protection from black.
    let mut names = s.candidates();
    names.sort();
    assert_eq!(names, ["Gray Ogre", "Runeclaw Bear"]);
    let mut none = s.clone();
    s.select(&["Runeclaw Bear"]);
    let bear = s.permanent("Runeclaw Bear");
    let gift = s.game.object(s.permanent("Gift of Doom")).unwrap();
    assert_eq!(gift.attached, Some(bear.into()));
    none.select(&[]);
    assert!(none.names(A, Zone::Graveyard).contains(&"Gift of Doom".to_string()));
}
// It doesn't stay on the creature. An Aura goes to the graveyard for that. [CR 310.10]
#[test]
fn a_battle_is_attached_to_nothing() {
    let s = scene().battlefield(A, "Memnite; Sword (on Memnite); Clinger (on Memnite)");
    let mut s = s.hand(A, "Besiege; Militarize").start(A, PrecombatMain);
    let power = |s: &Play| s.game.chars(s.permanent("Memnite")).power;
    assert_eq!(power(&s), Some(3));
    s.cast_at(A, "Besiege", "Sword").resolve();
    assert_eq!(power(&s), Some(1));
    assert_eq!(s.game.object(s.permanent("Sword")).unwrap().attached, None);
    s.cast_at(A, "Militarize", "Clinger").resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Besiege", "Militarize", "Clinger"]);
}
