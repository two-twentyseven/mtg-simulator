//! The meld pairs of later sets, each played as its cards say. CR 713.2d to 713.2g.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{card::Keyword, types::CardType};

const CARDS: &str = r#"[
  (name: "Zap Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Borrow", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [])], effects: [Lasting(what: Target(0), does: [Control(You)])])]),
  (name: "Trinket", mana_cost: "{4}", types: [Artifact]),
  (name: "Tidings", mana_cost: "{4}", types: [Sorcery], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Beast", mana_cost: "{4}", types: [Creature], power: 2, toughness: 2),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn size(s: &Play, name: &str) -> (Option<i32>, Option<i32>) {
    let c = s.game.chars(s.permanent(name));
    (c.power, c.toughness)
}
fn count(s: &Play, p: PlayerId, zone: Zone, name: &str) -> usize {
    s.names(p, zone).iter().filter(|n| *n == name).count()
}

/// Choose the first `n` that there are, or all in the order they are in.
#[track_caller]
fn first(s: &mut Play, reason: Reason, n: usize) {
    assert_eq!(s.decision().reason, reason);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!("not a selection") };
    s.answer(Answer::Select(from[..n].to_vec()));
}

// ---- Mishra, Lost to Phyrexia ----

// Both attack and come back as one, which is tapped and attacking although it wasn't declared as an
// attacker. [CR 508.4, 701.42a, 713.2d, 713.6]
#[test]
fn mishra() {
    let s = scene().battlefield(A, "Mishra, Claimed by Gix; Phyrexian Dragon Engine");
    let mut s = s.battlefield(B, "Memnite").start(A, PrecombatMain);
    s.attack(&["Mishra, Claimed by Gix", "Phyrexian Dragon Engine"]).pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&["Phyrexian Dragon Engine"]);
    assert_eq!((s.life(A), s.life(B)), (22, 18));
    // It triggers once, for entering.
    s.mode(1).mode(4).mode(5).target(&["B"]);
    assert_eq!(s.stack().len(), 1);
    let it = s.permanent("Mishra, Lost to Phyrexia");
    assert!(s.game.object(it).unwrap().tapped);
    assert_eq!(s.game.mana_value(it), 7);
    assert_eq!(s.game.chars(it).colors.len(), 2);
    s.resolve();
    assert_eq!(s.life(B), 15);
    assert!(s.names(B, Zone::Battlefield).is_empty());
    assert_eq!(count(&s, A, Zone::Battlefield, "Powerstone Token"), 2);
    s.to(CombatDamage);
    assert_eq!(s.life(B), 15 - 9);
    s.game.check_invariants().unwrap();
}
// It triggers again when it attacks, with other modes.
#[test]
fn mishra_attacks_again() {
    let s = scene().battlefield(A, "Mishra, Claimed by Gix; Phyrexian Dragon Engine; Memnite");
    let s = s.battlefield(B, "Trinket").hand(B, "3 Forest").life(B, 60);
    let mut s = s.library(A, "3 Forest").library(B, "3 Forest").start(A, PrecombatMain);
    s.attack(&["Mishra, Claimed by Gix", "Phyrexian Dragon Engine"]).pass().pass();
    s.select(&["Phyrexian Dragon Engine"]).mode(1).mode(4).mode(5).target(&["B"]).resolve();
    s.to_turn(A, PrecombatMain).attack(&["Mishra, Lost to Phyrexia", "Memnite"]);
    s.mode(0).mode(2).mode(3).target(&["B"]).target(&["Trinket"]).pass().pass();
    first(&mut s, Reason::Discard, 2);
    first(&mut s, Reason::GraveyardOrder, 2);
    assert_eq!(count(&s, B, Zone::Graveyard, "Trinket"), 1);
    for name in ["Mishra, Lost to Phyrexia", "Memnite"] {
        let c = s.game.chars(s.permanent(name));
        assert!(c.has(Keyword::Menace) && c.has(Keyword::Trample), "{name}");
    }
}
// Only if both are attacking; the life is lost in any case.
#[test]
fn mishra_without_the_engine() {
    for (attackers, life) in [
        (&["Mishra, Claimed by Gix"][..], 21),
        (&["Phyrexian Dragon Engine", "Memnite"], 22),
        (&["Mishra, Claimed by Gix", "Memnite"], 22),
    ] {
        let s = scene().battlefield(A, "Mishra, Claimed by Gix; Phyrexian Dragon Engine; Memnite");
        let mut s = s.start(A, PrecombatMain);
        s.attack(attackers).resolve();
        assert_eq!((s.life(A), s.life(B)), (life, 40 - life));
        s.permanent("Mishra, Claimed by Gix");
        s.permanent("Phyrexian Dragon Engine");
    }
}
// "When this creature enters from your graveyard".
#[test]
fn the_engine_from_the_graveyard() {
    let s = scene().graveyard(A, "Phyrexian Dragon Engine").hand(A, "2 Memnite");
    let s = s.battlefield(A, "5 Mountain").library(A, "4 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Phyrexian Dragon Engine").pay().resolve();
    s.pass().pass().yes_no(A, Reason::May, true);
    first(&mut s, Reason::GraveyardOrder, 2);
    assert_eq!(s.names(A, Zone::Hand), ["Forest", "Forest", "Forest"]);
    assert_eq!(count(&s, A, Zone::Graveyard, "Memnite"), 2);
    // Not from the hand.
    let s = scene().hand(A, "Phyrexian Dragon Engine").battlefield(A, "3 Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Phyrexian Dragon Engine");
    assert!(s.stack().is_empty());
}

// ---- Urza, Planeswalker ----

/// Urza, Planeswalker, who has just been melded.
fn urza(others: &str, hand: &str) -> Play {
    let mine = "Urza, Lord Protector; The Mightstone and Weakstone; 7 Island";
    let s = scene().battlefield(A, &format!("{mine}; {others}")).hand(A, hand);
    let mut s = s.library(A, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
    s.activate("Urza, Lord Protector").pay().pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&["The Mightstone and Weakstone"]);
    s
}
fn loyalty(s: &Play) -> Option<i32> {
    s.game.chars(s.permanent("Urza, Planeswalker")).loyalty
}

// A planeswalker, whose loyalty abilities can be activated twice each turn, be it the same one or
// two of them. [CR 606.3, 701.42a, 713.2e]
#[test]
fn urza_twice_each_turn() {
    for second in [0, 1] {
        let mut s = urza("Chandra Nalaar", "");
        assert_eq!(loyalty(&s), Some(7));
        assert_eq!(s.game.mana_value(s.permanent("Urza, Planeswalker")), 8);
        s.activate_nth("Urza, Planeswalker", 0).resolve();
        assert!(s.can_activate("Urza, Planeswalker"));
        s.activate_nth("Urza, Planeswalker", second);
        if second == 0 {
            s.resolve();
            assert_eq!((loyalty(&s), s.life(A)), (Some(11), 24));
        } else {
            s.pass().pass().expects(A, Reason::Discard);
            first(&mut s, Reason::Discard, 1);
            assert_eq!((loyalty(&s), s.names(A, Zone::Hand).len()), (Some(10), 1));
        }
        assert!(!s.can_activate("Urza, Planeswalker"));
        // That says nothing about others.
        s.activate("Chandra Nalaar").target(&["B"]).resolve();
        assert!(!s.can_activate("Chandra Nalaar"));
        s.to_turn(A, PrecombatMain);
        assert!(s.can_activate("Urza, Planeswalker"));
    }
}
// Its own abilities are left standing by the last one, and so are artifacts.
#[test]
fn urza_destroys() {
    let mut s = urza("Trinket; Memnite; Beast", "");
    s.activate("Urza, Planeswalker").resolve().activate("Urza, Planeswalker").resolve();
    s.to_turn(A, PrecombatMain);
    s.activate_nth("Urza, Planeswalker", 4).resolve();
    let left = s.names(A, Zone::Battlefield);
    for (name, stays) in
        [("Urza, Planeswalker", true), ("Trinket", true), ("Memnite", true), ("Beast", false)]
    {
        assert_eq!(left.contains(&name.into()), stays, "{name}");
    }
    assert_eq!((loyalty(&s), count(&s, A, Zone::Battlefield, "Island")), (Some(1), 7));
    // Two Soldiers.
    s.activate_nth("Urza, Planeswalker", 2).resolve();
    assert_eq!(count(&s, A, Zone::Battlefield, "Soldier Token"), 2);
}
// What costs less, and by how much. [CR 118.7a, 601.2f]
#[test]
fn urza_makes_it_cheaper() {
    let s = scene().battlefield(A, "Urza, Lord Protector; 3 Island");
    let s = s.hand(A, "Trinket; Tidings; Beast").start(A, PrecombatMain);
    assert_eq!(["Trinket", "Tidings", "Beast"].map(|c| s.offers(c)), [true, true, false]);
    // "This turn". Two Islands are left.
    let mut s = urza("", "Trinket; Tidings; Beast");
    assert!(!s.offers("Trinket"));
    s.activate("Urza, Planeswalker").resolve();
    assert_eq!(["Trinket", "Tidings", "Beast"].map(|c| s.offers(c)), [true, true, false]);
    let mut s = urza("", "Trinket");
    s.activate("Urza, Planeswalker").resolve().to(End).to_turn(A, Upkeep);
    s.to(PrecombatMain);
    s.cast(A, "Trinket");
    assert_eq!(
        s.game
            .zone(Zone::Battlefield, A)
            .iter()
            .filter(|o| { s.game.object(**o).unwrap().tapped })
            .count(),
        4
    );
}
// Not without both, or if one of them is somebody else's.
#[test]
fn urza_alone() {
    for with in ["", "Borrow"] {
        let s = scene().battlefield(A, "Urza, Lord Protector; 7 Island").hand(A, with);
        let theirs = if with.is_empty() { "" } else { "The Mightstone and Weakstone" };
        let mut s = s.battlefield(B, theirs).start(A, PrecombatMain);
        if !with.is_empty() {
            s.cast_at(A, "Borrow", "The Mightstone and Weakstone").resolve();
        }
        s.activate("Urza, Lord Protector").pay().resolve();
        s.permanent("Urza, Lord Protector");
    }
}
// "This mana can't be spent to cast nonartifact spells", but on anything else. [CR 106.6]
#[test]
fn the_mightstone_and_weakstone() {
    let s = scene()
        .battlefield(A, "The Mightstone and Weakstone; 2 Island")
        .hand(A, "Trinket; Tidings; Beast");
    let s = s.start(A, PrecombatMain);
    assert_eq!(["Trinket", "Tidings", "Beast"].map(|c| s.offers(c)), [true, false, false]);
    for mode in [0, 1] {
        let s = scene().battlefield(A, "5 Island").hand(A, "The Mightstone and Weakstone");
        let s = s.battlefield(B, "Craw Wurm").library(A, "3 Forest");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "The Mightstone and Weakstone").pass().pass().mode(mode);
        if mode == 1 {
            s.target(&["Craw Wurm"]).resolve();
            assert_eq!(s.names(B, Zone::Graveyard), ["Craw Wurm"]);
        } else {
            s.resolve();
            assert_eq!(s.names(A, Zone::Hand).len(), 2);
        }
    }
}

// ---- Titania, Gaea Incarnate ----

// At the beginning of the upkeep, with four land cards in the graveyard, all of which come back.
// [CR 604.3, 701.42a, 713.2f]
#[test]
fn titania() {
    for lands in [3, 4] {
        let s = scene().graveyard(A, &format!("{lands} Forest; Memnite"));
        let s = s.battlefield(
            A,
            "Titania, Voice of Gaea; Argoth, Sanctum of Nature; 4 Mountain; Forest",
        );
        let mut s = s.library(A, "3 Forest").library(B, "3 Forest").start(A, Upkeep);
        if lands == 3 {
            assert!(s.stack().is_empty());
            continue;
        }
        s.pass().pass().expects(A, Reason::ChooseObjects).select(&["Argoth, Sanctum of Nature"]);
        assert_eq!(size(&s, "Titania, Gaea Incarnate"), (Some(5), Some(5)));
        assert_eq!(s.game.mana_value(s.permanent("Titania, Gaea Incarnate")), 3);
        s.resolve();
        assert_eq!(size(&s, "Titania, Gaea Incarnate"), (Some(9), Some(9)));
        assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
        let tapped = |o: &&ObjId| s.game.object(**o).unwrap().tapped;
        assert_eq!(s.game.zone(Zone::Battlefield, A).iter().filter(tapped).count(), 4);
        // For the rest of the game, and more than once.
        s.to(PrecombatMain);
        s.activate("Titania, Gaea Incarnate").target(&["Mountain"]).pay().resolve();
        s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
        let all = s.game.zone(Zone::Battlefield, A);
        let of = |o: &&ObjId| {
            s.game.chars(**o).is(CardType::Creature) && &*s.game.chars(**o).name == "Mountain"
        };
        let it = *all.iter().find(of).expect("a land that is a creature");
        let c = s.game.chars(it);
        assert_eq!((c.power, c.toughness), (Some(4), Some(4)));
        assert!(c.is(CardType::Land) && c.has(Keyword::Haste));
        assert_eq!(c.subtypes.len(), 2);
    }
}
// "Whenever one or more land cards are put into your graveyard from anywhere". [CR 603.2c]
#[test]
fn argoth() {
    let s = scene()
        .battlefield(A, "Titania, Voice of Gaea; 4 Forest")
        .hand(A, "Argoth, Sanctum of Nature");
    let s = s.library(A, "2 Forest; Memnite; Forest");
    let mut s = s.start(A, PrecombatMain);
    s.play_land(A, "Argoth, Sanctum of Nature");
    assert!(!s.tapped("Argoth, Sanctum of Nature"));
    s.activate("Argoth, Sanctum of Nature").pay().pass().pass();
    first(&mut s, Reason::GraveyardOrder, 3);
    s.resolve();
    assert!(s.stack().is_empty());
    assert_eq!((s.life(A), s.names(A, Zone::Graveyard).len()), (22, 3));
    assert_eq!(size(&s, "Bear Token"), (Some(2), Some(2)));
    // Tapped without a legendary green creature.
    for others in ["", "Runeclaw Bear", "Mishra, Claimed by Gix"] {
        let s = scene().battlefield(A, others).hand(A, "Argoth, Sanctum of Nature");
        let mut s = s.start(A, PrecombatMain);
        s.play_land(A, "Argoth, Sanctum of Nature");
        assert!(s.tapped("Argoth, Sanctum of Nature"), "{others}");
    }
}

// ---- Ragnarok, Divine Deliverance ----

// At the beginning of the first main phase, for mana. [CR 505.1b, 603.4, 701.42a, 713.2g]
#[test]
fn ragnarok() {
    for pays in [true, false] {
        let mine = "Fang, Fearless l'Cie; Vanille, Cheerful l'Cie; 4 Swamp; Forest";
        let s = scene().battlefield(A, mine).battlefield(B, "Craw Wurm").hand(A, "Zap Away");
        let s = s.graveyard(A, "Memnite; Titania, Voice of Gaea; Tidings");
        let mut s = s.library(A, "3 Forest").start(A, Upkeep);
        s.to(PrecombatMain).pass().pass().yes_no(A, Reason::MayPay, pays);
        if !pays {
            s.permanent("Fang, Fearless l'Cie");
            continue;
        }
        s.pay().expects(A, Reason::ChooseObjects).select(&["Fang, Fearless l'Cie"]);
        let it = s.permanent("Ragnarok, Divine Deliverance");
        assert_eq!(
            (size(&s, "Ragnarok, Divine Deliverance"), s.game.mana_value(it)),
            ((Some(7), Some(6)), 7)
        );
        // It dies: a permanent goes with it, and a nonlegendary permanent card comes back.
        s.cast_at(A, "Zap Away", "Ragnarok, Divine Deliverance").pass().pass();
        s.expects(A, Reason::GraveyardOrder);
        s.select(&["Fang, Fearless l'Cie", "Vanille, Cheerful l'Cie"]);
        s.target(&["Craw Wurm"]);
        assert_eq!(s.candidates(), ["Memnite"]);
        s.target(&["Memnite"]).resolve();
        assert_eq!(s.names(B, Zone::Graveyard), ["Craw Wurm"]);
        assert_eq!(count(&s, A, Zone::Battlefield, "Memnite"), 1);
    }
}
// Vanille takes a permanent card back, and Fang sees that once each turn. [CR 603.2c, 603.2h]
#[test]
fn fang_and_vanille() {
    let s = scene().battlefield(A, "Fang, Fearless l'Cie; 8 Forest");
    let s = s.hand(A, "2 Vanille, Cheerful l'Cie").library(A, "Tidings; Memnite; 5 Forest");
    let mut s = s.start(A, PostcombatMain);
    s.cast(A, "Vanille, Cheerful l'Cie").resolve().pass().pass();
    first(&mut s, Reason::GraveyardOrder, 2);
    s.expects(A, Reason::ChooseObjects);
    assert_eq!(s.candidates(), ["Memnite"]);
    s.select(&["Memnite"]).resolve();
    assert_eq!(s.life(A), 19);
    assert_eq!(count(&s, A, Zone::Hand, "Memnite"), 1);
    assert_eq!(s.names(A, Zone::Hand).len(), 3);
    // Not a second time this turn.
    s.cast(A, "Vanille, Cheerful l'Cie").pass().pass();
    s.expects(A, Reason::LegendRule);
}
