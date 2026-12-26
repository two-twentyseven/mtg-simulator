//! Preparation cards. CR 723.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::CardType;

const CARDS: &str = r#"[
  (name: "Steal", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Counter(Target(0))])]),
  (name: "Blank", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [LoseAbilities])]),
  (name: "Prepared Hunter", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), HasPrepareSpell, Prepared])], effects: [
      Destroy(Target(0))])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn prepared(s: &Play, name: &str) -> bool {
    let o = s.permanent(name);
    s.game.observe(A).battlefield.iter().find(|v| v.id == o).unwrap().prepared
}

// "This creature enters prepared": there is a copy of the prepare spell in exile that its controller
// may cast, and then it is unprepared.
// [CR 723.2, 723.3, 723.3a, 723.3c, 704.5e]
#[test]
fn adventurous_eater() {
    let s = scene().hand(A, "Adventurous Eater").battlefield(A, "4 Swamp");
    let mut s = s.start(A, PrecombatMain);
    // Not from the hand. [CR 723.3]
    let card = s.find(Zone::Hand, A, "Adventurous Eater");
    let ways = s.options().iter().filter(|c| matches!(c, Choice::CastAs { .. })).count();
    assert_eq!((s.options().contains(&Choice::Cast(card)), ways), (true, 0));
    s.cast(A, "Adventurous Eater").resolve();
    assert!(prepared(&s, "Adventurous Eater"));
    let copy = s.find(Zone::Exile, A, "Have a Bite");
    let c = s.game.chars(copy);
    assert!(c.is(CardType::Sorcery) && c.other.is_none() && c.power.is_none());
    s.choose(Choice::Cast(copy)).target(&["Adventurous Eater"]);
    // Until it has been cast.
    assert!(prepared(&s, "Adventurous Eater"));
    s.pay();
    assert!(!prepared(&s, "Adventurous Eater"));
    s.resolve();
    assert_eq!(
        (s.life(A), s.names(A, Zone::Exile).len(), s.names(A, Zone::Graveyard).len()),
        (21, 0, 0)
    );
    assert_eq!(s.game.chars(s.permanent("Adventurous Eater")).power, Some(4));
}
// Everywhere it is only the creature card. [CR 723.2c, 723.4]
#[test]
fn it_is_one_card() {
    let s = scene().hand(A, "Adventurous Eater").graveyard(A, "Adventurous Eater");
    let s = s.start(A, PrecombatMain);
    for zone in [Zone::Hand, Zone::Graveyard] {
        let c = s.game.chars(s.find(zone, A, "Adventurous Eater"));
        assert!(c.is(CardType::Creature) && !c.is(CardType::Sorcery));
        assert_eq!(c.mana_value(0), 3);
    }
}
// The copy goes when the permanent does, and when it is countered nothing is left.
// [CR 723.3c, 704.5e]
#[test]
fn the_copy_stays_as_long_as_it() {
    let s =
        scene().hand(A, "Adventurous Eater").battlefield(A, "3 Swamp; Mountain").hand(A, "Shock");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Adventurous Eater").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Have a Bite"]);
    s.cast_at(A, "Shock", "Adventurous Eater").resolve();
    assert!(s.names(A, Zone::Exile).is_empty());
}
// Casting it is enough. [CR 723.3c]
#[test]
fn a_countered_prepare_spell() {
    let s = scene().hand(A, "Adventurous Eater; Hush").battlefield(A, "4 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Adventurous Eater").resolve();
    let copy = s.find(Zone::Exile, A, "Have a Bite");
    s.choose(Choice::Cast(copy)).target(&["Adventurous Eater"]).pay();
    s.cast_at(A, "Hush", "Have a Bite").resolve();
    assert!(!prepared(&s, "Adventurous Eater") && s.names(A, Zone::Exile).is_empty());
}
// Whoever controls the permanent may cast it, not who prepared it. [CR 723.3c]
#[test]
fn under_new_control() {
    let s = scene().battlefield(A, "3 Mountain").battlefield(B, "3 Mountain").hand(B, "Steal");
    let s = s.library(A, "9 Forest").library(B, "9 Forest");
    let mut s = s.hand(A, "Blazing Firesinger").start(A, PrecombatMain);
    s.cast(A, "Blazing Firesinger").resolve();
    s.to_turn(B, PrecombatMain).cast_at(B, "Steal", "Blazing Firesinger").resolve();
    let copy = Choice::Cast(s.game.zone(Zone::Exile, B)[0]);
    assert!(s.options().contains(&copy));
    s.priority(A);
    assert!(!s.options().contains(&copy));
}
// Nothing happens if it is prepared already or has no prepare spell. [CR 723.3a, 723.3b]
#[test]
fn becoming_prepared_and_unprepared() {
    let s = scene().hand(A, "2 Biblioplex Tomekeeper").battlefield(A, "8 Swamp; Memnite");
    let s = s.battlefield(A, "Adventurous Eater; Skycoach Waypoint; 3 Plains");
    let mut s = s.start(A, PrecombatMain);
    assert!(!prepared(&s, "Adventurous Eater"));
    s.cast(A, "Biblioplex Tomekeeper").pass().pass();
    s.choose(Choice::Mode(0)).target(&["Adventurous Eater"]).resolve();
    assert!(prepared(&s, "Adventurous Eater"));
    s.activate_nth("Skycoach Waypoint", 0).target(&["Adventurous Eater"]).pay().resolve();
    assert_eq!(s.names(A, Zone::Exile).len(), 1);
    s.cast(A, "Biblioplex Tomekeeper").pass().pass();
    s.choose(Choice::Mode(1)).target(&["Adventurous Eater"]).resolve();
    assert!(!prepared(&s, "Adventurous Eater") && s.names(A, Zone::Exile).is_empty());
}
#[test] // [CR 723.3a]
fn without_a_prepare_spell() {
    let s = scene().battlefield(A, "Memnite; Skycoach Waypoint; 3 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.activate_nth("Skycoach Waypoint", 0).target(&["Memnite"]).pay().resolve();
    assert!(!prepared(&s, "Memnite") && s.names(A, Zone::Exile).is_empty());
}
// It has a prepare spell even without its abilities, and so does a copy of it.
// [CR 723.2a, 723.2b]
#[test]
fn having_a_prepare_spell() {
    let s = scene().hand(A, "Clone; Prepared Hunter").battlefield(A, "Adventurous Eater; 4 Island");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Clone").pay().pass().pass().select(&["Adventurous Eater"]);
    // The copy enters prepared, and the original isn't.
    assert_eq!(s.names(A, Zone::Exile), ["Have a Bite"]);
    s.cast(A, "Prepared Hunter");
    let copy = s.permanent("Adventurous Eater");
    assert!(matches!(&s.decision().kind, Kind::Select { from, .. } if from.len() == 1), "{copy:?}");

    let s = scene().battlefield(A, "Adventurous Eater; Blank; Skycoach Waypoint; 3 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.activate_nth("Skycoach Waypoint", 0).target(&["Adventurous Eater"]).pay().resolve();
    assert!(prepared(&s, "Adventurous Eater"));
}
// It stays prepared while it is phased out, and there is a new copy when it is back. [CR 723.3c]
#[test]
fn phasing_in_prepared() {
    let s =
        scene().hand(A, "Adventurous Eater; Reality Ripple").battlefield(A, "3 Swamp; 2 Island");
    let s = s.library(A, "9 Forest").library(B, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Adventurous Eater").resolve();
    let old = s.find(Zone::Exile, A, "Have a Bite");
    s.cast_at(A, "Reality Ripple", "Adventurous Eater").resolve();
    assert!(s.names(A, Zone::Exile).is_empty());
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    assert!(prepared(&s, "Adventurous Eater"));
    assert_ne!(s.find(Zone::Exile, A, "Have a Bite"), old);
}
// A copy of a prepare spell is one too. [CR 723.3d]
#[test]
fn codie_copies_prepare_spells() {
    let s = scene().hand(A, "Adventurous Eater; Shock");
    let mut s =
        s.battlefield(A, "Codie, Ravenous Codex; 4 Swamp; Mountain").start(A, PrecombatMain);
    s.cast(A, "Adventurous Eater").resolve();
    let copy = s.find(Zone::Exile, A, "Have a Bite");
    s.choose(Choice::Cast(copy)).target(&["Adventurous Eater"]).pay();
    s.pass().pass(); // Codie's ability
    s.expects(A, Reason::NewTargets).target(&["Adventurous Eater"]);
    assert!(s.game.stack().iter().all(|o| s.game.chars(*o).prepare));
    assert_eq!(s.game.stack().len(), 2);
}
