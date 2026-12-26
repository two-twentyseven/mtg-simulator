//! Meld cards. CR 701.42, 713.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Steal", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Zap Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Send Up", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Move(what: Target(0), to: Library)])]),
  (name: "Send Down", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Move(what: Target(0), to: Library, bottom: true)])]),
  (name: "Blink", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Move(what: Target(0), to: Exile, slot: "it"),
      Move(what: Slot("it"), to: Battlefield, under: Owner)])]),
  (name: "Cover", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [TurnFaceDown(Target(0))])]),
  (name: "Turn", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Transform(Target(0))])]),
  (name: "Twin", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Create(token: CopyOf(of: Target(0)))])]),
  (name: "Force", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: []), (what: [])], effects: [
      Meld(what: Each([Target(0), Target(1)]))])]),
  (name: "Untwist", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Transformed]))])]),
  (name: "Weigh", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      GainLife(who: You, amount: ManaValue(Target(0)))])]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Void", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Type(Creature)], to: Graveyard), does: [To(zone: Exile)])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
/// Resolve the ability on top of the stack, which melds something with this, and then what that does
/// as it enters.
#[track_caller]
fn meld(s: &mut Play, with: &str) {
    s.pass().pass().expects(A, Reason::ChooseObjects).select(&[with]);
    while !s.stack().is_empty() {
        s.resolve();
    }
}
/// Chittering Host on the battlefield, in its first combat.
fn host(hand: &str, others: &str) -> Play {
    let s = scene().hand(A, hand).library(A, "3 Forest").library(B, "3 Forest");
    let s = s.battlefield(A, &format!("Graf Rats; Midnight Scavengers; {others}"));
    let mut s = s.start(A, PrecombatMain);
    meld(s.to(BeginCombat), "Midnight Scavengers");
    s
}
fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

// They leave as two cards and come back as one permanent, with only the characteristics of the
// combined face, except for its mana value.
// [CR 701.42a, 713.1a, 713.2a, 713.5, 713.5c, 713.6, 202.3c]
#[test]
fn chittering_host() {
    let mut s = host("Weigh", "Memnite");
    assert_eq!(sorted(s.names(A, Zone::Battlefield)), ["Chittering Host", "Memnite"]);
    assert!(s.names(A, Zone::Exile).is_empty());
    let it = s.permanent("Chittering Host");
    let c = s.game.chars(it);
    assert_eq!((c.power, c.toughness), (Some(5), Some(6)));
    assert!(c.colors.is_empty() && c.mana_cost.is_none());
    // What it does as it enters.
    assert_eq!(s.game.chars(s.permanent("Memnite")).power, Some(2));
    s.game.check_invariants().unwrap();
    s.cast_at(A, "Weigh", "Chittering Host").resolve();
    assert_eq!(s.life(A), 20 + 7);
    // It has haste.
    s.attack(&["Chittering Host"]);
}

// What it consists of is still known turns later. [CR 713.5c, 202.3c]
#[test]
fn a_turn_later() {
    let mut s = host("Zap Away", "");
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    let it = s.permanent("Chittering Host");
    assert_eq!(s.game.mana_value(it), 7);
    let seen = s.game.observe(B);
    let seen = seen.battlefield.iter().find(|o| o.id == it).unwrap();
    assert_eq!(
        seen.parts.iter().map(|n| &**n).collect::<Vec<_>>(),
        ["Graf Rats", "Midnight Scavengers"]
    );
    s.cast_at(A, "Zap Away", "Chittering Host").pass().pass();
    s.expects(A, Reason::GraveyardOrder).select(&["Midnight Scavengers", "Graf Rats"]);
    assert_eq!(s.names(A, Zone::Graveyard)[..2], ["Midnight Scavengers", "Graf Rats"]);
}

// By themselves, they are only what is on the front. [CR 713.1b, 713.5a, 713.5b]
#[test]
fn the_cards_by_themselves() {
    let s = scene().battlefield(A, "Graf Rats").hand(A, "Graf Rats").start(A, PrecombatMain);
    for o in [s.permanent("Graf Rats"), s.game.zone(Zone::Hand, A)[0]] {
        let c = s.game.chars(o);
        assert_eq!((&*c.name, c.power, c.toughness), ("Graf Rats", Some(2), Some(1)));
    }
}

// "One permanent leaves the battlefield and two cards are put into the appropriate zone", in the
// order that their owner likes. [CR 713.8, 713.8a, 713.8e]
#[test]
fn dying() {
    for order in [["Graf Rats", "Midnight Scavengers"], ["Midnight Scavengers", "Graf Rats"]] {
        let mut s = host("Zap Away", "Mourner");
        s.cast_at(A, "Zap Away", "Chittering Host").pass().pass();
        s.expects(A, Reason::GraveyardOrder).select(&order).resolve();
        assert_eq!(s.names(A, Zone::Graveyard)[..2], order);
        assert_eq!(s.life(A), 21);
        s.game.check_invariants().unwrap();
    }
}
// Something else can lie between them. [CR 404.3, 713.8a]
#[test]
fn cards_between_them() {
    let mut s = host("Day of Judgment", "Memnite; 4 Plains");
    s.to(PostcombatMain).cast(A, "Day of Judgment").pass().pass();
    let order = ["Midnight Scavengers", "Memnite", "Graf Rats"];
    s.expects(A, Reason::GraveyardOrder).select(&order).priority(A);
    assert_eq!(s.names(A, Zone::Graveyard)[..3], order);
}
// Only the owner knows the order. [CR 713.8a]
#[test]
fn into_the_library() {
    for (spell, order) in [
        ("Send Up", ["Graf Rats", "Midnight Scavengers"]),
        ("Send Up", ["Midnight Scavengers", "Graf Rats"]),
        ("Send Down", ["Graf Rats", "Midnight Scavengers"]),
        ("Send Down", ["Midnight Scavengers", "Graf Rats"]),
    ] {
        let mut s = host(spell, "");
        s.cast_at(A, spell, "Chittering Host").pass().pass();
        s.expects(A, Reason::PartsOrder).select(&order).priority(A);
        let library = s.names(A, Zone::Library);
        let at = if spell == "Send Up" { library.len() - 2 } else { 0 };
        assert_eq!(library[at..at + 2], order, "{spell}");
        let top =
            |seed| s.game.sample(B, seed).printed(s.game.zone(Zone::Library, A)[at]).name.clone();
        assert!((0..40).any(|i| top(i) != top(0)));
    }
}
// What happens to it happens to both cards. [CR 713.8b, 713.8c]
#[test]
fn coming_back_apart() {
    let mut s = host("Blink", "");
    s.cast_at(A, "Blink", "Chittering Host").pass().pass();
    s.expects(A, Reason::PartsOrder).select(&["Graf Rats", "Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.resolve();
    }
    assert_eq!(sorted(s.names(A, Zone::Battlefield)), ["Graf Rats", "Midnight Scavengers"]);
    let s = scene().hand(A, "Send Up").hand(B, "Banisher Priest").library(B, "3 Forest");
    let s = s.battlefield(A, "Graf Rats; Midnight Scavengers").library(A, "3 Forest");
    let mut s = s.battlefield(B, "3 Plains").start(A, PrecombatMain);
    meld(s.to(BeginCombat), "Midnight Scavengers");
    s.to_turn(B, PrecombatMain);
    s.cast(B, "Banisher Priest").resolve();
    s.target(&["Chittering Host"]).pass().pass();
    // Whoever exiles it. [CR 713.8b]
    s.expects(B, Reason::PartsOrder).select(&["Midnight Scavengers", "Graf Rats"]);
    assert_eq!(sorted(s.names(A, Zone::Exile)), ["Graf Rats", "Midnight Scavengers"]);
    s.pass().cast_at(A, "Send Up", "Banisher Priest").resolve();
    assert_eq!(sorted(s.names(A, Zone::Battlefield)), ["Graf Rats", "Midnight Scavengers"]);
}
// A replacement effect applies to both cards. [CR 713.8d]
#[test]
fn replaced_for_both() {
    let mut s = host("Zap Away", "Void");
    s.cast_at(A, "Zap Away", "Chittering Host").pass().pass();
    s.expects(A, Reason::PartsOrder).select(&["Graf Rats", "Midnight Scavengers"]);
    assert_eq!(sorted(s.names(A, Zone::Exile)), ["Graf Rats", "Midnight Scavengers"]);
}

// Tokens and cards that aren't a pair stay where they are. [CR 701.42b, 701.42c]
#[test]
fn what_cannot_be_melded() {
    let s = scene().hand(A, "Twin").battlefield(A, "Graf Rats").library(A, "3 Forest");
    let s = s.battlefield(B, "Midnight Scavengers").library(B, "3 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Twin", "Midnight Scavengers").resolve();
    meld(s.to(BeginCombat), "Midnight Scavengers");
    assert_eq!(s.names(A, Zone::Exile), ["Graf Rats"]);
    assert!(s.names(A, Zone::Battlefield).is_empty());
    for (a, b, both) in [
        ("Graf Rats", "Hanweir Garrison", false),
        ("Graf Rats", "Memnite", false),
        ("Midnight Scavengers", "Hanweir Battlements", false),
        ("Hanweir Garrison", "Hanweir Battlements", true),
    ] {
        let s = scene().hand(A, "Force").battlefield(A, &format!("{a}; {b}"));
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Force").target(&[a]).target(&[b]).pay().resolve();
        assert_eq!(s.names(A, Zone::Battlefield).len(), if both { 1 } else { 2 }, "{a}, {b}");
    }
}
// "If you both own and control" them. [CR 713.1a, 603.4]
#[test]
fn someone_elses_card() {
    let s = scene().hand(A, "Steal").battlefield(A, "Graf Rats").library(A, "3 Forest");
    let mut s = s.battlefield(B, "Midnight Scavengers").start(A, PrecombatMain);
    s.cast_at(A, "Steal", "Midnight Scavengers").resolve().to(BeginCombat);
    assert!(s.stack().is_empty());
}

// They have no other face to turn to, and can't be turned face down. [CR 713.1c, 713.7]
#[test]
fn neither_transformed_nor_face_down() {
    for spell in ["Cover", "Turn"] {
        let mut s = host(spell, "");
        s.cast_at(A, spell, "Chittering Host").resolve();
        assert_eq!(&*s.game.chars(s.permanent("Chittering Host")).name, "Chittering Host");
        let s = scene().hand(A, spell).battlefield(A, "Graf Rats");
        let mut s = s.start(A, PrecombatMain);
        s.cast_at(A, spell, "Graf Rats").resolve();
        assert_eq!(&*s.game.chars(s.permanent("Graf Rats")).name, "Graf Rats");
    }
}

// Its cards have their backs up, but it isn't a "transformed permanent". [CR 701.27h]
#[test]
fn not_transformed() {
    let mut s = host("Untwist", "");
    s.cast(A, "Untwist").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Chittering Host"]);
}

// The mana value of a copy is 0, and it is a single object. [CR 202.3c, 713.5c]
#[test]
fn copying_it() {
    let mut s = host("Twin; Weigh; Zap Away", "");
    s.to(PostcombatMain).cast_at(A, "Twin", "Chittering Host").resolve().resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Chittering Host", "Chittering Host"]);
    s.cast_at(A, "Weigh", "Chittering Host#2").resolve();
    assert_eq!(s.life(A), 20);
    s.cast_at(A, "Zap Away", "Chittering Host#2").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Chittering Host"]);
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
}

// The name of the combined face can be chosen. [CR 201.4e, 713.9]
#[test]
fn naming_it() {
    let s = scene().hand(A, "Pithing Needle").battlefield(A, "Forest").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Pithing Needle").pass().pass().expects(A, Reason::ChooseWord);
    let names = s.card_names();
    for name in ["Graf Rats", "Midnight Scavengers", "Chittering Host"] {
        assert_eq!(names.iter().filter(|n| *n == name).count(), 1, "{name}");
    }
}

// An activated ability of a land, which taps for it. [CR 701.42a, 713.2b]
#[test]
fn hanweir() {
    let s = scene().battlefield(A, "Hanweir Garrison; Hanweir Battlements; 5 Mountain");
    let mut s = s.start(A, PrecombatMain);
    meld(s.activate_nth("Hanweir Battlements", 1).pay(), "Hanweir Garrison");
    let it = s.permanent("Hanweir, the Writhing Township");
    assert!(!s.game.object(it).unwrap().tapped);
    assert_eq!(s.game.mana_value(it), 3);
    s.attack(&["Hanweir, the Writhing Township"]).resolve();
    assert_eq!(s.names(A, Zone::Battlefield).len(), 8);
    s.to(CombatDamage);
    assert_eq!(s.life(B), 20 - 7 - 6);
}
// Bruna returns Gisela, and they meld at the end of the turn. [CR 701.42a, 713.2c]
#[test]
fn brisela() {
    let s = scene().hand(A, "Bruna, the Fading Light").graveyard(A, "Gisela, the Broken Blade");
    let s = s.battlefield(A, "7 Plains").hand(B, "Zap Away; Day of Judgment");
    let mut s = s.battlefield(B, "4 Plains").start(A, PrecombatMain);
    s.cast(A, "Bruna, the Fading Light").target(&["Gisela, the Broken Blade"]);
    s.pass().pass().yes_no(A, Reason::May, true).resolve();
    meld(s.to(End), "Bruna, the Fading Light");
    let it = s.permanent("Brisela, Voice of Nightmares");
    assert_eq!(s.game.mana_value(it), 11);
    s.pass();
    assert!(!s.offers("Zap Away"));
}
