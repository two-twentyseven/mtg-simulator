//! What changes to the code no other test noticed, found by mutation testing.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    decision::{Answer, Reason},
    keywords::Keyword,
};

const CARDS: &str = r#"[
  (name: "Digger", types: [Artifact], abilities: [MayPlayFrom(from: Graveyard, what: [Type(Land)])]),
  (name: "Grave Lock", types: [Artifact], abilities: [Cant(what: PlayLandsFrom(Opponents, Graveyard))]),
  (name: "Peek", types: [Artifact], abilities: [
    Shows(what: Top()), MayPlayFrom(from: Library, what: [])]),
  (name: "Robber", types: [Artifact], abilities: [AsThoughOwn(Graveyard)]),
  (name: "Late Spark", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [AddManaOf(choices: These([Red]), keep: EndOfTurn)])]),
  (name: "War Spark", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [AddManaOf(choices: These([Red]), keep: EndOfCombat)])]),
  (name: "Flip", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Transform(Target(0))])]),
  (name: "Moth", types: [Creature], power: 1, toughness: 1, abilities: [
    Triggered(when: Transforms(what: [This]), body: (effects: [GainLife(who: You, amount: N(1))]))],
   other: Back(name: "Big Moth", types: [Creature], power: 2, toughness: 2, abilities: [
    Triggered(when: Transforms(what: [This]), body: (effects: [GainLife(who: You, amount: N(3))]))])),
  (name: "Bury", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [TurnFaceDown(Target(0))])]),
  (name: "Pay Twice", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [MayPay(any_number: true, max_x: N(2), cost: [Mana("{1}")], then: [
      GainLife(who: You, amount: X)])])]),
  (name: "Learner", types: [Creature], power: 3, toughness: 4, abilities: [
    Activated(cost: [], body: (targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: This, does: [GainActivated(Target(0))])]))]),
  (name: "Grave Racer", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(StartYourEngines),
    Named(word: MaxSpeed, ability: Triggered(
      when: Step(step: Upkeep, whose: You), zone: Graveyard, body: (effects: [Move(what: This, to: Hand)])))]),
  (name: "Grave Banner", types: [Creature], power: 1, toughness: 1, abilities: [
    Keyword(StartYourEngines),
    Named(word: MaxSpeed, ability: Static(
      zone: Graveyard, what: [Type(Artifact)], does: [Gain([Keyword(Indestructible)])]))]),
  (name: "Spy", types: [Enchantment], abilities: [
    Activated(cost: [], body: (effects: [
      Move(what: Top(of: Opponents, count: N(3)), to: Exile, face_down: (), slot: "it"),
      Reveal(what: Slot("it"), to: You)]))]),
  (name: "No Rush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [IncreaseSpeed(by: N(0))])]),
  (name: "Lending Rod", types: [Artifact], abilities: [
    Static(what: [Type(Creature), ControlledBy(You)], does: [Gain([Activated(cost: [], body: (effects: [
      Move(what: Top(), to: Exile, slot: "it"),
      Link("it"),
      Delayed(ability: (when: Step(step: End, whose: Players), body: (effects: [
        Move(what: Linked("it"), to: Hand)])))]))])])]),
  (name: "Rush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [IncreaseSpeed(by: N(4))])]),
  (name: "Bind", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [Type(Creature)])], effects: [
      Pair(Target(0), Target(1))])]),
  (name: "Tribute", mana_cost: "{3}", types: [Instant], abilities: [
    CostChange(of: This, by: Less(mana: "{1}"), times: Count(All([Type(Creature), ControlledBy(You)]))),
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Loot", types: [Artifact], abilities: [
    MayPlayFrom(from: Graveyard, what: [Type(Instant)]), AsThoughOwn(Graveyard)]),
]"#;
fn scene(mine: &str, theirs: &str) -> Scenario {
    Scenario::new().define(CARDS).battlefield(A, mine).battlefield(B, theirs)
}
fn has(s: &Play, name: &str, k: Keyword) -> bool {
    s.game.chars(s.permanent(name)).has(k)
}

// Lands can't be played from the graveyard, but from the hand they can. [CR 305.2, 101.2]
#[test]
fn no_lands_from_graveyards() {
    let lands = |lock| {
        let s = scene("Digger", lock).graveyard(A, "Forest").hand(A, "Island");
        let s = s.start(A, PrecombatMain);
        ["Forest", "Island"].map(|n| s.offers(n))
    };
    assert_eq!(lands("Memnite"), [true, true]);
    assert_eq!(lands("Grave Lock"), [false, true]);
}
// Cards in other graveyards are only as good as those in one's own. [CR 609.4a]
#[test]
fn other_graveyards() {
    let offered = |mine: &str| {
        let s = scene(mine, "Memnite").graveyard(B, "Forest").graveyard(A, "Island");
        let s = s.library(A, "Swamp; Plains").start(A, PrecombatMain);
        ["Forest", "Island", "Swamp"].map(|n| s.offers(n))
    };
    assert_eq!(offered("Digger; Robber"), [true, true, false]);
    assert_eq!(offered("Digger"), [false, true, false]);
    // Leave to play cards from a library doesn't extend to graveyards.
    assert_eq!(offered("Peek; Robber"), [false, false, true]);
}

// Mana that stays until end of turn, or until end of combat. [CR 106.4, 500.5]
#[test]
fn mana_that_stays() {
    let mana = |s: &Play| s.game.player(A).mana.len();
    let mut s = scene("Forest", "").hand(A, "Late Spark").library(A, "9 Forest");
    s = s.library(B, "9 Forest");
    let mut s = s.start(A, Upkeep);
    s.cast(A, "Late Spark").resolve();
    for step in [Draw, PrecombatMain, BeginCombat, PostcombatMain, End] {
        s.to(step);
        assert_eq!(mana(&s), 1, "{step:?}");
    }
    s.to_turn(B, Upkeep);
    assert_eq!(mana(&s), 0);
    let mut s = scene("Memnite", "").hand(A, "War Spark").start(A, BeginCombat);
    s.cast(A, "War Spark").resolve().attack(&["Memnite"]);
    assert_eq!((s.steps().last(), mana(&s)), (Some(&DeclareAttackers), 1));
    s.to(PostcombatMain);
    assert_eq!(mana(&s), 0);
}

// "When this creature transforms", not another one. [CR 603.2, 701.27a]
#[test]
fn only_this_one_transforms() {
    let s = scene("Moth; Village Ironsmith", "").hand(A, "2 Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Flip", "Village Ironsmith").resolve();
    assert!(s.stack().is_empty());
    s.cast_at(A, "Flip", "Moth").resolve();
    assert_eq!(s.stack().len(), 1);
}
// A card in a graveyard can't be turned face down. [CR 708.2]
#[test]
fn only_permanents_are_turned_face_down() {
    let s = scene("", "").hand(A, "Bury").graveyard(A, "Hill Giant");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Bury", "Hill Giant").resolve();
    assert!(!s.game.object(s.find(Zone::Graveyard, A, "Hill Giant")).unwrap().is_face_down());
}
// Up to twice, though there is mana for more. [CR 107.1c]
#[test]
fn paying_any_number_of_times_with_a_limit() {
    let mut s = scene("5 Forest", "").hand(A, "Pay Twice").start(A, PrecombatMain);
    s.cast(A, "Pay Twice").pass().pass().expects(A, Reason::HowOften);
    assert_eq!(s.decision().kind, Kind::Number { min: 0, max: 2 });
}
// All activated abilities, also those after a keyword that stands for one. [CR 607.5, 702.87a]
#[test]
fn activated_abilities_of_a_leveler() {
    let mut s = scene("Learner; Student of Warfare; Plains", "").start(A, PrecombatMain);
    s.activate("Learner").target(&["Student of Warfare"]).resolve();
    let learner = s.permanent("Learner");
    let mine = |c: &&Choice| matches!(c, Choice::Activate { obj, .. } if *obj == learner);
    assert_eq!(s.options().iter().filter(mine).count(), 2);
}

// "Max speed" before abilities that work in a graveyard. [CR 702.178a, 702.178b]
#[test]
fn max_speed_in_a_graveyard() {
    for fast in [false, true] {
        let s = scene("Memnite; Hill Giant", "").graveyard(A, "Grave Racer; Grave Banner");
        let s = s.hand(A, "Rush").library(A, "9 Forest").library(B, "9 Forest");
        let mut s = s.start(A, Upkeep);
        assert!(s.stack().is_empty());
        if fast {
            s.cast(A, "Rush").resolve();
        }
        assert_eq!(has(&s, "Memnite", Keyword::Indestructible), fast);
        assert!(!has(&s, "Hill Giant", Keyword::Indestructible));
        s.to_turn(B, Upkeep).to_turn(A, Upkeep);
        assert_eq!(s.stack().len(), usize::from(fast));
    }
}
// Disguise isn't morph. [CR 702.37a, 702.168a]
#[test]
fn which_word_it_is() {
    let words = |name: &str| {
        let s = scene(name, "").start(A, PrecombatMain);
        [Keyword::Morph, Keyword::Megamorph, Keyword::Disguise]
            .map(|k| s.game.chars(s.permanent(name)).with(k))
    };
    assert_eq!(words("Dog Walker"), [false, false, true]);
    assert_eq!(words("Grinning Demon"), [true, false, false]);
}

// Only two unpaired creatures their controller controls. [CR 702.95c, 702.95d]
#[test]
fn what_can_be_paired() {
    let paired = |first: &str, second: &str, with: &str| {
        let s = scene("Memnite; Hill Giant; Craw Wurm", "Runeclaw Bear; Dog Walker");
        let mut s = s.hand(A, "2 Bind").start(A, PrecombatMain);
        if !with.is_empty() {
            s.begin_cast(A, "Bind").target(&["Memnite"]).target(&[with]).resolve();
        }
        s.begin_cast(A, "Bind").target(&[first]).target(&[second]).resolve();
        let partner = s.game.object(s.permanent(first)).unwrap().paired;
        partner == Some(s.permanent(second))
    };
    assert!(paired("Hill Giant", "Craw Wurm", ""));
    assert!(!paired("Runeclaw Bear", "Dog Walker", ""));
    assert!(!paired("Hill Giant", "Dog Walker", ""));
    assert!(!paired("Hill Giant", "Memnite", "Craw Wurm"));
    assert!(!paired("Memnite", "Hill Giant", "Craw Wurm"));
}
// "You" in the cost of a card from another player's graveyard is whoever casts it.
// [CR 109.5, 601.2f]
#[test]
fn whose_creatures_count_for_the_cost() {
    let able = |mine: &str, theirs: &str| {
        let s = scene(&format!("Loot; Forest; {mine}"), theirs).graveyard(B, "Tribute");
        s.start(A, PrecombatMain).offers("Tribute")
    };
    assert!(able("Memnite; Hill Giant", "Forest"));
    assert!(!able("Forest", "Memnite; Hill Giant"));
}
// Each Elemental spell gains evoke, also while an earlier one is there. [CR 610.5]
#[test]
fn ashling_twice() {
    let s = Scenario::new().define(
        r#"[(name: "Spark", mana_cost: "{5}", types: [Creature], subtypes: ["Elemental"],
            power: 1, toughness: 1)]"#,
    );
    let s = s.battlefield(A, "Ashling, the Limitless; 9 Mountain").hand(A, "2 Spark");
    let mut s = s.library(A, "9 Forest").library(B, "9 Forest").start(A, PrecombatMain);
    s.cast(A, "Spark").pay().resolve();
    // Four Mountains are left: not enough for its mana cost.
    assert!(s.offers("Spark"));
    s.priority(A).to(PrecombatMain);
}
// The helper can pay with each kind of mana they have. [CR 702.132a]
#[test]
fn assisting_with_two_colors() {
    let s = scene("4 Forest", "3 Plains; 3 Island").hand(A, "Charging Binox");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Charging Binox").choose(Choice::Player(B));
    while s.decision().reason == Reason::AssistMana {
        let c = s.options()[0];
        s.choose(c);
    }
    while s.decision().reason == Reason::ManaAbilities {
        let c = s.options()[0];
        s.choose(c);
    }
    s.expects(B, Reason::Assist);
    assert_eq!(s.options().len(), 3); // White, blue, or no more.
}
// A creature with companion that isn't the companion is only a creature. [CR 702.139a, 116.2g]
#[test]
fn a_companion_in_hand() {
    let s = scene("3 Forest", "").hand(A, "Kaheera, the Orphanguard").start(A, PrecombatMain);
    assert!(!s.allows_special("Kaheera, the Orphanguard"));
}
// Only what is on the battlefield can begin with its back face up. [CR 712.2]
#[test]
#[should_panic(expected = "can't be transformed there")]
fn a_transformed_card_in_a_hand() {
    scene("", "").hand(A, "Moth (transformed)").start(A, PrecombatMain);
}
#[test]
#[should_panic(expected = "can't be transformed there")]
fn a_transformed_card_with_one_face() {
    scene("Memnite (transformed)", "").start(A, PrecombatMain);
}

// Whoever may look at the cards of a pile chooses one of them, not just the pile. [CR 406.4]
#[test]
fn choosing_from_a_pile_they_know() {
    let mut got = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS);
        let s = s.battlefield(A, "Cryptic Cruiser; 3 Island; Memnite; Spy");
        let s = s.library(A, "20 Plains").library(B, "Opt; Murder; Forest; 9 Plains");
        let mut s = s.start(A, PrecombatMain);
        s.activate("Spy").resolve().activate("Cryptic Cruiser").target(&["Memnite"]).pay();
        let second = s.game.exile()[1];
        assert!(s.game.object(second).unwrap().is_face_down());
        s.answer(Answer::Select(vec![second.into()]));
        got.extend(s.names(B, Zone::Graveyard));
    }
    assert_eq!(got.len(), 1, "{got:?}");
}

// Speed that increases by nothing isn't set to anything. [CR 702.179b, 702.179c]
#[test]
fn increasing_speed_by_nothing() {
    let mut s = Scenario::new().define(CARDS).hand(A, "No Rush").start(A, PrecombatMain);
    s.cast_and_resolve(A, "No Rush");
    assert_eq!(s.game.player(A).speed, None);
}

// A cost that depends on another one is known before that is paid. [CR 601.2b, 601.2f, 702.166c]
#[test]
fn affordable_only_if_bargained() {
    let offered = |on: &str| {
        let s = Scenario::new().battlefield(A, on).hand(A, "Ice Out; Memnite");
        s.start(A, PrecombatMain).cast(A, "Memnite").offers("Ice Out")
    };
    assert!(offered("3 Island"));
    assert!(offered("2 Island; Memnite"));
    assert!(!offered("2 Island") && !offered("Island; Memnite"));
}

// A delayed triggered ability created by an ability that something was given still refers to
// what that ability did. [CR 603.7, 607.2a, 607.5]
#[test]
fn what_a_given_ability_exiled_comes_back() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Lending Rod; Memnite");
    let mut s = s.library(A, "Opt; 5 Plains").start(A, PrecombatMain);
    s.activate("Memnite").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Opt"]);
    s.to(End).resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Opt"]);
}
