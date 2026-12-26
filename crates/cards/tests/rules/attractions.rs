//! Attractions. CR 701.51, 701.52, 702.159, 718.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{Deck, GameBuilder, event::Event};

const CARDS: &str = r#"[
  (name: "Open", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: OpenAttraction)])]),
  (name: "Doorman", types: [Enchantment], abilities: [
    Triggered(when: Does(act: OpenAttraction, who: You), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Fan", types: [Enchantment], abilities: [
    Triggered(when: Does(act: Visit, who: You), body: (effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "Closed Gates", types: [Enchantment], abilities: [
    Replace(would: Enter(what: [Subtype("Attraction")]), does: [To(zone: Exile)])]),
  (name: "Void", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Type(Artifact)], to: Graveyard), does: [To(zone: Exile)])]),
  (name: "Smash", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Destroy(Target(0))])]),
  (name: "Repulse", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Bury", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Move(what: Target(0), to: Library)])]),
  (name: "Twin", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Lasting(what: Target(0), does: [LoseAbilities])])]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Artifact)], from: Battlefield, to: Graveyard),
      body: (effects: [LoseLife(who: You, amount: N(1))]))]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn deck_size(s: &Play, p: PlayerId) -> usize {
    s.game.observe(B).players[p.index()].attraction_deck_size
}
/// The Attraction cards that lie in the command zone.
fn junkyard(s: &Play) -> Vec<String> {
    s.names(A, Zone::Command)
}
fn on_battlefield(s: &Play, name: &str) -> usize {
    s.names(A, Zone::Battlefield).iter().filter(|n| *n == name).count()
}

// ---- Opening ----

// [CR 701.51, 701.51a, 701.51b, 701.51c, 718.2, 718.3]
#[test]
fn opening_attractions() {
    let s = scene().attractions(A, "Information Booth; Clown Extruder").battlefield(A, "Doorman");
    let mut s = s.hand(A, "3 Open").hand(B, "Open").start(A, PrecombatMain);
    assert_eq!((deck_size(&s, A), deck_size(&s, B)), (2, 0));
    s.cast(A, "Open").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Doorman", "Information Booth"]);
    assert_eq!(deck_size(&s, A), 1);
    s.resolve();
    assert_eq!(s.life(A), 21);
    s.cast(A, "Open").resolve().resolve();
    assert_eq!((on_battlefield(&s, "Clown Extruder"), deck_size(&s, A), s.life(A)), (1, 0, 22));
    // Nothing happens without any more, or without a deck.
    s.cast(A, "Open").resolve().cast(B, "Open").resolve();
    assert!(s.stack().is_empty());
    assert!(s.names(B, Zone::Battlefield).is_empty());
}
// If something else happens instead, no Attraction has been opened. [CR 701.51c]
#[test]
fn an_attraction_that_does_not_enter() {
    let s = scene().attractions(A, "Information Booth").battlefield(A, "Doorman; Closed Gates");
    let mut s = s.hand(A, "Open").start(A, PrecombatMain);
    s.cast(A, "Open").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Information Booth"]);
    assert!(s.stack().is_empty());
}
#[test]
fn opening_two() {
    let s = scene().attractions(A, "Trash Bin; Fortune Teller; Balloon Stand");
    let mut s = s.battlefield(A, "4 Swamp").hand(A, "Step Right Up").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Step Right Up");
    assert_eq!((on_battlefield(&s, "Trash Bin"), on_battlefield(&s, "Fortune Teller")), (1, 1));
    assert_eq!(deck_size(&s, A), 1);
}

// ---- The Attraction deck ----

// It is shuffled, and it isn't the library. Nobody knows its order. [CR 103.3a, 718.2]
#[test]
fn a_shuffled_attraction_deck() {
    let names = ["Trash Bin", "Fortune Teller", "Balloon Stand", "Spinny Ride", "Bumper Cars"];
    let mut first = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS).library(A, "20 Forest");
        let s = s.library(B, "20 Forest").attractions(A, &names.join("; "));
        let s = s.new_game();
        assert_eq!(deck_size(&s, A), 5);
        assert_eq!(s.names(A, Zone::Library).len() + s.names(A, Zone::Hand).len(), 20);
        let deck = s.names(A, Zone::Attractions);
        first.insert(deck[4].clone());
        // Both players could have it in any order.
        for p in [A, B] {
            let orders: std::collections::BTreeSet<_> = (0..20)
                .map(|i| Play { game: s.game.sample(p, i) }.names(A, Zone::Attractions))
                .collect();
            assert!(orders.len() > 10);
            let mut sorted = orders.into_iter().map(|mut o| {
                o.sort();
                o
            });
            let all = sorted.next().unwrap();
            assert!(sorted.all(|o| o == all));
        }
    }
    assert_eq!(first.len(), 5);
}
// [CR 108.5, 718.1, 718.2]
#[test]
fn only_attractions_are_in_an_attraction_deck() {
    let card = |name: &str| CardDb::fixtures().find(name).unwrap();
    let build = |deck: Deck| {
        let new = GameBuilder::new(Config::default(), 2).attractions(A, deck.attractions);
        new.deck(A, deck.main).sideboard(A, deck.sideboard).build().map(|_| ())
    };
    let (stand, forest) = (vec![card("Balloon Stand")], vec![card("Forest")]);
    assert!(build(Deck { attractions: stand.clone(), ..Deck::default() }).is_ok());
    assert!(build(Deck { attractions: forest, ..Deck::default() }).is_err());
    assert!(build(Deck { main: stand.clone(), ..Deck::default() }).is_err());
    assert!(build(Deck { sideboard: stand, ..Deck::default() }).is_err());
}

// ---- Visiting ----

// As the precombat main phase begins, right after lore counters. [CR 505.5, 703.4g, 718.4]
// [CR 701.52, 701.52a, 702.159, 702.159a, 718.5]
#[test]
fn visiting_at_the_beginning_of_the_main_phase() {
    for (roll, lit) in [(1, false), (2, false), (3, true), (4, false), (5, false), (6, true)] {
        let s = scene().battlefield(A, "Clown Extruder (3 6)").library(A, "9 Forest");
        let mut s = s.start(A, Draw);
        s.dice(6, &[roll]).to(PrecombatMain);
        assert_eq!(s.stack().len(), usize::from(lit), "{roll}");
        if lit {
            s.resolve();
        }
        assert_eq!(on_battlefield(&s, "Clown Robot Token"), usize::from(lit), "{roll}");
    }
}
// One roll for all of them, each with its own lights. [CR 701.52a, 718.1]
#[test]
fn several_attractions_and_one_roll() {
    let s =
        scene().battlefield(A, "Clown Extruder (2 6); Information Booth (4 6); Fan; Brazen Dwarf");
    let s = s.battlefield(A, "Clown Extruder (4 6)").battlefield(B, "Concession Stand (4 6)");
    let mut s = s.library(A, "9 Forest").start(A, Draw);
    s.dice(6, &[4]).to(PrecombatMain);
    let rolls = s.batches().flatten().filter(|e| matches!(e, Event::Die { .. })).count();
    assert_eq!(rolls, 1);
    // Two visit abilities, twice "whenever you visit an Attraction", and "whenever you roll".
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::Choose(0));
    }
    assert_eq!(s.stack().len(), 5);
    while !s.stack().is_empty() {
        s.resolve();
    }
    assert_eq!((s.life(A), s.life(B)), (40, 19));
    assert_eq!(on_battlefield(&s, "Clown Robot Token"), 1);
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
    assert!(!s.names(B, Zone::Battlefield).contains(&"Food Token".to_string()));
}
// Players without Attractions don't roll then, and nobody does in the other main phase.
// [CR 505.5, 703.4g, 718.4]
#[test]
fn no_attractions_no_roll() {
    let s = scene().battlefield(B, "Clown Extruder").library(A, "9 Forest").library(B, "9 Forest");
    let mut s = s.start(A, Draw);
    let rolls = |s: &Play| s.batches().flatten().filter(|e| matches!(e, Event::Die { .. })).count();
    s.to(PrecombatMain).to(PostcombatMain);
    assert_eq!(rolls(&s), 0);
    s.dice(6, &[1]).to_turn(B, PrecombatMain);
    assert_eq!(rolls(&s), 1);
    s.to(PostcombatMain);
    assert_eq!(rolls(&s), 1);
}
// Lore counters come first. [CR 703.4f, 703.4g]
#[test]
fn after_the_lore_counters() {
    let s = scene().battlefield(A, "History of Benalia (1 lore); Clown Extruder (3 6)");
    let mut s = s.library(A, "9 Forest").start(A, Draw);
    s.dice(6, &[3]).to(PrecombatMain);
    let lore = |e: &&Event| matches!(e, Event::PutCounters { .. });
    let die = |e: &&Event| matches!(e, Event::Die { .. });
    let all: Vec<_> = s.batches().flatten().cloned().collect();
    let at = |f: &dyn Fn(&&Event) -> bool| all.iter().position(|e| f(&e)).unwrap();
    assert!(at(&lore) < at(&die));
}
// An instruction to roll to visit is followed even without any. [CR 701.52a]
#[test]
fn rolling_to_visit_as_an_instruction() {
    let s = scene().battlefield(A, "8 Swamp; Brazen Dwarf").hand(A, "2 Line Cutter; Open");
    let mut s = s.attractions(A, "Concession Stand (5 6)").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Line Cutter").dice(6, &[5]).resolve();
    assert_eq!(s.stack(), ["Brazen Dwarf ability"]);
    s.resolve().cast(A, "Open").resolve();
    s.cast_and_resolve(A, "Line Cutter").dice(6, &[5]).resolve();
    s.trigger("Brazen Dwarf").resolve().resolve();
    assert_eq!((on_battlefield(&s, "Food Token"), s.life(B)), (1, 18));
}
// "If you roll a 6", and it works from the graveyard. The result counts after it has been changed.
// [CR 701.52, 706.2]
#[test]
fn a_lifetime_pass() {
    let s = scene().battlefield(A, "4 Swamp; Night Shift of the Living Dead");
    let mut s = s.hand(A, "Line Cutter").graveyard(A, "\"Lifetime\" Pass Holder");
    let mut s = std::mem::replace(&mut s, Scenario::new()).start(A, PrecombatMain);
    s.cast_and_resolve(A, "Line Cutter").dice(6, &[5]).pass().pass();
    let up = |c: &Choice| matches!(c, Choice::AfterRoll { change: 1, .. });
    let up = s.options().into_iter().find(up).unwrap();
    s.choose(up).trigger("\"Lifetime\" Pass Holder").resolve().pass().pass();
    s.yes_no(A, Reason::May, true);
    assert!(s.tapped("\"Lifetime\" Pass Holder"));
}
// The number of Attractions visited this turn, and one that is no longer there. [CR 701.52a]
#[test]
fn as_many_as_were_visited() {
    let s = scene().battlefield(A, "Clown Extruder (4 6); Fortune Teller (2 3 6); 4 Swamp");
    let s = s.battlefield(B, "3 Hill Giant").library(A, "9 Forest").hand(A, "Black Hole; Smash");
    let mut s = s.start(A, Draw);
    s.dice(6, &[4]).to(PrecombatMain).resolve();
    s.cast_at(A, "Smash", "Clown Extruder").resolve();
    s.begin_cast(A, "Black Hole").target(&["Hill Giant"]).target(&["Hill Giant#2"]).pay();
    s.resolve();
    assert_eq!(s.names(B, Zone::Graveyard).len(), 2);
}
// [CR 702.159b]
#[test]
fn claiming_a_prize() {
    let s = scene().attractions(A, "Pick-a-Beeble (2 3 6); Clown Extruder").library(A, "9 Forest");
    let mut s = s.library(B, "9 Forest").hand(A, "Open").start(A, Upkeep);
    s.cast(A, "Open").resolve().dice(6, &[3, 2]).to(PrecombatMain).resolve();
    assert_eq!((on_battlefield(&s, "Treasure Token"), on_battlefield(&s, "Pick-a-Beeble")), (1, 1));
    s.to_turn(A, Upkeep).dice(6, &[2, 4]).to(PrecombatMain).resolve();
    assert_eq!((on_battlefield(&s, "Treasure Token"), on_battlefield(&s, "Pick-a-Beeble")), (4, 0));
    assert_eq!(
        (on_battlefield(&s, "Clown Extruder"), junkyard(&s)),
        (1, vec!["Pick-a-Beeble".into()])
    );
}
// A copy has the same numbers lit up. Without its abilities there is no visit ability, but it has
// been visited. [CR 718.1, 707.2]
#[test]
fn copies_of_attractions() {
    let s = scene().battlefield(A, "Clown Extruder (3 6); Fan").hand(A, "Twin; Hush");
    let mut s = s.library(A, "9 Forest").start(A, Draw);
    s.cast_at(A, "Twin", "Clown Extruder").resolve().cast_at(A, "Hush", "Clown Extruder").resolve();
    s.dice(6, &[3]).to(PrecombatMain);
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::Choose(0));
    }
    assert_eq!(s.stack().len(), 3);
}

// ---- The junkyard ----

// Instead of a graveyard, a hand, or a library. [CR 718.6, 718.6a]
#[test]
fn attractions_go_to_the_junkyard() {
    for spell in ["Smash", "Repulse", "Bury"] {
        let s = scene().battlefield(A, "Clown Extruder (3 6); Mourner; Fan").hand(A, spell);
        let mut s = s.library(A, "9 Forest").start(A, Draw);
        s.cast_at(A, spell, "Clown Extruder").resolve();
        assert_eq!((junkyard(&s), deck_size(&s, A)), (vec!["Clown Extruder".to_string()], 0));
        assert!(s.names(A, Zone::Library).iter().all(|n| n == "Forest"));
        // It hasn't been put into a graveyard, everybody sees it, and it does nothing there.
        assert!(s.stack().is_empty());
        assert_eq!(s.game.observe(B).command.len(), 1);
        s.to(PrecombatMain);
        assert!(s.stack().is_empty());
        let token =
            scene().battlefield(A, "Clown Extruder (3 6)").hand(A, &format!("Twin; {spell}"));
        let mut s = token.start(A, Upkeep);
        s.cast_at(A, "Twin", "Clown Extruder").resolve();
        s.cast_at(A, spell, "Clown Extruder#2").resolve();
        // A token has no card back.
        assert!(junkyard(&s).is_empty());
    }
}
// The owner chooses among replacement effects. In exile it stays. [CR 718.6, 616.1]
#[test]
fn exiled_or_junked() {
    for (first, zone) in [(0, Zone::Exile), (1, Zone::Command)] {
        let s = scene().battlefield(A, "Clown Extruder").battlefield(B, "Void").hand(B, "Smash");
        let mut s = s.start(A, Upkeep);
        s.cast_at(B, "Smash", "Clown Extruder").pass().pass();
        s.expects(A, Reason::Replacement);
        let from_void = |c: &Choice| {
            matches!(c, Choice::Replace { source, .. }
            if *source == s.permanent("Void"))
        };
        let options = s.options();
        let i = options.iter().position(|c| from_void(c) == (first == 0)).unwrap();
        s.answer(Answer::Choose(i));
        assert_eq!(s.names(A, zone), ["Clown Extruder"]);
    }
}
#[test]
fn a_robot_at_the_gate() {
    for mode in [0, 1] {
        let s = scene().battlefield(A, "5 Swamp").battlefield(B, "Clown Extruder");
        let s = s.attractions(A, "Trash Bin").hand(A, "Draconian Gate-Bot");
        let mut s = s.start(A, PrecombatMain);
        s.cast_and_resolve(A, "Draconian Gate-Bot").mode(mode);
        if mode == 1 {
            s.target(&["Clown Extruder"]);
        }
        s.resolve();
        assert_eq!(on_battlefield(&s, "Trash Bin"), 1 - mode);
        assert_eq!(s.names(B, Zone::Battlefield).len(), 1 - mode);
    }
}

// ---- Other games ----

// All Attractions a player owns are in their deck in the new game. [CR 728.2, 718.2]
#[test]
fn restarting_with_attractions() {
    let s = scene().attractions(A, "Trash Bin; Fortune Teller").battlefield(A, "Clown Extruder");
    let s = s.exile(A, "Spinny Ride").library(A, "20 Forest").library(B, "20 Forest");
    let mut s = s.hand(A, "Open; Start Over; Smash").start(A, Upkeep);
    s.dice(6, &[1]).to(PrecombatMain);
    s.cast(A, "Open").resolve().cast_at(A, "Smash", "Trash Bin").resolve();
    s.cast(A, "Start Over").resolve();
    assert_eq!((deck_size(&s, A), junkyard(&s).len()), (4, 0));
    assert_eq!(s.names(A, Zone::Library).len() + s.names(A, Zone::Hand).len(), 23);
}
// The decks go along into a subgame, and what lies face up doesn't. [CR 730.2a, 730.5a]
#[test]
fn attractions_in_a_subgame() {
    let s = scene().attractions(A, "Trash Bin; Fortune Teller; Spinny Ride");
    let s = s.library(A, "20 Forest").library(B, "20 Forest").battlefield(A, "Clown Extruder");
    let mut s = s.hand(A, "Open; Smash; Smaller Game").start(A, Upkeep);
    s.dice(6, &[1]).to(PrecombatMain);
    s.cast(A, "Open").resolve().cast_at(A, "Smash", "Trash Bin").resolve();
    s.cast(A, "Smaller Game").pass().pass();
    assert!(s.game.observe(A).main.is_some());
    assert_eq!((deck_size(&s, A), junkyard(&s).len()), (2, 0));
    s.game.concede(B);
    s.game.run();
    assert!(s.game.observe(A).main.is_none());
    assert_eq!((deck_size(&s, A), junkyard(&s)), (2, vec!["Trash Bin".to_string()]));
    assert_eq!(on_battlefield(&s, "Clown Extruder"), 1);
}
