//! Ending turns and phases, and controlling other players. CR 724, 725.

use Step::*;
use mtg_cards::scenario::*;

const CARDS: &str = r#"[
  (name: "Stop", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [EndTurn])]),
  (name: "Peace", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [EndCombatPhase])]),
  (name: "Enslave", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [ControlNextTurn(who: Target(0))])]),
  (name: "Grow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(2), toughness: N(2))])])]),
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Watcher", types: [Enchantment], abilities: [
    Triggered(when: Step(step: End, whose: Players), body: (effects: [
      GainLife(who: You, amount: N(1))])),
    Triggered(when: Step(step: EndCombat, whose: Players), body: (effects: [
      GainLife(who: You, amount: N(10))]))]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
  (name: "Exile Watch", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Instant)], from: Stack, to: Exile), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
  (name: "Fall", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0)), EndTurn])]),
  (name: "Doomed", types: [Creature], power: 0, toughness: 1, abilities: [
    Static(what: [This], only_if: Exists([In(Exile), Named("Stop")]), does: [Boost(toughness: N(-1))])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Plains").library(B, "20 Plains")
}

// ---- Ending the turn ----

// Everything on the stack is exiled, the ending spell too, and only the cleanup step is left: no
// end step, but hands are discarded down and effects end. [CR 725.1, 725.1b, 725.1d, 725.1e]
#[test]
fn end_the_turn() {
    let s = scene().hand(A, "Grow; 9 Island").battlefield(A, "Craw Wurm; Watcher");
    let mut s = s.hand(B, "Stop; Zap").start(A, PrecombatMain);
    s.cast_at(A, "Grow", "Craw Wurm").resolve();
    let wurm = s.permanent("Craw Wurm");
    assert_eq!(s.game.chars(wurm).power, Some(8));
    s.priority(B).cast_at(B, "Zap", "Craw Wurm").cast(B, "Stop").pass().pass();
    s.expects(A, Reason::HandSize);
    assert_eq!(s.names(B, Zone::Exile), ["Stop", "Zap"]);
    assert_eq!(s.game.turn().step, Cleanup);
    s.select(&["Island", "Island#2"]);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
    s.expects(A, Reason::GraveyardOrder).answer(Answer::Select(from));
    assert_eq!((s.life(A), s.game.turn().active), (20, B));
    assert_eq!(s.game.chars(wurm).power, Some(6));
    s.game.check_invariants().unwrap();
}

// In combat, all creatures are removed from it, and the rest of it doesn't happen. [CR 725.1d]
#[test]
fn end_the_turn_in_combat() {
    let s = scene().battlefield(A, "Craw Wurm; Watcher").hand(B, "Stop").battlefield(B, "Memnite");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Craw Wurm"]).priority(B).cast(B, "Stop").pass().pass();
    assert_eq!((s.life(A), s.life(B), s.game.turn().active), (20, 20, B));
    assert!(s.game.observe(A).combat.is_empty());
}

// What had triggered before is forgotten. What triggers from the exiling waits for the cleanup
// step, in which players then get priority, and there is another one after it. State-based actions
// are checked before that. [CR 725.1a, 725.1c, 725.1f]
#[test]
fn triggers_while_ending() {
    let s = scene().battlefield(A, "Memnite; Mourner").hand(A, "Fall");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Fall", "Memnite").pass().pass();
    assert_eq!((s.life(A), s.game.turn().active), (20, B));

    let s = scene().battlefield(A, "Exile Watch; Doomed; Mourner").hand(A, "Stop; Grow; Zap");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Stop").pass().pass();
    assert_eq!((s.names(A, Zone::Graveyard), s.game.turn().step), (vec!["Doomed".into()], Cleanup));
    s.expects(A, Reason::TriggerOrder).answer(Answer::Choose(0));
    assert!(s.offers("Zap") || s.stack().len() == 2);
    s.resolve().resolve();
    assert_eq!(s.life(A), 22);
    // The next cleanup step.
    s.pass().pass();
    assert_eq!(s.game.turn().active, B);
}

// During the cleanup step, a new one begins. [CR 725.1d]
#[test]
fn end_the_turn_in_the_cleanup_step() {
    let s = scene().battlefield(A, "Exile Watch").hand(A, "2 Stop; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Stop").pass().pass();
    assert_eq!((s.game.turn().step, s.stack().len()), (Cleanup, 1));
    s.cast(A, "Stop").pass().pass();
    // The first trigger was exiled with it, and the second Stop has made another.
    assert_eq!((s.game.turn().step, s.stack().len(), s.life(A)), (Cleanup, 1, 20));
    s.resolve();
    assert_eq!((s.life(A), s.game.turn().active), (21, A));
}

// The instructions after "end the turn" are still followed. [CR 725.1]
#[test]
fn glorious_end() {
    let s = scene().battlefield(A, "3 Mountain").hand(A, "Glorious End");
    let mut s = s.start(B, PrecombatMain);
    s.priority(A).cast(A, "Glorious End").pay().pass().pass();
    assert_eq!((s.game.turn().active, s.names(A, Zone::Exile).len()), (A, 1));
    s.to(End).pass().pass();
    assert_eq!(s.result(), Some(&GameResult::Win(B)));
}

// ---- Ending the combat phase ----

// Attackers leave combat, the stack is exiled, and the next phase begins without an end of combat
// step. Outside combat nothing happens. [CR 725.2, 725.2a, 725.2b, 725.2c, 725.2d, 725.2e]
// [CR 725.2f, 725.2g]
#[test]
fn end_the_combat_phase() {
    let s = scene().battlefield(A, "Craw Wurm; Exile Watch; Watcher").hand(A, "2 Peace");
    let mut s = s.hand(B, "Zap").start(A, BeginCombat);
    s.attack(&["Craw Wurm"]).priority(B).cast_at(B, "Zap", "Craw Wurm");
    s.priority(A).cast(A, "Peace").pass().pass();
    assert_eq!(s.game.turn().step, PostcombatMain);
    assert!(s.game.observe(A).combat.is_empty());
    assert_eq!(s.names(B, Zone::Exile), ["Zap"]);
    // Both spells were exiled, and that has triggered.
    s.expects(A, Reason::TriggerOrder).answer(Answer::Choose(0));
    s.resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (22, 20));
    s.cast(A, "Peace").pass().pass();
    assert_eq!(
        (s.names(A, Zone::Graveyard), s.game.turn().step),
        (vec!["Peace".into()], PostcombatMain)
    );
}
#[test]
fn mandate_of_peace() {
    let s = scene().battlefield(A, "Craw Wurm").battlefield(B, "2 Plains");
    let mut s = s.hand(B, "Mandate of Peace").hand(A, "Grow").start(A, BeginCombat);
    s.attack(&["Craw Wurm"]).priority(B).cast(B, "Mandate of Peace").pay().pass().pass();
    s.expects(A, Reason::Priority);
    assert_eq!((s.game.turn().step, s.offers("Grow")), (PostcombatMain, false));
}

// ---- Controlling another player ----

// The controller makes the choices of that player in their next turn, with that player's cards and
// mana, and sees what they see. [CR 724.1, 724.3, 724.4, 724.5, 724.5a, 724.8]
#[test]
fn control_a_player() {
    let s = scene().hand(A, "Enslave; Zap").hand(B, "Shock; Craw Wurm").battlefield(B, "Mountain");
    let mut s = s.start(A, PrecombatMain);
    let decider = |s: &Play| (s.decision().player, s.decision().decider);
    s.cast(A, "Enslave").target(&["B"]).resolve();
    // Not yet.
    s.priority(B);
    assert_eq!((decider(&s), s.game.observe(A).players[1].hand.len()), ((B, B), 0));
    s.to_turn(B, PrecombatMain);
    assert_eq!((decider(&s), s.game.turn().active), ((B, A), B));
    assert_eq!(s.game.observe(A).players[1].hand.len(), 3);
    assert!(s.game.observe(A).decision.is_some() && s.game.observe(B).decision.is_none());
    s.cast(B, "Shock").target(&["B"]).pay();
    s.pass();
    // Their own choices are theirs as before.
    assert_eq!(decider(&s), (A, A));
    s.pass();
    assert_eq!(s.life(B), 18);
    // Until the next turn begins.
    s.to_turn(A, Upkeep).priority(B);
    assert_eq!(decider(&s), (B, B));
    s.to_turn(B, Upkeep);
    assert_eq!(decider(&s), (B, B));
    s.game.check_invariants().unwrap();
}

// Of several such effects the last one counts, and a player can come to control themselves. One of a
// turn that is skipped waits for the next. [CR 724.1a, 724.1b, 724.9]
#[test]
fn several_controllers() {
    let s = scene().hand(A, "Enslave").hand(B, "Enslave");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Enslave").target(&["B"]).resolve();
    s.priority(B).cast(B, "Enslave").target(&["B"]).resolve();
    s.to_turn(B, Upkeep);
    assert_eq!(s.decision().decider, B);

    let s = scene().hand(A, "Enslave; Meditate").battlefield(A, "3 Island");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Meditate").pay().resolve();
    s.cast(A, "Enslave").target(&["A"]).resolve();
    s.to_turn(B, Upkeep).to_turn(B, Upkeep);
    assert_eq!(s.decision().decider, B);
    s.to_turn(A, Upkeep);
    assert_eq!((s.decision().player, s.decision().decider), (A, A));
}

// Conceding is the player's own business. [CR 724.6, 104.3a]
#[test]
fn a_controlled_player_concedes() {
    let mut s = scene().hand(A, "Enslave").start(A, PrecombatMain);
    s.cast(A, "Enslave").target(&["B"]).resolve().to_turn(B, Upkeep);
    assert_eq!(s.decision().decider, A);
    // No choice that A gets for B is to concede.
    assert_eq!(s.options(), [Choice::Pass]);
    s.game.concede(B);
    assert_eq!(s.result(), Some(&GameResult::Win(A)));
}
