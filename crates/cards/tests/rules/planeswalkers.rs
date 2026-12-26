//! Planeswalkers, loyalty abilities, emblems, and the "legend rule".
//! CR 306, 606, 107.7, 114, 704.5i, 704.5j.

use Step::*;
use mtg_cards::scenario::*;

fn loyalty(s: &Play, name: &str) -> i32 {
    s.game.chars(s.permanent(name)).loyalty.unwrap()
}

// [CR 306.1, 306.2, 306.5a, 306.5b, 306.5c, 122.1e]
#[test]
fn starting_loyalty() {
    let mut s = Scenario::new()
        .hand(A, "Chandra Nalaar")
        .battlefield(A, "5 Mountain")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Chandra Nalaar");
    let c = s.permanent("Chandra Nalaar");
    assert_eq!(s.game.counters(c.into()).get(&CounterKind::new("loyalty")), Some(&6));
    assert_eq!(loyalty(&s, "Chandra Nalaar"), 6);
    // It can be used at once; loyalty costs don't tap it. [CR 302.6]
    assert!(s.can_activate("Chandra Nalaar"));
}

// Paid when activating, whatever becomes of the ability. Once each turn among all
// of them. [CR 606.2, 606.3, 606.4, 306.5d, 107.7, 209.1, 209.2]
#[test]
fn one_loyalty_ability_each_turn() {
    let mut s = Scenario::new()
        .battlefield(A, "Chandra Nalaar")
        .library(A, "2 Forest")
        .library(B, "2 Forest")
        .start(A, PrecombatMain);
    s.activate("Chandra Nalaar").target(&["B"]);
    assert_eq!((loyalty(&s, "Chandra Nalaar"), s.life(B)), (7, 20));
    s.resolve();
    assert_eq!(s.life(B), 19);
    assert!(!s.can_activate("Chandra Nalaar"));
    s.to(PostcombatMain);
    assert!(!s.can_activate("Chandra Nalaar"));
    s.to_turn(A, PrecombatMain);
    assert!(s.can_activate("Chandra Nalaar"));
}

// Only in one's own main phase with an empty stack. [CR 113.5, 606.3]
#[test]
fn when_loyalty_abilities_can_be_activated() {
    let start = |step| Scenario::new().battlefield(A, "Professor Dellian Fel").start(A, step);
    assert!(!start(Upkeep).can_activate("Professor Dellian Fel"));
    assert!(!start(BeginCombat).can_activate("Professor Dellian Fel"));
    assert!(start(PostcombatMain).can_activate("Professor Dellian Fel"));
    let mut s = Scenario::new()
        .hand(A, "Shock")
        .battlefield(A, "Professor Dellian Fel; Mountain")
        .start(A, PrecombatMain);
    s.cast_at(A, "Shock", "B");
    assert!(!s.can_activate("Professor Dellian Fel"));
    let s = Scenario::new().battlefield(B, "Professor Dellian Fel").start(A, PrecombatMain);
    let mut s = s;
    s.priority(B);
    assert!(!s.can_activate("Professor Dellian Fel"), "not on another player's turn");
}

// The cost can't be more than there is. X is anything up to that. [CR 606.6, 107.3a]
#[test]
fn negative_costs() {
    let mut s = Scenario::new()
        .battlefield(A, "Chandra Nalaar")
        .battlefield(B, "Craw Wurm")
        .start(A, PrecombatMain);
    let c = s.permanent("Chandra Nalaar");
    let abilities = s
        .options()
        .iter()
        .filter(|x| matches!(x, Choice::Activate { obj, .. } if *obj == c))
        .count();
    assert_eq!(abilities, 2, "-8 is too much");
    s.activate_nth("Chandra Nalaar", 1).expects(A, Reason::X);
    assert_eq!(s.decision().kind, Kind::Number { min: 0, max: 6 });
    s.x(4).target(&["Craw Wurm"]).resolve();
    assert_eq!(
        (loyalty(&s, "Chandra Nalaar"), s.names(B, Zone::Graveyard)),
        (2, vec!["Craw Wurm".to_string()])
    );
}

// At loyalty 0 it is put into the graveyard; its ability resolves regardless.
// [CR 306.9, 704.5i, 113.7a]
#[test]
fn the_last_loyalty() {
    let mut s = Scenario::new()
        .battlefield(A, "Chandra Nalaar (8 loyalty)")
        .battlefield(B, "Hill Giant; Craw Wurm")
        .start(A, PrecombatMain);
    s.activate_nth("Chandra Nalaar", 2).target(&["B"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Chandra Nalaar"]);
    s.resolve();
    assert_eq!((s.life(B), s.names(B, Zone::Battlefield).len()), (10, 0));
}

// [CR 120.3c, 306.8, 120.1a]
#[test]
fn damage_to_a_planeswalker() {
    let mut s = Scenario::new()
        .hand(A, "3 Lightning Bolt")
        .battlefield(A, "3 Mountain")
        .battlefield(B, "Professor Dellian Fel")
        .start(A, PrecombatMain);
    s.cast_at(A, "Lightning Bolt", "Professor Dellian Fel").resolve();
    assert_eq!(loyalty(&s, "Professor Dellian Fel"), 2);
    let o = s.game.object(s.permanent("Professor Dellian Fel")).unwrap();
    assert_eq!(o.damage, 0);
    s.cast_at(A, "Lightning Bolt", "Professor Dellian Fel").resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Professor Dellian Fel"]);
}

// A neutral cost is payable at any loyalty, and counts as the use for the turn.
// [CR 107.7, 606.3]
#[test]
fn a_cost_of_zero() {
    let mut s = Scenario::new()
        .library(A, "Forest")
        .battlefield(A, "Professor Dellian Fel (1 loyalty)")
        .start(A, PrecombatMain);
    s.activate_nth("Professor Dellian Fel", 1).resolve();
    assert_eq!((loyalty(&s, "Professor Dellian Fel"), s.life(A)), (1, 19));
    assert!(!s.can_activate("Professor Dellian Fel"));
}

// The emblem stays although the planeswalker is gone, and its ability works from
// the command zone. It has no characteristics but the ability.
// [CR 114.1, 114.2, 114.3, 114.4, 114.5, 109.4c, 408.1, 408.2]
#[test]
fn an_emblem() {
    let mut s = Scenario::new()
        .hand(A, "Angel's Mercy")
        .battlefield(A, "Professor Dellian Fel (6 loyalty); 4 Plains")
        .start(A, PrecombatMain);
    s.activate_nth("Professor Dellian Fel", 2); // Nothing to destroy.
    assert_eq!(s.names(A, Zone::Graveyard), ["Professor Dellian Fel"]);
    s.resolve();
    let [emblem] = s.game.command()[..] else { panic!("one emblem") };
    let (o, c) = (s.game.object(emblem).unwrap(), s.game.chars(emblem));
    assert_eq!((o.owner, o.controller), (A, Some(A)));
    assert!(
        c.name.is_empty() && c.types.is_empty() && c.colors.is_empty() && c.mana_cost.is_none()
    );
    s.cast_and_resolve(A, "Angel's Mercy").target(&["B"]).resolve();
    assert_eq!((s.life(A), s.life(B)), (27, 13));
    assert_eq!(s.game.observe(B).command.len(), 1);
}

// ---- The "legend rule" ----

// Its controller chooses one to keep. [CR 704.5j, 205.4d, 306.4]
#[test]
fn two_legendary_permanents_with_one_name() {
    let mut s = Scenario::new()
        .hand(A, "Isamaru, Hound of Konda")
        .battlefield(A, "Isamaru, Hound of Konda (1 +1/+1); Plains; Hansk, Slayer Zealot")
        .battlefield(B, "Isamaru, Hound of Konda")
        .start(A, PrecombatMain);
    let old = s.permanent("A's Isamaru, Hound of Konda");
    s.cast_and_resolve(A, "Isamaru, Hound of Konda").expects(A, Reason::LegendRule);
    assert_eq!(s.candidates().len(), 2, "not Bob's");
    s.answer(Answer::Select(vec![old.into()])).expects(A, Reason::Priority);
    assert_eq!(s.permanent("A's Isamaru, Hound of Konda"), old);
    assert_eq!(s.names(A, Zone::Graveyard), ["Isamaru, Hound of Konda"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Isamaru, Hound of Konda"]);
}

// All state-based actions are performed at once, so choosing one with lethal
// damage leaves none. [CR 704.3, 704.5g, 704.5j]
#[test]
fn keeping_a_dying_legend() {
    let mut s = Scenario::new()
        .battlefield(A, "2 Isamaru, Hound of Konda (damage 2)")
        .start(A, PrecombatMain);
    s.expects(A, Reason::LegendRule).select(&["Isamaru, Hound of Konda"]).pass_or_decline();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 2);
}
