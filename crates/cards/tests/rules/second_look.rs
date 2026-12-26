//! What reading the rules again from beginning to end found.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    commanders::CommanderGame,
    types::{CounterKind, ManaType},
};

const CARDS: &str = r#"[
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Destroy(All([OneOf([Type(Creature), Type(Enchantment)]), Not(Has(Indestructible))]))])]),
  (name: "Rite", mana_cost: "{1}", types: [Enchantment], subtypes: ["Aura"], abilities: [
    Enchant([Type(Creature)]),
    Static(what: [Among(Host(This))], does: [Gain([Triggered(when: Moves(what: [Type(Creature)],
      from: Battlefield, to: Graveyard), body: (effects: [GainLife(who: You, amount: N(1))]))])])]),
  (name: "Rock", types: [Creature], power: 0, toughness: 5, abilities: [Keyword(Indestructible)]),
  (name: "Echoer", types: [Creature], power: 1, toughness: 1, abilities: [
    TriggersAgain(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      of: [ControlledBy(You)])]),
  (name: "Always", types: [Enchantment], abilities: [TriggersAgain(of: [ControlledBy(You)])]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Homesick", types: [Artifact], abilities: [
    Triggered(when: State(Not(Exists([Type(Land), ControlledBy(You)]))),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Bearer", types: [Creature], subtypes: ["Flagbearer"], power: 1, toughness: 1, abilities: [
    Must(what: Target(who: Opponents, what: [Subtype("Flagbearer")]))]),
  (name: "Any Flag", types: [Artifact], abilities: [
    Must(what: Target(who: Players, what: [Subtype("Flagbearer")], triggers: true))]),
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [AnyTarget])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Zap Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)], min: N(0), max: N(2))],
      effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Zap Both", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [AnyTarget])],
      effects: [Damage(to: Target(0), amount: N(1)), Damage(to: Target(1), amount: N(1))])]),
  (name: "Upkeep Zap", types: [Artifact], abilities: [
    Triggered(when: Step(step: Upkeep, whose: You), body: (targets: [(what: [AnyTarget])],
      effects: [Damage(to: Target(0), amount: N(1))]))]),
  (name: "Watcher", types: [Enchantment], abilities: [
    Triggered(when: Activates(who: Players), body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: Activates(who: Players, loyalty: true),
      body: (effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "Walker", types: [Planeswalker], loyalty: 3, abilities: [
    Activated(cost: [Loyalty(N(1))], sorcery_speed: true, body: (effects: [Draw(who: You)]))]),
  (name: "Button", types: [Artifact], abilities: [
    Activated(cost: [Mana("{0}")], body: (effects: [Draw(who: You)])),
    Activated(cost: [Tap], body: (effects: [AddMana([Red])]))]),
  (name: "Homestead", types: [Enchantment], abilities: [
    Triggered(when: PlaysLand(who: Opponents), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Settle", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Hand), OwnedBy(You), Type(Land)]), to: Battlefield)])]),
  (name: "Red Sun", types: [Artifact], abilities: [
    Triggered(when: AddsMana(who: You, what: [Type(Land)], kind: Red),
      body: (effects: [AddMana([Red])]))]),
  (name: "Vent", types: [Land], abilities: [
    Activated(cost: [Sacrifice(what: [This])], body: (effects: [AddMana([Red])]))]),
  (name: "Gamble", mana_cost: "{0}", types: [Instant], abilities: [
    AdditionalCost([Discard(what: [], random: true), Life(N(2))]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Duelist", types: [Creature], power: 3, toughness: 9, abilities: [
    Triggered(when: BecomesBlocked(what: [This], exactly: 1),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Yank", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Single File", types: [Enchantment], abilities: [
    Cant(what: AttackMoreThan(n: 1, each_turn: true))]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Extra(what: [Combat])])]),
  (name: "Prelude", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Extra(what: [Step(Upkeep)], after: Before(Draw))])]),
  (name: "Coward", types: [Creature], power: 0, toughness: 9, abilities: [
    MoreBlocks(what: [This], n: 1),
    BlockCost(what: [This], whom: [Power(Ge, N(3))], cost: [Mana("{1}")])]),
  (name: "Once", types: [Artifact], abilities: [
    Triggered(when: Casts(who: Players), do_once: true, body: (effects: [
      May(who: You, then: [GainLife(who: You, amount: N(1))])]))]),
  (name: "Take It", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Nothing", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [])]),
  (name: "Mimic", types: [Creature], power: 2, toughness: 2, abilities: [
    Static(what: [This], does: [GainLike(words: [Flying], from: All([Type(Creature), Other]))])]),
  (name: "Updraft", mana_cost: "{0}", types: [Enchantment], abilities: [
    Static(what: [Type(Creature), Power(Ge, N(3))], does: [Gain([Keyword(Flying)])])]),
  (name: "Keeper", types: [Artifact], abilities: [
    Cant(what: PutCounters([Type(Creature), Power(Ge, N(3))]))]),
  (name: "Shift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [Type(Creature)])], effects: [
      MoveCounters(kind: "+1/+1", from: Target(0), onto: Target(1))])]),
  (name: "Study", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Draw(who: You, count: N(2), slot: "drawn")])]),
  (name: "Riddle", types: [Enchantment], abilities: [
    Replace(would: DrawCards(who: You, at_least: 1), does: [Amount(Sum([TriggeringAmount, N(1)]))])]),
  (name: "Swift Blade", types: [Artifact], subtypes: ["Equipment"], abilities: [
    Keyword(Phasing), Named(word: Equip, cost: [Mana("{0}")])]),
  (name: "Fade", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Phase(out: Target(0))])]),
  (name: "Rusher", types: [Creature], power: 7, toughness: 7, abilities: [
    Keyword(TrampleOverPlaneswalkers)]),
  (name: "Siege", types: [Battle], subtypes: ["Siege"], defense: 4),
  (name: "Raze", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Battle)])], effects: [Destroy(Target(0))])]),
  (name: "Arm", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [In(Graveyard), Subtype("Equipment")]), (what: [Type(Creature)])],
      effects: [Move(what: Target(0), to: Battlefield, attached: Target(1))])]),
  (name: "Petrify", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [CardTypes(types: [Artifact])], until: Forever)])]),
  (name: "Bounce", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Become Memnite", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [Named("Memnite")])], effects: [
      BecomeCopy(what: Target(0), of: Target(1))])]),
  (name: "Fetch", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Choose(from: [In(Outside), OwnedBy(You)], slot: "it"),
      Move(what: Slot("it"), to: Hand)])]),
  (name: "Venom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [PutCounters(kind: "poison", on: Opponents)])]),
  (name: "Spread", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Proliferate)])]),
  (name: "Vault", types: [Artifact], abilities: [
    Activated(cost: [Mana("{0}")], body: (effects: [
      Move(what: Top(), to: Exile, slot: "exiled"), Link("exiled")])),
    Activated(cost: [Mana("{0}")], body: (effects: [Move(what: Linked("exiled"), to: Hand)]))]),
  (name: "Learner", types: [Creature], power: 1, toughness: 1, abilities: [
    Static(what: [This], does: [GainActivated(All([Type(Artifact)]))])]),
  (name: "Shield", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      Rules(rules: [Replace(would: Damage(to: [Among(You)]), does: [Redirect(Target(0))])])])]),
  (name: "Open Book", types: [Enchantment], abilities: [Shows(what: Top(of: Players))]),
  (name: "Void", types: [Enchantment], abilities: [
    Replace(would: Move(what: [], to: Graveyard), does: [To(zone: Exile)])]),
  (name: "Digger", types: [Creature], power: 1, toughness: 1, abilities: [
    Morph(cost: [Mill(N(1)), Mill(N(1))])]),
  (name: "Pair", types: [Land], abilities: [
    Activated(cost: [Tap], body: (effects: [AddMana([Green, Green])]))]),
  (name: "Sphere", types: [Artifact], abilities: [
    Replace(would: Mana(from: [Type(Land)], at_least: 2), does: [ManaOf(of: These([Colorless]))])]),
  (name: "Harass", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [Defending], slot: "who"), LoseLife(who: Slot("who"), amount: N(1))])]),
  (name: "Ambush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), ControlledBy(All([Defending]))])],
      effects: [Destroy(Target(0))])]),
  (name: "Taunt", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseLife(who: Defender, amount: N(1))])]),
  (name: "Join In", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Planeswalker)])], effects: [
      Create(combat: Some(Attacking(whom: Some(Target(0)))), token: New(
        types: [Creature], subtypes: ["Soldier"], power: N(1), toughness: N(1)))])]),
  (name: "Toll", types: [Enchantment], abilities: [
    AttackCost(whom: You, cost: [Mana("{1}")], times: Count(All([Type(Creature), Tapped])))]),
  (name: "Split", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)], min: N(2), max: N(2), divide: N(3))],
      effects: [Damage(to: Target(0), amount: Divided)])]),
  (name: "Swerve", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [
      ChangeTargets(what: Target(0), how: All)])]),
  (name: "Lead", mana_cost: "{0}", supertypes: [Legendary], types: [Creature], power: 2, toughness: 2),
  (name: "Subgame", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Fire", mana_cost: "{1}{R}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])],
   other: Split(name: "Ice", mana_cost: "{1}{U}", types: [Instant], abilities: [
    Spell(effects: [Draw(who: You)])])),
  (name: "Twice Shy", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(Hexproof), Keyword(Hexproof)]),
  (name: "Expose", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Lose([Hexproof])])])]),
  (name: "Halfling", mana_cost: "{2/W}", types: [Creature], power: 1, toughness: 1),
  (name: "Descend", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [Venture()])]),
  (name: "Clean Up", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([])), Move(what: All([In(Command)]), to: Hand)])]),
  (name: "Offerings", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [ForEach(what: Players, slot: "p", do: [
      Reflexive(body: (effects: [GainLife(who: You, amount: N(1))]))])])]),
  (name: "Prelude Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Extra(what: [Step(Draw)], after: ThisStep)])]),
  (name: "Prelude Three", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Extra(what: [Step(Upkeep)], after: ThisStep)])]),
  (name: "Rebate", types: [Artifact], abilities: [
    CostChange(of: Spells(cast_by: You), by: Less(mana: "{W/U}"))]),
  (name: "Double", mana_cost: "{W}{U}", types: [Instant], abilities: [Spell(effects: [])]),
  (name: "Promote", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Enchantment)])], effects: [PutCounters(kind: "level", on: Target(0))])]),
  (name: "One Each", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature), ControlledBy(Opponents)], each: Opponents)],
      effects: [Destroy(Target(0))])]),
  (name: "New Aim", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [ChangeTargets(what: Target(0), how: New)])]),
  (name: "Other Aim", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [ChangeTargets(what: Target(0), how: All)])]),
  (name: "Take", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Phase(out: Target(0))])]),
  (name: "Lure", types: [Artifact], subtypes: ["Clue"], abilities: [
    Must(what: Target(who: Opponents, what: [Subtype("Clue")]))]),
  (name: "Zap Things", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Not(Player)]), (what: [Not(Player)])], effects: [
      Destroy(Target(0)), Destroy(Target(1))])]),
  (name: "Either", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [May(
    then: [Choose(from: [In(Graveyard), OwnedBy(You), Type(Creature)], slot: "it"),
      Move(what: Slot("it"), to: Hand)],
    or_else: [GainLife(who: You, amount: N(1))])])]),
  (name: "Doubt", types: [Enchantment], abilities: [
    CostChange(of: Spells(what: []), by: More([Mana("{W/P}{W/U}")]))]),
  (name: "Census", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      GainLife(who: You, amount: Count(All([Type(Creature)]))),
      GainLife(who: You, amount: Times(10, Count(All([In(Graveyard), Type(Creature)])))),
      GainLife(who: You, amount: Times(100, Count(All([In(Stack), Spell, Type(Creature)]))))])]),
  (name: "Bear", mana_cost: "{0}", types: [Creature], power: 2, toughness: 2, abilities: [Keyword(Flash)]),
  (name: "Muster", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Create(token: New(types: [Creature], power: N(1), toughness: N(1)))])]),
  (name: "Pick One", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [Type(Creature)], slot: "it"), Destroy(Slot("it"))])]),
  (name: "Ground", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Lose([Flying])])])]),
  (name: "Lift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Gain([Keyword(Flying)])])])]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Wastes").library(B, "20 Wastes")
}

/// Put waiting triggers of one player on the stack in any order.
fn in_any_order(s: &mut Play) -> &mut Play {
    while s.decision().reason == Reason::TriggerOrder {
        s.answer(Answer::Choose(0));
    }
    s
}

// ---- Triggers that look back ----

// The survivor has lost the ability by then, but had it until then. [CR 603.10, 603.10a]
#[test]
fn an_ability_lost_in_the_same_event() {
    let mine = "Rock; Rite (on Rock); 2 Memnite";
    let mut s = scene().battlefield(A, mine).hand(A, "Doom").start(A, PrecombatMain);
    s.cast(A, "Doom").resolve();
    in_any_order(&mut s);
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!(s.life(A), 22);
}
// What makes it trigger once more dies at the same time. [CR 603.2d, 603.10a]
#[test]
fn an_additional_time_from_something_that_died_too() {
    let s = scene().battlefield(A, "Rock; Rite (on Rock); Echoer; Memnite").hand(A, "Doom");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Doom").resolve();
    in_any_order(&mut s);
    assert_eq!(s.stack().len(), 4);
}
// [CR 603.2d, 603.8]
#[test]
fn a_state_trigger_an_additional_time() {
    for (mine, times) in [("Homesick", 1), ("Homesick; Always", 2)] {
        let mut s = scene().battlefield(A, mine).start(A, PrecombatMain);
        in_any_order(&mut s);
        assert_eq!(s.stack().len(), times);
    }
}
// Whoever controls it then hasn't done it yet. [CR 603.2h]
#[test]
fn doing_it_once_for_each_controller() {
    let s = scene().battlefield(A, "Once").hand(A, "2 Nothing").hand(B, "Take It; 2 Nothing");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Nothing").pass().pass().yes_no(A, Reason::May, true).resolve();
    s.cast(A, "Nothing").resolve();
    assert_eq!((s.life(A), s.stack().len()), (21, 0));
    s.cast_at(B, "Take It", "Once").resolve();
    s.cast(B, "Nothing").pass().pass().yes_no(B, Reason::May, true).resolve();
    s.cast(B, "Nothing").resolve();
    assert_eq!((s.life(B), s.stack().len()), (21, 0));
}

// ---- Targets that must be chosen ----

// [CR 601.2c]
#[test]
fn a_flagbearer_must_be_chosen() {
    let s = scene().battlefield(A, "Memnite").battlefield(B, "Bearer; Rock");
    let mut s = s.hand(A, "Zap; Zap Two; Zap Both").hand(B, "Zap").start(A, PrecombatMain);
    let mut t = s.clone();
    s.begin_cast(A, "Zap").expects(A, Reason::Targets);
    assert_eq!(s.candidates(), ["Bearer"]);
    // Not by its controller.
    t.priority(B).begin_cast(B, "Zap");
    assert_eq!(t.candidates().len(), 5);
    // One is enough, and then the others are free.
    let mut t = scene().battlefield(B, "2 Bearer; Rock").hand(A, "Zap Two").start(A, PrecombatMain);
    t.begin_cast(A, "Zap Two").expects(A, Reason::Targets).select(&["Bearer"]);
    assert_eq!(t.candidates(), ["Bearer", "Rock"]);
    t.select(&[]).resolve();
    assert_eq!(t.names(B, Zone::Battlefield), ["Bearer", "Rock"]);
}
// Either of two targets will do. [CR 601.2c]
#[test]
fn one_of_several_targets_is_the_flagbearer() {
    let s = scene().battlefield(B, "Bearer; Rock").hand(A, "Zap Both");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Zap Both");
    assert_eq!(s.candidates(), ["Bearer", "Rock"]);
    let mut t = s.clone();
    s.select(&["Rock"]);
    assert_eq!(s.candidates(), ["Bearer"]);
    t.select(&["Bearer"]);
    assert_eq!(t.candidates().len(), 4);
}
// Only casting and activating, unless it says more. [CR 601.2c, 603.3d]
#[test]
fn a_trigger_and_a_flagbearer() {
    for (theirs, n) in [("Bearer; Rock", 4), ("Bearer; Rock; Any Flag", 1)] {
        let s = scene().battlefield(A, "Upkeep Zap").battlefield(B, theirs);
        let s = s.start(A, Upkeep);
        assert_eq!(s.candidates().len(), n);
    }
}

// ---- What else can trigger ----

// Mana abilities don't count. [CR 602.1c, 605.1a, 606.1]
#[test]
fn whenever_an_ability_is_activated() {
    let s = scene().battlefield(A, "Watcher; Walker; Button");
    let mut s = s.start(A, PrecombatMain);
    s.activate_nth("Button", 1);
    assert!(s.stack().is_empty());
    s.activate_nth("Button", 0).resolve().resolve();
    assert_eq!(s.life(A), 21);
    s.activate("Walker");
    in_any_order(&mut s);
    assert_eq!(s.stack().len(), 3);
}
// A land that an effect puts onto the battlefield isn't played. [CR 601.1a, 305.4]
#[test]
fn whenever_an_opponent_plays_a_land() {
    let s = scene().battlefield(B, "Homestead").hand(A, "2 Forest; Settle");
    let mut s = s.start(A, PrecombatMain);
    s.play_land(A, "Forest");
    assert_eq!(s.stack().len(), 1);
    s.resolve().cast(A, "Settle").resolve();
    assert!(s.stack().is_empty());
}
// Nothing is tapped for this mana. It doesn't use the stack. [CR 605.1b, 605.4a]
#[test]
fn mana_from_a_sacrifice() {
    let s = scene().battlefield(A, "Red Sun; Vent; Button; Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Vent");
    assert_eq!((s.mana(A).len(), s.stack().len()), (2, 0));
    s.activate("Mountain");
    assert_eq!(s.mana(A).len(), 4);
    s.activate_nth("Button", 1);
    assert_eq!(s.mana(A).len(), 5);
}

// ---- Costs ----

// Chance comes last, and nobody chooses the card. [CR 601.2h]
#[test]
fn discarding_at_random_as_a_cost() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS).library(A, "Wastes");
        let s = s.hand(A, "Gamble; Forest; Island; Swamp; Mountain");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Gamble");
        let last: Vec<_> = s
            .batches()
            .filter(|b| b.iter().any(|e| matches!(e, Event::LoseLife { .. } | Event::Move(_))))
            .collect();
        assert!(last.last().unwrap().iter().any(|e| matches!(e, Event::Move(_))));
        seen.extend(s.names(A, Zone::Graveyard));
    }
    assert_eq!(seen.len(), 4);
}
// The one that costs something doesn't have to come first. [CR 509.1d]
#[test]
fn a_cost_for_blocking_one_of_two() {
    for mine in ["Memnite; Craw Wurm", "Craw Wurm; Memnite"] {
        let s = scene().battlefield(A, mine).battlefield(B, "Coward; Forest");
        let mut s = s.start(A, BeginCombat);
        s.attack(&["Memnite", "Craw Wurm"]);
        s.block(&[("Coward", "Memnite"), ("Coward", "Craw Wurm")]).pay();
        assert!(s.tapped("Forest"), "{mine}");
    }
}

// ---- Combat ----

// Also because one of two is gone. [CR 509.3e]
#[test]
fn blocked_by_exactly_one() {
    let s = scene().battlefield(A, "Duelist").battlefield(B, "2 Rock").hand(A, "2 Yank");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Duelist"]);
    let mut t = s.clone();
    t.block(&[("Rock", "Duelist")]);
    assert_eq!(t.stack().len(), 1);
    s.block(&[("Rock", "Duelist"), ("Rock#2", "Duelist")]);
    assert!(s.stack().is_empty());
    s.cast_at(A, "Yank", "Rock").resolve();
    assert_eq!(s.stack().len(), 1);
    s.resolve().cast_at(A, "Yank", "Rock").resolve();
    assert!(s.stack().is_empty());
}
// Those of an earlier combat count. [CR 508.1c, 508.1d#1]
#[test]
fn one_attacker_each_turn() {
    let s = scene().battlefield(A, "Single File; Memnite; Rock").hand(A, "Again");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Memnite"]).to(EndCombat).cast(A, "Again").resolve();
    while s.decision().reason != Reason::Attackers {
        s.pass();
    }
    let rock = s.permanent("Rock");
    s.refuses(Answer::Attack(vec![(rock, B.into())]));
}

// ---- Steps ----

// [CR 500.9]
#[test]
fn an_additional_step_before_another() {
    let mut s = scene().hand(A, "Prelude").start(A, Upkeep);
    s.cast(A, "Prelude").resolve().to(Draw);
    assert_eq!(s.steps(), [Upkeep, Upkeep, Draw]);
}

// ---- Counters and draws ----

// They stay where they are. [CR 122.5]
#[test]
fn moving_counters_onto_something_that_cant_have_any() {
    for (to, stays) in [("Memnite", 0), ("Craw Wurm", 1)] {
        let s = scene().battlefield(A, "Rock (1 +1/+1); Memnite; Craw Wurm; Keeper");
        let mut s = s.hand(A, "Shift").start(A, PrecombatMain);
        s.begin_cast(A, "Shift").target(&["Rock"]).target(&[to]).pay().resolve();
        let rock = s.permanent("Rock");
        let left = s.game.object(rock).unwrap().counters.values().sum::<u32>();
        assert_eq!(left, stays);
    }
}

// However many the effect remembers. [CR 121.2a]
#[test]
fn drawing_cards_that_are_remembered() {
    let s = scene().battlefield(A, "Riddle").hand(A, "Study").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Study").resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 3);
}

// ---- Phasing, trampling, attaching ----

// Both phase in at the same time, and it is still attached. [CR 702.26i]
#[test]
fn equipment_and_creature_phase_in_together() {
    let s = scene().battlefield(A, "Swift Blade; Rock").hand(A, "Fade").start(A, PrecombatMain);
    let mut s = s;
    s.activate("Swift Blade").target(&["Rock"]).pay().resolve();
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    s.cast_at(A, "Fade", "Rock").resolve();
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    let (blade, rock) = (s.permanent("Swift Blade"), s.permanent("Rock"));
    assert_eq!(s.game.object(blade).unwrap().attached, Some(rock.into()));
}
// It attacked no planeswalker. [CR 702.19e, 506.4c]
#[test]
fn trampling_over_planeswalkers_at_a_battle() {
    let s = scene().battlefield(A, "Rusher; Siege").hand(A, "Raze");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("Rusher", "Siege")]).cast_at(A, "Raze", "Siege").resolve();
    s.to(EndCombat);
    assert_eq!(s.life(B), 20);
}
// [CR 702.151b]
#[test]
fn reconfigure_entering_attached() {
    let s = scene().battlefield(A, "Rock").graveyard(A, "Rabbit Battery").hand(A, "Arm");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Arm").target(&["Rabbit Battery"]).target(&["Rock"]).pay().resolve();
    let battery = s.permanent("Rabbit Battery");
    assert!(s.game.object(battery).unwrap().attached.is_some());
    assert_eq!(s.game.chars(battery).power, None);
}
// "This creature" is this object, whatever it is now. [CR 700.7, 702.142a]
#[test]
fn boasting_as_an_artifact() {
    let s = scene().battlefield(A, "Dragonkin Berserker; 5 Mountain").hand(A, "Petrify");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Dragonkin Berserker"]).to(PostcombatMain);
    s.cast_at(A, "Petrify", "Dragonkin Berserker").resolve();
    assert!(s.can_activate("Dragonkin Berserker"));
}

// ---- Several players ----

fn several(players: usize) -> Scenario {
    let mut s = Scenario::of(players).define(CARDS);
    for p in [A, B, C].into_iter().take(players) {
        s = s.library(p, "20 Wastes");
    }
    s
}
// One for each opponent, but one ability that sacrifices them. [CR 702.141a]
#[test]
fn encore_against_two_opponents() {
    let s = several(3).battlefield(A, "4 Mountain").graveyard(A, "Impulsive Pilferer");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Impulsive Pilferer").pay().resolve();
    let created = |b: &&Vec<Event>| b.iter().any(|e| matches!(e, Event::CreateToken { .. }));
    assert_eq!(s.batches().filter(created).count(), 1);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let (x, y) = ("Impulsive Pilferer", "Impulsive Pilferer#2");
    let [x, y] = [x, y].map(|n| s.permanent(n));
    s.refuses(Answer::Attack(vec![(x, B.into()), (y, B.into())]));
    let across = vec![(x, B.into()), (y, C.into())];
    let across_too = vec![(x, C.into()), (y, B.into())];
    let ways = [across, across_too].map(|w| s.game.clone().submit(Answer::Attack(w)).is_ok());
    assert_eq!(ways.iter().filter(|w| **w).count(), 1);
    let way = if ways[0] { [B, C] } else { [C, B] };
    s.answer(Answer::Attack(vec![(x, way[0].into()), (y, way[1].into())])).to(End);
    assert_eq!((s.life(B), s.life(C), s.stack().len()), (19, 19, 1));
}
// [CR 702.117a]
#[test]
fn surge_after_a_teammate() {
    let teams = |c: &mut Config| c.teams = vec![0, 0, 1, 1];
    for (who, can) in [(B, true), (C, false)] {
        let s = Scenario::of_with(4, teams).define(CARDS).battlefield(A, "3 Island");
        let s = s.hand(A, "Comparative Analysis").hand(who, "Nothing");
        let mut s = s.start(A, PrecombatMain);
        s.cast(who, "Nothing").resolve().priority(A);
        assert_eq!(s.offers("Comparative Analysis"), can);
    }
}
// Only teams with shared turns share the first draw and their poison. [CR 103.8c, 904.13, 810.10]
#[test]
fn what_players_against_an_archenemy_share() {
    let rules = Config::archenemy_commander(2);
    let s = Scenario::of_with(3, |c| {
        let Config { teams, archenemies, shared_turns, shared_life, commander, .. } = rules;
        *c = Config { teams, archenemies, shared_turns, shared_life, commander, ..c.clone() };
    });
    let mut s = s.define(CARDS).library(B, "20 Wastes").library(C, "20 Wastes");
    s = s.library(A, "20 Wastes").hand(A, "Venom; Spread");
    let mut s = s.start(A, Upkeep);
    s.cast(A, "Venom");
    in_any_order(&mut s);
    s.resolve().cast(A, "Spread").pass().pass();
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.select(&["B", "C"]);
    let poison = |p| s.game.player(p).counters.get(&CounterKind::new("poison")).copied();
    assert_eq!([poison(B), poison(C)], [Some(2); 2]);
    s.to(PrecombatMain);
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
}
// The effect does nothing: the damage is dealt to whom it would have been. [CR 614.9]
#[test]
fn redirecting_to_somebody_who_left() {
    let s = several(3).hand(A, "Shield").hand(B, "Zap").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Shield", "C").resolve();
    s.game.concede(C);
    s.game.run();
    s.cast_at(B, "Zap", "A").resolve();
    assert_eq!(s.life(A), 19);
}
// Whose hand it is gets chosen as it is activated. [CR 107.3c, 602.2b]
#[test]
fn an_opponent_chosen_for_x() {
    let s = several(3).battlefield(A, "Bargaining Table; 3 Forest").hand(B, "4 Swamp");
    let mut s = s.hand(C, "2 Swamp").start(A, PrecombatMain);
    s.activate("Bargaining Table").expects(A, Reason::Opponent);
    // Four can't be paid.
    s.choose(Choice::Player(C)).pay().resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
    assert!(s.tapped("Forest#2") && !s.tapped("Forest#3"));
}

// ---- The end of a turn ----

// Leaving the commander where it is performs no action, so nobody gets priority. [CR 514.3a, 903.9a]
#[test]
fn discarding_a_commander_in_the_cleanup_step() {
    for (moves, cleanups) in [(true, 2), (false, 1)] {
        let s = Scenario::with(|c| c.commander = Some(CommanderGame::Commander)).define(CARDS);
        let s = s.library(B, "9 Wastes").hand(A, "Isamaru, Hound of Konda (commander); 7 Wastes");
        let mut s = s.start(A, End);
        s.to(Cleanup).select(&["Isamaru, Hound of Konda"]);
        s.expects(A, Reason::CommandZone).select(if moves {
            &["Isamaru, Hound of Konda"]
        } else {
            &[]
        });
        while s.game.turn().active == A {
            s.pass_or_decline();
        }
        assert_eq!(s.steps().iter().filter(|x| **x == Cleanup).count(), cleanups);
    }
}

// ---- What is seen ----

// Also the part of it that was face down under the others. [CR 708.9]
#[test]
fn a_face_down_part_that_leaves() {
    let s = scene().battlefield(A, "Gray Ogre (face down); 5 Forest");
    let mut s = s.hand(A, "Gemrazer; Bounce").start(A, PrecombatMain);
    s.begin_cast(A, "Gemrazer");
    if s.decision().reason == Reason::WhichCost {
        let way = s.options().into_iter().find(|c| matches!(c, Choice::AlternativeCost(_)));
        s.choose(way.unwrap());
    }
    s.target(&["Gray Ogre"]).pay().pass().pass().yes_no(A, Reason::MergeOver, true);
    s.cast_at(A, "Bounce", "Gemrazer").pay().resolve();
    let seen = s.game.observe(B);
    let mut names: Vec<_> = seen.players[0].hand.iter().map(|o| o.chars.name.to_string()).collect();
    names.sort();
    assert_eq!(names, ["Gemrazer", "Gray Ogre"]);
}
// Not until the special action is done. [CR 401.5]
#[test]
fn the_top_card_during_a_special_action() {
    let s = Scenario::new().define(CARDS).library(A, "Island; Forest; Swamp");
    let mut s = s.battlefield(A, "Open Book; Digger (face down); 2 Void").start(A, PrecombatMain);
    let known = |s: &Play| {
        let seen = s.game.observe(B).players[0].library.clone();
        seen.iter().map(|(_, o)| o.chars.name.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(known(&s), ["Island"]);
    s.turn_up("Digger");
    // Two effects want to replace each move: the first card has gone when the second is asked about.
    s.expects(A, Reason::Replacement).answer(Answer::Choose(0));
    s.expects(A, Reason::Replacement);
    assert_eq!(s.names(A, Zone::Exile), ["Island"]);
    assert_eq!(known(&s), Vec::<String>::new());
    s.answer(Answer::Choose(0));
    assert_eq!(known(&s), ["Swamp"]);
}

// ---- Others ----

// It was in the starting deck, whatever it is a copy of now. [CR 903.11a]
#[test]
fn a_card_of_the_starting_deck_from_outside() {
    let s = Scenario::with(|c| c.commander = Some(CommanderGame::Commander)).define(CARDS);
    let s = s.battlefield(A, "Runeclaw Bear; Memnite").hand(A, "Fetch; Become Memnite");
    let s = s.sideboard(A, "Runeclaw Bear; Llanowar Elves");
    let mut s = s.commander(A, "Derevi, Empyrial Tactician").start(A, PrecombatMain);
    s.begin_cast(A, "Become Memnite").target(&["Runeclaw Bear"]).target(&["Memnite"]);
    s.pay().resolve().cast(A, "Fetch").pass().pass();
    assert_eq!(s.candidates(), ["Llanowar Elves"]);
}
// Each pair of linked abilities stays a pair. [CR 607.5]
#[test]
fn linked_abilities_of_two_others() {
    let mut s = scene().battlefield(A, "Learner; 2 Vault").start(A, PrecombatMain);
    s.activate_nth("Learner", 0).resolve().activate_nth("Learner", 3).resolve();
    assert_eq!(s.names(A, Zone::Exile).len(), 1);
    s.activate_nth("Learner", 1).resolve();
    assert_eq!(s.names(A, Zone::Exile).len(), 0);
}
// Whether it has flying depends on the other, which is newer. [CR 613.8a]
#[test]
fn having_what_another_was_given() {
    let s = scene().battlefield(A, "Mimic; Craw Wurm").hand(A, "Updraft");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Updraft").resolve();
    let mimic = s.permanent("Mimic");
    assert!(s.game.chars(mimic).has(mtg_engine::card::Keyword::Flying));
}

// ---- What could be produced ----

// What replaces the mana counts, if the land would be tapped for enough of it. [CR 106.7]
#[test]
fn replacing_what_a_land_could_produce() {
    use mtg_engine::types::ManaType::*;
    let colors = |theirs: &str, water: bool| {
        let s = scene().battlefield(A, "Exotic Orchard").battlefield(B, theirs);
        let mut s = s.start(A, PrecombatMain);
        if water {
            s.priority(B).activate("Deep Water").pay().resolve().priority(A);
        }
        s.activate("Exotic Orchard");
        let all: Vec<_> = <ManaType as mtg_engine::types::Flag>::ALL.to_vec();
        match s.decision().reason {
            Reason::ManaColor => {
                all.into_iter().filter(|m| s.options().contains(&Choice::Mana(*m))).collect()
            }
            _ => s.mana(A),
        }
    };
    assert_eq!(colors("Forest", false), [Green]);
    assert_eq!(colors("Forest; Deep Water; Island (tapped)", false), [Blue, Green]);
    assert_eq!(colors("Forest; Deep Water; Island", true), [Blue]);
    assert_eq!(colors("Forest; Pulse of Llanowar", false), [White, Blue, Black, Red, Green]);
    // Two mana are colorless instead, and doubled mana is two.
    assert_eq!(colors("Pair", false), [Green]);
    assert_eq!(colors("Pair; Sphere", false), []);
    assert_eq!(colors("Forest; Sphere", false), [Green]);
    assert_eq!(colors("Forest; Sphere; Mana Reflection", false), []);
}

// ---- Teams ----

// It can matter who goes first if one of them may do something else instead. [CR 121.2d]
#[test]
fn which_teammate_draws_first() {
    let teams = |c: &mut Config| {
        let rules = Config::two_headed_giant(2);
        (c.teams, c.shared_turns, c.shared_life) =
            (rules.teams, rules.shared_turns, rules.shared_life);
    };
    let mut s = Scenario::of_with(4, teams).define(CARDS);
    for p in [A, B, C, D] {
        s = s.library(p, "20 Wastes");
    }
    let mut s = s.graveyard(A, "Shambling Shell").start(C, End);
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.expects(A, Reason::TeamOrder).choose(Choice::Player(B));
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (0, 1));
    assert_eq!(s.decision().player, A);
}

// ---- Defending players ----

// The controller chooses one of several. [CR 508.5a, 802.2a]
#[test]
fn one_of_several_defending_players() {
    let s = several(3).battlefield(A, "Memnite").battlefield(B, "Rock").battlefield(C, "Mimic");
    let mut s = s.hand(A, "Harass; Ambush; Taunt").start(A, PrecombatMain);
    // Before combat there is none.
    assert!(!s.offers("Ambush"));
    s.to(BeginCombat).begin_cast(A, "Ambush");
    assert_eq!(s.candidates(), ["Rock", "Mimic"]);
    s.select(&["Mimic"]).resolve();
    s.cast(A, "Harass").pass().pass().pass().select(&["C"]);
    assert_eq!((s.life(B), s.life(C)), (20, 19));
    // Nobody in particular.
    s.cast(A, "Taunt").resolve();
    assert_eq!((s.life(B), s.life(C)), (20, 19));
    let mut s = scene().hand(A, "Taunt").start(A, BeginCombat);
    s.cast(A, "Taunt").resolve();
    assert_eq!(s.life(B), 19);
}
// It enters, but doesn't attack. [CR 508.4a]
#[test]
fn attacking_a_planeswalker_of_somebody_who_isnt_defending() {
    for (owner, attackers) in [(B, 1), (C, 0)] {
        let s = Scenario::of_with(3, |c| c.attacks = mtg_engine::state::Attacks::Left);
        let s = s.define(CARDS).battlefield(owner, "Walker (3 loyalty)").hand(A, "Join In");
        let mut s = s.start(A, BeginCombat);
        s.cast_at(A, "Join In", "Walker").resolve();
        assert_eq!(s.names(A, Zone::Battlefield), ["Soldier Token"]);
        assert_eq!(s.game.turn().attackers.len(), attackers);
    }
}
// They are tapped before the cost is determined. [CR 508.1f, 508.1h]
#[test]
fn a_cost_for_each_tapped_creature() {
    let s = scene().battlefield(A, "2 Rock; 3 Wastes").battlefield(B, "Toll");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Rock"]).pay();
    assert!(s.tapped("Wastes") && !s.tapped("Wastes#2"));
}

// ---- Changing targets ----

// Two of them can change places, but their shares stay. [CR 115.7a, 115.7e, 115.7f]
#[test]
fn targets_that_change_places() {
    let s = scene().battlefield(B, "Rock; Duelist").hand(A, "Split; Swerve");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Split").select(&["Rock", "Duelist"]).divide(&[("Rock", 1), ("Duelist", 2)]);
    s.cast_at(A, "Swerve", "Split").pass().pass();
    while s.decision().reason == Reason::NewTargets {
        let Kind::Select { from, .. } = &s.decision().kind else { unreachable!() };
        let first = from[0];
        s.answer(Answer::Select(vec![first]));
    }
    s.resolve();
    assert_eq!((s.damage("Rock"), s.damage("Duelist")), (2, 1));
}

// ---- Subgames ----

// Instead of the library, wherever it was in the subgame. [CR 730.5, 903.9b]
#[test]
fn a_commander_comes_back_from_a_subgame() {
    for stays in [true, false] {
        let s = Scenario::with(|c| c.commander = Some(CommanderGame::Commander)).define(CARDS);
        let s = s.library(A, "20 Wastes").library(B, "20 Wastes").hand(A, "Subgame");
        let mut s = s.commander(A, "Lead").start(A, PrecombatMain);
        s.cast(A, "Subgame").pass().pass();
        while s.decision().reason == Reason::Mulligan {
            s.answer(Answer::YesNo(false));
        }
        s.to_turn(A, PrecombatMain).cast(A, "Lead").resolve();
        s.game.concede(B);
        s.game.run();
        s.expects(A, Reason::CommandZone);
        s.select(if stays { &["Lead"] } else { &[] });
        assert!(s.game.observe(A).main.is_none());
        assert_eq!(s.names(A, Zone::Command).len(), usize::from(stays));
        let there = s.names(A, Zone::Library).contains(&"Lead".to_string());
        assert_eq!(there, !stays);
    }
}

// ---- Rules that had no test of their own ----

// The card has both halves' mana costs, the spell only its own. [CR 702.1b, 702.1b#2, 709.3b]
#[test]
fn flashback_for_half_a_card() {
    for (lands, halves) in [("Mountain; Wastes", vec![1]), ("Island; Wastes", vec![2])] {
        // Four lands for the sorcery, which are the first to be tapped.
        let s = scene().battlefield(A, "Mountain; 3 Wastes").battlefield(A, lands);
        let s = s.graveyard(A, "Fire").hand(A, "Past in Flames");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Past in Flames");
        s.pay().resolve();
        let all: Vec<_> = s
            .options()
            .into_iter()
            .filter_map(|c| match c {
                Choice::CastAs { form: Form::Side(n), .. } => Some(n),
                Choice::Cast { .. } => Some(9),
                _ => None,
            })
            .collect();
        assert_eq!(all, halves, "{lands}");
    }
}
// Two are like one: losing the ability loses both. [CR 702.11h]
#[test]
fn hexproof_twice() {
    let s = scene().battlefield(B, "Twice Shy").hand(A, "Yank; Expose").start(A, PrecombatMain);
    let mut s = s;
    assert!(!s.offers("Yank"));
    s.cast(A, "Expose").resolve();
    assert!(s.offers("Yank"));
}
// Two colorless mana for the generic half. [CR 106.8]
#[test]
fn mana_for_a_generic_half() {
    use mtg_engine::types::ManaType::*;
    for (half, made) in [(0, vec![White]), (1, vec![Colorless; 2])] {
        let s = scene().battlefield(A, "Halfling; Elemental Resonance (on Halfling)");
        let mut s = s.start(A, Draw);
        s.to(PrecombatMain).pass().pass().expects(A, Reason::ManaColor);
        assert_eq!(s.options().len(), 2);
        s.answer(Answer::Choose(half));
        let mut now = s.mana(A);
        now.sort();
        assert_eq!(now, made);
    }
}
// It is no permanent, no card that can be cast, and nothing moves it. [CR 309.2c]
#[test]
fn a_dungeon_stays_where_it_is() {
    let s = scene().hand(A, "Descend; Clean Up").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Descend").pass().pass();
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::Choose(0));
    }
    while !s.stack().is_empty() {
        s.pass();
        while s.decision().reason != Reason::Priority {
            let n = match &s.decision().kind {
                Kind::Select { from, min, .. } => Answer::Select(from[..*min].to_vec()),
                Kind::YesNo => Answer::YesNo(false),
                _ => Answer::Choose(0),
            };
            s.answer(n);
        }
    }
    let there = s.game.command().to_vec();
    assert_eq!(there.len(), 1);
    s.cast(A, "Clean Up").resolve();
    assert_eq!(s.game.command(), there);
    assert!(s.priority(A).options().iter().all(|c| !matches!(c, Choice::Cast { .. })));
}
// Once for each time it happens. [CR 603.12a]
#[test]
fn a_reflexive_trigger_for_each_time() {
    let mut s = scene().hand(A, "Offerings").start(A, PrecombatMain);
    s.cast(A, "Offerings").resolve();
    in_any_order(&mut s);
    assert_eq!(s.stack().len(), 2);
}
// The one created last comes first. [CR 500.9]
#[test]
fn additional_steps_in_reverse_order() {
    let mut s = scene().hand(A, "Prelude Three; Prelude Two").start(A, Upkeep);
    s.cast(A, "Prelude Three").resolve().cast(A, "Prelude Two").resolve().to(PrecombatMain);
    assert_eq!(s.steps(), [Upkeep, Draw, Upkeep, Draw, PrecombatMain]);
}
// Whoever pays chooses the half. [CR 118.7e]
#[test]
fn reducing_by_a_hybrid_symbol() {
    for (half, land) in [(0, "Island"), (1, "Plains")] {
        let s = scene().battlefield(A, "Rebate").battlefield(A, land).hand(A, "Double");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Double").expects(A, Reason::ReduceBy);
        assert_eq!(s.options().len(), 2);
        s.answer(Answer::Choose(half)).pay();
        assert_eq!(s.stack(), ["Double"]);
    }
}

// ---- Words of the rules ----

// "Creature" is a permanent, "creature card" a card where it says, "creature spell" a spell. A token
// is no card, and leaves no card behind. [CR 108.2b, 109.2, 109.2a, 109.2b, 110.4a, 110.4b]
#[test]
fn creatures_and_creature_cards_and_creature_spells() {
    let s = scene().battlefield(A, "Memnite").graveyard(B, "2 Memnite; Forest");
    let mut s = s.hand(A, "Census; Muster; Bear; Zap; Memnite").start(A, PrecombatMain);
    s.cast(A, "Muster").resolve().cast(A, "Bear").cast(A, "Census").resolve();
    assert_eq!(s.life(A), 20 + 2 + 20 + 100);
    s.resolve().cast_at(A, "Zap", "Token").resolve();
    assert!(!s.names(A, Zone::Graveyard).iter().any(|n| n.contains("Token")));
}
// Making a choice isn't voting. [CR 701.38c]
#[test]
fn an_additional_vote_for_no_vote() {
    let s = scene().battlefield(A, "Brago's Representative; Rock; Memnite").hand(A, "Pick One");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Pick One").pass().pass().expects(A, Reason::ChooseObjects).select(&["Memnite"]);
    s.expects(A, Reason::Priority);
}
// "Can't" is about what happens, not about abilities that are lost and gained: the most recent of
// those prevails. [CR 101.2a, 113.10]
#[test]
fn gaining_what_was_lost() {
    let flies = |order: [&str; 2]| {
        let s = scene().battlefield(A, "Rock").hand(A, "Ground; Lift");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, order[0]).resolve().cast(A, order[1]).resolve();
        s.game.chars(s.permanent("Rock")).has(mtg_engine::card::Keyword::Flying)
    };
    assert_eq!([flies(["Ground", "Lift"]), flies(["Lift", "Ground"])], [true, false]);
}
// Its own options, unless they are changed. [CR 806.2, 806.2a, 801.2a]
#[test]
fn free_for_all_has_no_limited_range() {
    let sees = |ranges: Vec<u8>| {
        let s = Scenario::of_with(4, |c| c.ranges = ranges).define(CARDS);
        let s = s.battlefield(C, "Memnite").hand(A, "Zap").start(A, PrecombatMain);
        let mut s = s;
        s.begin_cast(A, "Zap").candidates().contains(&"Memnite".to_string())
    };
    assert!(Config::default().ranges.is_empty());
    assert_eq!([sees(vec![]), sees(vec![1]), sees(vec![2])], [true, false, true]);
}
// Level counters have nothing to do with the level of a Class. [CR 702.87c]
#[test]
fn level_counters_on_a_class() {
    let s = scene().battlefield(A, "Wizard Class; 3 Island").hand(A, "Promote");
    let mut s = s.start(A, PrecombatMain);
    let class = s.permanent("Wizard Class");
    let before = s.game.object(class).unwrap().level;
    s.cast_at(A, "Promote", "Wizard Class").resolve();
    let now = s.game.object(class).unwrap();
    assert_eq!((now.level, now.counters.len()), (before, 1));
    s.activate("Wizard Class").pay().resolve();
    assert_eq!(s.game.object(class).unwrap().level, 2);
}

// ---- What the last reader found ----

// It costs {1} less if it's bargained, and only then can it be paid. [CR 601.2b, 601.2f, 702.166c]
#[test]
fn casting_what_only_a_bargain_makes_affordable() {
    let s = Scenario::new().battlefield(A, "2 Island; Memnite").hand(A, "Ice Out; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Memnite").begin_cast(A, "Ice Out");
    s.expects(A, Reason::OptionalCosts)
        .answer(Answer::Choose(0))
        .target(&["Memnite"])
        .pay()
        .resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
}
// One target for each player, also after they have been changed. [CR 115.7a, 115.7d, 608.2b]
#[test]
fn new_targets_for_each_player() {
    let start = |aim: &str, theirs: &str| {
        let s =
            Scenario::of(3).define(CARDS).battlefield(B, theirs).battlefield(C, "Coward; Duelist");
        let mut s = s.hand(A, &format!("One Each; {aim}")).start(A, PrecombatMain);
        let first = if theirs.contains("Rock") { "Rock" } else { "Memnite" };
        s.begin_cast(A, "One Each").select(&[first]).select(&["Coward"]);
        s.cast_at(A, aim, "One Each").pass().pass().pass();
        s
    };
    let mut s = start("New Aim", "Rock; Memnite");
    assert_eq!(s.candidates(), ["Rock", "Memnite"]);
    s.expects(A, Reason::NewTargets).select(&["Memnite"]);
    assert_eq!(s.candidates(), ["Coward", "Duelist"]);
    s.select(&["Duelist"]).pass().pass().pass();
    assert_eq!(s.names(B, Zone::Battlefield), ["Rock"]);
    assert_eq!(s.names(C, Zone::Battlefield), ["Coward"]);
    let mut s = start("Other Aim", "Rock; Memnite");
    assert_eq!(s.candidates(), ["Memnite"]);
    s.select(&["Memnite"]).select(&["Duelist"]).pass().pass().pass();
    assert_eq!(s.names(C, Zone::Battlefield), ["Coward"]);
    // Bob has nothing else, so nothing changes.
    let mut s = start("Other Aim", "Memnite");
    s.expects(A, Reason::Priority).pass().pass().pass();
    assert_eq!(s.names(C, Zone::Battlefield), ["Duelist"]);
}
// [CR 608.2d]
#[test]
fn an_option_with_nothing_to_choose() {
    let s = scene().hand(A, "2 Either").graveyard(A, "Forest").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Either").resolve();
    assert_eq!(s.life(A), 21);
    let mut s = scene().hand(A, "Either").graveyard(A, "Memnite").start(A, PrecombatMain);
    s.cast(A, "Either").pass().pass().yes_no(A, Reason::May, true).select(&["Memnite"]);
    assert_eq!((s.life(A), s.names(A, Zone::Hand)), (20, vec!["Memnite".into()]));
}
// What another player pays is not what the caster spends. [CR 700.14, 702.132a]
#[test]
fn assistance_is_not_expended() {
    let s =
        Scenario::new().battlefield(A, "Bark-Knuckle Boxer; 3 Forest").battlefield(B, "5 Forest");
    let mut s = s.hand(A, "Charging Binox").start(A, PrecombatMain);
    s.begin_cast(A, "Charging Binox").choose(Choice::Player(B));
    let mut paid = 0;
    while s.decision().reason != Reason::Priority {
        // Bob taps and pays with everything, and Alice too.
        paid += (s.decision().player == B && s.decision().reason == Reason::Assist) as u32;
        let c = s.options()[0];
        s.choose(c);
    }
    assert_eq!((paid, s.stack()), (5, vec!["Charging Binox".to_string()]));
}
// The one who controlled it by default has left, but another player has it now. [CR 800.4a, 800.4c]
#[test]
fn phased_out_under_somebody_elses_control() {
    let s = Scenario::of(4).define(CARDS).battlefield(A, "5 Island").library(C, "Rock; 9 Forest");
    let s = s.hand(A, "Bribery").hand(D, "Take; Away");
    let mut s = s.library(D, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
    s.cast_at(A, "Bribery", "C");
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.select(&["Rock"]);
    s.priority(D).cast_at(D, "Take", "Rock").resolve();
    s.priority(D).cast_at(D, "Away", "Rock").resolve();
    s.game.concede(A);
    s.game.run();
    assert_eq!(s.game.phased_out().len(), 1);
    s.to_turn(D, Upkeep);
    assert_eq!(s.game.object(s.permanent("Rock")).unwrap().controller, Some(D));
}
// The number of targets comes first, and it can be none. [CR 601.2c]
#[test]
fn no_target_although_there_is_a_flagbearer() {
    let mut s = scene().battlefield(B, "Bearer; Rock").hand(A, "Zap Two").start(A, PrecombatMain);
    s.begin_cast(A, "Zap Two").expects(A, Reason::Targets).select(&[]);
    s.expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Zap Two"]);
}
// Each of the two targets can see to only one of the two. [CR 601.2c]
#[test]
fn two_things_that_must_be_targets() {
    let s = scene().battlefield(B, "Bearer; Lure; Rock").hand(A, "Zap Things");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Zap Things");
    assert_eq!(s.candidates(), ["Bearer", "Lure"]);
    s.select(&["Lure"]);
    assert_eq!(s.candidates(), ["Bearer"]);
}
// [CR 107.4e, 107.4f, 601.2f, 118.13]
#[test]
fn symbols_with_several_ways_in_what_makes_a_spell_cost_more() {
    let s = scene().battlefield(A, "Doubt; Island").hand(A, "Zap").start(A, PrecombatMain);
    let mut s = s;
    s.begin_cast(A, "Zap").select(&["B"]);
    s.choose(Choice::PayLife).choose(Choice::PayMana(ManaType::Blue)).pay();
    assert_eq!((s.life(A), s.stack().len(), s.tapped("Island")), (18, 1, true));
}
// "Devour Food" is a variant of devour, so what loses devour loses it as well. [CR 113.10b, 702.82c]
#[test]
fn nothing_devours_food_any_more() {
    let sated = r#"[
      (name: "Snack", types: [Artifact], subtypes: ["Food"]),
      (name: "Sated", types: [Enchantment], abilities: [
        Static(what: [Type(Creature)], does: [Lose([Devour])])]),
    ]"#;
    for (more, asks) in [("", true), ("; Sated", false)] {
        let there = format!("2 Forest; Snack{more}");
        let s = scene().define(sated).battlefield(A, &there).hand(A, "Feasting Hobbit");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Feasting Hobbit").pay().pass().pass();
        assert_eq!(s.decision().reason != Reason::Priority, asks);
    }
}
