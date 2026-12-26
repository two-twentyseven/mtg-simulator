//! Limited range of influence, and whom players can attack. CR 506.2a, 507.1, 801, 803.
//!
//! In the examples of the rules, Alex sits to the left of Rob, and Carissa to the right of Rob.
//! Here Carissa is A, Rob is B, and Alex is C: turns go to the left.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    decision::Reason,
    state::{Attacks, Config, LossReason},
};

const CARDS: &str = r#"[
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Slay", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Hit", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [AnyTarget])], effects: [Damage(to: Target(0), amount: N(4))])]),
  (name: "Offer", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(modes: (by: Opponents, options: [
      (effects: [Draw(who: You, count: N(2))]),
      (effects: [Lasting(what: All([Type(Creature), ControlledBy(You)]),
        does: [Boost(power: N(2), toughness: N(2))])])]))]),
  (name: "Watching", types: [Enchantment], subtypes: ["Aura"], abilities: [
    Enchant([Type(Creature)]),
    Triggered(when: BecomesBlocked(what: [Among(Host(This))]),
      body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: BecomesBlocked(what: [Among(Host(This))], each: true),
      body: (effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "Peace", types: [Enchantment], abilities: [
    Replace(would: Damage(by: [Type(Creature)]), does: [Prevent(None)])]),
  (name: "Victory", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [WinGame(You)])]),
  (name: "Truce", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [DrawGame])]),
  (name: "No Winning", types: [Artifact], abilities: [Cant(what: WinGame(Players))]),
  (name: "Siege", mana_cost: "{0}", types: [Battle], subtypes: ["Siege"], defense: 3),
  (name: "Fort", types: [Creature], power: 0, toughness: 9),
  (name: "Old World", supertypes: [World], types: [Enchantment]),
  (name: "New World", mana_cost: "{0}", supertypes: [World], types: [Enchantment]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Restart(leaving: All([In(Exile), Type(Creature)]))])]),
  (name: "Ebb", types: [Artifact], abilities: [
    Triggered(when: GainsLife(who: You), body: (effects: [LoseLife(who: You, amount: N(1))]))]),
  (name: "Flow", types: [Artifact], abilities: [
    Triggered(when: LosesLife(who: You), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Start", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Turn Aside", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Attacking])], effects: [Reselect(what: Target(0))])]),
]"#;
const E: PlayerId = PlayerId(4);
const F: PlayerId = PlayerId(5);

fn scene_with(n: usize, change: impl FnOnce(&mut Config)) -> Scenario {
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for p in [A, B, C, D, E, F].into_iter().take(n) {
        s = s.library(p, "20 Island");
    }
    s
}
/// Everybody has a range of influence of 1.
fn scene(n: usize) -> Scenario {
    scene_with(n, |c| c.ranges = vec![1])
}
fn begin(s: &mut Play) -> &mut Play {
    while s.decision().reason == Reason::Priority && !s.stack().is_empty() {
        let n = s.stack().len();
        s.pass();
        if s.result().is_some() || s.stack().len() < n {
            break;
        }
    }
    s
}
fn there(s: &Play, name: &str) -> bool {
    s.game.battlefield().iter().any(|o| s.name(*o) == name)
}
fn stats(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn still_playing(s: &Play, n: usize) -> Vec<bool> {
    [A, B, C, D, E, F].into_iter().take(n).map(|p| s.game.is_playing(p)).collect()
}

// ---- Who is within range ----

// Who is within range changes only as a turn begins. [CR 801.2, 801.2b, 801.2c, 801.2c#1, 801.4]
#[test]
fn range_after_somebody_leaves() {
    let s = scene(4).hand(C, "2 Lava Axe; Doom").battlefield(C, "10 Mountain");
    let mut s = s.start(C, PrecombatMain);
    s.begin_cast(C, "Lava Axe").expects(C, Reason::Targets);
    assert_eq!(s.candidates(), ["C", "D", "B"]);
    s.select(&["B"]).pay().resolve();
    s.cast_at(C, "Doom", "B").resolve();
    s.begin_cast(C, "Lava Axe");
    assert_eq!(s.candidates(), ["C", "D"]);
    s.select(&["D"]).pay().resolve();
    let mut s = scene(4).hand(C, "Hit; Doom").start(C, PrecombatMain);
    s.cast_at(C, "Doom", "B").resolve();
    s.to_turn(D, Upkeep).priority(C).begin_cast(C, "Hit");
    assert_eq!(s.candidates(), ["D", "A", "C"]);
}

// Each player can have a range of their own. [CR 801.2a, 801.2d]
#[test]
fn ranges_of_different_players() {
    let s = scene_with(6, |c| c.ranges = vec![1, 0, 2, 1, 1, 1]);
    let s = s.battlefield(E, "Hill Giant").battlefield(F, "Memnite");
    let mut s = s.hand(A, "Hit").hand(B, "Hit").hand(C, "Hit").start(A, PrecombatMain);
    s.begin_cast(A, "Hit");
    assert_eq!(s.candidates(), ["A", "B", "F", "Memnite"]);
    s.select(&["A"]).resolve();
    s.priority(B).begin_cast(B, "Hit");
    assert_eq!(s.candidates(), ["B"]);
    s.select(&["B"]).resolve();
    s.priority(C).begin_cast(C, "Hit");
    assert_eq!(s.candidates(), ["A", "B", "C", "D", "E", "Hill Giant"]);
}

// A battle is also within range of those near its protector. [CR 801.2d]
#[test]
fn a_battle_within_range_of_its_protector() {
    let s = scene(5).hand(C, "Siege").hand(E, "Hit").hand(A, "Hit").battlefield(E, "Memnite");
    let mut s = s.start(C, PrecombatMain);
    begin(s.cast(C, "Siege")).expects(C, Reason::Protector);
    assert_eq!(s.candidates(), ["D", "B"]);
    s.select(&["D"]);
    s.priority(E).begin_cast(E, "Hit");
    assert!(s.candidates().contains(&"Siege".to_string()));
    s.select(&["E"]).resolve();
    s.priority(A).begin_cast(A, "Hit");
    assert!(!s.candidates().contains(&"Siege".to_string()));
    s.select(&["A"]).resolve();
    s.to_turn(E, BeginCombat).attack_at(&[("Memnite", "Siege")]);
}

// ---- Attacking ----

// [CR 801.3]
#[test]
fn attacking_within_range() {
    let s = scene(4).battlefield(A, "Memnite").battlefield(C, "Hill Giant");
    let mut s = s.start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let attacker = s.permanent("Memnite");
    s.refuses(Answer::Attack(vec![(attacker, C.into())]));
    s.attack_at(&[("Memnite", "D")]);
    assert_eq!(s.game.turn().attackers.len(), 1);
    // If nobody is within range, nothing can attack.
    let s = scene_with(4, |c| c.ranges = vec![0]).battlefield(A, "Memnite");
    let mut s = s.start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let it = s.permanent("Memnite");
    for p in [B, C, D] {
        s.refuses(Answer::Attack(vec![(it, p.into())]));
    }
}

// ---- Choices ----

// The other target has to be within the range of both players. [CR 801.4, 801.5a, 801.5a#1]
#[test]
fn cuombajj_witches() {
    let s = scene(4).battlefield(C, "Cuombajj Witches").battlefield(A, "Memnite");
    let s = s.battlefield(B, "Hill Giant").battlefield(D, "Craw Wurm");
    let mut s = s.start(C, PrecombatMain);
    s.activate("Cuombajj Witches").target(&["B"]).expects(C, Reason::WhoChooses);
    s.choose(Choice::Player(B)).expects(B, Reason::Targets);
    let mut from = s.candidates();
    from.sort();
    assert_eq!(from, ["B", "C", "Cuombajj Witches", "Hill Giant"]);
}

// Options may refer to what is out of range of whoever chooses. [CR 801.5b, 801.5b#1]
#[test]
fn options_out_of_range() {
    let s = scene_with(4, |c| c.ranges = vec![1, 1, 2, 1]);
    let mut s = s.hand(C, "Offer").battlefield(C, "Memnite").start(C, PrecombatMain);
    s.begin_cast(C, "Offer").expects(C, Reason::WhoChooses);
    s.choose(Choice::Player(A)).expects(A, Reason::Mode);
    s.choose(Choice::Mode(1)).resolve();
    assert_eq!(stats(&s, "Memnite"), (3, 3));
}

// Without an opponent within range, the closest one to the left makes the choice.
// [CR 801.5c, 801.5c#1]
#[test]
fn nobody_within_range_to_choose() {
    let s = scene_with(4, |c| c.ranges = vec![0]).battlefield(A, "4 Island");
    let mut s = s.hand(A, "Fact or Fiction").start(A, PrecombatMain);
    begin(s.cast(A, "Fact or Fiction")).expects(B, Reason::Separate);
}

// "Any player may activate this ability", if it is within their range.
// [CR 602.2, 801.6, 801.10]
#[test]
fn aether_storm() {
    let s = scene(4).battlefield(A, "Aether Storm").hand(B, "Memnite").hand(C, "Memnite");
    let mut s = s.start(C, PrecombatMain);
    assert!(!s.can_activate("Aether Storm"));
    s.cast(C, "Memnite").resolve();
    s.to_turn(D, PrecombatMain);
    s.priority(B);
    assert!(s.can_activate("Aether Storm"));
    s.activate("Aether Storm").pay().resolve();
    assert_eq!((s.life(B), there(&s, "Aether Storm")), (16, false));
}

// ---- Triggers ----

// Only what the trigger event is about has to be within range. [CR 801.7, 801.7#1]
#[test]
fn becoming_blocked_out_of_range() {
    let s = scene(4).battlefield(C, "Runeclaw Bear").battlefield(D, "Hill Giant");
    let s = s.battlefield(B, "Watching (on Runeclaw Bear)");
    let mut s = s.start(C, BeginCombat);
    s.attack_at(&[("Runeclaw Bear", "D")]).block(&[("Hill Giant", "Runeclaw Bear")]);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.life(B), 21);
}

// What left was within range of whoever controlled it then. [CR 801.7a, 801.7a#1]
#[test]
fn extractor_demon() {
    let s = scene(4).battlefield(A, "Extractor Demon").hand(A, "Seize; Slay").hand(B, "Seize");
    let mut s = s.battlefield(C, "Extractor Demon; Runeclaw Bear").start(A, PrecombatMain);
    // C's Bear comes to A by way of B, whose range has both of them.
    s.priority(B).cast_at(B, "Seize", "Runeclaw Bear").resolve();
    s.priority(A).cast_at(A, "Seize", "Runeclaw Bear").resolve();
    s.cast_at(A, "Slay", "Runeclaw Bear").resolve();
    assert_eq!(s.names(C, Zone::Graveyard), ["Runeclaw Bear"]);
    s.expects(A, Reason::Targets).select(&["D"]);
    assert_eq!(s.stack().len(), 1);
}

// ---- Attached ----

// [CR 801.8, 801.9]
#[test]
fn attached_to_something_that_goes_out_of_range() {
    let s = scene(4).battlefield(B, "Hill Giant").hand(C, "Seize");
    let s = s.battlefield(A, "Watching (on Hill Giant); Bonesplitter (on Hill Giant)");
    let mut s = s.start(C, PrecombatMain);
    assert_eq!(stats(&s, "Hill Giant"), (5, 3));
    s.cast_at(C, "Seize", "Hill Giant").resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Watching"]);
    assert!(there(&s, "Bonesplitter"));
    assert_eq!(stats(&s, "Hill Giant"), (3, 3));
}

// ---- Effects and information ----

// [CR 801.10, 801.10#1]
#[test]
fn pyroclasm() {
    let mut s = scene(6).hand(A, "Pyroclasm").battlefield(A, "2 Mountain; Fort");
    for p in [B, C, D, E, F] {
        s = s.battlefield(p, "Runeclaw Bear");
    }
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Pyroclasm").pay().resolve();
    let dead = |p| s.names(p, Zone::Graveyard).len();
    assert_eq!([B, C, D, E, F].map(dead), [1, 0, 0, 0, 1]);
}

// It counts what its controller can see, also for creatures of others.
// [CR 801.11, 801.11#1, 801.11#2]
#[test]
fn coat_of_arms() {
    let mut s = scene(6).battlefield(A, "Coat of Arms; Runeclaw Bear");
    for p in [B, C, F] {
        s = s.battlefield(p, "Runeclaw Bear");
    }
    let s = s.start(A, PrecombatMain);
    let power = |p| {
        let it = s.game.battlefield().iter().find(|o| {
            let o = s.game.object(**o).unwrap();
            o.controller == Some(p) && s.game.chars(o.id).power.is_some()
        });
        s.game.chars(*it.unwrap()).power
    };
    assert_eq!([A, B, C, F].map(power), [Some(4), Some(4), Some(2), Some(4)]);
}

// Only the newest world permanent within the range of its controller stays. [CR 801.12]
#[test]
fn worlds_apart() {
    let s = scene(4).battlefield(A, "Old World").battlefield(C, "Old World").hand(B, "New World");
    let mut s = s.start(B, PrecombatMain);
    assert_eq!(s.game.battlefield().len(), 2);
    s.cast(B, "New World").resolve();
    assert_eq!(s.game.battlefield().len(), 1);
    assert!(there(&s, "New World"));
}

// ---- Replacement and prevention ----

// [CR 801.13, 801.13a, 801.13a#1]
#[test]
fn captains_maneuver() {
    let s = scene(4).hand(C, "Lava Axe").battlefield(C, "5 Mountain");
    let s = s.hand(B, "Captain's Maneuver").battlefield(B, "4 Mountain; Plains");
    let mut s = s.start(C, PrecombatMain);
    s.cast_at(C, "Lava Axe", "B").pay();
    s.priority(B).begin_cast(B, "Captain's Maneuver").answer(Answer::Number(3));
    s.target(&["B"]).target(&["A"]).pay();
    while !s.stack().is_empty() {
        s.pass();
    }
    assert_eq!((s.life(A), s.life(B)), (20, 18));
}

// "Damage by creatures" is about the source, which has to be within range. [CR 801.13b, 801.13b#1]
#[test]
fn prevention_that_names_a_source() {
    let s = scene(4).battlefield(C, "Peace").battlefield(A, "Memnite");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("Memnite", "B")]).to(EndCombat);
    assert_eq!(s.life(B), 19);
}
// Here it is about who would be dealt damage. [CR 801.13b, 801.13b#2]
#[test]
fn prevention_that_names_a_recipient() {
    let s = scene(4).hand(A, "Hit").hand(C, "Mending Hands").battlefield(C, "Plains");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Hit", "B").priority(C).cast_at(C, "Mending Hands", "B").pay();
    s.resolve().resolve();
    assert_eq!(s.life(B), 20);
}
// And here about neither, so both have to be. [CR 801.13b, 801.13b#3]
#[test]
fn fog() {
    for (fog, prevented) in [(C, false), (B, true)] {
        let s = scene(4).battlefield(A, "Hill Giant").battlefield(B, "Craw Wurm; Forest");
        let s = s.battlefield(C, "Forest").hand(fog, "Fog");
        let mut s = s.start(A, BeginCombat);
        s.attack_at(&[("Hill Giant", "B")]).block(&[("Craw Wurm", "Hill Giant")]);
        s.priority(fog).cast(fog, "Fog").pay().resolve();
        s.to(EndCombat);
        assert_eq!(there(&s, "Hill Giant"), prevented);
    }
}

// ---- Winning and drawing ----

// [CR 801.14, 104.3h]
#[test]
fn winning_within_range() {
    let mut s = scene(6).hand(A, "Victory").start(A, PrecombatMain);
    s.cast(A, "Victory").resolve();
    assert_eq!(still_playing(&s, 6), [true, false, true, true, true, false]);
    assert_eq!(s.result(), None);
    assert_eq!(s.game.player(B).lost, Some(LossReason::Effect));
    // If they can't win, that doesn't happen either.
    let s = scene(6).hand(A, "Victory").battlefield(B, "No Winning");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Victory").resolve();
    assert_eq!(still_playing(&s, 6), [true; 6]);
}

// [CR 801.15, 104.4e]
#[test]
fn a_draw_within_range() {
    let mut s = scene(6).hand(A, "Truce").start(A, PrecombatMain);
    s.cast(A, "Truce").resolve();
    assert_eq!(still_playing(&s, 6), [false, false, true, true, true, false]);
    assert_eq!(s.result(), None);
    assert_eq!(s.game.player(B).lost, Some(LossReason::Drawn));
    // If that is everybody, the game is over.
    let mut s = scene(3).hand(A, "Truce").start(A, PrecombatMain);
    s.cast(A, "Truce").resolve();
    assert_eq!(s.result(), Some(&GameResult::Draw));
}

// The game is a draw for whoever controls something in the loop and those within their range.
// [CR 801.16, 104.4f]
#[test]
fn a_loop_within_range() {
    let s = scene(6).battlefield(C, "Ebb; Flow").hand(C, "Start").hand(A, "Start");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Start").priority(C).cast(C, "Start");
    let mut n = 0;
    while s.game.is_playing(C) {
        s.pass();
        n += 1;
        assert!(n < 5000);
    }
    assert_eq!(still_playing(&s, 6), [true, false, false, false, true, true]);
    assert_eq!(s.result(), None);
    s.to_turn(E, Upkeep);
}

// Everybody is in the new game, and what stays in exile does so for everybody. [CR 728.7, 801.17]
#[test]
fn restarting_out_of_range() {
    let s = scene(4).hand(A, "Again").battlefield(C, "Memnite").exile(C, "Hill Giant");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Again");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(A, Reason::Mulligan);
    assert!(s.game.battlefield().is_empty());
    assert_eq!(s.names(C, Zone::Exile), ["Hill Giant"]);
    assert_eq!([A, B, C, D].map(|p| s.names(p, Zone::Hand).len()), [7; 4]);
}

// ---- Attacking left or right, or one opponent ----

// [CR 803.1, 803.1a, 803.1b, 806.2b]
#[test]
fn attacking_left_or_right() {
    for (attacks, only) in [(Attacks::Left, B), (Attacks::Right, D)] {
        let s = scene_with(4, |c| c.attacks = attacks).battlefield(A, "Memnite");
        let mut s = s.start(A, BeginCombat);
        s.to(DeclareAttackers).expects(A, Reason::Attackers);
        let it = s.permanent("Memnite");
        for p in [B, C, D].into_iter().filter(|p| *p != only) {
            s.refuses(Answer::Attack(vec![(it, p.into())]));
        }
        s.answer(Answer::Attack(vec![(it, only.into())]));
    }
}

// The active player chooses who is the defending player as combat begins. What they attack can only
// be changed to something of the same player. [CR 506.2a, 507.1, 508.7d, 703.4h]
#[test]
fn one_defending_player() {
    let s = scene_with(3, |c| c.attacks = Attacks::One).battlefield(A, "Memnite");
    let s = s.battlefield(B, "Karn Liberated").battlefield(C, "Karn Liberated");
    let mut s = s.hand(A, "Turn Aside").start(A, PrecombatMain);
    s.pass().pass().pass().expects(A, Reason::DefendingPlayer);
    assert_eq!(s.options(), [Choice::Player(B), Choice::Player(C)]);
    s.choose(Choice::Player(B)).expects(A, Reason::Priority);
    assert_eq!(s.game.turn().step, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let it = s.permanent("Memnite");
    s.refuses(Answer::Attack(vec![(it, C.into())]));
    s.answer(Answer::Attack(vec![(it, B.into())]));
    begin(s.cast_at(A, "Turn Aside", "Memnite")).expects(A, Reason::AttackWhat);
    assert_eq!(s.candidates(), ["B", "Karn Liberated"]);
}

// Somebody who sees farther can't turn the attack to what is out of range of the attacker's
// controller. [CR 508.7e]
#[test]
fn turning_an_attack_aside() {
    let s = scene_with(5, |c| c.ranges = vec![1, 2, 2, 2, 2]).battlefield(A, "Memnite");
    let s = s.battlefield(C, "Karn Liberated").battlefield(E, "Karn Liberated");
    let mut s = s.hand(B, "Turn Aside").start(A, BeginCombat);
    s.attack_at(&[("Memnite", "B")]).priority(B).cast_at(B, "Turn Aside", "Memnite");
    begin(&mut s).expects(B, Reason::AttackWhat);
    assert_eq!(s.candidates(), ["B", "E", "Karn Liberated"]);
}
