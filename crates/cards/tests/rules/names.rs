//! Names, and choosing the name of a card. CR 201.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Pinger", types: [Creature], power: 1, toughness: 1, abilities: [
    Activated(cost: [Tap], body: (effects: [GainLife(who: You, amount: N(1))])),
    Activated(cost: [Tap], body: (effects: [AddMana([Red])]))]),
  (name: "First Hero", mana_cost: "{0}", supertypes: [Legendary], types: [Creature], power: 1,
   toughness: 1),
  (name: "Second Hero", mana_cost: "{0}", supertypes: [Legendary], types: [Creature], power: 1,
   toughness: 1, same_as: "First Hero"),
  (name: "First Twin", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1),
  (name: "Second Twin", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1,
   same_as: "First Twin"),
  (name: "Other Hero", mana_cost: "{0}", supertypes: [Legendary], types: [Creature], power: 1,
   toughness: 1),
  (name: "Spare Kit", types: [Artifact], subtypes: ["Equipment"], abilities: [
    Static(what: [Among(Host(This))], does: [CreatureNames]),
    Named(word: Equip, cost: [Mana("{2}")])]),
  (name: "Roll Call", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    GainLife(who: You, amount: Count(All([ControlledBy(You), Named("Wing Shredder")]))),
    GainLife(who: You, amount: Times(10, Count(All([ControlledBy(You), Named("First Hero")])))),
    GainLife(who: You, amount: Times(100, Count(All([ControlledBy(You), Named("Treasure")])))),
    GainLife(who: You, amount: Times(1000, Count(All([ControlledBy(You), Named("Mutavault")])))),
  ])]),
  (name: "Census", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: DifferentNames(All([Type(Creature)])))])]),
  (name: "Stranger", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), ControlledBy(Opponents),
      OtherNameThan(All([Type(Creature), ControlledBy(You)]))]))])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}

// ---- Choosing one ----

// Any card there is, of whatever kind. A token's name isn't one. [CR 201.4, 108.1]
#[test]
fn pithing_needle() {
    let s = scene().hand(A, "Pithing Needle").battlefield(A, "Forest").battlefield(B, "Pinger");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Pithing Needle").pass().pass().expects(A, Reason::ChooseWord);
    let names = s.card_names();
    for name in ["Forest", "Hill Giant", "Pinger", "Pithing Needle"] {
        assert!(names.iter().any(|n| n == name), "{name}");
    }
    assert!(!names.iter().any(|n| n == "Treasure" || n == "Incubator"));
    s.refuses(Answer::Choose(names.len())).refuses(Answer::YesNo(true));
    s.pick_name(A, "Pinger").priority(B);
    // Only its mana ability is left.
    let offered = s.options().iter().filter(|c| matches!(c, Choice::Activate { .. })).count();
    assert_eq!(offered, 1);
}
// "A nonland card name". Of a card with several things printed on it, each name counts with what
// comes with it. [CR 201.4a, 201.4b, 201.4c, 201.4d, 201.4f]
// [CR 709.4a, 710.5, 712.16, 716.5, 721.5, 723.5]
#[test]
fn a_nonland_card_name() {
    let s = scene().hand(A, "Meddling Mage").battlefield(A, "Plains; Island");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Meddling Mage").pass().pass();
    let names = s.card_names();
    let has = |name: &str| names.iter().any(|n| n == name);
    // The front face is a creature, and the back face is a land.
    assert!(has("Kazandu Mammoth") && !has("Kazandu Valley") && !has("Forest"));
    assert!(has("Fire") && has("Ice") && !has("Fire // Ice"));
    assert!(has("Bird Admirer") && has("Wing Shredder"));
    assert!(has("Skimming Strike"), "an Omen");
    assert!(has("Adventurous Eater") && has("Have a Bite"));
    assert_eq!(names.iter().filter(|n| *n == "Blitz Automaton").count(), 1);
    for (kind, is) in [("Adventure", "Adventure("), ("Flip", "Flip(")] {
        let all = mtg_cards::CardDb::fixtures().iter();
        let mut other = all.filter(|c| format!("{:?}", c.other).starts_with(&format!("Some({is}")));
        let name = other.next().unwrap().other.as_ref().unwrap().def().unwrap().name.clone();
        assert!(has(&name), "{kind}: {name}");
    }
}
// Only the half with that name can't be cast. [CR 201.4b, 709.4a]
#[test]
fn half_of_a_split_card_is_named() {
    let s = scene().hand(A, "Meddling Mage; Fire").battlefield(A, "4 Plains; 4 Island; 4 Mountain");
    let mut s = s.battlefield(B, "Hill Giant").start(A, PrecombatMain);
    s.cast(A, "Meddling Mage").pass().pass().pick_name(A, "Ice");
    let card = s.find(Zone::Hand, A, "Fire // Ice");
    let can = |n| Choice::CastAs { card, form: Form::Side(n) };
    let options = s.options();
    assert_eq!((options.contains(&can(1)), options.contains(&can(2))), (true, false));
}
// The card has both names where it is a card. [CR 709.4a]
#[test]
fn cabal_therapy() {
    let s = scene().hand(A, "Cabal Therapy").battlefield(A, "Swamp; Memnite");
    let s = s.hand(B, "2 Hill Giant; Memnite; Fire");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Cabal Therapy", "B").pass().pass().pick_name(A, "Hill Giant").resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant", "Hill Giant"]);
    assert_eq!(s.names(B, Zone::Hand).len(), 2);
    let card = s.find(Zone::Graveyard, A, "Cabal Therapy");
    s.choose(Choice::Cast(card)).target(&["B"]).pay();
    s.pass().pass().pick_name(A, "Fire");
    assert_eq!(s.names(B, Zone::Hand), ["Memnite"]);
}
// The target chooses. [CR 201.4]
#[test]
fn petra_sphinx() {
    for (guess, zone) in [("Island", Zone::Graveyard), ("Hill Giant", Zone::Hand)] {
        let s = scene().battlefield(A, "Petra Sphinx").library(B, "Hill Giant; Island");
        let mut s = s.start(A, PrecombatMain);
        s.activate("Petra Sphinx").target(&["B"]).pass().pass().pick_name(B, guess);
        assert_eq!(s.names(B, zone), ["Hill Giant"], "{guess}");
    }
}
// "You have protection from the chosen card name." [CR 702.16a, 201.4]
#[test]
fn runed_halo() {
    let s = scene()
        .hand(A, "Runed Halo")
        .battlefield(A, "2 Plains")
        .library(B, "9 Forest")
        .library(A, "9 Forest");
    let s = s.battlefield(B, "Hill Giant; Runeclaw Bear; 2 Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Runed Halo").pass().pass().pick_name(A, "Hill Giant");
    s.to_turn(B, BeginCombat).attack(&["Hill Giant", "Runeclaw Bear"]).to(EndCombat);
    assert_eq!(s.life(A), 18);
}
// Without a card reference, the names of other players' cards aren't given away. [CR 201.4]
#[test]
fn no_card_reference() {
    let card = |name: &str| mtg_cards::CardDb::fixtures().get(name).unwrap().clone();
    let place = |p, zone, name| Placement::new(p, zone, card(name));
    let b = GameBuilder::new(Config { auto_forced: false, ..Config::default() }, 2)
        .place(place(A, Zone::Hand, "Pithing Needle"))
        .place(place(A, Zone::Battlefield, "Forest"))
        .place(place(B, Zone::Hand, "Hill Giant"));
    let mut s = Play::new(b.start_at(A, PrecombatMain, 5).build().unwrap());
    s.cast(A, "Pithing Needle").pass().pass();
    assert_eq!(s.card_names(), ["Forest", "Pithing Needle"]);
}

// ---- Interchangeable names ----

// They count as the same name, whichever is chosen. [CR 201.3, 201.3a, 201.4g]
#[test]
fn interchangeable_names() {
    for chosen in ["First Hero", "Second Hero"] {
        let s = scene().hand(A, "Cabal Therapy").battlefield(A, "Swamp");
        let mut s = s.hand(B, "First Hero; Second Hero; Memnite").start(A, PrecombatMain);
        s.cast_at(A, "Cabal Therapy", "B").pass().pass().pick_name(A, chosen).resolve();
        assert_eq!(s.names(B, Zone::Hand), ["Memnite"], "{chosen}");
    }
    // The legend rule. [CR 704.5j]
    let s = scene().hand(A, "Second Hero").battlefield(A, "First Hero");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Second Hero").pass().pass().select(&["Second Hero"]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Second Hero"]);
}
// Not while it has another name. [CR 201.3a, 612.8]
#[test]
fn a_renamed_card_with_an_interchangeable_name() {
    let s = scene().hand(A, "Witness Protection; First Hero").battlefield(A, "Island; Second Hero");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Witness Protection", "Second Hero").resolve().cast_and_resolve(A, "First Hero");
    // The legend rule doesn't apply.
    s.expects(A, Reason::Priority);
    let all = s.names(A, Zone::Battlefield);
    assert!(
        all.contains(&"Legitimate Businessperson".into()) && all.contains(&"First Hero".into())
    );
}

// ---- Different names ----

// Something without a name doesn't count. [CR 201.2a, 201.2b, 201.2b#1]
#[test]
fn different_names() {
    let s = scene().hand(A, "Census").battlefield(A, "2 Memnite; Hill Giant; First Hero");
    let mut s = s.battlefield(B, "Second Hero; Runeclaw Bear (face down)").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Census");
    assert_eq!(s.life(A), 23);
}
// It has to have a name to have a different one. [CR 201.2c]
#[test]
fn a_different_name() {
    let s = scene().hand(A, "Stranger").battlefield(A, "Memnite; Gray Ogre (face down)");
    let s = s.battlefield(B, "Memnite; Hill Giant; Runeclaw Bear (face down)");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Stranger");
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant"]);
}

// ---- All names of nonlegendary creature cards ----

// Also those on the back of a card, but not those of legendary creatures, tokens, or lands, even
// if these can become creatures. [CR 612.7, 108.1]
#[test]
fn spy_kit() {
    let s = scene().hand(A, "Roll Call; Stranger").battlefield(A, "Memnite; Spy Kit; 2 Plains");
    let s = s.battlefield(B, "Hill Giant; Second Twin; First Hero; Runeclaw Bear (face down)");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Spy Kit").target(&["Memnite"]).pay().resolve().cast_and_resolve(A, "Roll Call");
    assert_eq!(s.life(A), 21);
    s.cast_and_resolve(A, "Stranger");
    assert_eq!(s.names(B, Zone::Graveyard), ["First Hero"]);
}
// Two legends have names in common if both are equipped, although neither name is among them.
// [CR 612.7, 704.5j, 201.2a]
#[test]
fn spy_kit_and_the_legend_rule() {
    let s = scene().battlefield(A, "First Hero; Other Hero; Spy Kit; Spare Kit; 4 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Spy Kit").target(&["First Hero"]).pay().resolve().expects(A, Reason::Priority);
    s.activate("Spare Kit")
        .target(&["Other Hero"])
        .pay()
        .pass()
        .pass()
        .select(&["Other Hero"])
        .expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Graveyard), ["First Hero"]);
}
// In the order of their timestamps with effects that set the name. [CR 612.7, 612.8, 613.7]
#[test]
fn spy_kit_and_another_name() {
    for (first, life) in [(true, 20), (false, 21)] {
        let s = scene().hand(A, "Witness Protection; Roll Call");
        let mut s = s.battlefield(A, "Memnite; Spy Kit; 3 Island").start(A, PrecombatMain);
        if first {
            s.activate("Spy Kit").target(&["Memnite"]).pay().resolve();
        }
        s.cast_at(A, "Witness Protection", "Memnite").resolve();
        if !first {
            s.activate("Spy Kit").target(&["Legitimate Businessperson"]).pay().resolve();
        }
        s.cast_and_resolve(A, "Roll Call");
        assert_eq!(s.life(A), life);
    }
}
