//! Archenemy. CR 314, 701.32, 701.33, 904.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{Deck, card::Keyword, commanders::CommanderGame, event::Event, state::Attacks};

const CARDS: &str = r#"[
  (name: "Grab", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Command)]), to: Hand)])]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: SetInMotion, who: Players)])]),
  (name: "Abandon All", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Abandon, what: All([In(Command)]))])]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Poison", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [PutCounters(kind: "poison", on: Target(0), count: N(10))])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
  (name: "Small World", supertypes: [Ongoing], types: [Scheme], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(1), toughness: N(1))])]),
  (name: "Large World", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(3), toughness: N(3))])]),
  (name: "Lever", supertypes: [Ongoing], types: [Scheme], abilities: [
    Activated(cost: [Mana("{0}")], per_turn: 1, body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Witness", types: [Enchantment], abilities: [
    Triggered(when: Does(act: SetInMotion, who: Players), body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: Does(act: Abandon, who: Players), body: (effects: [GainLife(who: You, amount: N(10))]))]),
]"#;
/// Played like this, but without anything automatic.
fn scene_like(n: usize, rules: Config) -> Scenario {
    let change = |c: &mut Config| {
        let Config { teams, archenemies, shared_turns, shared_life, commander, .. } = rules;
        *c = Config { teams, archenemies, shared_turns, shared_life, commander, ..c.clone() };
    };
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for p in [A, B, C].into_iter().take(n) {
        s = s.library(p, "20 Wastes");
    }
    s
}
/// A is the archenemy of B and C.
fn scene() -> Scenario {
    scene_like(3, Config::archenemy(2))
}
fn face_up(s: &Play) -> Vec<String> {
    s.game.command().iter().map(|o| s.name(*o)).collect()
}
fn deck_size(s: &Play) -> usize {
    s.game.observe(B).players[0].scheme_deck_size
}
/// The names in the scheme deck, the top one first.
fn deck(s: &Play) -> Vec<String> {
    s.names(A, Zone::Schemes).into_iter().rev().collect()
}
fn count(s: &Play, name: &str) -> usize {
    s.names(A, Zone::Battlefield).iter().filter(|n| *n == name).count()
}
fn stats(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
/// What has triggered goes on the stack in the order in which it is offered.
fn stack_all(s: &mut Play) -> &mut Play {
    while s.decision().reason == Reason::TriggerOrder {
        let first = s.options()[0];
        s.choose(first);
    }
    s
}
/// Everything on the stack resolves.
fn finish(s: &mut Play) {
    while !stack_all(s).stack().is_empty() {
        s.resolve();
    }
}

// ---- Setup ----

// The archenemy goes first and has 40 life; the others are a team that shares its turns.
// [CR 103.1b, 103.4e, 119.1e, 314.1, 408.3, 904.1, 904.2, 904.2a, 904.2b, 904.3, 904.5, 904.6]
#[test]
fn starting_a_game() {
    for others in [1, 2] {
        // Whoever the settings say would begin.
        let rules = Config::archenemy(others);
        let s = scene_like(others + 1, Config { first: First::Player(B), ..rules });
        let mut s = s.schemes(A, "20 Roots of All Evil").new_game();
        for p in [A, B, C].into_iter().take(others + 1) {
            assert_eq!(
                (s.life(p), s.names(p, Zone::Hand).len()),
                (if p == A { 40 } else { 20 }, 7)
            );
            if p == B && others == 2 {
                s.expects(B, Reason::TeamOrder).choose(Choice::Player(B));
            }
            s.yes_no(p, Reason::Mulligan, false);
        }
        assert_eq!((s.game.turn().active, deck_size(&s)), (A, 20));
        assert!(!s.game.is_active(B));
        s.to(PrecombatMain).resolve().play_land(A, "Wastes").to_turn(B, Upkeep);
        assert_eq!(s.game.is_active(C), others == 2);
    }
}
// [CR 904.2, 904.2a, 904.3, 904.12b, 701.32a]
#[test]
fn who_can_be_the_archenemy() {
    let with = |rules: Config, schemes: PlayerId| {
        let n = rules.teams.len().max(3);
        let mut decks = vec![Deck::default(); n];
        let card = CardDb::fixtures().get("Roots of All Evil").unwrap().clone();
        decks[schemes.index()].schemes = vec![card; 20];
        mtg_engine::Game::new(rules, decks).is_ok()
    };
    assert!(with(Config::archenemy(3), A) && !with(Config::archenemy(3), B));
    assert!(with(Config::supervillain_rumble(3), B));
    assert!(!with(Config::default(), A));
    let team = |teams: &[u8]| Config { teams: teams.to_vec(), ..Config::archenemy(2) };
    assert!(with(team(&[0, 1, 1]), A) && !with(team(&[0, 0, 1]), A) && !with(team(&[0, 1, 2]), A));
    let two = Config { archenemies: vec![A, B], ..Config::default() };
    assert!(!with(two, A));
    // And no other cards.
    let odd = Deck {
        schemes: vec![CardDb::fixtures().get("Memnite").unwrap().clone()],
        ..Deck::default()
    };
    let decks = vec![odd, Deck::default(), Deck::default()];
    assert!(mtg_engine::Game::new(Config::archenemy(2), decks).is_err());
}

// ---- Setting schemes in motion ----

// As the first main phase of each of their turns begins, before anything else. What has triggered
// goes on the stack, and once that is over, the scheme goes to the bottom of the deck.
// [CR 109.4f, 314.2, 314.4, 314.5, 314.6, 505.3, 701.32, 701.32b, 703.4e, 704.6e, 904.4, 904.7]
// [CR 904.8, 904.9, 904.10]
#[test]
fn a_scheme_each_turn() {
    let s =
        scene().schemes(A, "The Iron Guardian Stirs; Roots of All Evil; Look Skyward and Despair");
    let mut s = s.battlefield(A, "History of Benalia").start(A, Upkeep);
    assert_eq!((deck_size(&s), face_up(&s).len()), (3, 0));
    s.to(Draw);
    assert!(face_up(&s).is_empty());
    s.to(PrecombatMain);
    // Before the lore counter is put on the Saga.
    let set = |e: &Event| matches!(e, Event::Move(m) if m.to == Zone::Command);
    let lore = |e: &Event| matches!(e, Event::PutCounters { .. });
    let first = |is: &dyn Fn(&Event) -> bool| s.batches().position(|b| b.iter().any(is)).unwrap();
    assert!(first(&set) < first(&lore));
    let view = s.game.observe(C);
    assert_eq!(
        (&*view.command[0].chars.name, view.command[0].controller),
        ("The Iron Guardian Stirs", Some(A))
    );
    assert_eq!(view.command[0].owner, A);
    stack_all(&mut s);
    assert_eq!((deck_size(&s), s.stack().len()), (2, 2));
    // It stays as long as its ability is on the stack.
    s.resolve();
    let left = s.stack().iter().any(|n| n.starts_with("The Iron"));
    assert_eq!(face_up(&s).len(), usize::from(left));
    finish(&mut s);
    assert_eq!((count(&s, "Golem Token"), face_up(&s).len(), deck_size(&s)), (1, 0, 3));
    assert_eq!(deck(&s)[2], "The Iron Guardian Stirs");
    // Everybody saw where it went, and nobody knows the others.
    let known = |s: &Play, p: PlayerId| {
        let is = |o: &&ObjId| s.game.object(**o).unwrap().known_by.contains(p);
        s.game.zone(Zone::Schemes, A).iter().filter(is).count()
    };
    assert_eq!((known(&s, A), known(&s, B)), (1, 1));
    // Not in the second main phase, nor in the turn of the others.
    s.to(PostcombatMain);
    assert_eq!(deck_size(&s), 3);
    s.to_turn(B, PrecombatMain);
    assert_eq!((s.stack().len(), deck_size(&s)), (0, 3));
    s.to_turn(A, PrecombatMain);
    finish(&mut s);
    assert_eq!(count(&s, "Saproling Token"), 5);
}
// It goes even if the ability was countered, and a scheme that did nothing goes at once.
// [CR 314.6, 704.6e, 904.10]
#[test]
fn schemes_without_any_effect() {
    let plain = r#"[(name: "Mere Threat", types: [Scheme])]"#;
    let s = scene().define(plain).schemes(A, "Mere Threat; Roots of All Evil");
    let mut s = s.battlefield(A, "Witness").start(A, Draw);
    s.to(PrecombatMain);
    assert_eq!((s.stack(), face_up(&s).len()), (vec!["Witness ability".to_string()], 0));
    assert_eq!(deck(&s), ["Roots of All Evil", "Mere Threat"]);
}
// "This scheme deals damage": the source is the scheme. [CR 109.2d, 314.7]
#[test]
fn this_scheme() {
    let s =
        scene().schemes(A, "There Is No Refuge; Roots of All Evil").battlefield(B, "Hill Giant");
    let mut s = s.start(A, Draw);
    s.to(PrecombatMain).expects(A, Reason::Targets).target(&["Hill Giant"]);
    let scheme = s.game.command()[0];
    s.resolve();
    let dealt = |e: &Event| matches!(e, Event::Damage { source, .. } if *source == scheme);
    assert!(s.batches().any(|b| b.iter().any(dealt)));
    assert_eq!((s.names(B, Zone::Graveyard).len(), count(&s, "Horror Token")), (1, 1));
}
// Only an archenemy does it, in an Archenemy game. [CR 314.1, 701.32a, 904.8]
#[test]
fn only_the_archenemy() {
    let s = scene().schemes(A, "Look Skyward and Despair").battlefield(C, "Witness");
    let mut s = s.hand(B, "Again").start(B, PrecombatMain);
    s.cast_and_resolve(B, "Again");
    assert_eq!((s.life(C), s.stack().len()), (20, 2)); // One scheme, and one Witness ability.
    finish(&mut s);
    assert_eq!((s.life(C), count(&s, "Dragon Token")), (21, 1));
    // An empty deck gives nothing.
    let mut s = scene().hand(A, "Again").battlefield(A, "Witness").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Again");
    assert!(s.stack().is_empty());
}
// "Schemes can't be set in motion." [CR 101.2, 701.32]
#[test]
fn schemes_that_cannot_be_set_in_motion() {
    let truce =
        r#"[(name: "Truce", types: [Enchantment], abilities: [Cant(what: Do(SetInMotion))])]"#;
    let s = scene().define(truce).schemes(A, "2 Roots of All Evil").battlefield(B, "Truce");
    let mut s = s.battlefield(A, "Witness").hand(A, "Again").start(A, Draw);
    s.to(PrecombatMain).cast_and_resolve(A, "Again");
    assert_eq!((s.stack().len(), face_up(&s).len(), deck_size(&s)), (0, 0, 2));
}
// Three schemes instead of one are set in motion one at a time. [CR 701.32c]
#[test]
fn several_schemes() {
    let schemes = "Plots That Span Centuries; Roots of All Evil; Look Skyward and Despair; \
                   The Iron Guardian Stirs; This World Belongs to Me";
    let mut s = scene().schemes(A, schemes).battlefield(A, "Witness").start(A, Draw);
    s.to(PrecombatMain);
    finish(&mut s);
    assert_eq!(s.life(A), 41);
    s.to_turn(A, PrecombatMain);
    let does = |e: &Event| match e {
        Event::Did { act: mtg_engine::actions::Act::SetInMotion, what, .. } => what.len(),
        _ => 0,
    };
    let each: Vec<usize> =
        s.batches().map(|b| b.iter().map(does).sum()).filter(|n| *n > 0).collect();
    assert_eq!(each, [1, 1, 1, 1]);
    assert_eq!((face_up(&s).len(), deck_size(&s)), (3, 2));
    finish(&mut s);
    assert_eq!(
        (count(&s, "Saproling Token"), count(&s, "Dragon Token"), count(&s, "Golem Token")),
        (5, 1, 1)
    );
    assert_eq!((s.life(A), deck_size(&s)), (44, 5));
    // Only the next time.
    s.to_turn(A, PrecombatMain);
    assert_eq!(face_up(&s), ["This World Belongs to Me"]);
}

// ---- Ongoing schemes ----

// They stay until something has them abandoned. [CR 205.4h, 314.4, 701.33, 701.33b, 904.8, 904.11]
// [CR 400.9]
#[test]
fn ongoing_schemes() {
    let s = scene().schemes(A, "The Very Soil Shall Shake; Roots of All Evil");
    let mut s = s.battlefield(A, "Memnite; Witness").hand(B, "Kill").start(A, Draw);
    s.to(PrecombatMain);
    finish(&mut s);
    assert_eq!(
        (face_up(&s), stats(&s, "Memnite")),
        (vec!["The Very Soil Shall Shake".to_string()], (3, 3))
    );
    assert!(s.game.chars(s.permanent("Memnite")).has(Keyword::Trample));
    s.to_turn(A, PrecombatMain);
    assert_eq!(face_up(&s), ["The Very Soil Shall Shake", "Roots of All Evil"]);
    finish(&mut s);
    assert_eq!(face_up(&s), ["The Very Soil Shall Shake"]);
    let life = s.life(A);
    let before = s.game.command()[0];
    s.cast_at(B, "Kill", "Memnite").resolve();
    assert_eq!(s.stack(), ["The Very Soil Shall Shake ability"]);
    s.resolve();
    assert_eq!((face_up(&s).len(), stats(&s, "Saproling Token")), (0, (1, 1)));
    // It is a new object there, on the bottom.
    assert_eq!(deck(&s), ["Roots of All Evil", "The Very Soil Shall Shake"]);
    assert!(!s.game.zone(Zone::Schemes, A).contains(&before));
    finish(&mut s);
    assert_eq!(s.life(A), life + 10);
}
// Others can't be abandoned. [CR 701.33a]
#[test]
fn only_ongoing_schemes_are_abandoned() {
    let s =
        scene().schemes(A, "Roots of All Evil; Look Skyward and Despair").battlefield(A, "Witness");
    let mut s = s.hand(A, "Abandon All").start(A, Draw);
    stack_all(s.to(PrecombatMain)).cast_and_resolve(A, "Abandon All");
    assert_eq!((face_up(&s), deck_size(&s)), (vec!["Roots of All Evil".to_string()], 1));
    finish(&mut s);
    assert_eq!(s.life(A), 41);
}
// A scheme that is face up already can be set in motion again. [CR 701.32b]
#[test]
fn setting_a_scheme_in_motion_again() {
    let s = scene().schemes(A, "My Laughter Echoes; Roots of All Evil; Look Skyward and Despair");
    let mut s = s.start(A, Draw);
    s.to(PrecombatMain);
    assert_eq!(face_up(&s), ["My Laughter Echoes"]);
    s.to_turn(A, PrecombatMain);
    s.trigger("Roots of All Evil");
    s.pass().pass().pass();
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::YesNo(true));
    }
    assert_eq!(s.stack().last().unwrap(), "Roots of All Evil ability");
    finish(&mut s);
    assert_eq!((count(&s, "Saproling Token"), face_up(&s).len()), (10, 0));
}
// Activated abilities work there too, for whoever controls the scheme.
// [CR 113.6p, 314.4, 314.5, 904.7, 904.8]
#[test]
fn activated_abilities() {
    let mut s = scene().schemes(A, "Lever").start(A, Draw);
    s.to(PrecombatMain);
    let pull = Choice::Activate { obj: s.game.command()[0], ability: 0 };
    s.choose(pull);
    while s.decision().reason != Reason::Priority {
        s.pay();
    }
    s.resolve();
    assert_eq!(s.life(A), 41);
    s.to_turn(B, PrecombatMain).priority(B);
    assert!(!s.options().contains(&pull));
}
// The timestamp is from when it was turned face up. [CR 613.7h]
#[test]
fn timestamps() {
    let s = scene().schemes(A, "Small World").battlefield(A, "Memnite; Large World");
    let mut s = s.start(A, Draw);
    assert_eq!(stats(&s, "Memnite"), (3, 3));
    s.to(PrecombatMain);
    assert_eq!(stats(&s, "Memnite"), (1, 1));
}
// [CR 314.2, 400.4b, 904.4]
#[test]
fn never_leaving() {
    let s = scene().schemes(A, "Small World; Roots of All Evil").hand(A, "Grab").start(A, Draw);
    let mut s = s;
    s.to(PrecombatMain).cast_and_resolve(A, "Grab");
    assert_eq!((face_up(&s), deck_size(&s)), (vec!["Small World".to_string()], 1));
}

// ---- Other games ----

// Scheme decks go into a subgame, and those that lie face up don't. [CR 730.2a, 730.5a]
#[test]
fn subgames() {
    let s = scene().schemes(A, "Small World; 9 Roots of All Evil").hand(A, "Smaller Game");
    let mut s = s.start(A, Draw);
    s.to(PrecombatMain).cast(A, "Smaller Game").pass().pass().pass().expects(A, Reason::Mulligan);
    assert_eq!((s.life(A), s.life(B), deck_size(&s), face_up(&s).len()), (40, 20, 9, 0));
    for p in [A, B, C] {
        if p == B {
            s.expects(B, Reason::TeamOrder).choose(Choice::Player(B));
        }
        s.yes_no(p, Reason::Mulligan, false);
    }
    s.to(PrecombatMain);
    assert_eq!((deck_size(&s), face_up(&s).len()), (8, 1));
    s.game.concede(A);
    s.game.run();
    assert_eq!((deck_size(&s), face_up(&s)), (9, vec!["Small World".to_string()]));
}
// All of them are in the deck again. [CR 728.2]
#[test]
fn restarting() {
    let s = scene().schemes(A, "Small World; 9 Roots of All Evil").hand(B, "Start Over");
    let mut s = s.start(A, Draw);
    s.to_turn(B, PrecombatMain).cast(B, "Start Over").pass().pass().pass();
    assert_eq!((s.life(A), s.life(B), deck_size(&s), face_up(&s).len()), (40, 20, 10, 0));
}

// Everybody is an archenemy and plays for themselves. [CR 904.12, 904.12a, 904.12b, 904.12c]
#[test]
fn supervillain_rumble() {
    let s = scene_like(3, Config::supervillain_rumble(3));
    let s = s.schemes(A, "20 Look Skyward and Despair").schemes(B, "20 The Iron Guardian Stirs");
    let mut s = s.new_game();
    // The starting player is determined as usual.
    s.expects(A, Reason::Mulligan);
    for p in [A, B, C] {
        assert_eq!(s.life(p), 40);
        s.yes_no(p, Reason::Mulligan, false);
    }
    s.to(PrecombatMain).resolve().play_land(A, "Wastes");
    s.to_turn(B, PrecombatMain).resolve();
    assert_eq!(
        (count(&s, "Dragon Token"), s.names(B, Zone::Battlefield)),
        (1, vec!["Golem Token".to_string()])
    );
    let rules = Config::supervillain_rumble(3);
    assert_eq!((rules.attacks, rules.teams.len(), rules.ranges.len()), (Attacks::Several, 0, 0));
    let starts = |seed| {
        let g = mtg_engine::Game::new(Config { seed, ..rules.clone() }, vec![Deck::default(); 3]);
        g.unwrap().run().unwrap().player
    };
    let all: std::collections::BTreeSet<_> = (0..20).map(starts).collect();
    assert_eq!(all.len(), 3);
}

// The archenemy starts with 60 life, and the others share 60. They don't share poison counters.
// [CR 904.13, 904.13a, 904.13b, 904.13c]
#[test]
fn archenemy_commander() {
    let s = scene_like(3, Config::archenemy_commander(2)).commander(A, "Isamaru, Hound of Konda");
    let s = s.schemes(A, "10 Look Skyward and Despair").hand(B, "2 Poison").life(A, 60);
    let mut s = s.start(A, Draw);
    assert_eq!((s.life(A), s.life(B), s.life(C)), (60, 60, 60));
    s.to(PrecombatMain).resolve();
    s.to_turn(A, BeginCombat).to(DeclareAttackers).attack_at(&[("Dragon Token", "B")]);
    s.to(PostcombatMain);
    assert_eq!((s.life(B), s.life(C)), (55, 55));
    let counters =
        |s: &Play, p: usize| -> u32 { s.game.observe(A).players[p].counters.values().sum() };
    s.cast_at(B, "Poison", "A").resolve();
    // Ten are enough for the archenemy.
    assert!(matches!(s.result(), Some(GameResult::TeamWin(all)) if *all == [B, C]));

    let s = scene_like(3, Config::archenemy_commander(2)).hand(B, "Poison");
    let mut s = s.start(A, Draw);
    s.cast_at(B, "Poison", "C");
    assert_eq!(counters(&s, 1), 0);
    s.resolve();
    assert_eq!((counters(&s, 1), counters(&s, 2)), (0, 10));
    assert!(matches!(s.result(), Some(GameResult::TeamWin(all)) if *all == [A]));
    // In a new game as well.
    let s = scene_like(3, Config::archenemy_commander(2)).new_game();
    assert_eq!((s.life(A), s.life(B)), (60, 60));
    assert_eq!(Config::archenemy_commander(2).commander, Some(CommanderGame::Commander));
}
