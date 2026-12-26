//! Flipping coins and rolling dice. CR 705, 706.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    event::Event,
    types::{CounterKind, ManaType},
};

const CARDS: &str = r#"[
  (name: "Flip", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [FlipCoin(slot: "won"), GainLife(who: You, amount: Stored("won"))])]),
  (name: "Three Coins", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [FlipCoin(count: N(3), slot: "won"), GainLife(who: You, amount: Stored("won"))])]),
  (name: "Look at Heads", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [FlipCoin(uncalled: true, slot: "won"),
      GainLife(who: You, amount: Stored("won"))])]),
  (name: "All Flip", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [FlipCoin(who: Players, slot: "won"),
      GainLife(who: Slot("won"), amount: N(5))])]),
  (name: "Sore Loser", types: [Enchantment], abilities: [
    Triggered(when: Flips(who: You, won: false), body: (effects: [LoseLife(who: You, amount: N(1))])),
    Triggered(when: Flips(who: You), body: (effects: [LoseLife(who: Opponents, amount: N(1))]))]),
  (name: "Roll", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [RollDice(sides: 6, slot: "roll"), GainLife(who: You, amount: Stored("roll"))])]),
  (name: "Add Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [RollDice(sides: 6, count: N(2), plus: N(2), slot: "roll"),
      GainLife(who: You, amount: Stored("roll"))])]),
  (name: "All Roll", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [RollDice(who: Players, sides: 6, slot: "roll"),
      GainLife(who: You, amount: Stored("roll"))])]),
  (name: "No Dice", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [RollDice(sides: 6, count: N(0), slot: "roll"),
      GainLife(who: You, amount: Stored("roll"))])]),
  (name: "Loaded Table", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [RollDice(sides: 6, slot: "roll"), Table(of: Stored("roll"), rows: [
      (to: 1, does: [GainLife(who: You, amount: N(100))]),
      (from: 3, to: 4, does: [GainLife(who: You, amount: N(10))]),
      (from: 6, does: [GainLife(who: You, amount: N(1))])])])]),
  (name: "Second Chance", types: [Enchantment], abilities: [
    AfterRoll(cost: [Mana("{1}")], reroll: true, once: true)]),
  (name: "Turn Back", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Hopeful Rock", types: [Artifact], abilities: [
    Activated(cost: [Tap], body: (effects: [FlipCoin(slot: "won"), AddManaOf(choices: AnyColor)])),
    Activated(cost: [Tap], body: (effects: [
      RollDice(sides: 6, slot: "roll"), AddManaOf(choices: AnyColor)]))]),
  (name: "Pricey", mana_cost: "{5}", types: [Artifact]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn treasures(s: &Play, p: PlayerId) -> usize {
    s.names(p, Zone::Battlefield).iter().filter(|n| *n == "Treasure Token").count()
}
fn size(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
/// Add this to the result of the only die there is, or roll it again.
fn change(s: &mut Play, by: i32) {
    let is = |c: &Choice| matches!(c, Choice::AfterRoll { change, .. } if *change == by);
    let c = s.options().into_iter().find(is).expect("offered");
    s.choose(c);
}

// ---- Coins ----

// The player who flips calls it, and wins or loses. [CR 705.1, 705.2]
#[test]
fn an_extra_turn_for_winning() {
    for won in [true, false] {
        let s = Scenario::new().battlefield(A, "Island; 2 Mountain").hand(A, "Stitch in Time");
        let mut s = s.library(A, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
        s.cast(A, "Stitch in Time").coins(&[won]).resolve();
        s.to(End).to(Upkeep);
        assert_eq!(s.game.turn().active, if won { A } else { B });
    }
}
// Both sides are equally likely. [CR 705.1]
#[test]
fn a_fair_coin() {
    let mut won = 0;
    for seed in 0..400 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS).hand(A, "Flip");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Flip").resolve();
        won += s.life(A) - 20;
    }
    assert!((160..=240).contains(&won), "{won}");
}
// [CR 705.2]
#[test]
fn abilities_that_trigger_on_flips() {
    let s = scene().battlefield(A, "Sore Loser; Tavern Scoundrel").battlefield(B, "Sore Loser");
    let mut s = s.hand(A, "2 Flip; Look at Heads").start(A, PrecombatMain);
    s.cast(A, "Flip").coins(&[true]).resolve();
    s.trigger("Sore Loser"); // "Whenever you flip", and winning.
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!((s.life(A), s.life(B), treasures(&s, A)), (21, 19, 2));
    s.cast(A, "Flip").coins(&[false]).resolve();
    s.answer(Answer::Choose(0)).resolve().resolve();
    assert_eq!((s.life(A), s.life(B), treasures(&s, A)), (20, 18, 2));
    // Nobody wins or loses if only heads and tails matter.
    s.cast(A, "Look at Heads").coins(&[false]).resolve();
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 17));
}
// Each player flips a coin, and only for themself. [CR 705.2]
#[test]
fn everybody_flips() {
    let s = scene().battlefield(B, "Sore Loser").hand(A, "All Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "All Flip").coins(&[true, false]).resolve();
    assert_eq!((s.life(A), s.life(B)), (25, 20));
    s.expects(B, Reason::TriggerOrder);
}
// [CR 705.2]
#[test]
fn heads_and_tails() {
    let s = Scenario::new().battlefield(A, "5 Mountain; Hill Giant").hand(A, "Goblin Assassin");
    let mut s = s.battlefield(B, "Memnite").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Goblin Assassin").coins(&[true, false]).resolve();
    assert!(s.names(B, Zone::Battlefield).is_empty());
    assert_eq!(s.names(A, Zone::Graveyard).len(), 0);
}
// "Take an extra turn after this one for each coin that comes up heads." [CR 705.2]
#[test]
fn five_coins() {
    let s = Scenario::new().battlefield(A, "Ral Zarek (7 loyalty)").library(A, "9 Forest");
    let mut s = s.library(B, "9 Forest").start(A, PrecombatMain);
    s.activate_nth("Ral Zarek", 1).coins(&[true, false, true, false, false]).resolve();
    for player in [A, A, B] {
        s.to(End).to(Upkeep);
        assert_eq!(s.game.turn().active, player);
    }
}
// [CR 705.2]
#[test]
fn flipping_until_one_is_lost() {
    let s = Scenario::new().battlefield(A, "Mirror March; Memnite; 2 Swamp");
    let mut s = s.hand(A, "Walking Corpse").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walking Corpse").coins(&[true, true, false]).resolve();
    let bears = |s: &Play| {
        s.names(A, Zone::Battlefield).iter().filter(|n| n.contains("Walking Corpse")).count()
    };
    assert_eq!(bears(&s), 3);
    s.to(End).resolve();
    assert_eq!(bears(&s), 1);
}
// Two coins are flipped and one is ignored: with two of them, four coins and three. The one that
// is ignored doesn't count as won or lost. [CR 705.2]
#[test]
fn two_coins_for_one() {
    let s = scene().battlefield(A, "Krark's Thumb; Sore Loser").hand(A, "4 Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Flip").coins(&[false, true]).pass().pass();
    s.yes_no(A, Reason::KeepCoin, true);
    assert_eq!((s.life(A), s.stack().len()), (21, 1));
    s.resolve();
    s.cast(A, "Flip").coins(&[true, false]).pass().pass();
    s.yes_no(A, Reason::KeepCoin, false);
    s.expects(A, Reason::TriggerOrder).answer(Answer::Choose(0));
    assert_eq!((s.life(A), s.stack().len()), (21, 2));
    s.resolve().resolve();
    assert_eq!(s.life(A), 20);
    // There is nothing to choose if they are the same.
    s.cast(A, "Flip").coins(&[true, true]).resolve();
    assert_eq!((s.life(A), s.stack().len()), (21, 1));
    s.resolve();
    s.cast(A, "Flip").coins(&[false, false]).resolve().answer(Answer::Choose(0));
    assert_eq!((s.life(A), s.stack().len()), (21, 2));
}
#[test]
fn the_thumb_and_several_coins() {
    let s = scene().battlefield(A, "Krark's Thumb").hand(A, "Three Coins").hand(B, "Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Three Coins").coins(&[true, true, false, true, true, false]).pass().pass();
    s.yes_no(A, Reason::KeepCoin, true).yes_no(A, Reason::KeepCoin, false);
    assert_eq!(s.life(A), 22);
    // It is only about its controller's.
    s.cast(B, "Flip").coins(&[true, false]).resolve();
    assert_eq!(s.life(B), 21);
}
// The coins come up heads and are won, whatever they were: the first time in each turn.
// [CR 705.3]
#[test]
fn a_two_headed_coin() {
    let s = scene().battlefield(A, "Edgar, King of Figaro").hand(A, "2 Three Coins; Look at Heads");
    let mut s = s.library(A, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
    let none = [false; 3];
    s.cast(A, "Three Coins").coins(&none).resolve();
    assert_eq!(s.life(A), 23);
    s.cast(A, "Three Coins").coins(&none).resolve();
    assert_eq!(s.life(A), 23);
    s.to_turn(B, Upkeep);
    s.priority(A);
    s.cast(A, "Look at Heads").coins(&none).resolve();
    assert_eq!(s.life(A), 24);
}
// An action with a coin or a die in it can't be taken back, or a player could try again.
// [CR 734.1]
#[test]
fn chance_is_not_taken_back() {
    for n in [0, 1] {
        let s = scene().battlefield(A, "Hopeful Rock").hand(A, "Pricey").start(A, PrecombatMain);
        let mut s = s;
        s.activate_nth("Hopeful Rock", n);
        assert!(s.tapped("Hopeful Rock"), "{n}");
    }
}

// ---- Dice ----

// [CR 706.1, 706.1a, 706.2, 706.4]
#[test]
fn as_many_treasures_as_the_result() {
    let mut s = Scenario::new().battlefield(A, "Ancient Copper Dragon").start(A, PrecombatMain);
    s.attack(&["Ancient Copper Dragon"]).to(CombatDamage).dice(20, &[17]).resolve();
    assert_eq!(treasures(&s, A), 17);
}
// Each of the outcomes is equally likely. [CR 706.1a]
#[test]
fn a_fair_die() {
    let mut seen = [0; 6];
    for seed in 0..600 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS).hand(A, "Roll");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Roll").resolve();
        seen[s.life(A) as usize - 21] += 1;
    }
    assert!(seen.iter().all(|n| (65..=135).contains(n)), "{seen:?}");
}
// What the instruction adds is part of the result, but not of the natural result. [CR 706.2]
#[test]
fn natural_results_and_modifiers() {
    let s = scene().battlefield(A, "Vexing Puzzlebox").hand(A, "Add Two; No Dice; All Roll");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Add Two").dice(6, &[1, 4]).resolve();
    assert_eq!(s.life(A), 29);
    let rolled: Vec<_> = s
        .batches()
        .flatten()
        .filter_map(|e| match e {
            Event::Die { natural, result, sides: 6, .. } => Some((*natural, *result)),
            _ => None,
        })
        .collect();
    assert_eq!(rolled, [(1, 3), (4, 6)]);
    // It triggers once for both, and the result is what they are together.
    s.resolve();
    let charge = |s: &Play| {
        let box_ = s.game.object(s.permanent("Vexing Puzzlebox")).unwrap();
        box_.counters.get(&CounterKind::new("charge")).copied().unwrap_or(0)
    };
    assert_eq!((charge(&s), s.stack().len()), (9, 0));
    // No dice are no roll.
    s.cast(A, "No Dice").resolve();
    assert_eq!((s.life(A), s.stack().len()), (29, 0));
    // Only their own dice count for it.
    s.cast(A, "All Roll").dice(6, &[2, 5]).resolve().resolve();
    assert_eq!(charge(&s), 11);
}
// It can add mana and has no target, so it is a mana ability, and rolls at once. [CR 706.3b]
#[test]
fn rolling_for_a_mana_ability() {
    let mut s = Scenario::new().battlefield(A, "Vexing Puzzlebox").start(A, PrecombatMain);
    s.dice(20, &[12]).activate("Vexing Puzzlebox").choose(Choice::Mana(ManaType::Blue));
    assert_eq!(s.mana(A), [ManaType::Blue]);
    assert_eq!(s.stack(), ["Vexing Puzzlebox ability"]);
}
// [CR 706.3, 706.3a, 706.3b]
#[test]
fn a_results_table() {
    for (roll, n) in [(1, 1), (9, 1), (10, 2), (19, 2), (20, 3)] {
        let mut s = Scenario::new().battlefield(A, "Hoarding Ogre").start(A, PrecombatMain);
        s.attack(&["Hoarding Ogre"]).dice(20, &[roll]).resolve();
        assert_eq!(treasures(&s, A), n, "{roll}");
    }
    // There may be results for which it says nothing.
    for (roll, life) in [(1, 120), (2, 20), (3, 30), (4, 30), (5, 20), (6, 21)] {
        let mut s = scene().hand(A, "Loaded Table").start(A, PrecombatMain);
        s.cast(A, "Loaded Table").dice(6, &[roll]).resolve();
        assert_eq!(s.life(A), life, "{roll}");
    }
}
// "15+", with a modifier. [CR 706.2, 706.3a]
#[test]
fn a_row_without_an_end() {
    for (roll, first) in [(12, false), (13, true), (20, true)] {
        let s = Scenario::new().battlefield(A, "4 Island").library(A, "9 Forest");
        let mut s = s.hand(A, "Diviner's Portent; 2 Memnite").start(A, PrecombatMain);
        s.begin_cast(A, "Diviner's Portent").x(1).pay().dice(20, &[roll]).pass().pass();
        assert_eq!(s.decision().reason != Reason::Priority, first, "{roll}");
    }
}
// [CR 706.3c]
#[test]
fn rolling_again() {
    let s =
        Scenario::new().battlefield(A, "Delina, Wild Mage; Memnite").battlefield(B, "Pixie Guide");
    let mut s = s.start(A, PrecombatMain);
    s.attack(&["Delina, Wild Mage"]).target(&["Memnite"]).dice(20, &[15, 20, 14]).pass().pass();
    s.yes_no(A, Reason::May, true).yes_no(A, Reason::May, true);
    let memnites =
        |s: &Play| s.names(A, Zone::Battlefield).iter().filter(|n| n.contains("Memnite")).count();
    assert_eq!((memnites(&s), s.game.turn().attackers.len()), (4, 4));
    s.to(EndCombat).answer(Answer::Choose(0)).answer(Answer::Choose(0));
    s.resolve().resolve().resolve();
    assert_eq!(memnites(&s), 1);
}
// [CR 706.5]
#[test]
fn doubles() {
    for (rolls, power, words) in [
        ([1, 1], 5, vec![Keyword::DoubleStrike]),
        ([2, 1], 4, vec![Keyword::Menace]),
        ([3, 5], 3, vec![Keyword::Vigilance, Keyword::Flying]),
        ([4, 4], 3, vec![Keyword::Lifelink, Keyword::DoubleStrike]),
        ([6, 2], 3, vec![Keyword::Indestructible, Keyword::Menace]),
    ] {
        let mut s = Scenario::new().battlefield(A, "Celebr-8000").start(A, PrecombatMain);
        s.to(BeginCombat).dice(6, &rolls).resolve();
        let c = s.game.chars(s.permanent("Celebr-8000"));
        assert_eq!(c.power, Some(power), "{rolls:?}");
        for w in [
            Keyword::Menace,
            Keyword::Vigilance,
            Keyword::Lifelink,
            Keyword::Flying,
            Keyword::Indestructible,
            Keyword::DoubleStrike,
        ] {
            assert_eq!(c.has(w), words.contains(&w), "{rolls:?} {w:?}");
        }
    }
}
// The lowest is ignored as if it had never been rolled. [CR 706.6]
#[test]
fn the_lowest_roll_is_ignored() {
    let s = scene().battlefield(A, "Pixie Guide; Vexing Puzzlebox").hand(A, "2 Roll; Add Two");
    let mut s = s.hand(B, "Roll").start(A, PrecombatMain);
    s.cast(A, "Roll").dice(6, &[5, 2]).resolve();
    assert_eq!((s.life(A), s.stack().len()), (25, 1));
    s.resolve();
    let charge = |s: &Play| {
        let it = s.game.object(s.permanent("Vexing Puzzlebox")).unwrap();
        it.counters.get(&CounterKind::new("charge")).copied().unwrap_or(0)
    };
    assert_eq!(charge(&s), 5);
    // Tied for the lowest.
    s.cast(A, "Roll").dice(6, &[3, 3]).resolve().resolve();
    assert_eq!((s.life(A), charge(&s)), (28, 8));
    // Three dice for two.
    s.cast(A, "Add Two").dice(6, &[4, 1, 6]).resolve().resolve();
    assert_eq!((s.life(A), charge(&s)), (42, 22));
    s.cast(B, "Roll").dice(6, &[1, 6]).resolve();
    assert_eq!(s.life(B), 21);
}
// Two of these: three dice, and two are ignored. [CR 706.6]
#[test]
fn two_rolls_are_ignored() {
    let s = scene().battlefield(A, "2 Pixie Guide; Brazen Dwarf").hand(A, "Roll");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Roll").dice(6, &[2, 1, 4]).pass().pass();
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::Choose(0));
    }
    assert_eq!((s.life(A), s.stack().len()), (24, 1));
    s.resolve();
    assert_eq!(s.life(B), 19);
}

// ---- Changing results ----

// The result is what it is after that, also for abilities that trigger. [CR 706.2, 706.2a]
#[test]
fn increasing_and_decreasing() {
    let s = scene().battlefield(A, "Night Shift of the Living Dead").hand(A, "3 Roll");
    let mut s = s.start(A, PrecombatMain);
    // They needn't.
    s.cast(A, "Roll").dice(6, &[4]).pass().pass();
    s.expects(A, Reason::AfterRoll).choose(Choice::Done);
    assert_eq!(s.life(A), 24);
    s.cast(A, "Roll").dice(6, &[5]).pass().pass();
    s.expects(A, Reason::AfterRoll);
    change(&mut s, 1);
    assert_eq!((s.life(A), s.stack().len()), (29, 1)); // 24 - 1 + 6.
    s.resolve();
    assert!(s.names(A, Zone::Battlefield).contains(&"Zombie Employee Token".to_string()));
    // Only once each turn. A natural 6 will do as well.
    s.cast(A, "Roll").dice(6, &[6]).resolve();
    assert_eq!((s.life(A), s.stack().len()), (35, 1));
}
#[test]
fn a_six_that_no_longer_is() {
    let s = scene().battlefield(A, "Night Shift of the Living Dead").hand(A, "Roll");
    let mut s = s.hand(B, "Roll").start(A, PrecombatMain);
    s.cast(B, "Roll").dice(6, &[6]).resolve();
    assert_eq!((s.life(B), s.stack().len()), (26, 0));
    s.cast(A, "Roll").dice(6, &[6]).pass().pass();
    change(&mut s, -1);
    assert_eq!((s.life(A), s.stack().len()), (24, 0));
}
// Each may be used for each roll, as long as the cost can be paid. [CR 706.2, 706.2b]
#[test]
fn several_changes() {
    let s = scene().battlefield(A, "2 Xenosquirrels (2 +1/+1); Night Shift of the Living Dead");
    let mut s = s.hand(A, "Add Two").start(A, PrecombatMain);
    s.cast(A, "Add Two").dice(6, &[1, 1]).pass().pass();
    // Three abilities, two dice, up or down.
    assert_eq!(s.options().len(), 13);
    for left in [11, 9, 7, 5] {
        s.answer(Answer::Choose(0));
        assert_eq!(s.options().len(), left);
    }
    s.answer(Answer::Choose(0));
    // The first die is 6 after one of each, and the second 5 without the enchantment.
    s.expects(A, Reason::GraveyardOrder).pass_or_decline();
    assert_eq!((s.life(A), s.stack().len()), (20 - 1 + 6 + 5, 1));
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
}
// Rerolls come first. The new natural result is modified like the first. [CR 706.2b]
#[test]
fn rerolling() {
    let s = scene().battlefield(A, "Second Chance; Night Shift of the Living Dead; 2 Forest");
    let mut s = s.hand(A, "2 Add Two").start(A, PrecombatMain);
    s.cast(A, "Add Two").dice(6, &[1, 5]).pass().pass();
    // One or both, before anything else.
    let rerolls = |c: &Choice| matches!(c, Choice::AfterRoll { change: 0, .. });
    assert_eq!(s.options().iter().filter(|c| rerolls(c)).count(), 2);
    assert_eq!(s.options().len(), 3);
    change(&mut s, 0);
    s.pay();
    s.expects(A, Reason::Reroll).dice(6, &[3]);
    assert_eq!(s.options(), [Choice::Reroll { die: 1, result: 7 }, Choice::Done]);
    s.choose(Choice::Done);
    // The first is 3 + 2 now. Only once each turn, so now for the other kind.
    let first = Choice::AfterRoll {
        obj: s.permanent("Night Shift of the Living Dead"),
        ability: 0,
        die: 0,
        result: 5,
        change: 1,
    };
    s.choose(first);
    assert_eq!(s.life(A), 20 - 1 + 6 + 7);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    s.cast(A, "Add Two").dice(6, &[1, 1]).resolve();
    assert_eq!(s.decision().reason, Reason::Priority);
}
#[test]
fn rerolling_both() {
    let s = scene().battlefield(A, "Second Chance; Brazen Dwarf; Forest").hand(A, "Add Two");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Add Two").dice(6, &[1, 5]).pass().pass();
    change(&mut s, 0);
    s.pay().dice(6, &[6, 6]).choose(Choice::Reroll { die: 1, result: 7 });
    assert_eq!(s.life(A), 36);
    // It is still one roll.
    assert_eq!(s.stack(), ["Brazen Dwarf ability"]);
}
// They have the chance to activate mana abilities. If they don't pay after all, nothing has
// happened. [CR 706.2a]
#[test]
fn not_paying_for_a_reroll() {
    let s = scene().battlefield(A, "Second Chance; Forest").hand(A, "Roll");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Roll").dice(6, &[2]).pass().pass();
    change(&mut s, 0);
    s.choose(Choice::Pay);
    assert_eq!((s.decision().reason, s.life(A)), (Reason::Priority, 22));
    assert!(!s.tapped("Forest"));
}

// ---- Stored results ----

fn stored(s: &Play) -> Vec<(u32, i32)> {
    let all = s.game.observe(B).battlefield;
    let it = s.permanent("Centaur of Attention");
    all.into_iter().find(|o| o.id == it).unwrap().dice
}
// [CR 706.8, 706.8a, 706.8b, 706.8c, 607.2e]
#[test]
fn storing_results() {
    let s = scene().battlefield(A, "5 Forest").hand(A, "Centaur of Attention; Roll; Turn Back");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Centaur of Attention");
    assert_eq!(size(&s, "Centaur of Attention"), (3, 3));
    s.dice(6, &[2, 5, 2, 1, 6]).resolve();
    assert_eq!(size(&s, "Centaur of Attention"), (5, 5));
    assert_eq!(stored(&s), [(6, 2), (6, 5), (6, 2), (6, 1), (6, 6)]);
    // Other rolls aren't stored.
    s.cast(A, "Roll").dice(6, &[2]).resolve();
    assert_eq!(size(&s, "Centaur of Attention"), (5, 5));
    s.to(BeginCombat).pass().pass();
    s.expects(A, Reason::Reroll).dice(6, &[2, 2]);
    s.choose(Choice::Reroll { die: 3, result: 1 }).choose(Choice::Reroll { die: 1, result: 5 });
    s.choose(Choice::Done);
    assert_eq!(size(&s, "Centaur of Attention"), (7, 7));
    assert_eq!(stored(&s), [(6, 2), (6, 2), (6, 6), (6, 2), (6, 2)]);
    // They are gone when it is.
    s.cast_at(A, "Turn Back", "Centaur of Attention").resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Centaur of Attention"]);
}
#[test]
fn rerolling_none_or_all() {
    let s = scene().battlefield(A, "5 Forest; Brazen Dwarf").hand(A, "Centaur of Attention");
    let mut s = s.library(A, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Centaur of Attention").dice(6, &[1, 2, 3, 4, 5]).resolve().resolve();
    assert_eq!(s.life(B), 19);
    s.to(BeginCombat).pass().pass().choose(Choice::Done);
    assert_eq!((size(&s, "Centaur of Attention"), s.stack().len()), ((4, 4), 0));
    s.to_turn(A, BeginCombat).pass().pass().dice(6, &[3, 3, 3, 3, 3]);
    for (die, result) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)] {
        s.choose(Choice::Reroll { die, result });
    }
    assert_eq!((size(&s, "Centaur of Attention"), s.stack().len()), ((8, 8), 1));
}
// [CR 706.4]
#[test]
fn a_die_roll_at_the_upkeep() {
    for (roll, left) in [(6, "Giant Bird Token"), (5, "Chicken Egg")] {
        let mut s = Scenario::new().battlefield(A, "Chicken Egg").start(A, Upkeep);
        s.dice(6, &[roll]).resolve();
        assert_eq!(s.names(A, Zone::Battlefield), [left]);
    }
}
// [CR 705.2]
#[test]
fn a_crypt() {
    for (won, life) in [(true, 20), (false, 17)] {
        let mut s = Scenario::new().battlefield(A, "Mana Crypt").start(A, Upkeep);
        s.coins(&[won]).resolve();
        assert_eq!(s.life(A), life);
    }
}

// In a sampled game the other player's question is asked again, and is the same.
#[test]
fn questions_in_a_sampled_game() {
    let again = |s: &Play, reason: Reason| {
        assert_eq!(s.decision().reason, reason);
        let mut other = s.game.sample(B, 7);
        assert_eq!(other.run(), Some(s.decision()));
    };
    let s = scene().battlefield(A, "Krark's Thumb; Second Chance; Forest; Centaur of Attention");
    let mut s = s.hand(A, "Flip; Add Two").start(A, Upkeep);
    s.cast(A, "Flip").coins(&[true, false]).pass().pass();
    again(&s, Reason::KeepCoin);
    s.answer(Answer::YesNo(true));
    s.cast(A, "Add Two").pass().pass();
    again(&s, Reason::AfterRoll);
    change(&mut s, 0);
    s.pay();
    again(&s, Reason::Reroll);
    let s = scene().battlefield(A, "5 Forest").hand(A, "Centaur of Attention");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Centaur of Attention").resolve().to(BeginCombat).pass().pass();
    again(&s, Reason::Reroll);
    s.answer(Answer::Choose(2));
    again(&s, Reason::Reroll);
}
