//! Words the rules define for cards, and what the rules do by themselves. CR 700, 703, 704.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    decision::{Kind, Reason},
    event::Event,
    keywords::Keyword,
    types::CardType,
};

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "Wipe", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([In(Battlefield)]))])]),
  (name: "Hurt", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [AnyTarget])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Hurt Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [AnyTarget], max: N(2))], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0), new_targets: true)])]),
  (name: "Elsewhere", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [ChangeTargets(what: Target(0), how: New)])]),
  (name: "Dredge Up", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Exile)])]),
  (name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Twin", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Topple", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Mill(who: You, count: N(4))])]),
  (name: "Two Ways", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(modes: (options: [
      (effects: [GainLife(who: You, amount: N(5))]),
      (targets: [(what: [Player])], effects: [LoseLife(who: Target(0), amount: N(3))]),
    ]))]),
  (name: "Both Ways", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(modes: (max: 2, options: [
      (effects: [GainLife(who: You, amount: N(5))]),
      (effects: [GainLife(who: You, amount: N(1))]),
    ]))]),
  (name: "Anyone's Guess", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(modes: (by: Players, options: [
      (effects: [GainLife(who: You, amount: N(5))]),
      (effects: [GainLife(who: Slot("chooser"), amount: N(1))]),
    ]))]),
  (name: "Pick", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], to: Battlefield), body: (modes: (options: [
      (effects: [GainLife(who: You, amount: N(5))]),
      (targets: [(what: [Type(Artifact)])], effects: [Destroy(Target(0))]),
    ])))]),
  (name: "Detective", types: [Enchantment], abilities: [
    Triggered(when: Does(act: CommitCrime, who: You), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Snitch", types: [Artifact], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], to: Battlefield), body: (
      targets: [(what: [Player])], effects: [LoseLife(who: Target(0), amount: N(1))]))]),
  (name: "Sparky", types: [Artifact], abilities: [
    Activated(cost: [Mana("{1}")], body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Measure", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: Devotion(to: [Black, Red]))])]),
  (name: "Hybrid", mana_cost: "{2}{B/R}{B/G}{2/R}{W}", types: [Artifact]),
  (name: "Triple", mana_cost: "{R}{R}{R}", types: [Enchantment]),
  (name: "Rust", types: [Enchantment], abilities: [
    Static(what: [Type(Artifact)], does: [LoseAbilities])]),
  (name: "Two Hats", types: [Creature], subtypes: ["Cleric", "Wizard"], power: 1, toughness: 1),
  (name: "Three Hats", types: [Creature], subtypes: ["Cleric", "Wizard", "Rogue"], power: 1, toughness: 1),
  (name: "Fighter", types: [Creature], subtypes: ["Warrior"], power: 1, toughness: 1),
  (name: "Sneak", types: [Creature], subtypes: ["Rogue"], power: 1, toughness: 1),
  (name: "Boss", supertypes: [Legendary], types: [Creature], color_indicator: [Red], power: 1, toughness: 1),
  (name: "Bad Boss", supertypes: [Legendary], types: [Creature], subtypes: ["Villain"], color_indicator: [Red],
   power: 1, toughness: 1),
  (name: "Blue Boss", supertypes: [Legendary], types: [Creature], color_indicator: [Blue], power: 1, toughness: 1),
  (name: "Free Boss", mana_cost: "{0}", supertypes: [Legendary], types: [Creature], power: 1, toughness: 1),
  (name: "Free Saga", mana_cost: "{0}", types: [Enchantment], subtypes: ["Saga"]),
  (name: "Free Charm", mana_cost: "{0}", types: [Enchantment]),
  (name: "Ribbon", types: [Enchantment], subtypes: ["Aura"], abilities: [Enchant([Type(Creature)])]),
  (name: "Sort", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Piles(what: All([In(Graveyard), OwnedBy(You)]), slot: "one", other: "two"),
      Move(what: Slot("one"), to: Exile)])]),
  (name: "Pump and Dump", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(2), toughness: N(2))]),
      Note(what: Target(0), slot: "it"),
      Delayed(ability: (when: Step(step: End, whose: Players), body: (effects: [Destroy(Slot("it"))])))])]),
  (name: "Harden", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [CardTypes(types: [Enchantment])], until: Forever)])]),
  (name: "Gate", types: [Enchantment], abilities: [
    Triggered(when: BecomesBlocked(what: [Type(Creature)]), body: (
      effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: BecomesBlocked(what: [Type(Creature)], by: [Type(Creature)], each: true), body: (
      effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "New Hand", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Discard(who: You, count: HandSize(You)), Draw(who: You, count: N(3))])]),
  (name: "Pauper", types: [Enchantment], abilities: [
    Triggered(when: State(Compare(HandSize(You), Eq, N(0))), body: (
      effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Dawn", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Draw, whose: You), body: (effects: [LoseLife(who: You, amount: HandSize(You))]))]),
  (name: "Miser", types: [Enchantment], abilities: [
    Triggered(when: State(Compare(Life(You), Eq, N(20))), body: (
      effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Greed", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Draw(who: You, count: N(2)), LoseLife(who: You, amount: N(2))])]),
  (name: "Wither", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      PutCounters(kind: "-1/-1", count: N(3), on: Target(0))])]),
  (name: "Doom", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [LoseGame(You)])]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn is_creature(s: &Play, name: &str) -> bool {
    s.game.chars(s.permanent(name)).is(CardType::Creature)
}
fn has(s: &Play, name: &str, word: Keyword) -> bool {
    s.game.chars(s.permanent(name)).with(word)
}
fn size(s: &Play, name: &str) -> (Option<i32>, Option<i32>) {
    let c = s.game.chars(s.permanent(name));
    (c.power, c.toughness)
}

// ---- One happening, one event or several ----

// One creature becomes blocked, by two creatures. [CR 700.1#1]
#[test]
fn becoming_blocked_once_by_two_creatures() {
    let s = scene().battlefield(A, "Gate; Hill Giant").battlefield(B, "2 Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.attack(&["Hill Giant"]).block(&[("Memnite", "Hill Giant"), ("Memnite#2", "Hill Giant")]);
    while s.decision().reason == Reason::TriggerOrder {
        s.trigger("Gate");
    }
    assert_eq!(s.stack().len(), 3);
    s.pass().pass().pass().pass().pass().pass();
    assert_eq!(s.life(A), 41);
}

// ---- Modes ----

// Only the targets of the mode that was chosen. [CR 700.2c]
#[test]
fn targets_come_with_the_mode() {
    let mut s = scene().hand(A, "2 Two Ways").start(A, PrecombatMain);
    s.begin_cast(A, "Two Ways").mode(0).pay().pass().pass();
    assert_eq!(s.life(A), 25);
    s.begin_cast(A, "Two Ways").mode(1).target(&["B"]).pay().pass().pass();
    assert_eq!((s.life(A), s.life(B)), (25, 17));
}
// A mode of a triggered ability is chosen as it goes on the stack. [CR 700.2b]
#[test]
fn the_mode_of_a_trigger() {
    let s = scene().battlefield(A, "Pick").battlefield(B, "Bonesplitter").hand(A, "2 Hill Giant");
    let s = s.battlefield(A, "8 Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Hill Giant").pass().pass().expects(A, Reason::Mode);
    assert_eq!(s.options().len(), 2);
    s.mode(1).target(&["Bonesplitter"]);
    assert_eq!(s.stack(), ["Pick ability"]);
    s.pass().pass();
    // Without an artifact, that one can't be chosen.
    s.cast(A, "Hill Giant").pass().pass();
    if s.decision().reason == Reason::Mode {
        assert_eq!(s.options(), [Choice::Mode(0)]);
        s.mode(0);
    }
    s.pass().pass();
    assert_eq!(s.life(A), 25);
}
// Its mode stays the same with another target, and on a copy. [CR 700.2f, 700.2g]
#[test]
fn a_mode_does_not_change() {
    let s = scene().hand(A, "2 Two Ways; Elsewhere; Again");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Two Ways").mode(1).target(&["B"]).pay();
    s.cast_at(A, "Elsewhere", "Two Ways").pass().pass();
    // Only its target is asked about.
    s.expects(A, Reason::NewTargets).target(&["A"]).pass().pass();
    assert_eq!((s.life(A), s.life(B)), (17, 20));
    s.begin_cast(A, "Two Ways").mode(0).pay();
    s.cast_at(A, "Again", "Two Ways").pass().pass().expects(A, Reason::Priority);
    s.pass().pass().pass().pass();
    assert_eq!((s.life(A), s.life(B)), (27, 20));
}
// An opponent chooses the mode, and its controller the targets for it. [CR 700.2e]
#[test]
fn an_opponent_chooses_the_mode() {
    let s = Scenario::new().battlefield(A, "8 Swamp; Memnite").hand(A, "2 Fatal Lore");
    let s = s.battlefield(B, "Hill Giant; Gray Ogre").library(A, "4 Swamp").library(B, "4 Island");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Fatal Lore").expects(B, Reason::Mode).mode(0).pay().pass().pass();
    assert_eq!(s.names(A, Zone::Hand).len(), 4);
    s.begin_cast(A, "Fatal Lore").expects(B, Reason::Mode).mode(1).expects(A, Reason::Targets);
    assert_eq!(s.candidates().len(), 2);
    s.target(&["Hill Giant", "Gray Ogre"]).pay().pass().pass();
    if s.decision().reason == Reason::GraveyardOrder {
        s.select(&["Hill Giant", "Gray Ogre"]);
    }
    s.expects(B, Reason::Amount).answer(Answer::Number(2));
    assert_eq!((s.names(B, Zone::Hand).len(), s.names(B, Zone::Battlefield).len()), (2, 0));
}
// If there are several who could, its controller chooses who does. [CR 700.2e]
#[test]
fn who_chooses_the_mode() {
    let mut s = scene().hand(A, "Anyone's Guess").start(A, PrecombatMain);
    s.begin_cast(A, "Anyone's Guess").expects(A, Reason::WhoChooses).choose(Choice::Player(B));
    s.expects(B, Reason::Mode).mode(1).pay().pass().pass();
    assert_eq!((s.life(A), s.life(B)), (20, 21));
}
// The mode that waits for the next upkeep, and the one that searches. [CR 700.2e]
#[test]
fn library_of_lat_nam() {
    let s = Scenario::new().battlefield(A, "10 Island").hand(A, "2 Library of Lat-Nam");
    let s = s.library(A, "Memnite; Shock; Murder; Fork; Divination").library(B, "4 Island");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Library of Lat-Nam").expects(B, Reason::Mode).mode(1).pay().pass().pass();
    s.select(&["Murder"]);
    assert_eq!(s.names(A, Zone::Hand), ["Library of Lat-Nam", "Murder"]);
    s.begin_cast(A, "Library of Lat-Nam").expects(B, Reason::Mode).mode(0).pay().pass().pass();
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
    s.to_turn(B, Upkeep).pass().pass();
    assert_eq!(s.names(A, Zone::Hand).len(), 4);
}

// ---- Piles ----

// The cards stay in the library, each in one pile, until the piles are moved.
// [CR 700.3, 700.3a, 700.3b, 700.3c, 700.3c#1]
#[test]
fn fact_or_fiction() {
    let s = Scenario::new().battlefield(A, "4 Island").hand(A, "Fact or Fiction");
    let s = s.library(A, "Memnite; Hill Giant; Shock; Murder; Divination; Fork");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Fact or Fiction").pass().pass().expects(B, Reason::Separate);
    assert_eq!(s.candidates().len(), 5);
    assert!(s.game.observe(B).piles.is_empty());
    s.select(&["Shock", "Murder"]).expects(A, Reason::ChoosePile);
    assert_eq!(s.names(A, Zone::Library).len(), 6);
    for viewer in [A, B] {
        let piles = s.game.observe(viewer).piles;
        let names: Vec<Vec<_>> =
            piles.iter().map(|p| p.iter().map(|o| s.name(*o)).collect()).collect();
        let first = vec!["Shock".to_string(), "Murder".into()];
        let second = vec!["Memnite".to_string(), "Hill Giant".into(), "Divination".into()];
        assert_eq!(names, [first, second]);
    }
    assert_eq!(s.options(), [Choice::Pile(0), Choice::Pile(1)]);
    s.choose(Choice::Pile(1));
    let mut hand = s.names(A, Zone::Hand);
    hand.sort();
    assert_eq!(hand, ["Divination", "Hill Giant", "Memnite"]);
    if s.decision().reason == Reason::GraveyardOrder {
        s.select(&["Shock", "Murder"]);
    }
    assert_eq!(s.names(A, Zone::Library), ["Fork"]);
    assert!(s.game.observe(A).piles.is_empty());
}
// A pile can be empty. [CR 700.3d]
#[test]
fn an_empty_pile() {
    let s = Scenario::new().battlefield(B, "Hill Giant; Memnite").battlefield(A, "4 Swamp");
    let mut s = s.hand(A, "2 Do or Die").start(A, PrecombatMain);
    s.cast_at(A, "Do or Die", "B").pass().pass().expects(A, Reason::Separate).select(&[]);
    s.expects(B, Reason::ChoosePile).choose(Choice::Pile(0));
    assert_eq!(s.names(B, Zone::Battlefield).len(), 2);
    // Without creatures there is nothing to choose.
    s.cast_at(A, "Do or Die", "A").pass().pass().expects(A, Reason::Priority);
    assert_eq!(s.names(B, Zone::Battlefield).len(), 2);
}
// Each of them is destroyed by itself, and one may survive. [CR 700.3b]
#[test]
fn objects_in_a_pile() {
    let s = scene().battlefield(B, "Hill Giant; Memnite; Darksteel Myr; Gray Ogre");
    let mut s = s.battlefield(A, "2 Swamp").hand(A, "Do or Die").start(A, PrecombatMain);
    s.cast_at(A, "Do or Die", "B").pass().pass();
    s.select(&["Hill Giant", "Darksteel Myr"]).choose(Choice::Pile(0));
    assert_eq!(s.names(B, Zone::Battlefield), ["Memnite", "Darksteel Myr", "Gray Ogre"]);
}
// Cards that stay in a graveyard keep their order. [CR 700.3c]
#[test]
fn piles_in_a_graveyard() {
    let s = scene().graveyard(A, "Shock; Murder; Fork; Memnite").hand(A, "Sort");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Sort").pass().pass().expects(A, Reason::Separate).select(&["Memnite", "Murder"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Shock", "Murder", "Fork", "Memnite"]);
    s.choose(Choice::Pile(0));
    assert_eq!(s.names(A, Zone::Graveyard), ["Shock", "Fork", "Sort"]);
}
// The opponent separates and its controller chooses. [CR 700.3]
#[test]
fn make_an_example() {
    let s = Scenario::new().battlefield(B, "Hill Giant; Memnite; Gray Ogre");
    let mut s =
        s.battlefield(A, "4 Swamp; Memnite").hand(A, "Make an Example").start(A, PrecombatMain);
    s.cast(A, "Make an Example").pass().pass().expects(B, Reason::Separate);
    assert_eq!(s.candidates().len(), 3);
    s.select(&["Hill Giant"]).expects(A, Reason::ChoosePile).choose(Choice::Pile(0));
    assert_eq!(s.names(B, Zone::Battlefield), ["Memnite", "Gray Ogre"]);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 5);
}

// ---- Dying and entering ----

// "Dies" is about any way from the battlefield to a graveyard, and nothing else.
// "Enters" is about the battlefield. [CR 700.4, 700.15]
#[test]
fn dying_and_entering() {
    let s = scene().battlefield(A, "Akki Ember-Keeper; Hill Giant (1 +1/+1)").hand(A, "Kill");
    let s = s.battlefield(A, "Pick").graveyard(A, "Memnite").hand(A, "Memnite");
    let mut s = s.library(A, "4 Memnite").hand(A, "Topple").start(A, PrecombatMain);
    // From a library to a graveyard is no dying, and no entering.
    s.cast(A, "Topple").pass().pass();
    if s.decision().reason == Reason::GraveyardOrder {
        s.select(&["Memnite", "Memnite#2", "Memnite#3", "Memnite#4"]);
    }
    s.expects(A, Reason::Priority);
    assert!(s.stack().is_empty());
    s.cast(A, "Memnite").pass().pass().expects(A, Reason::Mode).mode(0).pass().pass();
    assert_eq!(s.life(A), 25);
    s.cast_at(A, "Kill", "Hill Giant").pass().pass();
    assert_eq!(s.stack(), ["Akki Ember-Keeper ability"]);
}

// ---- Devotion ----

// Symbols of the color among the costs of what the player controls. [CR 700.5]
#[test]
fn devotion() {
    let s = scene().battlefield(A, "Hybrid; Triple").battlefield(B, "Triple");
    let s = s.hand(A, "Measure; Triple; Twin; Steal").battlefield(A, "5 Swamp");
    let mut s =
        s.hand(A, "Gray Merchant of Asphodel").graveyard(A, "Triple").start(A, PrecombatMain);
    // A symbol that is black and red counts once, and so do those that are partly one of them.
    s.cast(A, "Measure").pass().pass();
    assert_eq!(s.life(A), 26);
    s.cast(A, "Gray Merchant of Asphodel").pass().pass().pass().pass();
    // Two of its own and two of the artifact.
    assert_eq!((s.life(A), s.life(B)), (30, 16));
    // A copy has the same mana cost.
    s.cast_at(A, "Twin", "Gray Merchant of Asphodel").pass().pass().pass().pass();
    assert_eq!((s.life(A), s.life(B)), (36, 10));
}
// What changes devotion counts even if it has lost its abilities, and before anything stops being
// a creature. [CR 700.5a, 700.5a#1]
#[test]
fn more_devotion() {
    let god = "Purphoros, God of the Forge";
    let s = scene().battlefield(A, &format!("{god}; Triple"));
    let s = s.battlefield(B, "Altar of the Pantheon; Rust").hand(A, "Steal; Kill");
    let mut s = s.start(A, PrecombatMain);
    assert!(!is_creature(&s, god));
    s.cast_at(A, "Steal", "Altar of the Pantheon").pass().pass();
    assert!(is_creature(&s, god));
    s.cast_at(A, "Kill", "Triple").pass().pass();
    assert!(!is_creature(&s, god));
}
// [CR 700.5]
#[test]
fn nykthos() {
    let s =
        scene().battlefield(A, "Nykthos, Shrine to Nyx; 2 Swamp; Triple; Altar of the Pantheon");
    let mut s = s.start(A, PrecombatMain);
    s.activate_nth("Nykthos, Shrine to Nyx", 1).pay().word(A, "red");
    assert_eq!(s.mana(A), [ManaType::Red; 4]);
}

// ---- Historic, modified, activated ----

// [CR 700.6]
#[test]
fn historic() {
    let s = scene().battlefield(A, "Cabal Paladin");
    let mut s = s.hand(A, "Memnite; Free Boss; Free Saga; Free Charm").start(A, PrecombatMain);
    for (card, left) in [("Free Charm", 20), ("Memnite", 18), ("Free Boss", 16), ("Free Saga", 14)]
    {
        s.cast(A, card);
        while !s.stack().is_empty() {
            s.pass().pass();
        }
        assert_eq!(s.life(B), left, "{card}");
    }
}
// By counters, Equipment, or an Aura of its controller's. [CR 700.9]
#[test]
fn modified() {
    let s =
        scene().battlefield(A, "Envoy of the Ancestors; Hill Giant (1 charge); Memnite; Fighter");
    let s = s.battlefield(A, "Sneak; Two Hats; Bonesplitter (on Memnite); Ribbon (on Fighter)");
    let s = s.battlefield(B, "Ribbon (on Sneak); Gray Ogre (1 +1/+1)").hand(A, "Steal; Kill");
    let mut s = s.start(A, PrecombatMain);
    let lifelink = |s: &Play, n| has(s, n, Keyword::Lifelink);
    for name in ["Hill Giant", "Memnite", "Fighter"] {
        assert!(lifelink(&s, name), "{name}");
    }
    for name in ["Envoy of the Ancestors", "Sneak", "Two Hats", "Gray Ogre"] {
        assert!(!lifelink(&s, name), "{name}");
    }
    s.cast_at(A, "Steal", "B's Ribbon").pass().pass();
    assert!(lifelink(&s, "Sneak"));
    s.cast_at(A, "Kill", "Bonesplitter").pass().pass();
    assert!(!lifelink(&s, "Memnite"));
}
// It was modified as it died, even if what did that is gone as well. [CR 700.9, 608.2h]
#[test]
fn modified_as_it_died() {
    let s = scene().battlefield(A, "Akki Ember-Keeper; Hill Giant; Bonesplitter (on Hill Giant)");
    let s = s.battlefield(A, "Memnite; Fighter (1 charge); Sneak; Ribbon (on Sneak)");
    let mut s = s.battlefield(B, "Ribbon (on Memnite)").hand(A, "Wipe").start(A, PrecombatMain);
    s.cast(A, "Wipe").pass().pass();
    if s.decision().reason == Reason::GraveyardOrder {
        let Kind::Select { from, .. } = s.decision().kind.clone() else { unreachable!() };
        s.answer(Answer::Select(from));
    }
    while s.decision().reason == Reason::TriggerOrder {
        s.trigger("Akki Ember-Keeper");
    }
    assert_eq!(s.stack(), ["Akki Ember-Keeper ability"; 3]);
}
// A planeswalker is chosen if one of its abilities was activated this turn. [CR 700.10]
#[test]
fn activated_this_turn() {
    let s = scene().battlefield(A, "Ral Zarek; 4 Plains").battlefield(B, "Gray Ogre");
    let mut s = s.hand(A, "Cut Short").start(A, PrecombatMain);
    assert!(!s.offers("Cut Short"));
    s.activate("Ral Zarek").target(&["Plains"]).target(&["Plains#2"]).pass().pass();
    s.begin_cast(A, "Cut Short");
    assert_eq!(s.candidates(), ["Ral Zarek"]);
    s.target(&["Ral Zarek"]).pay().pass().pass();
    assert!(s.names(A, Zone::Battlefield).iter().all(|n| n == "Plains"));
}
// Only this turn, and only something activated. [CR 700.10]
#[test]
fn activated_last_turn() {
    let s =
        scene().battlefield(A, "Ral Zarek; 4 Plains").library(A, "4 Plains").library(B, "4 Plains");
    let mut s = s.hand(A, "Cut Short").start(A, PrecombatMain);
    s.activate("Ral Zarek")
        .target(&["Plains"])
        .target(&["Plains#2"])
        .pass()
        .pass()
        .to_turn(B, Upkeep)
        .priority(A);
    assert!(!s.offers("Cut Short"));
}

// ---- Parties ----

// One creature is one member, and the best way counts. [CR 700.8, 700.8a, 700.8b]
#[test]
fn the_size_of_a_party() {
    let priest = "Archpriest of Iona";
    let s = scene().battlefield(A, &format!("{priest}; Hill Giant")).battlefield(B, "Fighter");
    let s = s.hand(A, "2 Twin; Steal").battlefield(A, "Two Hats");
    let mut s = s.start(A, PrecombatMain);
    // A Cleric and a Wizard, though that one could be the Cleric too.
    assert_eq!(size(&s, priest), (Some(2), Some(2)));
    s.cast_at(A, "Twin", "Two Hats").pass().pass();
    assert_eq!(size(&s, priest).0, Some(2));
    s.cast_at(A, "Steal", "Fighter").pass().pass();
    assert_eq!(size(&s, priest).0, Some(3));
    s.cast_at(A, "Twin", "Fighter").pass().pass();
    assert_eq!(size(&s, priest).0, Some(3));
    s.to(BeginCombat);
    assert!(s.stack().is_empty());
}
// [CR 700.8b, 700.8c]
#[test]
fn a_full_party() {
    let s = scene().battlefield(A, "Archpriest of Iona; Three Hats; Two Hats; Fighter");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(size(&s, "Archpriest of Iona").0, Some(4));
    s.to(BeginCombat).expects(A, Reason::Targets).target(&["Fighter"]).pass().pass();
    assert_eq!(
        (size(&s, "Fighter"), has(&s, "Fighter", Keyword::Flying)),
        ((Some(2), Some(2)), true)
    );
}
// Each player chooses up to one of each type, and one can be chosen twice. [CR 700.8d]
#[test]
fn stick_together() {
    let s = scene().battlefield(A, "5 Plains; Two Hats; Three Hats; Hill Giant; Fighter");
    let s = s.battlefield(B, "Sneak; Gray Ogre").hand(A, "Stick Together");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Stick Together").pass().pass().expects(A, Reason::ChooseObjects);
    assert_eq!(s.candidates(), ["Two Hats", "Three Hats"]);
    s.select(&["Two Hats"]);
    assert_eq!(s.candidates(), ["Three Hats"]);
    s.select(&[]).select(&["Fighter"]).select(&["Two Hats"]);
    s.expects(B, Reason::ChooseObjects).select(&["Sneak"]);
    if s.decision().reason == Reason::GraveyardOrder {
        s.select(&["Three Hats", "Hill Giant"]);
    }
    let left: Vec<_> =
        s.names(A, Zone::Battlefield).into_iter().filter(|n| n != "Plains").collect();
    assert_eq!(left, ["Two Hats", "Fighter"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Sneak"]);
}

// ---- Descending ----

// Each permanent card counts, wherever it came from and wherever it is now. [CR 700.11]
#[test]
fn descending() {
    let s = scene()
        .battlefield(A, "The Mycotyrant; Memnite")
        .library(A, "Shock; Swamp; Hill Giant; Murder");
    let s = s.hand(A, "Topple; Kill; Twin; Kill; Dredge Up").battlefield(B, "Ruin-Lurker Bat");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Topple").pass().pass();
    if s.decision().reason == Reason::GraveyardOrder {
        s.select(&["Shock", "Swamp", "Hill Giant", "Murder"]);
    }
    s.cast_at(A, "Dredge Up", "Swamp").pass().pass();
    // A token isn't a card.
    s.cast_at(A, "Twin", "Memnite").pass().pass();
    s.cast_at(A, "Kill", "Memnite#2").pass().pass();
    s.cast_at(A, "Kill", "Memnite").pass().pass();
    s.to(End).pass().pass();
    let fungi = s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Fungus Token").count();
    assert_eq!((fungi, size(&s, "The Mycotyrant")), (3, (Some(4), Some(4))));
}
// Only their own graveyard, and only this turn. [CR 700.11]
#[test]
fn whether_a_player_descended() {
    let s = scene()
        .battlefield(A, "Ruin-Lurker Bat; Memnite")
        .battlefield(B, "Memnite")
        .hand(A, "2 Kill");
    let s = s.library(A, "4 Plains").library(B, "4 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Kill", "B's Memnite").pass().pass().to(End);
    assert!(s.stack().is_empty());
    s.cast_at(A, "Kill", "Memnite").pass().pass();
    // On the turn after that it is forgotten.
    s.to_turn(B, End).to_turn(A, End);
    assert!(s.stack().is_empty());
}

// ---- Outlaws, crimes, worthy creatures ----

// [CR 700.12, 700.12a]
#[test]
fn outlaws() {
    let s = scene().battlefield(A, "At Knifepoint; Sneak; Hill Giant; 2 Swamp");
    let s = s.graveyard(A, "Sneak").battlefield(B, "Sneak").hand(A, "Shoot the Sheriff");
    let mut s = s.library(B, "4 Swamp").start(A, PrecombatMain);
    assert!(has(&s, "A's Sneak", Keyword::FirstStrike));
    assert!(
        !has(&s, "B's Sneak", Keyword::FirstStrike) && !has(&s, "Hill Giant", Keyword::FirstStrike)
    );
    s.begin_cast(A, "Shoot the Sheriff");
    assert_eq!(s.candidates(), ["Hill Giant"]);
    s.target(&["Hill Giant"]).pay().pass().pass();
    s.to_turn(B, Upkeep);
    assert!(!has(&s, "A's Sneak", Keyword::FirstStrike));
}
// Targeting an opponent, what an opponent controls, or a card in an opponent's graveyard, once for
// each spell or ability. [CR 700.13]
#[test]
fn crimes() {
    let s = scene()
        .battlefield(A, "Detective; Memnite; Omenport Vigilante")
        .battlefield(B, "Hill Giant");
    let s = s.graveyard(A, "Shock").graveyard(B, "Murder").battlefield(B, "Snitch");
    let s = s.hand(A, "3 Hurt; Hurt Two; 2 Dredge Up; Again; Memnite; Topple").hand(B, "Topple");
    let mut s = s.start(A, PrecombatMain);
    let mut crimes = 0;
    let mut check = |s: &mut Play, more: i32| {
        crimes += more;
        while !s.stack().is_empty() {
            s.pass_or_decline();
        }
        assert_eq!(s.life(A), 20 + crimes);
        assert_eq!(has(s, "Omenport Vigilante", Keyword::DoubleStrike), crimes > 0);
    };
    s.cast_at(A, "Dredge Up", "Shock");
    check(&mut s, 0);
    s.cast_at(A, "Hurt", "Hill Giant");
    check(&mut s, 1);
    s.cast_at(A, "Dredge Up", "Murder");
    check(&mut s, 1);
    s.cast_at(A, "Hurt", "B");
    check(&mut s, 1);
    // Two targets of one spell.
    s.begin_cast(A, "Hurt Two").target(&["B", "Hill Giant"]).pay();
    check(&mut s, 1);
}
// A spell on the stack counts, a copy with an opponent as its target is no crime of its own, and
// neither is what the opponent does. [CR 700.13]
#[test]
fn crimes_with_spells() {
    let s = scene().battlefield(A, "Detective").hand(A, "Hurt; 2 Again").hand(B, "Both Ways");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Hurt", "A");
    s.cast_at(A, "Again", "Hurt").pass().pass().expects(A, Reason::NewTargets).target(&["B"]);
    assert_eq!(s.stack(), ["Hurt", "Hurt"]);
    s.pass().pass().pass().pass();
    assert_eq!((s.life(A), s.life(B)), (19, 19));
    s.pass().begin_cast(B, "Both Ways").mode(0);
    if s.decision().reason == Reason::Mode {
        s.answer(Answer::Choose(s.options().len() - 1));
    }
    s.pay().priority(A).cast_at(A, "Again", "Both Ways");
    assert_eq!(s.stack().last().unwrap(), "Detective ability");
}
// Activated and triggered abilities, and one that triggers in a graveyard. [CR 700.13]
#[test]
fn crimes_with_abilities() {
    let s = scene().battlefield(A, "Blood Hustler; Snitch; 6 Swamp").hand(A, "Memnite");
    let mut s = s.graveyard(A, "Forsaken Miner").start(A, PrecombatMain);
    s.activate("Blood Hustler").target(&["B"]).pay();
    // Its own ability goes above it, and the card in the graveyard triggers as well.
    if s.decision().reason == Reason::TriggerOrder {
        s.trigger("Blood Hustler");
    }
    assert_eq!(s.stack().len(), 3);
    s.pass().pass().expects(A, Reason::MayPay).answer(Answer::YesNo(true)).pay();
    // It entered, so that the other artifact triggers. That one is a crime too, though this
    // creature is no longer in the graveyard, and the other triggers only once each turn.
    s.expects(A, Reason::Targets).target(&["B"]).pass().pass();
    while !s.stack().is_empty() {
        s.pass().pass();
    }
    assert_eq!(size(&s, "Blood Hustler"), (Some(2), Some(2)));
    assert_eq!((s.life(A), s.life(B)), (21, 18));
}
// [CR 700.16]
#[test]
fn worthy_creatures() {
    let s = scene()
        .battlefield(A, "Mjölnir, Hammer of Thor; Boss; Bad Boss; Blue Boss; Hill Giant; Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Mjölnir, Hammer of Thor");
    assert_eq!(s.candidates(), ["Boss"]);
    s.target(&["Boss"]).pay().pass().pass().attack(&["Boss"]).block(&[]).to(PostcombatMain);
    assert_eq!(s.life(B), 18);
}

// ---- Expending ----

// The mana for that spell takes the total past four. [CR 700.14, 700.14#1]
#[test]
fn expending_four() {
    let s = Scenario::new()
        .battlefield(A, "2 Forest; 5 Island")
        .hand(A, "Bark-Knuckle Boxer; Divination");
    let mut s = s.library(A, "4 Island").hand(A, "Memnite").start(A, PrecombatMain);
    s.cast(A, "Bark-Knuckle Boxer").pass().pass();
    s.cast(A, "Divination");
    assert_eq!(s.stack(), ["Divination", "Bark-Knuckle Boxer ability"]);
    s.pass().pass();
    assert!(has(&s, "Bark-Knuckle Boxer", Keyword::Indestructible));
    s.pass().pass();
    // It was at least four before this one, for which no mana is spent.
    s.cast(A, "Memnite");
    assert_eq!(s.stack(), ["Memnite"]);
}
// Mana for abilities doesn't count, nor does that of other turns or players. [CR 700.14]
#[test]
fn what_is_not_expended() {
    let s =
        scene().battlefield(A, "Bark-Knuckle Boxer; Sparky; 8 Island").battlefield(B, "4 Island");
    let s = s.library(A, "9 Island").library(B, "4 Island").hand(A, "2 Divination");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Sparky").pay().pass().pass().activate("Sparky").pay().pass().pass();
    s.cast(A, "Divination").pass().pass();
    assert!(!has(&s, "Bark-Knuckle Boxer", Keyword::Indestructible));
    s.to_turn(A, PrecombatMain).cast(A, "Divination");
    assert_eq!(s.stack(), ["Divination"]);
}

// ---- Dilemmas ----

// One for each spell or ability, however many modes are chosen. [CR 700.17]
#[test]
fn dilemmas() {
    let s = scene().battlefield(A, "Melkotian Adjudicator; Captain Benjamin Sisko; Pick");
    let mut s = s.hand(A, "Both Ways; Two Ways; Memnite; Topple").start(A, PrecombatMain);
    s.begin_cast(A, "Both Ways").mode(0).mode(1).pay();
    assert_eq!(s.stack(), ["Both Ways", "Melkotian Adjudicator ability"]);
    s.pass().pass().pass().pass();
    s.cast(A, "Topple");
    assert_eq!(s.stack(), ["Topple"]);
    s.pass().pass();
    s.cast(A, "Memnite").pass().pass().mode(0);
    assert_eq!(s.stack(), ["Pick ability", "Melkotian Adjudicator ability"]);
    s.pass().pass().pass().pass();
    assert_eq!(size(&s, "Melkotian Adjudicator"), (Some(4), Some(3)));
    s.to(End).pass().pass();
    s.trigger("Pick").mode(0).mode(0);
    let officers = s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Officer Token").count();
    assert_eq!(officers, 2);
}
// The player who chose the mode faces it. [CR 700.17]
#[test]
fn the_dilemma_of_an_opponent() {
    let s = Scenario::new().battlefield(A, "Melkotian Adjudicator; 4 Swamp").library(A, "4 Swamp");
    let mut s =
        s.battlefield(B, "Melkotian Adjudicator").hand(A, "Fatal Lore").start(A, PrecombatMain);
    s.begin_cast(A, "Fatal Lore").mode(0).pay().pass().pass();
    assert_eq!(size(&s, "A's Melkotian Adjudicator").0, Some(2));
    assert_eq!(size(&s, "B's Melkotian Adjudicator").0, Some(3));
}

// ---- "That creature" ----

// It is the same object, whatever it has become. [CR 700.7, 700.7#1]
#[test]
fn that_creature_is_no_creature_now() {
    let s = scene().battlefield(B, "Hill Giant; Memnite").hand(A, "Pump and Dump; Harden");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Pump and Dump", "Hill Giant").pass().pass();
    assert_eq!(size(&s, "Hill Giant"), (Some(5), Some(5)));
    s.cast_at(A, "Harden", "Hill Giant").pass().pass();
    assert!(!is_creature(&s, "Hill Giant"));
    s.to(End).pass().pass();
    assert_eq!(s.names(B, Zone::Battlefield), ["Memnite"]);
}

// ---- State-based actions ----

// They look only once a spell has resolved, but a trigger notices what happens during that.
// [CR 704.4, 704.4#1]
#[test]
fn maro_with_an_empty_hand_for_a_moment() {
    let s = scene().battlefield(A, "Maro; Pauper").hand(A, "New Hand; Shock").library(A, "4 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "New Hand").pass().pass();
    assert_eq!(size(&s, "Maro"), (Some(3), Some(3)));
    assert_eq!(s.stack(), ["Pauper ability"]);
}
// Two reasons to lose, and one replacement for both. [CR 704.7, 704.7#1]
#[test]
fn lichs_mirror() {
    let s = scene().battlefield(A, "Lich's Mirror; 9 Swamp").battlefield(B, "Hill Giant");
    let s = s.library(A, "Swamp").graveyard(A, "Shock").hand(A, "Greed").life(A, 1);
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Greed").pass().pass().expects(A, Reason::Priority);
    assert!(s.result().is_none());
    // Thirteen cards were shuffled together and seven drawn.
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (20, 7));
    assert_eq!(s.names(A, Zone::Library).len(), 6);
    assert!(s.names(A, Zone::Battlefield).is_empty() && s.names(A, Zone::Graveyard).is_empty());
    assert_eq!(s.names(B, Zone::Battlefield), ["Hill Giant"]);
}
// An effect that makes its controller lose is replaced too, but conceding is not. [CR 704.7, 104.3a]
#[test]
fn lichs_mirror_and_other_ways_to_lose() {
    let s = scene().battlefield(A, "Lich's Mirror; 9 Swamp").hand(A, "Doom");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Doom").pass().pass();
    assert!(s.result().is_none());
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    let s = scene().battlefield(A, "Lich's Mirror; 9 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.game.concede(A);
    assert!(s.result().is_some());
}
// It had both kinds of counters as it was put into the graveyard. [CR 704.8, 704.8#1]
#[test]
fn young_wolf() {
    let s = scene().battlefield(A, "Young Wolf (1 +1/+1)").hand(A, "Wither");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Wither", "Young Wolf").pass().pass().expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Graveyard), ["Wither", "Young Wolf"]);
    assert!(s.stack().is_empty());
    // It has undying if there was none.
    let s = scene().battlefield(A, "Young Wolf").hand(A, "Wither");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Wither", "Young Wolf").pass().pass().pass().pass();
    assert_eq!(size(&s, "Young Wolf"), (Some(2), Some(2)));
}
// Neither turn-based nor state-based actions use the stack, and nobody controls them. What triggers
// at the beginning of a step waits for them. [CR 703.1, 703.1a, 703.2, 703.3, 704.1, 704.1a, 704.2]
#[test]
fn actions_of_the_game_itself() {
    let s = scene().battlefield(A, "Miser; Dawn").battlefield(B, "Memnite (damage 1)");
    let s = s.battlefield(A, "Memnite (tapped)").library(A, "4 Swamp").library(B, "4 Swamp");
    let mut s = s.start(B, End);
    // Before anyone has priority, the creature with lethal damage is gone.
    assert!(s.names(B, Zone::Battlefield).is_empty());
    // That didn't use the stack, but the ability that watches for a state did.
    assert_eq!(s.stack(), ["Miser ability"]);
    s.pass().pass().to_turn(A, Upkeep);
    assert!(!s.tapped("Memnite") && s.stack().is_empty());
    // The card is drawn first, and then the ability that triggered is put on the stack.
    s.to(Draw);
    assert_eq!(s.names(A, Zone::Hand), ["Swamp"]);
    assert_eq!(s.stack(), ["Dawn ability"]);
    s.pass().pass();
    assert_eq!(s.life(A), 20);
    // Nothing of what the game itself did is anyone's, and none of it was on the stack.
    let on_stack = |e: &&Event| matches!(e, Event::Move(m) if m.to == Zone::Stack);
    assert_eq!(s.batches().flatten().filter(on_stack).count(), 0);
}
