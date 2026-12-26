//! Examples in the rules that no other test covers. What is expected is what they say.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, Color, ManaType},
};

const CARDS: &str = r#"[
  (name: "Newt", types: [Creature], power: 1, toughness: 3),
  (name: "Black Newt", mana_cost: "{B}", types: [Creature], power: 2, toughness: 2),
  (name: "White Newt", mana_cost: "{W}", types: [Creature], power: 1, toughness: 1),
  (name: "Zebra", color_indicator: [White, Black], types: [Creature], power: 1, toughness: 1),
  (name: "Relic", types: [Artifact]),
  (name: "Mine", types: [Artifact, Land], subtypes: ["Forest"], supertypes: [Snow]),
  (name: "Shrine", types: [Artifact, Enchantment]),
  (name: "Whiten", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [OneOf([In(Battlefield), In(Stack)])])], effects: [Lasting(what: Target(0), does: [Colors(colors: [White])])])]),
  (name: "Redden", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Lasting(what: Target(0), does: [Colors(colors: [Red])])])]),
  (name: "Whitewash", types: [Enchantment], subtypes: ["Aura"], mana_cost: "{0}", abilities: [
    Enchant([Type(Creature)]),
    Static(what: [Among(Host(This))], does: [Colors(colors: [White])])]),
  (name: "Crusade", types: [Enchantment], mana_cost: "{0}", abilities: [
    Static(what: [Type(Creature), Color(White)], does: [Boost(power: N(1), toughness: N(1))])]),
  (name: "Rally", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature), Color(White)]),
      does: [Boost(power: N(1), toughness: N(1))])])]),
  (name: "Wide Shield", types: [Enchantment], mana_cost: "{0}", abilities: [
    Static(what: [Type(Creature), ControlledBy(You)], does: [Boost(toughness: N(2))])]),
  (name: "Grow Four", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(4), toughness: N(4))])])]),
  (name: "Shrink", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Base(power: N(0), toughness: N(1))])])]),
  (name: "Wings", types: [Enchantment], subtypes: ["Aura"], mana_cost: "{0}", abilities: [
    Enchant([Type(Creature)]), Static(what: [Among(Host(This))], does: [Gain([Keyword(Flying)])])]),
  (name: "Weights", types: [Enchantment], subtypes: ["Aura"], mana_cost: "{0}", abilities: [
    Enchant([Type(Creature)]), Static(what: [Among(Host(This))], does: [Lose([Flying])])]),
  (name: "Ground It", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Lose([Flying])])])]),
  (name: "Living Lands", mana_cost: "{0}", types: [Enchantment], abilities: [
    Static(what: [Type(Land)], does: [
      CardTypes(types: [Creature], keep: true), Base(power: N(1), toughness: N(1))])]),
  (name: "March", mana_cost: "{0}", types: [Enchantment], abilities: [
    Static(what: [Type(Artifact)], does: [
      CardTypes(types: [Artifact, Creature], keep: true), Base(power: N(1), toughness: N(1))])]),
  (name: "Tap Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)], min: N(2), max: N(2))], effects: [Tap(Target(0))])]),
  (name: "Smash Both", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)]), (what: [Type(Land)])],
      effects: [Destroy(Each([Target(0), Target(1)]))])]),
  (name: "Thirst", mana_cost: "{0}", color_indicator: [Black], types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Damage(to: Target(0), amount: N(2)), GainLife(who: You, amount: N(2))])]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Destroy(Target(0))])]),
  (name: "Doom Black", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Color(Black)]))])]),
  (name: "Doom Nonblack", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Not(Color(Black))]))])]),
  (name: "Peace", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Rules(rules: [Replace(would: Damage(by: [Type(Creature)]), does: [Prevent(None)])])])]),
  (name: "Doomed", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Note(what: Target(0), slot: "it"), Delayed(ability: (
      when: Moves(what: [Among(Slot("it"))], from: Battlefield),
      body: (effects: [GainLife(who: You, amount: N(1))])))])]),
  (name: "Exile Later", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Note(what: Target(0), slot: "it"), Delayed(ability: (
      when: Step(step: End, whose: Players),
      body: (effects: [Move(what: Slot("it"), to: Exile)])))])]),
  (name: "Animate", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Lasting(what: Target(0), until: EndOfCombat, does: [
      CardTypes(types: [Creature], keep: true), Base(power: N(3), toughness: N(3))])])]),
  (name: "Swap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)], min: N(2), max: N(2))],
      effects: [ExchangeControl(what: Target(0))])]),
  (name: "Spring", types: [Artifact], abilities: [
    Activated(cost: [Mana("{2}"), Tap], body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Hurl", mana_cost: "{9}", types: [Sorcery], abilities: [
    Named(word: Cycling, cost: [Mana("{0}")]),
    Triggered(when: Does(act: Cycle, what: [This]), body: (
      targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [Boost(power: N(-1), toughness: N(-1))])]))]),
  (name: "Venom", types: [Creature], power: 1, toughness: 1, abilities: [Named(word: Toxic, n: N(2))]),
  (name: "More Venom", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [Gain([Named(word: Toxic, n: N(1))])])]),
  (name: "Eater", types: [Creature], power: 5, toughness: 5, abilities: [
    Named(word: CumulativeUpkeep, cost: [Sacrifice(what: [Type(Creature)])])]),
  (name: "Wurm", color_indicator: [Green], types: [Creature], power: 6, toughness: 6, abilities: [
    Keyword(Trample)]),
  (name: "Warded", types: [Creature], power: 2, toughness: 2, abilities: [
    Named(word: Protection, what: [Color(Green)])]),
  (name: "Regrower", types: [Creature], power: 4, toughness: 3),
  (name: "Spawn", types: [Creature], power: 2, toughness: 3),
  (name: "Hunter", types: [Creature], power: 1, toughness: 1),
  (name: "Weigher", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature), Power(Ge, N(2))], to: Battlefield),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Explore", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Rules(rules: [MoreLands(1)])])]),
  (name: "Stay Home", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Rules(rules: [Cant(what: PlayLands(You))])])]),
  (name: "Twice Phyrexian", mana_cost: "{W/P}{W/P}", types: [Sorcery], abilities: [
    Spell(effects: [Draw(who: You)])]),
  (name: "Aura Flash", types: [Enchantment], abilities: [
    AsThoughFlash(of: Spells(cast_by: You, what: [Subtype("Aura")]))]),
  (name: "Untap Later", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Note(what: Target(0), slot: "it"), Delayed(
      ability: (when: Untapped(what: [Among(Slot("it"))]),
        body: (effects: [GainLife(who: You, amount: N(1))])))])]),
  (name: "Untap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Untap(Target(0))])]),
  (name: "Tap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Tap(Target(0))])]),
  (name: "Gainer", mana_cost: "{U}", types: [Creature], power: 3, toughness: 4, abilities: [
    Activated(cost: [Mana("{0}")], body: (targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: This, does: [GainActivated(Target(0))])]))]),
  (name: "Free Mana", types: [Artifact], abilities: [AnyMana()]),
  (name: "Bloom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      ChooseWord(from: Any(Color), slot: "color"),
      Lasting(what: Target(0), does: [Boost(power: N(1), toughness: N(1)), ChosenColor(slot: "color")])])]),
  (name: "Walk", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Land)])], effects: [Lasting(what: Target(0), does: [
      CardTypes(types: [Creature], keep: true), Base(power: N(3), toughness: N(3))])])]),
  (name: "Library Payment", types: [Enchantment], abilities: [
    Replace(would: PayLife(who: You), only_if: Compare(CardsIn(Library, You), Ge, TriggeringAmount),
      does: [Do([Move(what: Top(count: TriggeringAmount), to: Exile)])])]),
  (name: "Lands on Top", types: [Enchantment], abilities: [
    Shows(what: Top()),
    MayPlayFrom(from: Library, what: [Type(Land)])]),
  (name: "Enchantress", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Enchantment)], to: Battlefield),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Rogue Copier", mana_cost: "{0}", types: [Creature], subtypes: ["Shapeshifter", "Rogue"],
   power: 0, toughness: 0, abilities: [Replace(would: Enter(), does: [First([
      Choose(from: [Type(Creature), ControlledBy(You)], min: N(0), slot: "it"),
      Change([CopyOf(of: Slot("it"), except: [
        Is([Subtypes(types: ["Shapeshifter", "Rogue"], keep: true)])])])])])]),
  (name: "Many Kinds", types: [Creature], power: 2, toughness: 2, abilities: [Keyword(Changeling)]),
  (name: "Moment", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(2), toughness: N(2))])])]),
]"#;
fn scene(mine: &str, theirs: &str) -> Scenario {
    Scenario::new().define(CARDS).battlefield(A, mine).battlefield(B, theirs)
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn types(s: &Play, name: &str) -> Vec<CardType> {
    s.game.chars(s.permanent(name)).types.iter().collect()
}

// ---- Card types, targets, and spells ----

// Lands stay lands, artifact lands stay both, and they keep subtypes and supertypes.
// [CR 205.1b, 205.1b#1]
#[test]
fn lands_that_are_creatures_as_well() {
    let s = scene("Living Lands; Mine; Swamp", "").start(A, PrecombatMain);
    assert_eq!(types(&s, "Swamp").len(), 2);
    let c = s.game.chars(s.permanent("Mine"));
    assert_eq!(c.types.iter().count(), 3);
    assert!([CardType::Artifact, CardType::Land, CardType::Creature].iter().all(|t| c.is(*t)));
    assert_eq!((c.subtypes.len(), c.supertypes.iter().count(), pt(&s, "Mine")), (1, 1, (1, 1)));
}
// [CR 205.1b, 205.1b#2]
#[test]
fn an_artifact_enchantment_becomes_a_creature() {
    let s = scene("March; Shrine", "").start(A, PrecombatMain);
    let c = s.game.chars(s.permanent("Shrine"));
    assert!(
        [CardType::Artifact, CardType::Enchantment, CardType::Creature].iter().all(|t| c.is(*t))
    );
    assert_eq!(c.types.iter().count(), 3);
}
// Two targets for one "target" differ. With the word twice, an artifact land can be both.
// [CR 601.2c, 601.2c#1]
#[test]
fn one_word_target_or_two() {
    let mut s =
        scene("Newt; Hunter; Mine", "").hand(A, "Tap Two; Smash Both").start(A, PrecombatMain);
    s.begin_cast(A, "Tap Two");
    let newt = Entity::Object(s.permanent("Newt"));
    s.refuses(Answer::Select(vec![newt, newt]));
    s.target(&["Newt", "Hunter"]).resolve();
    assert!(s.tapped("Newt") && s.tapped("Hunter"));
    s.begin_cast(A, "Smash Both").target(&["Mine"]).target(&["Mine"]).resolve();
    assert_eq!(s.names(A, Zone::Graveyard).iter().filter(|n| *n == "Mine").count(), 1);
}
// With its only target gone, or protected from it, nobody gains life. [CR 608.2b, 608.2b#1]
#[test]
fn a_spell_whose_target_is_illegal() {
    let mut s = scene("", "Newt").hand(A, "2 Thirst; Kill").start(A, PrecombatMain);
    s.cast_at(A, "Thirst", "Newt").cast_at(A, "Kill", "Newt").resolve().resolve();
    assert_eq!((s.life(A), s.stack().len()), (20, 0));
}
// [CR 608.2j, 608.2j#1]
#[test]
fn both_colors_count() {
    for (spell, left) in [("Doom Black", 1), ("Doom Nonblack", 1)] {
        let mut s = scene("Zebra; White Newt", "").hand(A, spell).start(A, PrecombatMain);
        s.cast(A, spell).resolve();
        let rest = s.names(A, Zone::Battlefield);
        assert_eq!(rest.len(), left);
        assert_eq!(rest[0] == "Zebra", spell == "Doom Nonblack");
    }
}
// Two mana of any type, and tapping it. [CR 602.1a, 602.1a#1]
#[test]
fn the_activation_cost() {
    let mut s = scene("Spring; Forest; Island", "").start(A, PrecombatMain);
    s.activate("Spring").pay();
    assert!(s.tapped("Spring") && s.tapped("Forest") && s.tapped("Island"));
    s.resolve();
    assert_eq!(s.life(A), 21);
    assert!(!scene("Spring; Forest", "").start(A, PrecombatMain).can_activate("Spring"));
    assert!(!scene("Spring (tapped); 2 Forest", "").start(A, PrecombatMain).can_activate("Spring"));
}
// The ability is targeted, but the card isn't: it can be cast without a creature.
// [CR 115.1a, 115.1a#1]
#[test]
fn an_ability_with_a_target_on_a_sorcery() {
    let mut s = scene("9 Forest", "").hand(A, "Hurl").start(A, PrecombatMain);
    s.cast(A, "Hurl").resolve();
    let mut s = scene("", "Newt").hand(A, "Hurl").library(A, "Forest").start(A, PrecombatMain);
    s.activate("Hurl").target(&["Newt"]).resolve();
    assert_eq!(pt(&s, "Newt"), (0, 2));
}
// It is white already as it enters, and stays so. [CR 112.4, 112.4#1]
#[test]
fn a_creature_spell_that_changed_color() {
    let s = scene("Swamp; Crusade; Weigher", "").hand(A, "Black Newt; Whiten");
    let mut s = s.library(B, "Forest").start(A, PrecombatMain);
    s.cast(A, "Black Newt").cast_at(A, "Whiten", "Black Newt").resolve().resolve();
    let white = |s: &Play| {
        s.game.chars(s.permanent("Black Newt")).colors.iter().collect::<Vec<_>>() == [Color::White]
    };
    assert!(white(&s) && pt(&s, "Black Newt") == (3, 3));
    s.resolve().to_turn(B, Upkeep);
    assert!(!white(&s));
}

// ---- Delayed abilities and durations ----

// It left before, so the ability never triggers. [CR 603.7a, 603.7a#1]
#[test]
fn what_happened_before_the_delayed_ability() {
    let mut s = scene("Newt", "").hand(A, "2 Doomed; 2 Kill").start(A, PrecombatMain);
    let mut t = s.clone();
    s.cast_at(A, "Doomed", "Newt").resolve().cast_at(A, "Kill", "Newt").resolve().resolve();
    assert_eq!(s.life(A), 21);
    t.cast_at(A, "Doomed", "Newt").cast_at(A, "Kill", "Newt").resolve().resolve();
    assert_eq!((t.life(A), t.stack().len()), (20, 0));
}
// It is exiled though it is no creature any more, but not if it has left and come back.
// [CR 603.7c, 603.7c#1]
#[test]
fn exiled_at_the_end_whatever_it_is() {
    let mut s = scene("Relic", "").hand(A, "Animate; Exile Later").start(A, PrecombatMain);
    s.cast_at(A, "Animate", "Relic").resolve().cast_at(A, "Exile Later", "Relic").resolve();
    assert_eq!(pt(&s, "Relic"), (3, 3));
    s.to(End);
    assert_eq!(types(&s, "Relic"), [CardType::Artifact]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Relic"]);
    let mut s = scene("Relic", "").hand(A, "Exile Later; Kill").start(A, PrecombatMain);
    s.cast_at(A, "Exile Later", "Relic").resolve().cast_at(A, "Kill", "Relic").resolve();
    s.to(End).resolve();
    assert!(s.names(A, Zone::Exile).is_empty());
}
// Those that are white as it resolves, whatever they are later. [CR 611.2c, 611.2c#1]
#[test]
fn all_white_creatures_until_end_of_turn() {
    let s = scene("Zebra; Newt; Plains", "").hand(A, "Rally; Whiten; Redden; White Newt");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Rally").resolve();
    s.cast_at(A, "Redden", "Zebra").resolve().cast_at(A, "Whiten", "Newt").resolve();
    s.cast(A, "White Newt").resolve();
    assert_eq!((pt(&s, "Zebra"), pt(&s, "Newt")), ((2, 2), (1, 3)));
    assert_eq!(pt(&s, "White Newt"), (1, 1));
}
// It is about rules, so it covers what becomes a creature later. [CR 611.2c, 611.2c#2]
#[test]
fn no_damage_from_later_creatures() {
    let s = scene("Relic; Plains", "Newt").hand(A, "Peace; Animate");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Peace").resolve().cast_at(A, "Animate", "Relic").resolve();
    s.to(DeclareAttackers).attack(&["Relic"]).to(EndCombat);
    assert_eq!(s.life(B), 20);
}
// [CR 611.3b, 611.3b#1]
#[test]
fn a_static_ability_follows_the_colors() {
    let mut s = scene("Crusade; Newt", "").hand(A, "Whiten; Redden").start(A, PrecombatMain);
    assert_eq!(pt(&s, "Newt"), (1, 3));
    s.cast_at(A, "Whiten", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (2, 4));
    s.cast_at(A, "Redden", "Newt").resolve();
    assert_eq!(pt(&s, "Newt"), (1, 3));
}
// It enters as a 2/2, which is what a trigger sees. [CR 611.3c, 611.3c#1]
#[test]
fn it_enters_with_the_bonus() {
    for (mine, life) in [("Crusade; Weigher; Plains", 21), ("Weigher; Plains", 20)] {
        let mut s = scene(mine, "").hand(A, "White Newt").start(A, PrecombatMain);
        s.cast(A, "White Newt").resolve();
        while !s.stack().is_empty() {
            s.resolve();
        }
        assert_eq!(s.life(A), life);
    }
}

// ---- Layers ----

// [CR 613.5, 613.5#1]
#[test]
fn honor_of_the_pure() {
    let s = scene("Honor of the Pure; Black Newt", "").hand(A, "Whiten; Redden");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(pt(&s, "Black Newt"), (2, 2));
    s.cast_at(A, "Whiten", "Black Newt").resolve();
    assert_eq!(pt(&s, "Black Newt"), (3, 3));
    s.cast_at(A, "Redden", "Black Newt").resolve();
    assert_eq!(pt(&s, "Black Newt"), (2, 2));
}
// [CR 613.5, 613.5#2]
#[test]
fn gray_ogre() {
    let s = scene("Gray Ogre (1 +1/+1)", "").hand(A, "Grow Four; Wide Shield; Shrink");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(pt(&s, "Gray Ogre"), (3, 3));
    s.cast_at(A, "Grow Four", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (7, 7));
    s.cast(A, "Wide Shield").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (7, 9));
    s.cast_at(A, "Shrink", "Gray Ogre").resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (5, 8));
}
// The last one wins, whether it is an Aura or not. [CR 613.9, 613.9#1]
#[test]
fn flying_or_not() {
    for (first, second, flies) in
        [("Wings", "Weights", false), ("Weights", "Wings", true), ("Wings", "Ground It", false)]
    {
        let hand = format!("{first}; {second}");
        let mut s = scene("Newt", "").hand(A, &hand).start(A, PrecombatMain);
        s.cast_at(A, first, "Newt").resolve().cast_at(A, second, "Newt").resolve();
        assert_eq!(s.game.chars(s.permanent("Newt")).with(Keyword::Flying), flies);
    }
}
// Whichever came first. [CR 613.9, 613.9#2]
#[test]
fn enchanted_to_be_white() {
    for order in [["Crusade", "Whitewash"], ["Whitewash", "Crusade"]] {
        let s = scene("Black Newt", "").hand(A, "Crusade; Whitewash");
        let mut s = s.start(A, PrecombatMain);
        for card in order {
            match card {
                "Crusade" => s.cast(A, card).resolve(),
                _ => s.cast_at(A, card, "Black Newt").resolve(),
            };
        }
        assert_eq!(pt(&s, "Black Newt"), (3, 3));
    }
}

// ---- Combat and keywords ----

// Each of the five divisions, and no other. [CR 510.1c, 510.1c#1]
#[test]
fn dividing_combat_damage() {
    let s = scene("Regrower", "Spawn; Hunter").start(A, DeclareAttackers);
    let mut s = s;
    s.attack(&["Regrower"]).to(DeclareBlockers);
    s.block(&[("Spawn", "Regrower"), ("Hunter", "Regrower")]).pass().pass();
    s.expects(A, Reason::CombatDamage);
    for (spawn, hunter) in [(0, 4), (1, 3), (2, 2), (3, 1), (4, 0)] {
        let mut t = s.clone();
        t.divide(&[("Spawn", spawn), ("Hunter", hunter)]);
        let dead = usize::from(spawn >= 3) + usize::from(hunter >= 1);
        assert_eq!(t.names(B, Zone::Graveyard).len(), dead);
    }
    s.refuses(Answer::Divide(vec![1, 2]));
}
// At least 2 to the blocker, though that will be prevented. [CR 702.19b, 702.19b#2]
#[test]
fn trampling_over_protection() {
    let mut s = scene("Wurm", "Warded").start(A, DeclareAttackers);
    s.attack(&["Wurm"]).to(DeclareBlockers).block(&[("Warded", "Wurm")]).pass().pass();
    s.expects(A, Reason::CombatDamage);
    s.refuses(Answer::Divide(vec![1, 5]));
    s.divide(&[("Warded", 2), ("B", 4)]);
    assert_eq!((s.life(B), s.damage("Warded")), (16, 0));
}
// [CR 702.164b, 702.164b#1]
#[test]
fn toxic_two_and_one() {
    let mut s = scene("Venom; More Venom", "").start(A, DeclareAttackers);
    s.attack(&["Venom"]).to(EndCombat);
    assert_eq!(s.game.player(B).counters.values().sum::<u32>(), 3);
}
// With one other creature, that and the Eater itself, or nothing. [CR 702.24a, 702.24a#2]
#[test]
fn cumulative_upkeep_of_two_creatures() {
    let s = scene("Eater (1 age); Newt", "").library(A, "2 Forest").start(B, End);
    let mut s = s;
    s.to_turn(A, Upkeep).pass().pass().yes_no(A, Reason::MayPay, true);
    while s.decision().reason != Reason::Priority {
        let all = s.candidates();
        s.select(&all.iter().map(|n| &**n).collect::<Vec<_>>());
    }
    assert!(s.names(A, Zone::Battlefield).is_empty());
    let s = scene("Eater (1 age)", "").library(A, "2 Forest").start(B, End);
    let mut s = s;
    s.to_turn(A, Upkeep).pass().pass();
    assert_eq!(s.names(A, Zone::Graveyard), ["Eater"]);
    // Two others are enough to keep it.
    let s = scene("Eater (1 age); Newt; Hunter", "").library(A, "2 Forest").start(B, End);
    let mut s = s;
    s.to_turn(A, Upkeep).pass().pass().yes_no(A, Reason::MayPay, true);
    s.select(&["Newt", "Hunter"]);
    s.expects(A, Reason::GraveyardOrder).select(&["Newt", "Hunter"]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Eater"]);
}
// One of them is gone, so the other stays where it is. [CR 701.12a, 701.12a#1]
#[test]
fn half_an_exchange() {
    let mut s = scene("Newt", "Hunter").hand(A, "2 Swap; Kill").start(A, PrecombatMain);
    let mut t = s.clone();
    t.begin_cast(A, "Swap").target(&["Newt", "Hunter"]).resolve();
    assert_eq!(
        (t.names(A, Zone::Battlefield), t.names(B, Zone::Battlefield)),
        (vec!["Hunter".to_string()], vec!["Newt".to_string()])
    );
    s.begin_cast(A, "Swap").target(&["Newt", "Hunter"]).cast_at(A, "Kill", "Newt");
    s.resolve().resolve();
    assert_eq!(s.names(B, Zone::Battlefield), ["Hunter"]);
}

// ---- Lands and mana ----

// Whatever says you can, "can't" wins. [CR 101.2, 101.2#1]
#[test]
fn an_additional_land_and_none() {
    for (cards, lands) in [("Explore", 2), ("Explore; Stay Home", 0), ("Stay Home; Explore", 0)] {
        let hand = format!("{cards}; 3 Forest");
        let mut s = scene("", "").hand(A, &hand).start(A, PrecombatMain);
        for card in cards.split("; ") {
            s.cast(A, card).resolve();
        }
        for _ in 0..lands {
            assert!(s.offers("Forest"));
            s.play_land(A, "Forest");
        }
        assert!(!s.offers("Forest"));
    }
}
// {W}{W}, {W} and 2 life, or 4 life. [CR 107.4f, 107.4f#1]
#[test]
fn two_phyrexian_mana() {
    for paid in 0..=2 {
        let mut s = scene("2 Plains", "").hand(A, "Twice Phyrexian").library(A, "Forest");
        s = s.life(A, 20);
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Twice Phyrexian");
        for i in 0..2 {
            s.expects(A, Reason::HowToPay);
            let life = Choice::PayLife;
            s.choose(if i < paid { life } else { Choice::PayMana(ManaType::White) });
        }
        if paid < 2 {
            s.pay();
        }
        let tapped = ["Plains#1", "Plains#2"].iter().filter(|p| s.tapped(p)).count();
        assert_eq!((s.life(A), tapped), (20 - 2 * paid, 2 - paid as usize));
    }
}
// The Familiar is there when the cost is worked out, and gone when it is paid.
// [CR 601.2h, 601.2h#1]
#[test]
fn the_total_cost_is_locked_in() {
    let s = scene("Thunderscape Familiar; Swamp", "").hand(A, "Altar's Reap");
    let mut s = s.library(A, "3 Forest").start(A, PrecombatMain);
    s.cast(A, "Altar's Reap").pay().resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
    assert_eq!(s.names(A, Zone::Graveyard).len(), 2);
    let s = scene("Newt; Swamp", "").hand(A, "Altar's Reap").start(A, PrecombatMain);
    assert!(!s.offers("Altar's Reap"));
}
// Only with bestow is it an Aura spell. [CR 601.3b, 601.3b#1]
#[test]
fn bestowing_as_though_it_had_flash() {
    let start = |mine: &str| {
        let s = scene(mine, "Newt").hand(A, "Leafcrown Dryad").library(B, "Forest");
        s.start(B, Upkeep)
    };
    let mut s = start("Aura Flash; 4 Forest");
    s.priority(A);
    assert!(s.offers_as("Leafcrown Dryad", Form::Bestowed));
    s.cast_bestowed(A, "Leafcrown Dryad").target(&["Newt"]).pay().resolve();
    assert_eq!(pt(&s, "Newt"), (3, 5));
    let mut s = start("4 Forest");
    s.priority(A);
    assert!(!s.offers_as("Leafcrown Dryad", Form::Bestowed));
    // Enough for the creature, but not for the Aura.
    let mut s = start("Aura Flash; 2 Forest");
    s.priority(A);
    assert!(!s.offers_as("Leafcrown Dryad", Form::Bestowed));
}
// Revealing it is possible though everybody sees it already. [CR 701.20c, 701.20c#1]
#[test]
fn revealing_what_is_revealed() {
    let s = scene("2 Island", "Telepathy").hand(A, "2 Silvergill Adept").library(A, "2 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Silvergill Adept").pay().resolve().resolve();
    let mut hand = s.names(A, Zone::Hand);
    hand.sort();
    assert_eq!(hand, ["Forest", "Silvergill Adept"]);
    // Without another Merfolk card, {3} more.
    let s = scene("2 Island", "Telepathy").hand(A, "Silvergill Adept").start(A, PrecombatMain);
    assert!(!s.offers("Silvergill Adept"));
}

// ---- Tokens ----

// [CR 111.3, 111.3#1]
#[test]
fn a_saproling() {
    let mut s = scene("Jade Mage; 3 Forest", "").start(A, PrecombatMain);
    s.activate("Jade Mage").pay().resolve();
    let c = s.game.chars(s.permanent("Saproling Token"));
    assert!(c.mana_cost.is_none() && c.abilities.is_empty());
    assert_eq!(c.supertypes.iter().count(), 0);
    assert_eq!((c.power, c.toughness), (Some(1), Some(1)));
    assert_eq!(c.colors.iter().collect::<Vec<_>>(), [Color::Green]);
}
// [CR 111.4, 111.4#1, 111.4#2, 111.4#3]
#[test]
fn the_names_of_tokens() {
    let s = scene("9 Mountain; 9 Forest; 9 Plains; 9 Island", "Doomed Dissenter");
    let hand = "Dwarven Reinforcements; Minsc, Beloved Ranger; Spitting Image";
    let mut s = s.hand(A, hand).start(A, PrecombatMain);
    s.cast(A, "Dwarven Reinforcements").pay().resolve();
    for name in ["Dwarf Berserker Token#1", "Dwarf Berserker Token#2"] {
        let c = s.game.chars(s.permanent(name));
        let all: Vec<_> = c.subtypes.iter().map(|t| t.to_string()).collect();
        assert_eq!(all, ["Dwarf", "Berserker"]);
    }
    s.cast(A, "Minsc, Beloved Ranger").pay().resolve().resolve();
    let c = s.game.chars(s.permanent("Boo"));
    assert_eq!(c.subtypes.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["Hamster"]);
    assert!(c.with(Keyword::Trample) && c.with(Keyword::Haste));
    s.begin_cast(A, "Spitting Image");
    s.choose(Choice::PayMana(ManaType::Green)).choose(Choice::PayMana(ManaType::Blue));
    s.target(&["Doomed Dissenter"]).pay().resolve();
    let c = s.game.chars(s.permanent("A's Doomed Dissenter"));
    assert_eq!(c.subtypes.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["Human"]);
    assert_eq!(c.mana_cost.as_ref().unwrap().to_string(), "{1}{B}");
}
// Without a card there is no token; with one, a copy of it. [CR 111.12, 111.12#1]
#[test]
fn mimic_vat() {
    let s = scene("Mimic Vat; 3 Forest; Black Newt; Hunter", "").hand(A, "2 Kill");
    let mut s = s.start(A, PrecombatMain);
    let mut none = s.clone();
    none.activate("Mimic Vat").pay().resolve();
    assert_eq!(none.names(A, Zone::Battlefield).len(), 6);
    // The other card is put into the graveyard.
    for name in ["Hunter", "Black Newt"] {
        s.cast_at(A, "Kill", name).resolve().pass().pass();
        s.yes_no(A, Reason::May, true);
        assert_eq!(s.names(A, Zone::Exile), [name]);
    }
    s.activate("Mimic Vat").pay().resolve();
    assert!(s.game.chars(s.permanent("Black Newt")).with(Keyword::Haste));
    s.to(End).resolve();
    assert!(!s.names(A, Zone::Battlefield).contains(&"Black Newt".to_string()));
    assert_eq!(s.names(A, Zone::Exile), ["Black Newt"]);
}

// ---- Abilities ----

// From the battlefield, and from exile. [CR 113.6k, 113.6k#1]
#[test]
fn both_conditions_of_absolver_thrull() {
    let s = scene("4 Plains", "Hill Giant; 2 Glorious Anthem").hand(A, "Absolver Thrull; 2 Kill");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Absolver Thrull").pay().resolve().target(&["Glorious Anthem#1"]).resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Glorious Anthem"]);
    s.cast_at(A, "Kill", "Absolver Thrull").resolve().target(&["Hill Giant"]).resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Absolver Thrull"]);
    s.cast_at(A, "Kill", "Hill Giant").resolve().target(&["Glorious Anthem"]).resolve();
    assert_eq!(s.names(B, Zone::Battlefield).len(), 0);
}
// The creature enters under the opponent's control, but the cost has been paid.
// [CR 118.12, 118.12#2]
#[test]
fn dermoplasm_and_gather_specimens() {
    let s = scene("Dermoplasm (face down); 4 Island", "6 Island").hand(A, "Grinning Demon");
    let mut s = s.hand(B, "Gather Specimens").start(A, PrecombatMain);
    s.cast(B, "Gather Specimens").pay().resolve();
    s.priority(A).turn_up("Dermoplasm").pay();
    s.pass().pass().yes_no(A, Reason::May, true).select(&["Grinning Demon"]);
    assert_eq!(s.names(A, Zone::Hand), ["Dermoplasm"]);
    assert!(s.names(B, Zone::Battlefield).contains(&"Grinning Demon".to_string()));
}
// 1/1 wherever nobody has been chosen. [CR 208.2a, 208.2a#1]
#[test]
fn lost_order_of_jarkeld() {
    let s = scene("4 Plains", "Newt; Hunter").hand(A, "2 Lost Order of Jarkeld");
    let mut s = s.start(A, PrecombatMain);
    let card = s.game.chars(s.find(Zone::Hand, A, "Lost Order of Jarkeld"));
    assert_eq!((card.power, card.toughness), (Some(1), Some(1)));
    s.cast(A, "Lost Order of Jarkeld").pay();
    let spell = s.game.chars(s.game.zone(Zone::Stack, A)[0]);
    assert_eq!((spell.power, spell.toughness), (Some(1), Some(1)));
    s.pass().pass();
    if s.decision().reason != Reason::Priority {
        s.select(&["B"]);
    }
    assert_eq!(pt(&s, "Lost Order of Jarkeld"), (3, 3));
}
// What untapped before doesn't matter: it is about the next time. [CR 603.7a, 603.7a#2]
#[test]
fn when_it_becomes_untapped() {
    let s = scene("Newt (tapped)", "").hand(A, "Untap Later; 2 Untap; Tap");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Untap Later", "Newt").cast_at(A, "Untap", "Newt").resolve().resolve();
    assert_eq!((s.life(A), s.stack().len(), s.tapped("Newt")), (20, 0, false));
    // It is untapped already, so it doesn't become untapped.
    let mut t = s.clone();
    t.cast_at(A, "Untap", "Newt").resolve();
    assert!(t.stack().is_empty());
    s.cast_at(A, "Tap", "Newt").resolve().cast_at(A, "Untap", "Newt").resolve();
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.life(A), 21);
}
// Every turn, the first card is shown, and a basic land is another card.
// [CR 603.11, 603.11#1, 607.2h]
#[test]
fn rowen() {
    let s = scene("Rowen", "").library(A, "Forest; Newt; Forest; Hunter").library(B, "2 Forest");
    let mut s = s.start(B, End);
    s.to_turn(A, Draw);
    let known = |s: &Play| {
        let hand = s.game.player(A).hand.iter();
        let mut v: Vec<_> = hand.map(|o| s.game.object(*o).unwrap().known_by.contains(B)).collect();
        v.sort();
        v
    };
    assert_eq!((known(&s), s.stack().len()), (vec![true], 1));
    s.resolve();
    // That was the second card of the turn, so nobody sees it and nothing triggers.
    assert_eq!((known(&s), s.stack().len()), (vec![false, true], 0));
    // The opponent's cards aren't shown, and the first one next turn is.
    s.to_turn(B, PrecombatMain);
    assert!(s.stack().is_empty());
    s.to_turn(A, Draw);
    assert_eq!((known(&s), s.stack().len()), (vec![false, true, true], 1));
}
// Each ability is about its own kicker. [CR 607.2i, 607.2i#1]
#[test]
fn stormscape_battlemage() {
    for (white, black) in [(false, false), (true, false), (false, true), (true, true)] {
        let s = scene("9 Island; 9 Plains; 9 Swamp", "Newt").hand(A, "Stormscape Battlemage");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Stormscape Battlemage").expects(A, Reason::OptionalCosts);
        let all = s.options();
        for (i, _) in [white, black].iter().enumerate().filter(|(_, yes)| **yes) {
            s.choose(all[i]);
        }
        if s.decision().reason == Reason::OptionalCosts {
            s.choose(Choice::Done);
        }
        s.pay().resolve();
        if white && black {
            s.expects(A, Reason::TriggerOrder).trigger("Stormscape Battlemage");
        }
        if black {
            s.target(&["Newt"]);
        }
        while !s.stack().is_empty() {
            s.resolve();
        }
        assert_eq!(s.life(A), if white { 23 } else { 20 });
        assert_eq!(s.names(B, Zone::Graveyard).len(), usize::from(black));
    }
}
// The first ability is linked to both others. [CR 607.4, 607.4#1]
#[test]
fn paradise_plume() {
    let s = scene("4 Forest", "").hand(A, "Paradise Plume; Black Newt; White Newt");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Paradise Plume").pay().pass().pass().word(A, "black");
    s.activate("Paradise Plume");
    assert_eq!(s.mana(A), [ManaType::Black]);
    s.cast(A, "Black Newt");
    assert_eq!(s.stack().len(), 2);
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(s.life(A), 21);
}
// What it exiled with Arc-Slogger's ability can't be returned with that of the Sisters.
// [CR 607.5, 607.5#1]
#[test]
fn abilities_gained_together_are_linked() {
    let s = scene("Gainer; Free Mana; 9 Forest", "Arc-Slogger; Sisters of Stone Death; Newt");
    let mut s = s.library(A, "9 Hunter; Spawn; Forest").library(B, "3 Forest");
    s = s.life(B, 20);
    let mut s = s.start(A, BeginCombat);
    s.activate("Gainer").target(&["Arc-Slogger"]).resolve();
    s.activate_nth("Gainer", 1);
    s.target(&["B"]).pay().resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Exile).len()), (18, 10));
    s.activate("Gainer").target(&["Sisters of Stone Death"]).resolve();
    s.attack(&["Gainer"]).to(DeclareBlockers).block(&[("Newt", "Gainer")]).priority(A);
    // Its own, Arc-Slogger's, and three of the Sisters.
    s.activate_nth("Gainer", 2);
    s.target(&["Newt"]).pay().resolve();
    assert_eq!(s.names(B, Zone::Exile), ["Newt"]);
    // The one before isn't offered now.
    s.activate_nth("Gainer", 2).pay().pass().pass();
    assert_eq!(s.candidates(), ["Newt"]);
    s.select(&["Newt"]);
    assert!(s.names(A, Zone::Battlefield).contains(&"Newt".to_string()));
    assert_eq!(s.names(A, Zone::Exile).len(), 10);
}
// The color was chosen for another ability. [CR 607.5a, 607.5a#2]
#[test]
fn a_color_for_another_ability() {
    let s = scene("Voice of All; 5 Island; Quirion Elves", "").hand(A, "Vesuvan Doppelganger");
    let mut s = s.library(A, "2 Forest").library(B, "2 Forest").start(A, PrecombatMain);
    s.cast(A, "Vesuvan Doppelganger").pay().pass().pass().select(&["Voice of All"]);
    s.word(A, "blue");
    let it = s.permanent("Voice of All#2");
    s.to_turn(B, Upkeep).to_turn(A, Upkeep).target(&["Quirion Elves"]);
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(&*s.game.chars(it).name, "Quirion Elves");
    let name =
        if s.permanent("Quirion Elves#1") == it { "Quirion Elves#1" } else { "Quirion Elves#2" };
    let mut green = s.clone();
    green.activate_nth(name, 0);
    assert_eq!(green.mana(A), [ManaType::Green]);
    s.activate_nth(name, 1);
    assert!(s.mana(A).is_empty() && s.tapped(name));
}

// ---- Entering, and layers again ----

// It enters as an enchantment. [CR 611.2e, 611.2e#1]
#[test]
fn arbiter_of_the_ideal() {
    let s = scene("Arbiter of the Ideal (tapped); Enchantress", "").hand(A, "Untap");
    let mut s = s.library(A, "Hunter").start(A, PrecombatMain);
    s.cast_at(A, "Untap", "Arbiter of the Ideal").resolve();
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(types(&s, "Hunter").len(), 2);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.life(A), 21);
}
// Its parts apply in two layers: white, it gets the bonus for white creatures as well.
// [CR 613.6, 613.6#1]
#[test]
fn an_effect_in_two_layers() {
    let s = scene("Black Newt; Crusade", "").hand(A, "Bloom").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Bloom", "Black Newt").pass().pass().word(A, "white");
    let c = s.game.chars(s.permanent("Black Newt"));
    assert_eq!(c.colors.iter().collect::<Vec<_>>(), [Color::White]);
    assert_eq!(pt(&s, "Black Newt"), (4, 4));
}
// [CR 613.6, 613.6#4]
#[test]
fn svogthos_step_by_step() {
    let it = "Svogthos, the Restless Tomb";
    let s = scene("", "")
        .define(
            r#"[(name: "Giant Growth One", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [Type(Creature)])],
            effects: [Lasting(what: Target(0), does: [Boost(power: N(1), toughness: N(1))])])]),
        (name: "Exhume", mana_cost: "{0}", types: [Instant], abilities: [Spell(
            targets: [(what: [In(Graveyard), Type(Creature)])],
            effects: [Move(what: Target(0), to: Exile)])])]"#,
        )
        .battlefield(A, &format!("{it}; 9 Swamp; 9 Forest"))
        .graveyard(A, "10 Newt");
    let s = s.hand(A, "2 Walk; Giant Growth One; Hunter; Exhume");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Walk", it).resolve();
    assert_eq!(pt(&s, it), (3, 3));
    s.cast_at(A, "Giant Growth One", it).resolve();
    assert_eq!(pt(&s, it), (4, 4));
    s.activate(it).pay().resolve();
    assert_eq!(pt(&s, it), (11, 11));
    s.begin_cast(A, "Exhume").target(&["Newt#1"]).resolve();
    assert_eq!(pt(&s, it), (10, 10));
    s.cast_at(A, "Walk", it).resolve();
    assert_eq!(pt(&s, it), (4, 4));
    assert!(types(&s, it).contains(&CardType::Land));
}
// It pays with the next two cards, not with itself. [CR 614.13b, 614.13b#1, 118.11]
#[test]
fn breeding_pool_from_the_library() {
    let s = scene("Library Payment; Lands on Top", "");
    let mut s = s.library(A, "Breeding Pool; Newt; Hunter; Forest").start(A, PrecombatMain);
    s.play_land(A, "Breeding Pool").yes_no(A, Reason::MayPay, true);
    assert!(!s.tapped("Breeding Pool"));
    assert_eq!((s.life(A), s.names(A, Zone::Library).len()), (20, 1));
    let mut gone = s.names(A, Zone::Exile);
    gone.sort();
    assert_eq!(gone, ["Hunter", "Newt"]);
    // With fewer cards there, it is paid with life.
    let s = scene("Library Payment; Lands on Top", "").library(A, "Breeding Pool");
    let mut s = s.start(A, PrecombatMain);
    s.play_land(A, "Breeding Pool").yes_no(A, Reason::MayPay, true);
    assert_eq!((s.life(A), s.names(A, Zone::Exile).len()), (18, 0));
}
// It is exiled, and the library is shuffled nevertheless. [CR 701.24c, 701.24c#2]
#[test]
fn black_suns_zenith_with_flashback() {
    let s = scene("9 Swamp; 9 Mountain", "Newt").graveyard(A, "Black Sun's Zenith");
    let s = s.define(
        r#"[(name: "Shuffle Watch", types: [Enchantment], abilities: [
            Triggered(when: Shuffles(who: You), body: (effects: [GainLife(who: You, amount: N(1))]))])]"#,
    );
    let s = s.battlefield(A, "Shuffle Watch").hand(A, "Recoup").library(A, "3 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Recoup", "Black Sun's Zenith").pay().resolve();
    s.begin_cast(A, "Black Sun's Zenith").x(1).pay().resolve();
    assert_eq!(pt(&s, "Newt"), (0, 2));
    assert_eq!(s.names(A, Zone::Exile), ["Black Sun's Zenith"]);
    assert_eq!(s.names(A, Zone::Library).len(), 3);
    s.resolve();
    assert_eq!(s.life(A), 21);
}
// A +1/+1 counter for each color, and they are moved when it dies. [CR 702.44c, 702.44c#1]
#[test]
fn modular_sunburst() {
    let s = scene("4 Forest; Island; Mountain; Memnite", "").hand(A, "Arcbound Wanderer; Kill");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Arcbound Wanderer").pay().resolve();
    assert_eq!(pt(&s, "Arcbound Wanderer"), (3, 3));
    s.cast_at(A, "Kill", "Arcbound Wanderer").resolve().target(&["Memnite"]);
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(pt(&s, "Memnite"), (4, 4));
}

// ---- Copies ----

// The Clone is an artifact, and has the ability. [CR 707.2, 707.2#1]
#[test]
fn a_clone_of_a_chimeric_staff() {
    let s = scene("Chimeric Staff; 9 Island; 3 Forest", "").hand(A, "Clone");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Chimeric Staff").x(5).pay().resolve();
    assert_eq!(pt(&s, "Chimeric Staff"), (5, 5));
    s.cast(A, "Clone").pay().pass().pass().select(&["Chimeric Staff"]);
    let c = s.game.chars(s.permanent("Chimeric Staff#2"));
    assert_eq!(c.types.iter().collect::<Vec<_>>(), [CardType::Artifact]);
    assert_eq!((c.power, c.subtypes.len()), (None, 0));
    s.activate("Chimeric Staff#2").x(3).pay().resolve();
    assert_eq!(pt(&s, "Chimeric Staff#2"), (3, 3));
}
// The Clone has the ability that the Shapeshifter gave itself. [CR 707.9a, 707.9a#1]
#[test]
fn a_clone_of_a_shapeshifter() {
    let s = scene("Unstable Shapeshifter; 9 Forest; 9 Island; Plains", "");
    let mut s = s.hand(A, "Quirion Elves; Clone; White Newt").start(A, PrecombatMain);
    let it = s.permanent("Unstable Shapeshifter");
    s.cast(A, "Quirion Elves").pay().pass().pass().word(A, "red").resolve();
    assert_eq!(&*s.game.chars(it).name, "Quirion Elves");
    let answer = Answer::Select(vec![it.into()]);
    s.cast(A, "Clone").pay().pass().pass().answer(answer);
    s.word(A, "red");
    // The Shapeshifter sees the Clone enter.
    while !s.stack().is_empty() {
        s.resolve();
    }
    // Triggers of the Shapeshifter and of the Clone.
    s.cast(A, "White Newt").pay().pass().pass();
    s.expects(A, Reason::TriggerOrder);
    let all = s.game.battlefield().iter();
    let from = all.filter(|o| s.game.chars(**o).triggered().next().is_some());
    assert_eq!(from.count(), 2);
}
// [CR 707.9b, 707.9b#1]
#[test]
fn copy_artifact() {
    let s = scene("2 Island", "Juggernaut").hand(A, "Copy Artifact");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Copy Artifact").pay().pass().pass().select(&["Juggernaut"]);
    let c = s.game.chars(s.permanent("A's Juggernaut"));
    let theirs = s.game.chars(s.permanent("B's Juggernaut"));
    let all = [CardType::Artifact, CardType::Creature, CardType::Enchantment];
    assert!(all.iter().all(|t| c.is(*t)) && c.types.iter().count() == 3);
    assert_eq!((c.power, c.toughness), (theirs.power, theirs.toughness));
    assert_eq!((&c.name, &c.mana_cost), (&theirs.name, &theirs.mana_cost));
    assert_eq!((&c.subtypes, &c.abilities), (&theirs.subtypes, &theirs.abilities));
}
// It doesn't have the ability that defines power and toughness. [CR 707.9d, 707.9d#1]
#[test]
fn quicksilver_gargantuan() {
    let s = scene("7 Island", "Tarmogoyf").hand(A, "Quicksilver Gargantuan");
    let mut s = s.graveyard(B, "Forest; Newt").start(A, PrecombatMain);
    s.cast(A, "Quicksilver Gargantuan").pay().pass().pass().select(&["Tarmogoyf"]);
    assert_eq!((pt(&s, "A's Tarmogoyf"), pt(&s, "B's Tarmogoyf")), ((7, 7), (2, 3)));
    assert!(s.game.chars(s.permanent("A's Tarmogoyf")).abilities.is_empty());
}
// It has changeling, though it says which types it has besides. [CR 707.9d, 707.9d#2]
#[test]
fn a_rogue_with_changeling() {
    let mut s = scene("Many Kinds", "").hand(A, "Rogue Copier").start(A, PrecombatMain);
    s.cast(A, "Rogue Copier").pass().pass().select(&["Many Kinds"]);
    let (one, c) = ("Many Kinds#1", "Many Kinds#2");
    let [one, c] = [one, c].map(|n| s.game.chars(s.permanent(n)));
    assert!(c.with(Keyword::Changeling));
    assert!(c.subtypes.len() == one.subtypes.len() && c.subtypes.len() > 200);
}
// The counters were a part of copying the Clone, not of what that then copies.
// [CR 707.9e, 707.9e#1]
#[test]
fn altered_ego_as_a_clone() {
    let s = scene("9 Island; Forest; Gray Ogre; Wide Shield", "Clone (2 +1/+1)");
    let mut s = s.hand(A, "Altered Ego").start(A, PrecombatMain);
    let mut stays = s.clone();
    s.cast(A, "Altered Ego").x(3).pay().pass().pass().select(&["Clone"]).select(&["Gray Ogre"]);
    assert_eq!(pt(&s, "Gray Ogre#2"), (2, 4));
    // If nothing is copied then, it has them.
    stays.cast(A, "Altered Ego").x(3).pay().pass().pass().select(&["Clone"]).select(&[]);
    assert_eq!(pt(&stays, "A's Clone"), (3, 5));
}
// It would enter as a land that isn't a creature. [CR 707.9f, 707.9f#1]
#[test]
fn moritte_of_the_frost() {
    let s = scene("5 Island; Forest; Newt", "").hand(A, "Moritte of the Frost; 2 Walk");
    let mut s = s.start(A, PrecombatMain);
    let mut creature = s.clone();
    s.cast_at(A, "Walk", "Forest").resolve();
    s.cast(A, "Moritte of the Frost").pay().pass().pass().select(&["Forest"]);
    let c = s.game.chars(s.permanent("Forest#2"));
    assert_eq!(c.types.iter().collect::<Vec<_>>(), [CardType::Land]);
    assert_eq!(c.supertypes.iter().count(), 3); // Basic as well.
    s.cast_at(A, "Walk", "Forest#2").resolve();
    assert_eq!(pt(&s, "Forest#2"), (3, 3));
    assert!(!s.game.chars(s.permanent("Forest#2")).with(Keyword::Changeling));
    // Of a creature it is different.
    creature.cast(A, "Moritte of the Frost").pay().pass().pass().select(&["Newt"]);
    assert_eq!(pt(&creature, "Newt#2"), (3, 5));
    assert!(creature.game.chars(creature.permanent("Newt#2")).with(Keyword::Changeling));
}
// The copy targets one of the two tokens. [CR 707.10e, 707.10e#1]
#[test]
fn frontline_heroism_with_two_tokens() {
    let s = scene("Frontline Heroism; Anointed Procession; Newt", "").hand(A, "Moment");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Moment", "Newt").pass().pass();
    let all = s.names(A, Zone::Battlefield);
    assert_eq!(all.iter().filter(|n| *n == "Soldier Token").count(), 2);
    s.select(&["Soldier Token#1"]);
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    let mut all = ["Soldier Token#1", "Soldier Token#2", "Newt"].map(|n| pt(&s, n));
    all.sort();
    assert_eq!(all, [(1, 1), (3, 3), (3, 5)]);
}
// Two of them trigger separately, and the ability can speak of the card. [CR 607.2h, 603.3b]
#[test]
fn what_was_revealed_as_drawn() {
    let s = Scenario::new().define(
        r#"[(name: "Unearther", types: [Enchantment], abilities: [
            RevealsFirstDrawn(what: [In(Hand), Type(Land)],
                body: (effects: [Move(what: Triggering, to: Battlefield)]))]),
           (name: "Drawer", mana_cost: "{0}", types: [Instant], abilities: [
            Spell(effects: [Draw(who: You)])])]"#,
    );
    let s = s.battlefield(A, "Unearther; Rowen").hand(A, "Drawer").library(A, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Drawer").pass().pass();
    s.expects(A, Reason::TriggerOrder);
    let options = s.options();
    assert_eq!(options.len(), 2);
    assert_ne!(options[0], options[1]);
    s.choose(options[0]).resolve().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
    assert!(s.names(A, Zone::Battlefield).contains(&"Forest".to_string()));
}
