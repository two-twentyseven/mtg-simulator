//! Dungeons, the monarch, the initiative, and rad counters. CR 309, 701.49, 726, 727, 729.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{card::Keyword, types::Title};

const CARDS: &str = r#"[
  (name: "Venture", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Venture()])]),
  (name: "Descend", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Venture(into: "Undercity")])]),
  (name: "Crown", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Take(title: Monarch)])]),
  (name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Take(title: Initiative)])]),
  (name: "Glow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [PutCounters(kind: "rad", count: N(3), on: You)])]),
  (name: "Fight On", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Damage(to: You, amount: N(1))])]),
  (name: "Toll", types: [Enchantment], abilities: [
    Triggered(when: CompletesDungeon(who: Players), body: (effects: [
      LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Banner", types: [Enchantment], abilities: [
    Static(what: [Type(Creature), ControlledBy(All([Holds(Monarch)]))],
      does: [Boost(power: N(1))])]),
  (name: "Courtier", types: [Enchantment], abilities: [
    Triggered(when: Takes(who: You, title: Monarch), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Plains").library(B, "20 Plains")
}
/// Choose from the names offered: a dungeon, or a room.
#[track_caller]
fn pick(s: &mut Play, why: Reason, all: &[&str], chosen: &str) {
    s.expects(A, why);
    let names = s.card_names();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, all);
    let i = names.iter().position(|n| n == chosen).unwrap();
    s.answer(Answer::Choose(i));
}
fn room(s: &Play) -> Option<String> {
    s.game.observe(B).players[0].room.as_ref().map(|r| r.to_string())
}
fn completed(s: &Play) -> Vec<String> {
    s.game.observe(B).players[0].completed.iter().map(|n| n.to_string()).collect()
}
const ORDINARY: &[&str] =
    &["Dungeon of the Mad Mage", "Lost Mine of Phandelver", "Tomb of Annihilation"];
/// Venture and resolve that, up to the first choice or the room's ability on the stack.
#[track_caller]
fn venture(s: &mut Play) {
    s.cast(A, "Venture").pass().pass();
}
#[track_caller]
fn enter(s: &mut Play, dungeon: &str) {
    venture(s);
    pick(s, Reason::Dungeon, ORDINARY, dungeon);
}

/// Resolve that, leaving the cards where they are.
#[track_caller]
fn scry(s: &mut Play) {
    s.pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&[]);
    while s.decision().reason == Reason::ChooseObjects {
        let Kind::Select { mut from, .. } = s.decision().kind.clone() else { panic!() };
        from.reverse();
        s.answer(Answer::Select(from));
    }
}

// A dungeon comes from outside the game into the command zone, with the marker in the topmost
// room, whose ability triggers. Then the marker follows the arrows, and once the ability of the
// last room is over, the dungeon is completed. [CR 309.2, 309.2a, 309.2b, 309.4, 309.4a, 309.4c]
// [CR 309.5, 309.5a, 309.6, 309.7, 701.49a, 701.49b, 704.5t]
#[test]
fn through_a_dungeon() {
    let s = scene().hand(A, "4 Venture").battlefield(B, "Toll");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!((room(&s), s.names(A, Zone::Command).len()), (None, 0));
    enter(&mut s, "Lost Mine of Phandelver");
    assert_eq!(room(&s).unwrap(), "Cave Entrance");
    assert_eq!(s.names(A, Zone::Command), ["Lost Mine of Phandelver"]);
    // Scry 1.
    scry(&mut s);
    // Two arrows, so the player chooses.
    venture(&mut s);
    pick(&mut s, Reason::Room, &["Goblin Lair", "Mine Tunnels"], "Goblin Lair");
    s.resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Goblin Token"]);
    venture(&mut s);
    pick(&mut s, Reason::Room, &["Dark Pool", "Storeroom"], "Dark Pool");
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 19));
    // The only way from there.
    venture(&mut s);
    assert_eq!(room(&s).unwrap(), "Temple of Dumathoin");
    assert_eq!((s.stack().len(), completed(&s).len()), (1, 0));
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Plains"]);
    assert_eq!((room(&s), completed(&s)), (None, vec!["Lost Mine of Phandelver".to_string()]));
    assert!(s.names(A, Zone::Command).is_empty());
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 19));
    s.game.check_invariants().unwrap();
}

// Venturing while the last room's ability is still on the stack completes that dungeon at once and
// begins another one. The ability resolves all the same. [CR 309.3, 309.5b, 701.49c]
#[test]
fn from_the_last_room() {
    let mut s = scene().hand(A, "5 Venture").start(A, PrecombatMain);
    enter(&mut s, "Tomb of Annihilation");
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (19, 19));
    venture(&mut s);
    pick(&mut s, Reason::Room, &["Oubliette", "Veils of Fear"], "Oubliette");
    // It has nothing to sacrifice.
    s.pass().pass().expects(A, Reason::Discard).select(&["Venture"]);
    venture(&mut s);
    assert_eq!(room(&s).unwrap(), "Cradle of the Death God");
    venture(&mut s);
    assert_eq!(completed(&s), ["Tomb of Annihilation"]);
    pick(&mut s, Reason::Dungeon, ORDINARY, "Tomb of Annihilation");
    assert_eq!((room(&s).unwrap(), s.stack().len()), ("Trapped Entry".into(), 2));
    assert_eq!(s.names(A, Zone::Command).len(), 1);
    s.resolve().resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["The Atropal"]);
    s.game.check_invariants().unwrap();
}

// Undercity is entered only by venturing into it. Whoever is in another dungeon goes on in that
// one. [CR 205.3p, 309.5a, 701.49d]
#[test]
fn venture_into_undercity() {
    let mut s = scene().hand(A, "Descend; Venture").start(A, PrecombatMain);
    s.cast(A, "Descend").pass().pass();
    assert_eq!(room(&s).unwrap(), "Secret Entrance");
    s.pass().pass().expects(A, Reason::Search).select(&["Plains"]);
    assert_eq!(s.names(A, Zone::Hand), ["Venture", "Plains"]);
    // Venturing into the dungeon is enough to go on in it.
    venture(&mut s);
    pick(&mut s, Reason::Room, &["Forge", "Lost Well"], "Lost Well");

    let mut s = scene().hand(A, "Descend; Venture").start(A, PrecombatMain);
    enter(&mut s, "Dungeon of the Mad Mage");
    s.resolve();
    s.cast(A, "Descend").pass().pass();
    assert_eq!((s.life(A), room(&s).unwrap()), (21, "Dungeon Level".into()));
}

// Each player has a dungeon of their own, and controls its abilities. [CR 309.2a, 309.4c]
#[test]
fn two_players_in_dungeons() {
    let s = scene().hand(A, "Venture").hand(B, "Venture");
    let mut s = s.start(A, PrecombatMain);
    enter(&mut s, "Dungeon of the Mad Mage");
    s.priority(B).cast(B, "Venture").pass().pass();
    s.expects(B, Reason::Dungeon);
    let i = s.card_names().iter().position(|n| n == "Dungeon of the Mad Mage").unwrap();
    s.answer(Answer::Choose(i));
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 21));
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 21));
    s.game.check_invariants().unwrap();
}

// Dungeon cards are no part of a deck or sideboard, so that nothing else brings them into the game.
// [CR 309.2, 309.2d]
#[test]
fn not_in_decks() {
    let dungeon = mtg_cards::CardDb::fixtures().get("Undercity").unwrap().clone();
    let deck = vec![dungeon];
    let e = mtg_engine::Game::new(Config::default(), vec![deck, vec![]]).unwrap_err();
    assert!(e.contains("Undercity"), "{e}");
}

// "Whenever you complete a dungeon", "as long as you've completed a dungeon", and "if you haven't
// completed Tomb of Annihilation". [CR 309.7]
#[test]
fn having_completed_one() {
    let s = scene().hand(A, "3 Venture; Acererak the Archlich").battlefield(A, "3 Swamp; Memnite");
    let s = s.battlefield(A, "Nadaar, Selfless Paladin").graveyard(A, "Dungeon Crawler");
    let mut s = s.start(A, PrecombatMain);
    enter(&mut s, "Tomb of Annihilation");
    s.resolve();
    venture(&mut s);
    pick(&mut s, Reason::Room, &["Oubliette", "Veils of Fear"], "Veils of Fear");
    s.pass().pass();
    s.yes_no(A, Reason::MayPay, false);
    assert_eq!((s.life(A), s.life(B)), (17, 17));
    // Acererak goes back, and the player ventures.
    s.cast_and_resolve(A, "Acererak the Archlich").pass().pass();
    assert_eq!(room(&s).unwrap(), "Sandfall Cell");
    assert_eq!(s.names(A, Zone::Hand), ["Venture", "Acererak the Archlich"]);
}

// ---- The monarch ----

fn monarch(s: &Play) -> Option<PlayerId> {
    s.game.observe(A).monarch
}

// Nobody is, until an effect says so. The monarch draws a card at the beginning of their end step,
// and a creature that deals combat damage to them makes its controller the monarch.
// [CR 726.1, 726.2, 726.3]
#[test]
fn the_monarch() {
    let s = scene().hand(A, "2 Crown").battlefield(A, "Courtier").battlefield(B, "2 Memnite");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(monarch(&s), None);
    s.cast_and_resolve(A, "Crown").resolve();
    assert_eq!((monarch(&s), s.life(A)), (Some(A), 21));
    // Already the monarch: nobody becomes it.
    s.cast_and_resolve(A, "Crown");
    assert_eq!((s.stack().len(), s.life(A)), (0, 21));
    s.to(End);
    assert_eq!((s.stack().len(), s.names(A, Zone::Hand).len()), (1, 0));
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
    // Not in the end step of anyone else, who takes it here with two creatures.
    s.to_turn(B, BeginCombat);
    s.attack(&["Memnite", "Memnite#2"]).to(CombatDamage);
    s.expects(A, Reason::TriggerOrder).answer(Answer::Choose(0));
    assert_eq!((s.stack().len(), monarch(&s)), (2, Some(A)));
    s.resolve().resolve();
    assert_eq!(monarch(&s), Some(B));
    let cards = s.names(B, Zone::Hand).len();
    s.to(End).resolve();
    assert_eq!((s.names(B, Zone::Hand).len(), s.names(A, Zone::Hand).len()), (cards + 1, 1));
}

// An effect that depends on who is the monarch does nothing until somebody is. [CR 726.5]
#[test]
fn an_effect_about_the_monarch() {
    let s = scene().hand(A, "Crown").battlefield(A, "Memnite; Banner").battlefield(B, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    let sizes = |s: &Play| {
        [A, B].map(|p| {
            s.game
                .observe(p)
                .battlefield
                .iter()
                .filter(|o| o.controller == Some(p))
                .find_map(|o| o.chars.power)
        })
    };
    assert_eq!(sizes(&s), [Some(1), Some(1)]);
    s.cast_and_resolve(A, "Crown");
    assert_eq!(sizes(&s), [Some(2), Some(1)]);
}

// "If an opponent is the monarch". [CR 726.1, 603.4]
#[test]
fn an_opponent_is_the_monarch() {
    let s = scene().hand(B, "Crown").battlefield(A, "Queen Marchesa").battlefield(B, "Island");
    let mut s = s.start(B, PrecombatMain);
    s.cast_and_resolve(B, "Crown").to_turn(A, Upkeep);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Queen Marchesa", "Assassin Token"]);
}

// ---- The initiative ----

// Taking it ventures into Undercity, again and again, as does each upkeep.
// [CR 727.1, 727.2, 727.3, 727.5]
#[test]
fn the_initiative() {
    let s = scene().hand(A, "2 Seize").battlefield(B, "2 Memnite");
    let mut s = s.start(A, PrecombatMain);
    let holder = |s: &Play| s.game.observe(B).initiative;
    assert_eq!(holder(&s), None);
    s.cast_and_resolve(A, "Seize");
    assert_eq!((holder(&s), s.stack().len()), (Some(A), 1));
    s.pass().pass();
    assert_eq!(room(&s).unwrap(), "Secret Entrance");
    s.pass().pass().expects(A, Reason::Search).select(&["Plains"]);
    // They have it already, and it triggers all the same.
    s.cast_and_resolve(A, "Seize").pass().pass();
    pick(&mut s, Reason::Room, &["Forge", "Lost Well"], "Lost Well");
    scry(&mut s);
    // One or more creatures: once. B takes it and ventures.
    s.to_turn(B, BeginCombat).attack(&["Memnite", "Memnite#2"]).to(CombatDamage);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!((holder(&s), s.stack().len()), (Some(B), 1));
    assert_eq!(s.game.titles().get(&Title::Initiative), Some(&B));
    s.resolve();
    assert_eq!(&**s.game.room(B).unwrap(), "Secret Entrance");
    s.pass().pass().expects(B, Reason::Search).select(&[]);
    // Not in the upkeep of A, who has lost it.
    s.to_turn(A, Upkeep);
    assert!(s.stack().is_empty());
    s.to_turn(B, Upkeep);
    assert_eq!(s.stack().len(), 1);
    s.pass().pass().expects(B, Reason::Room);
}

// ---- What the rooms do ----

/// In this room of Undercity or an ordinary dungeon, with its ability on the stack.
fn arrive(s: Scenario, dungeon: &str, path: &[&str]) -> Play {
    let spell = if dungeon == "Undercity" { "Descend" } else { "Venture" };
    let mut s = s.hand(A, &format!("9 {spell}")).start(A, PrecombatMain);
    let go = |s: &mut Play| {
        s.cast(A, spell).pass().pass();
    };
    go(&mut s);
    for next in path {
        while room(&s).as_deref() != Some(*next) {
            match s.decision().reason {
                Reason::Dungeon | Reason::Room => {
                    let names = s.card_names();
                    let there = names.iter().position(|n| n == dungeon || path.contains(&&**n));
                    s.answer(Answer::Choose(there.unwrap()));
                }
                // The first room's ability and the like wait below.
                Reason::Priority => go(&mut s),
                Reason::Targets => {
                    s.target(&["Memnite"]);
                }
                r => panic!("{r:?}"),
            }
        }
    }
    s
}
fn creatures(s: &Play, name: &str) -> (Option<i32>, Option<i32>) {
    let c = s.game.chars(s.permanent(name));
    (c.power, c.toughness)
}

// [CR 309.4c]
#[test]
fn throne_of_the_dead_three() {
    let s = Scenario::new().define(CARDS).library(B, "9 Plains").battlefield(B, "Memnite");
    let s = s.library(A, "3 Plains; Craw Wurm; Hill Giant; 9 Plains; Memnite");
    let path = ["Secret Entrance", "Lost Well", "Stash", "Catacombs", "Throne of the Dead Three"];
    let mut s = arrive(s, "Undercity", &path);
    s.pass().pass().expects(A, Reason::ChooseObjects);
    s.select(&["Craw Wurm"]);
    assert_eq!(creatures(&s, "Craw Wurm"), (Some(9), Some(7)));
    assert!(s.game.chars(s.permanent("Craw Wurm")).with(Keyword::Hexproof));
    // The abilities of the other rooms are still on the stack, so the dungeon stays. [CR 309.6]
    assert_eq!((completed(&s).len(), s.stack().len()), (0, 4));
    s.resolve();
    assert_eq!(creatures(&s, "Skeleton Token"), (Some(4), Some(1)));
    s.resolve();
    scry(&mut s);
    assert_eq!(completed(&s).len(), 0);
    s.pass().pass().expects(A, Reason::Search).select(&["Plains"]);
    assert_eq!(completed(&s), ["Undercity"]);
}

// Cards exiled by Runestone Caverns stay playable, and one of those drawn in the last room is free.
// [CR 309.4c]
#[test]
fn the_mad_mage() {
    let path = ["Yawning Portal", "Dungeon Level", "Goblin Bazaar", "Lost Level"];
    let path = [&path[..], &["Runestone Caverns", "Deep Mines", "Mad Wizard's Lair"]].concat();
    let s = Scenario::new().define(CARDS).library(B, "9 Plains");
    let s = s.library(A, "Craw Wurm; Hill Giant; Plains; Memnite; Forest; 9 Plains");
    let mut s = arrive(s, "Dungeon of the Mad Mage", &path);
    s.pass().pass();
    let Kind::Select { from, max: 1, .. } = s.decision().kind.clone() else { panic!() };
    // Craw Wurm and Hill Giant; not the land.
    assert_eq!(from.len(), 2);
    s.select(&["Craw Wurm"]).resolve();
    scry(&mut s);
    // Then the two on top, Memnite and Forest, are exiled, and may be played at any time.
    s.resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Memnite", "Forest"]);
    while !s.stack().is_empty() {
        if s.decision().reason == Reason::ChooseObjects {
            let Kind::Select { mut from, min, .. } = s.decision().kind.clone() else { panic!() };
            from.reverse();
            from.truncate(min);
            s.answer(Answer::Select(from));
        } else {
            s.pass();
        }
    }
    assert!(s.offers("Memnite"));
    s.to_turn(A, PrecombatMain).cast_and_resolve(A, "Memnite").play_land(A, "Forest");
    assert_eq!(s.names(A, Zone::Exile).len(), 0);
}

// ---- Rad counters ----

// Mill as many cards as there are counters; for each nonland card lose 1 life and one counter.
// [CR 122.1i, 729.1]
#[test]
fn rad_counters() {
    let s = Scenario::new().define(CARDS).library(B, "9 Plains");
    let s = s.hand(A, "Glow").library(A, "Memnite; Plains; Memnite; 9 Plains");
    let mut s = s.start(A, Upkeep);
    s.cast_and_resolve(A, "Glow").to(PrecombatMain);
    // The card for the turn was drawn first.
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 4);
    assert_eq!((s.life(A), rads(&s)), (19, 2));
    // Only in their own turn, and only while there are any.
    s.to_turn(B, PrecombatMain);
    assert!(s.stack().is_empty());
}
fn rads(s: &Play) -> u32 {
    s.game.player(A).counters.values().sum()
}
#[test]
fn glowing_one() {
    let s = Scenario::new()
        .battlefield(A, "Glowing One")
        .library(B, "2 Memnite; Plains; Memnite; 9 Plains");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Glowing One"]).to(CombatDamage).resolve();
    assert_eq!(s.life(B), 18);
    s.to_turn(B, PrecombatMain).resolve();
    // Milled: Memnite, Plains, Memnite, Plains, after one was drawn.
    assert_eq!(s.life(B), 16);
    s.expects(A, Reason::TriggerOrder).answer(Answer::Choose(0));
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!(s.life(A), 22);
}
