use Step::*;
use mtg_cards::scenario::*;

// With an attack, all steps happen, in order. The untap and cleanup steps come
// and go without anyone receiving priority.
// [CR 500.1, 501.1, 502.4, 506.1, 512.1, 514.3, 117.3a]
#[test]
fn a_whole_turn() {
    let mut had_priority = vec![];
    let mut s =
        Scenario::new().battlefield(A, "Runeclaw Bear").library(A, "9 Forest").start(A, Untap);
    while s.game.turn().active == A {
        let step = s.game.turn().step;
        match s.decision().reason {
            Reason::Attackers => s.attack(&["Runeclaw Bear"]),
            Reason::Blockers => s.block(&[]),
            _ => {
                had_priority.push((s.decision().player, step));
                s.pass()
            }
        };
    }
    assert_eq!(s.steps()[..12], Step::TURN);
    let asked: Vec<_> = had_priority.iter().filter(|x| x.0 == A).map(|x| x.1).collect();
    assert_eq!(asked, Step::TURN[1..11]);
    // The active player first, then the other, in every step.
    assert_eq!(had_priority.len(), 20);
    assert!(had_priority.chunks(2).all(|c| c[0] == (A, c[0].1) && c[1] == (B, c[0].1)));
}

// [CR 506.1, 508.8]
#[test]
fn no_attack_no_blocks_or_damage() {
    let mut s = Scenario::new().battlefield(A, "Runeclaw Bear").start(A, BeginCombat);
    s.attack(&[]);
    s.to(PostcombatMain);
    assert_eq!(s.steps(), [BeginCombat, DeclareAttackers, EndCombat, PostcombatMain]);
}

// [CR 502.3, 703.4c]
#[test]
fn untap_step_untaps_only_the_active_players_permanents() {
    let mut s = Scenario::new()
        .battlefield(A, "Forest (tapped); Runeclaw Bear (tapped)")
        .battlefield(B, "Island (tapped)")
        .start(A, Untap);
    s.priority(A);
    assert_eq!(s.game.turn().step, Upkeep);
    assert!(!s.tapped("Forest") && !s.tapped("Runeclaw Bear") && s.tapped("Island"));
    // Both at once.
    let untaps = |b: &&Vec<Event>| matches!(b[..], [Event::Untap { .. }, Event::Untap { .. }]);
    assert_eq!(s.batches().filter(untaps).count(), 1);
}

// [CR 504.1, 504.2, 121.1, 117.2c, 703.4d]
#[test]
fn draw_step_draws_before_priority() {
    let mut s = Scenario::new().library(A, "Forest; Island").library(B, "Swamp").start(A, Upkeep);
    s.expects(A, Reason::Priority);
    assert!(s.names(A, Zone::Hand).is_empty());
    s.to(Draw);
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand), ["Forest"], "the top card");
    assert_eq!(s.names(A, Zone::Library), ["Island"]);
    assert!(s.names(B, Zone::Hand).is_empty());
}

// [CR 106.4, 500.5, 703.4q]
#[test]
fn unspent_mana_empties_between_steps() {
    let mut s = Scenario::new().battlefield(A, "Forest").start(A, Upkeep);
    s.activate("Forest");
    assert_eq!(s.mana(A), [ManaType::Green]);
    s.pass();
    assert_eq!(s.mana(A), [ManaType::Green], "still there while B has priority");
    s.pass();
    assert_eq!(s.game.turn().step, Draw);
    assert!(s.mana(A).is_empty());
}

// Main phases have no steps, but it empties all the same.
// [CR 106.4, 500.5]
#[test]
fn unspent_mana_empties_after_a_main_phase() {
    let mut s = Scenario::new().battlefield(A, "Forest").start(A, PrecombatMain);
    s.activate("Forest").pass().pass();
    assert_eq!(s.game.turn().step, BeginCombat);
    assert!(s.mana(A).is_empty());
}

// The nonactive player loses theirs too.
// [CR 106.4, 500.5, 117.1d, 605.3a]
#[test]
fn both_mana_pools_empty() {
    let mut s = Scenario::new().battlefield(B, "Island").library(A, "Forest").start(A, Upkeep);
    s.priority(B).activate("Island");
    assert_eq!(s.mana(B), [ManaType::Blue]);
    s.to(PrecombatMain);
    assert!(s.mana(B).is_empty());
}

// Taking an action means the earlier passes no longer count.
// [CR 117.3c, 117.3d, 117.4, 405.6c, 500.2]
#[test]
fn passes_must_be_in_succession() {
    let mut s =
        Scenario::new().battlefield(A, "Forest").battlefield(B, "Island").start(A, PostcombatMain);
    s.expects(A, Reason::Priority).pass();
    s.expects(B, Reason::Priority).activate("Island");
    s.expects(B, Reason::Priority).pass();
    // A passed earlier, but not since B acted.
    s.expects(A, Reason::Priority).pass();
    assert_eq!(s.game.turn().step, End);
}

// [CR 402.2, 514.1, 514.3, 703.4p, 703.4n]
#[test]
fn discard_down_to_seven() {
    let mut s = Scenario::new().hand(A, "8 Forest; Island").hand(B, "9 Swamp").start(A, End);
    s.to(Cleanup);
    s.expects(A, Reason::HandSize);
    let island = s.find(Zone::Hand, A, "Island");
    let forest = s.find(Zone::Hand, A, "Forest");
    s.refuses(Answer::Select(vec![island.into()]));
    s.refuses(Answer::Select(vec![island.into(), island.into()]));
    let swamp = s.find(Zone::Hand, B, "Swamp");
    s.refuses(Answer::Select(vec![island.into(), swamp.into()]));
    s.answer(Answer::Select(vec![island.into(), forest.into()]));
    // Together, so their owner orders them. [CR 404.3]
    s.expects(A, Reason::GraveyardOrder);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
    s.answer(Answer::Select(from.into_iter().rev().collect()));
    assert_eq!(s.names(A, Zone::Graveyard), ["Forest", "Island"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    // Only the active player discards.
    assert_eq!(s.names(B, Zone::Hand).len(), 9);
    assert_eq!((s.game.turn().active, s.game.turn().step), (B, Upkeep));
}

// [CR 514.2, 120.6, 302.7, 703.4p]
#[test]
fn damage_wears_off_in_cleanup() {
    let mut s = Scenario::new()
        .battlefield(A, "Hill Giant (damage 2)")
        .battlefield(B, "Craw Wurm (damage 3)")
        .library(B, "Forest")
        .start(A, End);
    assert_eq!(s.damage("Hill Giant"), 2);
    s.to(Upkeep);
    assert_eq!((s.damage("Hill Giant"), s.damage("Craw Wurm")), (0, 0));
}

// [CR 505.1, 505.6b, 305.1, 305.2, 116.2a, 701.18a]
#[test]
fn one_land_per_turn() {
    let mut s = Scenario::new()
        .hand(A, "3 Forest")
        .hand(B, "Island")
        .library(A, "9 Forest")
        .library(B, "9 Island")
        .start(A, Upkeep);
    assert!(!s.offers("Forest"), "not in upkeep");
    s.to(PrecombatMain);
    assert!(s.offers("Forest"));
    s.play_land(A, "Forest");
    // It never used the stack, and A has priority again. [CR 305.1, 116.3]
    assert!(s.game.stack().is_empty());
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Battlefield), ["Forest"]);
    assert!(!s.offers("Forest"), "already played one");
    s.priority(B);
    assert!(!s.offers("Island"), "not B's turn");
    s.to(PostcombatMain);
    assert!(!s.offers("Forest"));
    // A new turn, a new land.
    s.to_turn(B, PrecombatMain);
    assert!(s.offers("Island"));
    s.to_turn(A, PostcombatMain);
    assert!(s.offers("Forest"), "either main phase will do");
}
