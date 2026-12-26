//! Cases that a review of the later keywords asked for (M6): above all several instances of the
//! same keyword on one object.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{card::Keyword, types::Designation};

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Flying Twin", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Create(token: CopyOf(of: Target(0), except: [Is([Gain([Keyword(Flying)])])]))])]),
  (name: "Two Offspring", mana_cost: "{0}", types: [Creature], power: 3, toughness: 3, abilities: [
    Named(word: Offspring, cost: [Mana("{G}")]), Named(word: Offspring, cost: [Mana("{1}")])]),
  (name: "Bear", mana_cost: "{0}", types: [Creature], power: 2, toughness: 2),
  (name: "Zap", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Damage(to: Opponents, amount: N(1))])]),
  (name: "Squad Giver", types: [Enchantment], abilities: [
    Static(what: [In(Hand), OwnedBy(You), Type(Creature)], does: [Gain([
      Named(word: Squad, cost: [Mana("{1}")])])])]),
  (name: "Evolver", mana_cost: "{0}", types: [Creature], power: 3, toughness: 3, abilities: [
    Keyword(Evolve)]),
  (name: "Big Bear", mana_cost: "{0}", types: [Creature], power: 4, toughness: 4),
  (name: "Unmake", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [CardTypes(types: [Artifact])], until: Forever)])]),
  (name: "Warper", mana_cost: "{4}", types: [Creature], power: 2, toughness: 2, abilities: [
    Named(word: Warp, cost: [Mana("{1}")])]),
  (name: "Blitz Giver", types: [Enchantment], abilities: [
    Static(what: [OneOf([In(Hand), In(Stack), In(Battlefield)]), OwnedBy(You), Type(Creature)], does: [Gain([
      Named(word: Blitz, cost: [Mana("{2}")])])])]),
  (name: "Blitzer", mana_cost: "{5}", types: [Creature], power: 2, toughness: 2, abilities: [
    Named(word: Blitz, cost: [Mana("{1}")])]),
  (name: "Two Blitz", mana_cost: "{5}", types: [Creature], power: 2, toughness: 2, abilities: [
    Named(word: Blitz, cost: [Mana("{1}")]), Named(word: Blitz, cost: [Mana("{2}")])]),
  (name: "Second Present", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [LoseLife(who: Opponents, amount: HandSize(Opponents))]),
    Named(word: Gift, ability: Spell(effects: [Draw(who: PaidWith("Gift"))]))]),
  (name: "Spell Blitz Giver", types: [Enchantment], abilities: [
    Static(what: [In(Stack), ControlledBy(You), Type(Creature)], does: [Gain([
      Named(word: Blitz, cost: [Mana("{2}")])])])]),
  (name: "Zone Squad Giver", types: [Enchantment], abilities: [
    Static(what: [OneOf([In(Hand), In(Stack), In(Battlefield)]), OwnedBy(You), Type(Creature)],
      does: [Gain([Named(word: Squad, cost: [Mana("{1}")])])])]),
  (name: "Two Squads", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1, abilities: [
    Named(word: Squad, cost: [Mana("{1}")]), Named(word: Squad, cost: [Mana("{1}")])]),
  (name: "Casualty Giver", types: [Enchantment], abilities: [
    Static(what: [In(Stack), ControlledBy(You), Type(Sorcery)], does: [Gain([
      Named(word: Casualty, n: N(1))])])]),
  (name: "Spell Dash Giver", types: [Enchantment], abilities: [
    Static(what: [In(Stack), ControlledBy(You), Type(Creature)], does: [Gain([
      Named(word: Dash, cost: [Mana("{2}")])])])]),
  (name: "One Offspring", mana_cost: "{0}", types: [Creature], power: 3, toughness: 3, abilities: [
    Named(word: Offspring, cost: [Mana("{1}")])]),
  (name: "Copy Spell", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Two Impending", mana_cost: "{5}", types: [Creature], power: 2, toughness: 2, abilities: [
    Named(word: Impending, n: N(2), cost: [Mana("{1}")]),
    Named(word: Impending, n: N(3), cost: [Mana("{2}")])]),
  (name: "Bargainer", mana_cost: "{0}", types: [Sorcery], abilities: [
    Keyword(Bargain),
    Spell(effects: [GainLife(who: You, amount: N(1)),
      If(cond: Paid("Bargain"), then: [GainLife(who: You, amount: N(5))])])]),
  (name: "Bargain Giver", types: [Enchantment], abilities: [
    Static(what: [In(Stack), ControlledBy(You), Type(Sorcery)], does: [Gain([Keyword(Bargain)])])]),
  (name: "Gift Giver", types: [Enchantment], abilities: [
    Static(what: [In(Stack), ControlledBy(You), Type(Sorcery)], does: [Gain([
      Named(word: Gift, ability: Spell(effects: [Draw(who: PaidWith("Gift"))]))])])]),
  (name: "Flashback Giver", types: [Enchantment], abilities: [
    Static(what: [In(Graveyard), OwnedBy(You), Type(Sorcery)], does: [Gain([
      Named(word: Flashback, cost: [Mana("{0}")])])])]),
  (name: "Flash Zap", mana_cost: "{0}", types: [Sorcery], abilities: [
    Named(word: Flashback, cost: [Mana("{G}")]),
    Spell(effects: [Damage(to: Opponents, amount: N(1))])]),
  (name: "Same Zap", mana_cost: "{0}", types: [Sorcery], abilities: [
    Named(word: Flashback, cost: [Mana("{0}")]),
    Spell(effects: [Damage(to: Opponents, amount: N(1))])]),
  (name: "Monk", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(Prowess), Keyword(Prowess)]),
  (name: "Drummer", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(BattleCry), Keyword(BattleCry)]),
  (name: "Extorter", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(Extort), Keyword(Extort)]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Forest").library(B, "20 Forest")
}
fn size(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn count(s: &Play, name: &str) -> usize {
    s.names(A, Zone::Battlefield).iter().filter(|n| *n == name).count()
}
fn pay_one(s: &mut Play) {
    let first = s.options()[0];
    s.expects(A, Reason::OptionalCosts).choose(first);
    while s.decision().reason == Reason::OptionalCosts {
        s.choose(Choice::Done);
    }
    s.pay().resolve();
    settle(s);
}
/// Any order of replacement effects and of triggered abilities.
fn settle(s: &mut Play) {
    while matches!(s.decision().reason, Reason::TriggerOrder | Reason::Replacement) {
        let first = s.options()[0];
        s.choose(first);
    }
}
/// Cast with the nth blitz ability: whether it had haste, how many abilities triggered when it
/// died, and how many at the end step.
fn blitzed(field: &str, card: &str, nth: usize) -> (bool, usize, usize) {
    let mut s =
        scene().battlefield(A, field).hand(A, &format!("{card}; Kill")).start(A, PrecombatMain);
    s.begin_cast(A, card).expects(A, Reason::WhichCost);
    let ways = s.options();
    let mut ways = ways.iter().filter(|c| matches!(c, Choice::AlternativeCost(_)));
    let way = *ways.nth(nth).unwrap();
    s.choose(way).pay().pass().pass();
    settle(&mut s);
    let haste = s.game.chars(s.permanent(card)).has(Keyword::Haste);
    let mut t = s.clone();
    s.cast_at(A, "Kill", card).pay().pass().pass();
    settle(&mut s);
    let dying = s.stack().len();
    t.to(PostcombatMain).pass().pass();
    settle(&mut t);
    (haste, dying, t.stack().len())
}
fn squads(field: &str, card: &str, times: usize) -> usize {
    let mut s = scene().battlefield(A, field).hand(A, card).start(A, PrecombatMain);
    s.begin_cast(A, card).expects(A, Reason::OptionalCosts);
    let first = s.options()[0];
    for _ in 0..times {
        s.choose(first);
    }
    while s.decision().reason == Reason::OptionalCosts {
        s.choose(Choice::Done);
    }
    s.pay().pass().pass();
    settle(&mut s);
    while !s.stack().is_empty() {
        s.pass().pass();
        settle(&mut s);
    }
    count(&s, card)
}
fn finish(s: &mut Play) {
    settle(s);
    while !s.stack().is_empty() {
        s.pass().pass();
        settle(s);
    }
}

// Each of two abilities from elsewhere has its own payments. [CR 607.5, 702.157b]
#[test]
fn squad_given_twice() {
    assert_eq!(squads("3 Forest; 2 Zone Squad Giver", "Bear", 1), 2);
}

// Two on the card itself, one of them paid for twice. [CR 702.157b]
#[test]
fn squad_twice() {
    assert_eq!(squads("3 Forest", "Two Squads", 2), 3);
}

// Only the one that was paid for triggers. [CR 702.175b]
#[test]
fn offspring_twice() {
    let mut s = scene().battlefield(A, "3 Forest").hand(A, "Two Offspring").start(A, PrecombatMain);
    s.begin_cast(A, "Two Offspring");
    pay_one(&mut s);
    assert_eq!(s.stack().len(), 1);
}

// One was paid for, so there is one copy. [CR 607.5, 702.153b]
#[test]
fn casualty_given_twice() {
    let mut s =
        scene().battlefield(A, "2 Casualty Giver; 2 Bear").hand(A, "Zap").start(A, PrecombatMain);
    s.begin_cast(A, "Zap").expects(A, Reason::OptionalCosts);
    let first = s.options()[0];
    s.choose(first);
    while s.decision().reason != Reason::Priority {
        if s.decision().reason == Reason::OptionalCosts {
            s.choose(Choice::Done);
        } else if matches!(s.decision().kind, Kind::Select { .. }) {
            s.select(&["Bear#1"]);
        } else {
            s.pay();
        }
    }
    finish(&mut s);
    assert_eq!((s.life(B), count(&s, "Bear")), (18, 1));
}

// Only the one it was cast for counts. [CR 702.152b]
#[test]
fn blitz_twice_on_a_card() {
    assert_eq!(blitzed("2 Forest", "Two Blitz", 0), (true, 1, 1));
}

// Whichever of them it was cast for. [CR 607.5, 702.152b]
#[test]
fn blitz_printed_and_given() {
    for nth in [0, 1] {
        assert_eq!(blitzed("2 Forest; Blitz Giver", "Blitzer", nth), (true, 1, 1));
    }
}

// Two time counters, not five. [CR 607.1, 702.176a]
#[test]
fn impending_twice() {
    let mut s = scene().battlefield(A, "3 Forest").hand(A, "Two Impending").start(A, PrecombatMain);
    s.begin_cast(A, "Two Impending").expects(A, Reason::WhichCost);
    let way = *s.options().iter().find(|c| matches!(c, Choice::AlternativeCost(_))).unwrap();
    s.choose(way).pay().pass().pass();
    settle(&mut s);
    let o = s.game.object(s.permanent("Two Impending")).unwrap();
    assert_eq!(o.counters.values().sum::<u32>(), 2);
}

// The ability of the spell counts, not one of the permanent. [CR 608.3g, 702.109a]
#[test]
fn dash_given_to_a_spell() {
    let mut s = scene()
        .battlefield(A, "2 Forest; Spell Dash Giver")
        .hand(A, "Bear")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Bear").expects(A, Reason::WhichCost);
    let way = *s.options().iter().find(|c| matches!(c, Choice::AlternativeCost(_))).unwrap();
    s.choose(way).pay().resolve();
    s.to(End);
    assert_eq!(s.stack().len(), 1);
}

// The permanent has an own ability, but its cost was not paid. [CR 608.3g, 702.152a, 702.152b]
#[test]
fn blitz_given_only_to_spells() {
    assert_eq!(blitzed("2 Forest; Spell Blitz Giver", "Blitzer", 1), (false, 0, 1));
}

// What entered has stopped being a creature. [CR 702.100a, 702.100c]
#[test]
fn evolve_when_it_is_no_creature_any_more() {
    let mut s =
        scene().battlefield(A, "Evolver").hand(A, "Big Bear; Unmake").start(A, PrecombatMain);
    s.cast(A, "Big Bear").pay().resolve();
    assert_eq!(s.stack().len(), 1);
    s.cast_at(A, "Unmake", "Big Bear").pay().resolve().resolve();
    assert_eq!(size(&s, "Evolver"), (3, 3));
}

// It comes first even if it is written last. [CR 702.174j]
#[test]
fn gift_before_everything_else() {
    let mut s = scene().hand(A, "Second Present").start(A, PrecombatMain);
    s.begin_cast(A, "Second Present");
    pay_one(&mut s);
    assert_eq!(s.names(B, Zone::Hand).len(), 1);
    assert_eq!(s.life(B), 19);
}

// The copy was paid for too. [CR 702.175a, 707.10]
#[test]
fn copy_of_a_spell_with_offspring() {
    let mut s = scene()
        .battlefield(A, "2 Forest")
        .hand(A, "One Offspring; Copy Spell")
        .start(A, PrecombatMain);
    s.begin_cast(A, "One Offspring").expects(A, Reason::OptionalCosts);
    let first = s.options()[0];
    s.choose(first).pay().cast_at(A, "Copy Spell", "One Offspring").pay().resolve();
    finish(&mut s);
    assert_eq!(count(&s, "One Offspring"), 4);
}

// The token is created even so. [CR 608.2h, 702.175a]
#[test]
fn offspring_of_what_is_gone() {
    let mut s =
        scene().battlefield(A, "5 Forest").hand(A, "Two Offspring; Kill").start(A, PrecombatMain);
    s.begin_cast(A, "Two Offspring");
    pay_one(&mut s);
    s.cast_at(A, "Kill", "Two Offspring").pay().resolve();
    while !s.stack().is_empty() {
        s.resolve();
    }
    assert_eq!(count(&s, "Two Offspring"), 1);
    assert_eq!(size(&s, "Two Offspring"), (1, 1));
}

// It is exiled, and only its owner may cast it later. [CR 702.185a, 702.185b]
#[test]
fn warp_under_other_control() {
    let mut s = scene()
        .battlefield(A, "1 Forest")
        .battlefield(B, "6 Forest")
        .hand(A, "Warper")
        .hand(B, "Steal")
        .start(A, PrecombatMain);
    s.cast(A, "Warper").pay().resolve();
    s.priority(B).cast_at(B, "Steal", "Warper").pay().resolve();
    assert_eq!(s.names(B, Zone::Battlefield).len(), 7);
    s.to(End).resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Warper"]);
    let card = s.game.zone(Zone::Exile, A)[0];
    assert!(s.game.chars(card).designations.contains(Designation::Warped));
    s.to_turn(B, PrecombatMain);
    assert!(!s.offers("Warper"));
}

// Only what is printed below it is given. [CR 702.165c]
#[test]
fn backup_and_a_copy_effect() {
    let mut s = scene()
        .battlefield(A, "Saiba Cryptomancer; Hill Giant")
        .hand(A, "Flying Twin")
        .start(A, PrecombatMain);
    s.cast_at(A, "Flying Twin", "Saiba Cryptomancer").pay().resolve();
    s.target(&["Hill Giant"]).resolve();
    let c = s.game.chars(s.permanent("Hill Giant"));
    assert!(c.has(Keyword::Hexproof));
    assert!(!c.has(Keyword::Flying));
}

// The card asks for its own bargain ability only, so the other one gives no bonus. Each can be
// paid for. [CR 607.5, 702.166c]
#[test]
fn bargain_given() {
    for (nth, life) in [(0, 26), (1, 21)] {
        let s = scene().battlefield(A, "Bargain Giver; Memnite").hand(A, "Bargainer");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Bargainer").expects(A, Reason::OptionalCosts);
        s.choose(s.options()[nth]);
        while s.decision().reason != Reason::Priority {
            match s.decision().reason {
                Reason::OptionalCosts => s.choose(Choice::Done),
                _ => s.select(&["Memnite"]),
            };
        }
        s.resolve();
        assert_eq!(s.life(A), life);
    }
}
// A spell ability that is given with a cost knows about that cost. [CR 607.5, 702.174b]
#[test]
fn gift_given() {
    let mut s = scene().battlefield(A, "Gift Giver").hand(A, "Zap").start(A, PrecombatMain);
    s.begin_cast(A, "Zap");
    pay_one(&mut s);
    assert_eq!((s.names(B, Zone::Hand).len(), s.life(B)), (1, 19));
}
// Whichever flashback ability it was cast with, it is exiled. [CR 400.7g, 702.34a]
#[test]
fn flashback_given_and_printed() {
    for (card, ways) in [("Zap", 1), ("Flash Zap", 2), ("Same Zap", 2)] {
        for nth in 0..ways {
            let s = scene().battlefield(A, "Forest; Flashback Giver").graveyard(A, card);
            let mut s = s.start(A, PrecombatMain);
            s.begin_cast(A, card);
            if ways > 1 {
                let way = s.options()[nth];
                s.expects(A, Reason::WhichCost).choose(way);
            }
            s.pay().resolve();
            assert_eq!((s.life(B), s.names(A, Zone::Exile)), (19, vec![card.to_string()]));
        }
    }
}
// Each instance triggers. [CR 702.91b, 702.101b, 702.108b]
#[test]
fn several_instances_on_one_permanent() {
    let s = scene().battlefield(A, "Monk; Extorter; Swamp").hand(A, "Zap").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Zap");
    settle(&mut s);
    assert_eq!(s.stack().len(), 5);
    let mut paid = false;
    while !s.stack().is_empty() {
        s.pass().pass();
        if s.decision().reason == Reason::MayPay {
            s.yes_no(A, Reason::MayPay, !paid);
            if !paid {
                s.pay();
            }
            paid = true;
        }
    }
    assert_eq!((size(&s, "Monk"), s.life(A), s.life(B)), ((3, 3), 21, 18));
    let mut s = scene().battlefield(A, "Drummer; Bear; Monk").start(A, DeclareAttackers);
    s.attack(&["Drummer", "Bear"]);
    settle(&mut s);
    s.resolve().resolve();
    assert_eq!((size(&s, "Drummer"), size(&s, "Bear"), size(&s, "Monk")), ((1, 1), (4, 2), (1, 1)));
}
