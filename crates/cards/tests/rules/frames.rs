//! Cards with striated text boxes, and Cases: Sagas, Classes, levelers, station cards.
//! CR 702.87, 702.155, 702.169, 702.184, 711, 715, 717, 720, 722.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, Designation},
};

const CARDS: &str = r#"[
  (name: "Lore", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [PutCounters(kind: "lore", on: Target(0))])]),
  (name: "Lores", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [PutCounters(kind: "lore", on: Target(0), count: N(2))])]),
  (name: "Mimic", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Clues", types: [Enchantment], subtypes: ["Case"], abilities: [
    Triggered(when: Step(step: End, whose: You), only_if: Not(Is(This, [Designated(Solved)])),
      body: (effects: [Lasting(what: This, does: [Become(Solved)], until: Forever)])),
    Named(word: Solved, ability: Activated(cost: [], body: (effects: [GainLife(who: You, amount: N(1))]))),
    Named(word: Solved, ability: Keyword(Indestructible))]),
  (name: "Twice", types: [Enchantment], mana_cost: "{0}", subtypes: ["Saga"], abilities: [
    Keyword(ReadAhead), Keyword(ReadAhead),
    Named(word: Chapter, n: N(3), ability: Spell(effects: [Draw(who: You)]))]),
  (name: "Hollow", types: [Enchantment], subtypes: ["Saga"]),
  (name: "Blank", types: [Enchantment], abilities: [
    Static(what: [Subtype("Saga")], does: [LoseAbilities])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn counters(s: &Play, name: &str, kind: &str) -> u32 {
    let o = s.game.object(s.permanent(name)).unwrap();
    o.counters.get(&CounterKind::new(kind)).copied().unwrap_or(0)
}
fn size(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn knights(s: &Play) -> usize {
    s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Knight Token").count()
}

// ---- Sagas ----

// A lore counter as it enters and one in each precombat main phase; then it is sacrificed, but
// not before its last chapter has left the stack.
// [CR 107.15, 107.15a, 107.15b, 505.4, 703.4f, 704.5s]
// [CR 715.2, 715.2a, 715.2b, 715.2c, 715.2d, 715.2e, 715.3, 715.3a, 715.3c, 715.4]
#[test]
fn a_saga() {
    let s = scene().battlefield(A, "3 Plains").hand(A, "History of Benalia");
    let mut s = s.library(A, "9 Plains").library(B, "9 Forest").start(A, PrecombatMain);
    s.cast_and_resolve(A, "History of Benalia");
    assert_eq!((counters(&s, "History of Benalia", "lore"), s.stack().len()), (1, 1));
    s.resolve();
    assert_eq!(knights(&s), 1);
    s.to_turn(B, PrecombatMain);
    assert_eq!(counters(&s, "History of Benalia", "lore"), 1);
    s.to_turn(A, PrecombatMain).resolve();
    assert_eq!((counters(&s, "History of Benalia", "lore"), knights(&s)), (2, 2));
    s.to_turn(A, PrecombatMain);
    assert_eq!((counters(&s, "History of Benalia", "lore"), s.stack().len()), (3, 1));
    s.resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["History of Benalia"]);
    assert_eq!(size(&s, "Knight Token"), (4, 3));
}
// Chapters that several counters pass at once all trigger. [CR 715.2b]
#[test]
fn several_lore_counters() {
    let s = scene().battlefield(A, "History of Benalia").hand(A, "Lores");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Lores", "History of Benalia").pass().pass();
    s.expects(A, Reason::TriggerOrder);
}
// One without chapters gets no counters in later turns and isn't sacrificed. Its last chapter is
// number 0. [CR 715.2d, 715.3c, 715.4]
#[test]
fn a_saga_without_chapters() {
    let s = scene().battlefield(A, "History of Benalia; Hollow; Blank").hand(A, "Lore");
    let s = s.library(A, "9 Plains").library(B, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Lore", "Hollow").resolve();
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    assert_eq!(counters(&s, "History of Benalia", "lore"), 0);
    assert_eq!(counters(&s, "Hollow", "lore"), 1);
}
// It enters with as many counters as they choose, and only that chapter triggers in that turn.
// [CR 702.155a, 702.155b, 715.3b]
#[test]
fn read_ahead() {
    let s = scene().battlefield(A, "3 Plains").hand(A, "Love Song of Night and Day");
    let mut s = s.library(A, "9 Plains").library(B, "9 Forest").start(A, PrecombatMain);
    s.cast(A, "Love Song of Night and Day").pass().pass();
    s.expects(A, Reason::Amount);
    assert_eq!(s.decision().kind, Kind::Number { min: 1, max: 3 });
    s.answer(Answer::Number(2));
    assert_eq!((counters(&s, "Love Song of Night and Day", "lore"), s.stack().len()), (2, 1));
    s.resolve();
    s.permanent("Bird Token");
    s.to_turn(A, PrecombatMain);
    assert_eq!(counters(&s, "Love Song of Night and Day", "lore"), 3);
}

// ---- Classes ----

// Each level once, in order, as a sorcery.
// [CR 107.16, 107.16a, 717.2, 717.2a, 717.2b, 717.2c, 717.2d, 717.3]
#[test]
fn a_class() {
    let s = scene().battlefield(A, "Wizard Class; Memnite; 8 Island").library(A, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    let class = s.permanent("Wizard Class");
    let ways = |s: &Play| {
        let is = |c: &&Choice| matches!(c, Choice::Activate { obj, .. } if *obj == class);
        s.options().iter().filter(is).count()
    };
    assert_eq!(ways(&s), 1);
    s.activate("Wizard Class").pay().resolve();
    assert_eq!((s.game.object(class).unwrap().level, s.stack().len()), (2, 1));
    s.resolve();
    assert_eq!((s.names(A, Zone::Hand).len(), ways(&s)), (2, 1));
    s.activate("Wizard Class").pay();
    assert_eq!(ways(&s), 0);
    s.resolve();
    assert_eq!((s.game.object(class).unwrap().level, ways(&s)), (3, 0));
}
// Not something that is copied. [CR 717.2b]
#[test]
fn the_level_is_not_copied() {
    let s =
        scene().battlefield(A, "Wizard Class; 3 Island").hand(A, "Mimic").library(A, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Wizard Class").pay().resolve().resolve();
    s.cast_at(A, "Mimic", "Wizard Class").resolve();
    let token = *s.game.battlefield().last().unwrap();
    assert_eq!((s.name(token), s.game.object(token).unwrap().level), ("Wizard Class".into(), 0));
}

// ---- Levelers ----

// [CR 107.8, 107.8a, 107.8b, 702.87a, 711.2, 711.2a, 711.2b, 711.4, 711.5, 711.6]
#[test]
fn a_leveler() {
    let s = scene().battlefield(A, "Student of Warfare; 9 Plains").start(A, PrecombatMain);
    let mut s = s;
    let has = |s: &Play, k| s.game.chars(s.permanent("Student of Warfare")).has(k);
    let mut seen = vec![];
    for _ in 0..8 {
        let keyword = (has(&s, Keyword::FirstStrike), has(&s, Keyword::DoubleStrike));
        seen.push((size(&s, "Student of Warfare").0, keyword));
        s.activate("Student of Warfare").pay();
        assert!(!s.can_activate("Student of Warfare")); // Only as a sorcery.
        s.resolve();
    }
    let (one, three) = ((1, (false, false)), (3, (true, false)));
    assert_eq!(seen, [one, one, three, three, three, three, three, (4, (false, true))]);
}

// ---- Cases ----

// Solved at the beginning of the end step if the condition is met, and for good. Only then does
// the last ability work. [CR 702.169a, 702.169c, 720.3, 720.3a, 720.3b, 720.3c]
#[test]
fn a_case() {
    let s = scene().battlefield(A, "Case of the Crimson Pulse").hand(A, "Forest");
    let mut s = s.library(A, "9 Plains").library(B, "9 Forest").start(A, PrecombatMain);
    s.to(End);
    assert!(s.stack().is_empty());
    s.to_turn(A, Upkeep);
    assert!(s.stack().is_empty());
    s.to(PrecombatMain).play_land(A, "Forest");
}
#[test] // [CR 720.3a, 702.169c]
fn a_solved_case() {
    let s = scene().battlefield(A, "Case of the Crimson Pulse");
    let mut s = s.library(A, "9 Plains").library(B, "9 Forest").start(A, PrecombatMain);
    s.to(End).resolve();
    let c = s.game.chars(s.permanent("Case of the Crimson Pulse"));
    assert!(c.designations.contains(Designation::Solved));
    s.to_turn(A, Upkeep).resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
}

// ---- Station ----

// [CR 702.184a, 722.2, 722.2a, 722.2b, 722.2c, 722.4]
#[test]
fn a_station_card() {
    let s =
        scene().battlefield(A, "Debris Field Crusher; Fusion Elemental; Hill Giant; 2 Mountain");
    let mut s = s.start(A, PrecombatMain);
    let id = s.permanent("Debris Field Crusher");
    s.activate("Debris Field Crusher");
    s.select(&["Hill Giant"]);
    assert!(!s.can_activate("Debris Field Crusher")); // Only as a sorcery.
    s.resolve();
    assert_eq!(counters(&s, "Debris Field Crusher", "charge"), 3);
    let c = s.game.chars(id);
    assert!(!c.is(CardType::Creature) && c.power.is_none());
    s.activate("Debris Field Crusher").resolve(); // Only one is left to tap.
    assert_eq!(counters(&s, "Debris Field Crusher", "charge"), 11);
    let c = s.game.chars(id);
    assert!(c.is(CardType::Creature) && c.is(CardType::Artifact) && c.has(Keyword::Flying));
    s.activate_nth("Debris Field Crusher", 0).pay().resolve();
    assert_eq!(size(&s, "Debris Field Crusher"), (3, 5));
}
// Of an activated and of a static ability. Twice read ahead is the same.
// [CR 702.169b, 702.169d, 702.155c, 720.3c]
#[test]
fn other_solved_abilities() {
    let s = scene().battlefield(A, "Clues").library(A, "9 Plains").library(B, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    assert!(!s.can_activate("Clues"));
    assert_eq!(s.game.chars(s.permanent("Clues")).supertypes.iter().count(), 0);
    s.to(End).resolve();
    assert!(s.can_activate("Clues"));
    assert!(s.game.chars(s.permanent("Clues")).has(Keyword::Indestructible));
}
#[test] // [CR 702.155c]
fn read_ahead_twice() {
    let s = scene().hand(A, "Twice").library(A, "9 Plains").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Twice").pass().pass().answer(Answer::Number(2));
    assert_eq!(counters(&s, "Twice", "lore"), 2);
}
