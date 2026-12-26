//! Restarting the game, and subgames. CR 728, 730.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Restart(leaving: All([In(Exile), Type(Creature)])),
      Move(what: All([In(Exile), Type(Creature)]), to: Battlefield)])]),
  (name: "Subgame", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Subgame(winners: "won"),
      GainLife(who: Slot("won"), amount: N(1)),
      LoseLife(who: All([Player, Not(Among(Slot("won")))]), amount: N(5))])]),
  (name: "Win", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [WinGame(You)])]),
  (name: "Tie", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [DrawGame])]),
  (name: "Watched", mana_cost: "{0}", types: [Artifact], abilities: [
    Triggered(when: Moves(what: [This], from: Battlefield),
      body: (effects: [GainLife(who: You, amount: N(3))]))]),
  (name: "Fetch", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [In(Outside), OwnedBy(You)], slot: "it"),
      Move(what: Slot("it"), to: Hand)])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
/// Everybody keeps, up to the first priority.
fn keep(s: &mut Play) {
    while s.decision().reason == Reason::Mulligan {
        s.answer(Answer::YesNo(false));
    }
    s.expects(s.game.turn().active, Reason::Priority);
}
fn cards(s: &Play, p: PlayerId) -> usize {
    s.names(p, Zone::Library).len() + s.names(p, Zone::Hand).len()
}

// ---- Restarting ----

// All cards are in the new game, wherever they were, but for those that stay in exile. The player
// whose effect it was goes first, and the effect ends just before that turn.
// [CR 728.1, 728.1a, 728.2, 728.4, 728.5, 104.6]
#[test]
fn restart() {
    let s = scene().library(A, "20 Plains").library(B, "20 Island").life(B, 3).life(A, 7);
    let s = s.hand(B, "Again").battlefield(B, "Hill Giant (tapped)").graveyard(B, "Shock");
    let s = s.exile(A, "Memnite").exile(B, "Forest; Craw Wurm").counters(A, 4, "poison");
    let mut s = s.battlefield(A, "Watchwolf").start(A, PrecombatMain);
    s.priority(B).cast(B, "Again").pass().pass();
    s.expects(B, Reason::Mulligan);
    assert!(s.game.result().is_none());
    assert_eq!((s.life(A), s.life(B), s.game.player(A).counters.len()), (20, 20, 0));
    keep(&mut s);
    assert_eq!((s.game.turn().active, s.game.turn().number), (B, 1));
    // Both creatures came under the control of the one who restarted the game.
    let mut there = s.names(B, Zone::Battlefield);
    there.sort();
    assert_eq!(
        (there, s.names(A, Zone::Battlefield).len()),
        (vec!["Craw Wurm".into(), "Memnite".into()], 0)
    );
    assert_eq!((cards(&s, A), cards(&s, B)), (21, 24));
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (7, 7));
    assert!(s.names(B, Zone::Graveyard).is_empty() && s.names(B, Zone::Exile).is_empty());
    // They have been there since the turn began.
    s.to(BeginCombat).attack(&["Craw Wurm", "Memnite"]).to(EndCombat);
    assert_eq!(s.life(A), 13);
    s.game.check_invariants().unwrap();
}

// Fewer than seven cards. [CR 728.3, 704.5b]
#[test]
fn restart_with_few_cards() {
    let s = scene().library(A, "20 Plains").library(B, "5 Island").hand(A, "Again");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Again").pass().pass();
    while s.game.result().is_none() {
        assert_eq!(s.decision().reason, Reason::Mulligan);
        s.answer(Answer::YesNo(false));
    }
    assert_eq!((s.result(), s.game.turn().step), (Some(&GameResult::Win(A)), Upkeep));
}

// Karn leaves in exile what he has exiled, unless it is no permanent card or an Aura.
// [CR 728.5, 607.2a, 406.6]
#[test]
fn karn_liberated() {
    let s = scene().library(A, "20 Plains").library(B, "20 Plains").exile(B, "Hill Giant");
    let s = s.battlefield(A, "Karn Liberated").battlefield(B, "Craw Wurm").hand(B, "Shock");
    let mut s = s.start(A, PrecombatMain);
    let karn = s.permanent("Karn Liberated");
    s.activate_nth("Karn Liberated", 0).target(&["B"]).pass().pass();
    s.expects(B, Reason::ChooseObjects).select(&["Shock"]);
    s.to_turn(A, PrecombatMain).activate("Karn Liberated").target(&["B"]).pass().pass();
    s.select(&["Plains"]);
    s.to_turn(A, PrecombatMain).activate_nth("Karn Liberated", 1).target(&["Craw Wurm"]).resolve();
    for _ in 0..2 {
        s.to_turn(A, PrecombatMain).activate("Karn Liberated").target(&["A"]).pass().pass();
        s.select(&["Plains"]);
    }
    assert_eq!(s.game.object(karn).unwrap().counters.values().sum::<u32>(), 6 + 8 - 3 + 8);
    s.to_turn(A, PrecombatMain).activate_nth("Karn Liberated", 2).pass().pass();
    keep(&mut s);
    let mut there = s.names(A, Zone::Battlefield);
    there.sort();
    assert_eq!(there, ["Craw Wurm", "Plains", "Plains", "Plains"]);
    assert_eq!((s.game.turn().active, s.game.turn().number), (A, 1));
    s.game.check_invariants().unwrap();
}

// ---- Subgames ----

/// In a subgame, with the first priority there.
fn in_subgame(s: Scenario) -> Play {
    let mut s = s.hand(A, "Subgame").start(A, PrecombatMain);
    s.cast(A, "Subgame").pass().pass();
    s.expects(s.decision().player, Reason::Mulligan);
    keep(&mut s);
    s
}

// A game of its own, with the libraries as decks, after which the main game goes on.
// [CR 730.1, 730.1a, 730.1b, 730.2, 730.4, 730.4b, 730.5]
#[test]
fn a_subgame() {
    let s = scene().library(A, "12 Win").library(B, "11 Win; 2 Memnite").life(A, 9).life(B, 30);
    let s = s.battlefield(A, "Craw Wurm").hand(B, "Shock").counters(B, 3, "poison");
    let mut s = in_subgame(s);
    assert_eq!((s.life(A), s.life(B), s.game.turn().number), (20, 20, 1));
    assert!(s.names(A, Zone::Battlefield).is_empty() && s.stack().is_empty());
    assert_eq!((cards(&s, A), cards(&s, B), s.game.player(B).counters.len()), (12, 13, 0));
    let seen = s.game.observe(B);
    let main = seen.main.as_ref().unwrap();
    assert_eq!((main.players[0].life, main.battlefield.len(), main.stack.len()), (9, 1, 1));
    assert!(main.decision.is_none() && main.main.is_none());
    s.priority(A).cast(A, "Win").pass().pass();
    // A has won only the subgame.
    assert!(s.game.result().is_none() && s.game.observe(A).main.is_none());
    assert_eq!((s.life(A), s.life(B)), (10, 25));
    assert_eq!((s.names(A, Zone::Library).len(), s.names(B, Zone::Library).len()), (12, 13));
    assert_eq!(s.names(A, Zone::Battlefield), ["Craw Wurm"]);
    assert_eq!(
        (s.names(A, Zone::Graveyard), s.names(B, Zone::Hand)),
        (vec!["Subgame".into()], vec!["Shock".into()])
    );
    assert_eq!((s.game.turn().number, s.game.player(B).counters.len()), (5, 1));
    s.game.check_invariants().unwrap();
}

// Nobody wins a drawn subgame. Any player can go first in one. [CR 730.2, 104.4]
#[test]
fn a_drawn_subgame() {
    let mut first = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS);
        let mut s = in_subgame(s.library(A, "12 Tie").library(B, "12 Tie"));
        first.insert(s.game.turn().active);
        s.priority(A).cast(A, "Tie").pass().pass();
        assert_eq!((s.life(A), s.life(B)), (15, 15));
    }
    assert_eq!(first.len(), 2);
}

// Fewer than seven cards. Conceding is about the subgame. [CR 730.3, 104.3a]
#[test]
fn a_short_subgame() {
    let s = scene().library(A, "12 Plains").library(B, "3 Plains").hand(A, "2 Subgame");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Subgame").pass().pass();
    while s.decision().reason == Reason::Mulligan {
        s.answer(Answer::YesNo(false));
    }
    assert_eq!((s.life(A), s.life(B), s.names(B, Zone::Library).len()), (21, 15, 3));
    s.cast(A, "Subgame").pass().pass();
    s.game.concede(A);
    s.game.run();
    assert_eq!((s.life(A), s.life(B), s.game.result()), (16, 16, None));
}

// A subgame in a subgame, and one that is restarted. [CR 730.6, 728.6]
#[test]
fn nested_subgames() {
    let s = Scenario::with(|c| c.hand_size = 20)
        .define(CARDS)
        .library(B, "60 Plains")
        .library(A, "4 Subgame; 4 Again; 40 Win")
        .hand(A, "Subgame")
        .start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Subgame").pass().pass();
    keep(&mut s);
    while !s.names(A, Zone::Hand).contains(&"Subgame".into()) {
        s.to_turn(A, PrecombatMain);
    }
    s.priority(A).cast(A, "Subgame").pass().pass();
    keep(&mut s);
    let depth =
        |s: &Play| std::iter::successors(s.game.observe(A).main, |m| m.main.clone()).count();
    assert_eq!(depth(&s), 2);
    s.game.check_invariants().unwrap();
    while !s.names(A, Zone::Hand).contains(&"Again".into()) {
        s.to_turn(A, PrecombatMain);
    }
    s.priority(A).cast(A, "Again").pass().pass();
    keep(&mut s);
    assert_eq!((depth(&s), s.game.turn().active, s.game.turn().number), (2, A, 1));
    s.priority(A).cast(A, "Win").pass().pass();
    assert_eq!((depth(&s), s.life(A), s.life(B)), (1, 21, 15));
    s.priority(A).cast(A, "Win").pass().pass();
    assert_eq!((depth(&s), s.life(A), s.life(B)), (0, 21, 15));
    s.game.check_invariants().unwrap();
}

// Half of an odd life total, rounded up. [CR 730.1, 107.1a]
#[test]
fn shahrazad() {
    let s = scene().library(A, "12 Win").library(B, "12 Plains").life(B, 15);
    let s = s.hand(A, "Shahrazad").battlefield(A, "2 Plains").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Shahrazad").pay().pass().pass();
    keep(&mut s);
    s.priority(A).cast(A, "Win").pass().pass();
    assert_eq!((s.life(A), s.life(B)), (20, 7));
}

/// Not a rule: when the simulation's own limit cuts short a subgame, that ends the games around it
/// too, however many there are.
#[test]
fn the_decision_limit_in_a_subgame_of_a_subgame() {
    let s = Scenario::with(|c| c.decision_limit = 40).define(CARDS);
    let mut s = in_subgame(s.library(A, "40 Subgame").library(B, "40 Plains"));
    s.priority(A).cast(A, "Subgame").pass().pass();
    keep(&mut s);
    assert_eq!(s.game.with_main_games().count(), 3);
    while s.game.decision().is_some() {
        s.pass_or_decline();
    }
    assert!(matches!(s.result(), Some(GameResult::Aborted(_))));
}

// A sideboard is outside the subgame too. What was brought in from it is one of the cards in the
// library afterwards. [CR 730.4, 730.5, 730.5#1]
#[test]
fn sideboards_in_subgames() {
    let s = scene().library(A, "12 Fetch").library(B, "12 Win").sideboard(A, "Memnite; Shock");
    let mut s = in_subgame(s);
    s.priority(A).cast(A, "Fetch").pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&["Memnite"]);
    s.priority(B).cast(B, "Win").pass().pass();
    assert_eq!(s.names(A, Zone::Library).len(), 13);
    assert_eq!(s.names(A, Zone::Outside), ["Shock"]);
    s.game.check_invariants().unwrap();
}

// The other cards of the main game are outside the subgame too. What triggers when one leaves its zone
// waits until the main game goes on. [CR 730.4, 730.4a, 730.5, 730.5#1]
#[test]
fn cards_brought_in_from_the_main_game() {
    let s = scene().library(A, "12 Fetch").library(B, "12 Win").graveyard(A, "Shock");
    let s = s.battlefield(A, "Watched; Hill Giant").battlefield(B, "Memnite").hand(B, "Opt");
    let mut s = in_subgame(s.exile(A, "Craw Wurm"));
    s.priority(A).cast(A, "Fetch").pass().pass().expects(A, Reason::ChooseObjects);
    let mut there = s.candidates();
    there.sort();
    // Also the spell that began it.
    assert_eq!(there, ["Craw Wurm", "Hill Giant", "Shock", "Subgame", "Watched"]);
    s.select(&["Watched"]);
    assert!(s.stack().is_empty());
    let seen = s.game.observe(A);
    assert_eq!(seen.main.as_ref().unwrap().battlefield.len(), 2);
    s.game.check_invariants().unwrap();
    s.priority(A).cast(A, "Fetch").pass().pass().select(&["Subgame"]);
    s.game.check_invariants().unwrap();
    s.priority(B).cast(B, "Win").pass().pass();
    // The rest of the spell has been followed, though its card isn't on the stack any more.
    assert_eq!((s.life(A), s.life(B)), (15, 21));
    assert_eq!(s.stack(), ["Watched ability"]);
    assert_eq!(
        (s.names(A, Zone::Library).len(), s.names(A, Zone::Graveyard)),
        (14, vec!["Shock".into()])
    );
    s.pass().pass();
    assert_eq!(s.life(A), 18);
    s.game.check_invariants().unwrap();
}
