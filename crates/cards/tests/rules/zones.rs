//! Zones, and what moving between them does. CR 4.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Bounce", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Bury", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "Tuck", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Library)])]),
  (name: "Bottom Third", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [Move(what: Target(0), to: Library, nth: 3)])]),
  (name: "Borrow", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Move(what: Top(), to: Exile, slot: "it"),
      Rules(rules: [MayPlay(what: Slot("it"))], until: Forever)])]),
  (name: "Exile Again", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Move(what: All([In(Exile)]), to: Exile)])]),
  (name: "Flicker", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      PutCounters(kind: "+1/+1", on: Target(0)), Move(what: Target(0), to: Exile, slot: "it"),
      Move(what: Slot("it"), to: Battlefield)])]),
  (name: "Wrath", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Destroy(All([Type(Creature)]))])]),
  (name: "Exile One", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Exile)])]),
  (name: "Exile Spell", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Move(what: Target(0), to: Exile)])]),
  (name: "Nope", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))])]),
  (name: "Thopter", mana_cost: "{0}", types: [Artifact, Creature], power: 0, toughness: 2),
  (name: "Halo", types: [Enchantment], subtypes: ["Aura"], abilities: [Enchant([Type(Creature)])]),
  (name: "Dread", mana_cost: "{0}", types: [Enchantment], abilities: [
    Static(what: [Type(Creature), Color(White)], does: [Boost(power: N(-1), toughness: N(-1))])]),
  (name: "Altar", types: [Artifact], abilities: [
    Activated(cost: [Sacrifice(what: [Type(Creature)])],
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}

// It's A's creature and A's effect, but B's card. [CR 400.3]
#[test]
fn cards_go_to_their_owner() {
    let to = |spell: &str| {
        let s = scene().battlefield(A, "Memnite");
        // B's creature, taken by A.
        let s = s.battlefield(B, "Thopter; Runeclaw Bear");
        let s = s.battlefield(A, "Control Magic (on Runeclaw Bear)").hand(A, spell);
        let mut s = s.start(A, PrecombatMain);
        let bear = s.permanent("Runeclaw Bear");
        assert_eq!(s.game.object(bear).unwrap().controller, Some(A));
        s.cast_at(A, spell, "Runeclaw Bear").resolve();
        s
    };
    let bear = |s: &Play, p, zone| s.names(p, zone).contains(&"Runeclaw Bear".to_string());
    for (spell, zone) in
        [("Bounce", Zone::Hand), ("Bury", Zone::Graveyard), ("Tuck", Zone::Library)]
    {
        let s = to(spell);
        assert!(bear(&s, B, zone) && !bear(&s, A, zone), "{spell}");
    }
}

// Third from the top, or on the bottom of a library with fewer than three cards. [CR 401.7]
#[test]
fn nth_from_the_top() {
    let library = |list: &str| {
        let s = Scenario::new().define(CARDS).library(A, "Forest").library(B, list);
        let mut s = s.battlefield(B, "Memnite").hand(A, "Bottom Third").start(A, PrecombatMain);
        s.cast_at(A, "Bottom Third", "Memnite").resolve();
        // The top card first.
        let ids = s.game.player(B).library.iter().rev();
        ids.map(|o| s.name(*o)).collect::<Vec<_>>()
    };
    assert_eq!(library("3 Forest"), ["Forest", "Forest", "Memnite", "Forest"]);
    assert_eq!(library("2 Forest"), ["Forest", "Forest", "Memnite"]);
    assert_eq!(library("Forest"), ["Forest", "Memnite"]);
    assert_eq!(library(""), ["Memnite"]);
}
// [CR 401.7]
#[test]
fn oust() {
    let s = scene().battlefield(A, "Plains").battlefield(B, "Memnite").hand(A, "Oust");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Oust", "Memnite").pay().resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 23));
    s.to_turn(B, Draw);
    assert_eq!(s.names(B, Zone::Hand), ["Forest"]);
    s.to_turn(A, Draw).to_turn(B, Draw);
    assert_eq!(s.names(B, Zone::Hand), ["Forest", "Memnite"]);
}

// It stays there, but the effect that said it could be played has lost it. [CR 400.8, 406.7]
#[test]
fn exiling_an_exiled_card() {
    let s = Scenario::new().define(CARDS).library(A, "2 Memnite").hand(A, "Borrow; Exile Again");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Borrow").resolve();
    let before = s.find(Zone::Exile, A, "Memnite");
    assert!(s.offers("Memnite"));
    s.cast(A, "Exile Again").resolve();
    assert_ne!(s.find(Zone::Exile, A, "Memnite"), before);
    assert_eq!(s.names(A, Zone::Exile), ["Memnite"]);
    assert!(!s.offers("Memnite"));
}

// Even if it's back at once. [CR 403.4, 403.3]
#[test]
fn a_new_object() {
    let s = scene().battlefield(A, "Runeclaw Bear; Halo (on Runeclaw Bear)");
    let mut s = s.hand(A, "Flicker").start(A, PrecombatMain);
    let before = s.permanent("Runeclaw Bear");
    s.cast_at(A, "Flicker", "Runeclaw Bear").resolve();
    let after = s.permanent("Runeclaw Bear");
    assert_ne!(before, after);
    // Without the counter or the Aura.
    assert_eq!(s.game.chars(after).power, Some(2));
    assert_eq!(s.names(A, Zone::Graveyard), ["Flicker", "Halo"]);
}

// "All creatures" and "target creature" are those on the battlefield. [CR 403.2]
#[test]
fn only_the_battlefield() {
    let s = scene().battlefield(A, "Memnite").hand(A, "Wrath; Memnite; Flicker");
    let mut s = s.graveyard(B, "Runeclaw Bear").start(A, PrecombatMain);
    s.begin_cast(A, "Flicker");
    assert_eq!(s.candidates(), ["Memnite"]);
    s.target(&["Memnite"]).pay().resolve();
    s.cast(A, "Wrath").resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Runeclaw Bear"]);
    assert!(s.names(A, Zone::Battlefield).is_empty());
}

// What was countered, sacrificed, destroyed, discarded, or has resolved, on top each time.
// [CR 404.1, 400.5]
#[test]
fn the_graveyard() {
    let s = scene().battlefield(A, "Altar; Memnite; Runeclaw Bear").battlefield(B, "3 Swamp");
    let s = s.hand(A, "Thopter; Bury; Shock").hand(B, "Nope; Mind Rot");
    let mut s = s.start(A, PrecombatMain);
    assert!(s.names(A, Zone::Graveyard).is_empty());
    s.cast(A, "Thopter").cast_at(B, "Nope", "Thopter").resolve();
    s.activate("Altar").select(&["Memnite"]).resolve();
    s.cast_at(A, "Bury", "Runeclaw Bear").resolve();
    let mut expected = vec!["Thopter", "Memnite", "Runeclaw Bear", "Bury"];
    assert_eq!(s.names(A, Zone::Graveyard), expected);
    s.to_turn(B, PrecombatMain).cast_at(B, "Mind Rot", "A").pay().resolve();
    expected.push("Shock");
    assert_eq!(s.names(A, Zone::Graveyard), expected);
    assert_eq!(s.names(B, Zone::Graveyard), ["Nope", "Mind Rot"]);
}

// From wherever it is. [CR 406.1, 406.2]
#[test]
fn exiling() {
    let s = scene().graveyard(B, "Shock").battlefield(B, "Runeclaw Bear; Plains");
    let s = s.hand(A, "Exile One; Swords to Plowshares; Memnite").battlefield(A, "Plains");
    let mut s = s.hand(B, "Exile Spell").start(A, PrecombatMain);
    s.cast_at(A, "Exile One", "Shock").resolve();
    s.cast_at(A, "Swords to Plowshares", "Runeclaw Bear").pay().resolve();
    s.cast(A, "Memnite").cast_at(B, "Exile Spell", "Memnite").resolve();
    assert_eq!(s.names(B, Zone::Exile), ["Shock", "Runeclaw Bear"]);
    assert_eq!(s.names(A, Zone::Exile), ["Memnite"]);
    assert!(s.stack().is_empty());
}

// An ability on the stack has a controller and text, and nothing else. [CR 405.4, 113.7a]
#[test]
fn what_is_on_the_stack() {
    let s = scene().battlefield(A, "Prodigal Pyromancer").hand(A, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Memnite");
    let spell = *s.game.stack().last().unwrap();
    let c = s.game.chars(spell);
    assert_eq!((&*c.name, c.power, c.toughness), ("Memnite", Some(1), Some(1)));
    s.resolve().activate("Prodigal Pyromancer").target(&["B"]);
    let ability = *s.game.stack().last().unwrap();
    let c = s.game.chars(ability);
    assert_eq!((&*c.name, c.power, c.colors.iter().count()), ("", None, 0));
    assert!(c.types.is_empty() && c.subtypes.is_empty() && c.mana_cost.is_none());
    assert_eq!(s.game.object(ability).unwrap().controller, Some(A));
}

// Drawing for the turn, playing a land, what a static ability does, and dying of it: nobody can
// respond, as nothing is on the stack. [CR 405.6, 405.6b, 405.6d, 405.6e, 405.6f]
#[test]
fn what_does_not_use_the_stack() {
    let s = scene().hand(B, "Dread; Plains").battlefield(B, "2 Swamp");
    let mut s = s.battlefield(A, "Savannah Lions").start(A, End);
    s.to_turn(B, Draw);
    assert_eq!((s.names(B, Zone::Hand).len(), s.stack().len()), (3, 0));
    s.to(PrecombatMain).play_land(B, "Plains");
    assert_eq!((s.names(B, Zone::Battlefield).len(), s.stack().len()), (3, 0));
    s.cast(B, "Dread").resolve();
    // White creatures get -1/-1, so a 2/1 is gone before anybody has priority.
    assert_eq!(s.names(A, Zone::Graveyard), ["Savannah Lions"]);
    assert!(s.stack().is_empty());
}
