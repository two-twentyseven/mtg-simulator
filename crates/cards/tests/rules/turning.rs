//! What turns double-faced cards over: day and night, craft, and defeating a Siege.
//! CR 310.12, 502.2, 701.27j, 702.145, 702.167, 732.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::{CardType, TimeOfDay::*};

const CARDS: &str = r#"[
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Turn", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Transform(All([Type(Creature)]))])]),
  (name: "Dusk", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [BecomeTime(Night)])]),
  (name: "Dawn", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [BecomeTime(Day)])]),
  (name: "Owl", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1,
   abilities: [Keyword(Nightbound)]),
  (name: "Watcher", types: [Enchantment], abilities: [
    Triggered(when: TimeChanges, body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Reflection", types: [Enchantment], abilities: [
    Replace(would: Enter(what: [Type(Battle)]), does: [CopyOf(of: All([Daylit]))])]),
]"#;
fn scene() -> Scenario {
    let cards = CARDS.replace("Daylit", r#"Named("Bird Admirer"), Not(Token)"#);
    Scenario::new().define(&cards).library(A, "20 Plains").library(B, "20 Plains")
}
fn has(s: &Play, p: PlayerId, name: &str) -> usize {
    s.names(p, Zone::Battlefield).iter().filter(|n| *n == name).count()
}

// ---- Day and night ----

// Neither until something says so. Then it goes by how many spells the player whose turn it was
// has cast. [CR 502.2, 703.4b, 702.145c, 702.145d, 702.145f, 732.1, 732.2, 732.2a, 732.2b, 732.2c]
#[test]
fn day_and_night() {
    let s = scene().battlefield(A, "3 Forest").hand(A, "Bird Admirer; 2 Zap");
    let mut s = s.hand(B, "Zap; Memnite").start(A, Upkeep);
    assert_eq!(s.game.time_of_day(), None);
    s.to(PrecombatMain);
    assert_eq!(s.game.time_of_day(), None);
    s.cast_and_resolve(A, "Bird Admirer");
    assert_eq!(s.game.time_of_day(), Some(Day));
    // One spell was cast in A's turn, and none by B in B's turn.
    s.to_turn(B, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(Day));
    s.to_turn(A, Upkeep);
    assert_eq!((s.game.time_of_day(), has(&s, A, "Wing Shredder")), (Some(Night), 1));
    // Spells of the other player don't count.
    s.to(PrecombatMain).priority(B).cast(B, "Zap").target(&["Wing Shredder"]);
    s.to_turn(B, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(Night));
}

// Two spells in one turn make it day again. [CR 702.145f, 732.1a, 732.2b, 502.2]
#[test]
fn night_becomes_day() {
    let s = scene().battlefield(A, "Bird Admirer; Watcher; Hill Giant; Runeclaw Bear");
    let mut s = s.hand(A, "2 Zap; Dusk").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Dusk");
    assert_eq!(has(&s, A, "Wing Shredder"), 1);
    s.resolve(); // Watcher.
    assert_eq!(s.life(A), 21);
    s.cast_at(A, "Zap", "Hill Giant").resolve().cast_at(A, "Zap", "Runeclaw Bear").resolve();
    assert_eq!(s.game.time_of_day(), Some(Night), "only as the next turn begins");
    s.to_turn(B, Upkeep).resolve();
    assert_eq!((s.game.time_of_day(), has(&s, A, "Bird Admirer")), (Some(Day), 1));
    assert_eq!(s.life(A), 22);
}
// At night it enters with its back face up, and it is turned in no other way.
// [CR 702.145b, 702.145e, 616.1d]
#[test]
fn daybound() {
    let s = scene().battlefield(A, "6 Forest").hand(A, "2 Bird Admirer; 2 Turn; Dawn; Dusk");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Dusk").cast_and_resolve(A, "Bird Admirer");
    let is_turning = |e: &Event| matches!(e, Event::Transform { .. });
    assert_eq!(has(&s, A, "Wing Shredder"), 1);
    assert!(!s.batches().flatten().any(is_turning), "it entered like that");
    s.cast_and_resolve(A, "Turn");
    assert_eq!(has(&s, A, "Wing Shredder"), 1);
    s.cast_and_resolve(A, "Dawn").cast_and_resolve(A, "Turn");
    assert_eq!(has(&s, A, "Bird Admirer"), 1);
}
// Nightbound without any daybound makes it night. [CR 702.145g]
#[test]
fn nightbound() {
    let mut s = scene().hand(A, "Owl").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Owl");
    assert_eq!(s.game.time_of_day(), Some(Night));
    let mut s = scene().hand(A, "Owl").battlefield(A, "Bird Admirer").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Owl");
    assert_eq!(s.game.time_of_day(), Some(Day));
}
// A copy isn't represented by a double-faced card. [CR 702.145b, 702.145c]
#[test]
fn copies_stay_as_they_are() {
    let s = scene().battlefield(A, "4 Island; Bird Admirer").hand(A, "Clone; Dusk");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Clone").pay().pass().pass().select(&["Bird Admirer"]);
    s.cast_and_resolve(A, "Dusk");
    assert_eq!((has(&s, A, "Bird Admirer"), has(&s, A, "Wing Shredder")), (1, 1));
}
// It would enter as a copy of something with daybound, and so transformed; but its back face is a
// sorcery. [CR 701.27j, 701.28h, 701.27j#1, 616.1d]
#[test]
fn the_back_is_a_sorcery() {
    let s = scene().battlefield(A, "4 Island; 2 Plains; 2 Mountain; Bird Admirer; Reflection");
    let mut s = s.hand(A, "Invasion of Kylem; Dusk; Clone").start(A, PrecombatMain);
    // The Clone, which isn't turned, is what is copied.
    s.cast(A, "Clone").pay().pass().pass().select(&["Bird Admirer"]);
    s.cast_and_resolve(A, "Dusk").cast_and_resolve(A, "Invasion of Kylem");
    assert!(s.names(A, Zone::Graveyard).contains(&"Invasion of Kylem".to_string()));
    assert_eq!((has(&s, A, "Bird Admirer"), has(&s, A, "Wing Shredder")), (1, 1));
}
#[test] // [CR 732.1, 732.1a]
fn the_celestus() {
    let s = scene().battlefield(A, "6 Plains").hand(A, "The Celestus; Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "The Celestus");
    assert_eq!((s.game.time_of_day(), s.stack().len()), (Some(Day), 0));
    s.activate("The Celestus").pay().resolve();
    assert_eq!(s.game.time_of_day(), Some(Night));
    s.pass().pass().answer(Answer::YesNo(false));
    assert_eq!(s.life(A), 21);
}

// ---- Craft ----

// With a creature from the battlefield or a creature card from the graveyard, but as a sorcery.
// [CR 702.167a, 702.167b]
#[test]
fn craft() {
    let s = scene().battlefield(A, "5 Swamp; Tithing Blade; Memnite").graveyard(A, "Hill Giant");
    let s = s.battlefield(B, "Runeclaw Bear").graveyard(B, "Runeclaw Bear");
    let mut s = s.start(A, Upkeep);
    assert!(!s.can_activate("Tithing Blade"));
    s.to(PrecombatMain).activate("Tithing Blade").pay();
    let mut from = s.candidates();
    from.sort();
    assert_eq!(from, ["Hill Giant", "Memnite"]);
    s.select(&["Hill Giant"]).resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
    assert_eq!((has(&s, A, "Consuming Sepulcher"), has(&s, A, "Tithing Blade")), (1, 0));
    s.to_turn(A, Upkeep).resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 19));
}

// ---- Sieges ----

// When its last defense counter is gone, it is exiled and can be cast transformed.
// [CR 310.12b]
#[test]
fn defeating_a_siege() {
    let s = scene().battlefield(A, "Fusion Elemental; Invasion of Kylem");
    let mut s = s.start(A, PrecombatMain);
    s.to(DeclareAttackers).attack_at(&[("Fusion Elemental", "Invasion of Kylem")]);
    s.to(CombatDamage);
    assert_eq!(has(&s, A, "Invasion of Kylem"), 1, "its ability is on the stack");
    s.pass().pass().select(&["Invasion of Kylem"]).resolve();
    assert_eq!(has(&s, A, "Warrior Token"), 2);
    assert_eq!(s.names(A, Zone::Graveyard), ["Invasion of Kylem"]);
}
#[test] // [CR 310.12b]
fn a_siege_becomes_a_creature() {
    let s = scene().battlefield(A, "Fusion Elemental; Invasion of Zendikar");
    let mut s = s.start(A, PrecombatMain);
    s.to(DeclareAttackers).attack_at(&[("Fusion Elemental", "Invasion of Zendikar")]);
    s.to(CombatDamage).pass().pass().select(&["Invasion of Zendikar"]).resolve();
    let c = s.game.chars(s.permanent("Awakened Skyclave"));
    assert!(c.is(CardType::Land) && c.is(CardType::Creature) && !c.is(CardType::Battle));
    // Or not: then it stays in exile.
    let s = scene().battlefield(A, "Fusion Elemental; Invasion of Zendikar");
    let mut s = s.start(A, PrecombatMain);
    s.to(DeclareAttackers).attack_at(&[("Fusion Elemental", "Invasion of Zendikar")]);
    s.to(CombatDamage).pass().pass().select(&[]);
    assert_eq!(s.names(A, Zone::Exile), ["Invasion of Zendikar"]);
}
