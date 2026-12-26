//! Cards from outside the game, and learning. CR 400.11, 701.23j, 701.48.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{Deck, Game, state::Config, types::CardType};

const CARDS: &str = r#"[
  (name: "Seek", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [
      Search(zones: [Library, Outside], what: [Type(Creature)], slot: "it"),
      Move(what: Slot("it"), to: Battlefield)])]),
  (name: "Learn", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Act(act: Learn)])]),
  (name: "Scholar", types: [Enchantment], abilities: [
    Triggered(when: Does(act: Learn, who: You), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
  (name: "Handful", mana_cost: "{1}", types: [Creature], abilities: [
    Defines([Base(power: HandSize(You), toughness: HandSize(You))])]),
  (name: "Repaint", types: [Enchantment], abilities: [
    Static(what: [OneOf([In(Hand), In(Library), In(Graveyard), In(Exile)])],
      does: [Colors(colors: [Red])])]),
  (name: "Reanimate", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Move(what: All([In(Graveyard), Type(Creature)]), to: Battlefield)])]),
]"#;

fn scenario() -> Scenario {
    Scenario::new().define(CARDS)
}
fn hand(s: &Play, p: PlayerId) -> Vec<String> {
    s.names(p, Zone::Hand)
}
fn outside(s: &Play, p: PlayerId) -> Vec<String> {
    s.names(p, Zone::Outside)
}

// It is shown and stays in the game. Only suitable cards of one's own can be taken.
// [CR 400.11b, 108.3b]
#[test]
fn living_wish() {
    let s = scenario().battlefield(A, "2 Forest").hand(A, "Living Wish");
    let s = s.sideboard(A, "Hill Giant; Shock; Swamp").sideboard(B, "Craw Wurm");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Living Wish").pay().pass().pass();
    let mut found = s.candidates();
    found.sort();
    assert_eq!(found, ["Hill Giant", "Swamp"]);
    s.select(&["Hill Giant"]);
    assert_eq!(
        (hand(&s, A), outside(&s, A)),
        (vec!["Hill Giant".to_string()], vec!["Shock".to_string(), "Swamp".to_string()])
    );
    assert_eq!(s.names(A, Zone::Exile), ["Living Wish"]);
    let card = s.game.zone(Zone::Hand, A)[0];
    assert_eq!(s.game.object(card).unwrap().owner, A);
    assert_eq!(s.game.observe(B).players[0].hand.len(), 1, "B has seen it");
}
// What isn't revealed isn't shown, and "may" allows finding nothing. [CR 400.11b]
#[test]
fn death_wish() {
    let start = || {
        let s = scenario().battlefield(A, "3 Swamp").hand(A, "Death Wish").life(A, 7);
        let mut s = s.sideboard(A, "Hill Giant; Shock").start(A, PrecombatMain);
        s.cast(A, "Death Wish").pay().pass().pass();
        s
    };
    let mut s = start();
    s.select(&["Shock"]);
    assert_eq!((hand(&s, A), s.life(A)), (vec!["Shock".to_string()], 3));
    let seen = s.game.observe(B);
    assert_eq!((seen.players[0].hand_size, seen.players[0].hand.len()), (1, 0));
    let mut s = start();
    s.select(&[]);
    assert_eq!((hand(&s, A).len(), s.life(A)), (0, 3));
}
// B can't tell which card was taken, so a guess at the state doesn't say that either.
#[test]
fn guessing_what_was_brought_in() {
    let s = scenario().battlefield(A, "3 Swamp").hand(A, "Death Wish");
    let s = s.library(A, "4 Forest").sideboard(A, "Hill Giant; Shock");
    let mut s = s.start(A, PrecombatMain);
    let count = |s: &Play, name: &str, zone| {
        let names = |i| {
            let g = s.game.sample(B, i);
            g.zone(zone, A).iter().map(|o| g.chars(*o).name.to_string()).collect::<Vec<_>>()
        };
        (0..50).filter(|i| names(*i).contains(&name.to_string())).count()
    };
    assert_eq!(count(&s, "Shock", Zone::Library), 0, "it is known to be in the sideboard");
    s.cast(A, "Death Wish").pay().pass().pass().select(&["Shock"]);
    let taken = ["Shock", "Hill Giant", "Forest"].map(|n| count(&s, n, Zone::Hand));
    assert!(taken.iter().all(|n| *n > 0), "{taken:?}");
}
// Outside the game is no zone: searching the library doesn't look there, and nobody else may.
// [CR 400.11, 400.11a, 100.4]
#[test]
fn sideboards_are_private() {
    let s = scenario().sideboard(A, "Hill Giant").library(A, "2 Forest");
    let s = s.start(A, PrecombatMain);
    let (own, other) = (s.game.observe(A), s.game.observe(B));
    assert_eq!((own.players[0].sideboard.len(), other.players[0].sideboard.len()), (1, 0));
    assert_eq!((own.players[0].library_size, own.players[0].hand_size), (2, 0));
    let card = |name: &str| CardDb::fixtures().get(name).unwrap().clone();
    let (main, sideboard) = (vec![card("Forest"); 40], vec![card("Shock"); 15]);
    let deck = Deck { main, sideboard, ..Deck::default() };
    let g = Game::new(Config::default(), vec![deck.clone(), deck]).unwrap();
    assert_eq!((g.zone(Zone::Library, A).len(), g.zone(Zone::Outside, A).len()), (40, 15));
}
// Characteristic-defining abilities work there, and nothing else applies. [CR 400.11c, 604.3]
#[test]
fn characteristics_outside_the_game() {
    let s = scenario().sideboard(A, "Handful").hand(A, "3 Handful").battlefield(A, "Repaint");
    let s = s.start(A, PrecombatMain);
    let of = |zone| s.game.chars(s.game.zone(zone, A)[0]);
    assert_eq!((of(Zone::Hand).power, of(Zone::Outside).power), (Some(3), Some(3)));
    assert!(!of(Zone::Hand).colors.is_empty() && of(Zone::Outside).colors.is_empty());
}
// [CR 701.23j]
#[test]
fn searching_outside_the_game() {
    for name in ["Memnite", "Hill Giant"] {
        let s = scenario().hand(A, "Seek").library(A, "Memnite; Forest");
        let s = s.sideboard(A, "Hill Giant; Shock").sideboard(B, "Craw Wurm");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Seek").pay().pass().pass().expects(A, Reason::Search);
        let mut found = s.candidates();
        found.sort();
        assert_eq!(found, ["Hill Giant", "Memnite"]);
        s.select(&[name]);
        assert!(s.game.chars(s.permanent(name)).is(CardType::Creature));
    }
}

// ---- Learn ----

fn learning(cards: &str, sideboard: &str) -> Play {
    let s = scenario().battlefield(A, "Scholar").hand(A, &format!("Learn; {cards}"));
    let s = s.library(A, "3 Forest").sideboard(A, sideboard);
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Learn").pay().pass().pass();
    s
}
// [CR 701.48a]
#[test]
fn learning_by_discarding() {
    let mut s = learning("Memnite; Shock", "Inkling Summoning");
    s.yes_no(A, Reason::MayPay, true).select(&["Memnite"]);
    assert_eq!(hand(&s, A), ["Shock", "Forest"]);
    assert_eq!(outside(&s, A).len(), 1);
    s.resolve();
    assert_eq!(s.life(A), 21);
}
// [CR 701.48a]
#[test]
fn learning_a_lesson() {
    let lessons = "Inkling Summoning; Introduction to Prophecy; Shock";
    let mut s = learning("Memnite", lessons);
    s.yes_no(A, Reason::MayPay, false);
    assert_eq!(s.candidates(), ["Inkling Summoning", "Introduction to Prophecy"]);
    s.select(&["Inkling Summoning"]);
    assert_eq!(hand(&s, A), ["Memnite", "Inkling Summoning"]);
    assert_eq!(s.game.observe(B).players[0].hand.len(), 1, "it was revealed");
    // Nor do they have to, and they have learned even so.
    let mut s = learning("Memnite", lessons);
    s.yes_no(A, Reason::MayPay, false).select(&[]).resolve();
    assert_eq!((hand(&s, A).len(), s.life(A)), (1, 21));
}
// [CR 701.48a]
#[test]
fn pop_quiz() {
    let s = scenario().battlefield(A, "3 Island").hand(A, "Pop Quiz").library(A, "Shock; Memnite");
    let mut s = s.sideboard(A, "Inkling Summoning").start(A, PrecombatMain);
    s.cast(A, "Pop Quiz").pay().pass().pass();
    assert_eq!(hand(&s, A), ["Shock"]);
    s.yes_no(A, Reason::MayPay, true);
    assert_eq!(
        (hand(&s, A), s.names(A, Zone::Graveyard)),
        (vec!["Memnite".to_string()], vec!["Shock".to_string(), "Pop Quiz".to_string()])
    );
}
// It learns only if it was cast, and works from the graveyard and nowhere else.
// [CR 113.6b, 400.7d, 701.48a]
#[test]
fn retriever_phoenix() {
    let s = scenario().battlefield(A, "4 Mountain; Retriever Phoenix; Scholar");
    let s = s.hand(A, "Retriever Phoenix; Learn; Memnite; Reanimate").library(A, "3 Forest");
    let mut s = s.graveyard(B, "Retriever Phoenix").start(A, PrecombatMain);
    s.cast(A, "Learn").pay().pass().pass();
    s.yes_no(A, Reason::MayPay, false).resolve();
    assert_eq!(s.life(A), 21);
    s.cast_and_resolve(A, "Retriever Phoenix");
    assert_eq!(s.stack(), ["Retriever Phoenix ability"]);
    s.pass().pass().expects(A, Reason::MayPay);

    let s = scenario().hand(A, "Learn; Memnite; Reanimate").battlefield(A, "Scholar");
    let s = s.library(A, "3 Forest").graveyard(A, "Retriever Phoenix");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Learn").pay().pass().pass().yes_no(A, Reason::May, true);
    assert!(s.names(A, Zone::Battlefield).contains(&"Retriever Phoenix".to_string()));
    assert_eq!((s.stack().len(), hand(&s, A).len()), (0, 2), "nobody learned, nor cast it");
}
