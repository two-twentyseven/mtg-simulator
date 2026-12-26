//! The world rule. CR 205.4f, 704.5k.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Worldmaker", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [Lasting(what: Target(0), does: [Supertypes(add: [World])], until: EndOfTurn)])]),
  (name: "Return Both", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Graveyard), Type(Enchantment)]), to: Battlefield)])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}

// The older one goes, whoever controls it. [CR 704.5k, 205.4f]
#[test]
fn the_newest_world_stays() {
    let s = scene().battlefield(B, "Living Plane").battlefield(A, "Forest");
    let mut s = s.hand(A, "Concordant Crossroads").start(A, PrecombatMain);
    s.cast(A, "Concordant Crossroads").pay().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Living Plane"]);
    assert!(s.names(A, Zone::Battlefield).contains(&"Concordant Crossroads".to_string()));
}
// Neither stays if they arrived together. [CR 704.5k]
#[test]
fn a_tie_between_worlds() {
    let s = scene().graveyard(A, "Living Plane; Concordant Crossroads").hand(A, "Return Both");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Return Both").pass().pass();
    while s.decision().reason != Reason::Priority {
        let Kind::Select { from, .. } = s.decision().kind.clone() else {
            s.answer(Answer::Choose(0));
            continue;
        };
        s.answer(Answer::Select(from));
    }
    assert!(s.names(A, Zone::Battlefield).is_empty());
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
}
// It is the supertype whose age counts, not the permanent's. [CR 704.5k]
#[test]
fn becoming_a_world_permanent() {
    let s = scene().battlefield(A, "Memnite; Concordant Crossroads").hand(A, "Worldmaker");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Worldmaker", "Memnite").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Memnite"]);
}
