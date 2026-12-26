//! Double-faced cards. CR 701.27, 712.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{Color, Entity},
};

const CARDS: &str = r#"[
  (name: "Flip", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Transform(Target(0))])]),
  (name: "Pump", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(2), toughness: N(2))])])]),
  (name: "Hide", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [TurnFaceDown(Target(0))])]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Raise", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [
      Move(what: Target(0), to: Battlefield, transformed: true)])]),
  (name: "Return", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Battlefield)])]),
  (name: "Small", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), ManaValue(Le, N(2))])], effects: [Destroy(Target(0))])]),
  (name: "Zero", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), ManaValue(Le, N(0))])], effects: [Destroy(Target(0))])]),
  (name: "Scholar", types: [Creature], power: 1, toughness: 1, other: Back(
    name: "Spellface", types: [Sorcery])),
  (name: "Chooser", types: [Creature], power: 1, toughness: 1, other: Back(
    name: "Grown", types: [Creature], power: 1, toughness: 1, abilities: [
      Replace(would: Transform(), does: [Counters(kind: "+1/+1", count: N(2))])])),
  (name: "Lamp", types: [Artifact], abilities: [
    Static(what: [Type(Creature)], does: [Colors(colors: [White])])], other: Back(
    name: "Lantern", types: [Artifact], abilities: [
      Static(what: [Type(Creature)], does: [Colors(colors: [White])])])),
  (name: "Shade", types: [Artifact], abilities: [
    Static(what: [Type(Creature)], does: [Colors(colors: [Black])])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn size(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}

// No spell was cast last turn, so it turns over; two by one player turn it back, but one by each
// don't. It is the same object with other characteristics.
// [CR 603.4, 701.27a, 701.27c, 712.2, 712.6, 712.6c, 712.6d]
#[test]
fn transforming() {
    let s = scene()
        .battlefield(A, "Village Messenger")
        .hand(B, "2 Pump")
        .library(A, "3 Forest")
        .library(B, "3 Forest");
    let mut s = s.start(A, End);
    let id = s.permanent("Village Messenger");
    s.to_turn(B, Upkeep).resolve();
    assert_eq!((s.permanent("Moonrise Intruder"), size(&s, "Moonrise Intruder")), (id, (2, 2)));
    let c = s.game.chars(id);
    assert!(c.with(Keyword::Menace) && !c.with(Keyword::Haste));
    assert!(c.colors.contains(Color::Red) && c.mana_cost.is_none());
    s.to(PrecombatMain);
    for _ in 0..2 {
        s.cast_at(B, "Pump", "Moonrise Intruder").resolve();
    }
    s.to_turn(A, Upkeep).resolve();
    assert_eq!(s.permanent("Village Messenger"), id);
}
#[test]
fn one_spell_each_is_not_two() {
    // [CR 603.4]
    let s =
        scene().battlefield(A, "Village Messenger (transformed)").hand(A, "Pump").hand(B, "Pump");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Pump", "Moonrise Intruder").resolve();
    s.pass().cast_at(B, "Pump", "Moonrise Intruder").resolve();
    s.to_turn(B, Upkeep);
    assert!(s.stack().is_empty());
}
// Effects go on applying. The example of the rule: +2/+2 on Village Ironsmith.
// [CR 701.27c, 701.27c#1, 701.28c, 712.15]
#[test]
fn effects_stay_when_it_transforms() {
    let s = scene().battlefield(A, "Village Ironsmith").hand(A, "Pump; Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Pump", "Village Ironsmith").resolve();
    s.cast_at(A, "Flip", "Village Ironsmith").resolve();
    assert_eq!(size(&s, "Ironfang"), (5, 3));
}
// Each time it turns over, its effects become the newest ones. [CR 613.7g]
#[test]
fn a_new_timestamp_when_it_transforms() {
    let s = scene().battlefield(A, "Memnite; Lamp; Shade").hand(A, "Flip");
    let mut s = s.start(A, PrecombatMain);
    let color = |s: &Play| s.game.chars(s.permanent("Memnite")).colors.iter().collect::<Vec<_>>();
    assert_eq!(color(&s), [Color::Black]);
    s.cast_at(A, "Flip", "Lamp").resolve();
    assert_eq!(color(&s), [Color::White]);
}
// Nothing happens to other cards, to one that would be a sorcery, or to one that may not.
// [CR 701.27d, 701.27e, 701.28d, 701.28e, 701.28g, 712.7]
#[test]
fn what_cannot_transform() {
    let mine = "Hill Giant; Scholar; Immerwolf; Village Messenger (transformed)";
    let s = scene().battlefield(A, mine).hand(A, "3 Flip").start(A, PrecombatMain);
    let mut s = s;
    for name in ["Hill Giant", "Scholar", "Moonrise Intruder"] {
        s.cast_at(A, "Flip", name).resolve();
        s.permanent(name);
    }
}
// "Whenever this creature enters or transforms into Huntmaster of the Fells".
// [CR 603.2e, 701.27f]
#[test]
fn transforms_into() {
    let s = scene().battlefield(A, "Huntmaster of the Fells").battlefield(B, "Hill Giant");
    let mut s = s.hand(A, "2 Flip").start(A, PrecombatMain);
    s.cast_at(A, "Flip", "Huntmaster of the Fells").resolve();
    s.target(&["B"]).target(&["Hill Giant"]);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!((s.life(B), s.damage("Hill Giant")), (18, 2));
    s.cast_at(A, "Flip", "Ravager of the Fells").resolve().resolve();
    assert_eq!(
        (s.life(A), s.names(A, Zone::Battlefield).contains(&"Wolf Token".into())),
        (22, true)
    );
}
// Of two activations only the first turns it over. [CR 701.27g, 701.28f]
#[test]
fn only_once_for_abilities_on_the_stack() {
    let mut s = scene().battlefield(A, "Conduit of Storms; 10 Mountain").start(A, PrecombatMain);
    s.activate("Conduit of Storms").pay().activate("Conduit of Storms").pay();
    s.resolve();
    s.permanent("Conduit of Emrakul");
    s.resolve();
    s.permanent("Conduit of Emrakul");
}
// The delayed ability was created before it was turned over. [CR 701.27g]
#[test]
fn only_once_for_delayed_abilities() {
    for flipped in [false, true] {
        let s = scene()
            .battlefield(A, "Archangel Avacyn; Runeclaw Bear; Hill Giant")
            .hand(A, "Kill; Flip");
        let mut s = s.start(A, PrecombatMain);
        s.cast_at(A, "Kill", "Runeclaw Bear").resolve().resolve();
        if flipped {
            s.cast_at(A, "Flip", "Archangel Avacyn").resolve().resolve();
            assert_eq!((s.life(B), s.names(A, Zone::Graveyard).len()), (17, 4));
        }
        s.to_turn(B, Upkeep).resolve();
        s.permanent("Avacyn, the Purifier");
    }
}
// "As this transforms" is applied while it does, on the face it will have. [CR 701.27i]
#[test]
fn as_it_transforms() {
    let mut s = scene().battlefield(A, "Chooser").hand(A, "Flip").start(A, PrecombatMain);
    s.cast_at(A, "Flip", "Chooser").resolve();
    assert_eq!(size(&s, "Grown"), (3, 3));
}
// It goes by the mana cost of the front face. A copy of the back face has none.
// [CR 202.3a, 202.3b, 202.3b#1, 202.3b#2, 712.6d]
#[test]
fn mana_value_of_the_back_face() {
    let s = scene()
        .battlefield(A, "Huntmaster of the Fells (transformed); Village Ironsmith (transformed)");
    let mut s = s.battlefield(A, "4 Island").hand(A, "Clone; 2 Small").start(A, PrecombatMain);
    s.begin_cast(A, "Small");
    assert_eq!(s.candidates(), ["Ironfang"]);
    s.target(&["Ironfang"]).resolve();
    s.cast(A, "Clone").pass().pass().select(&["Ravager of the Fells"]);
    s.begin_cast(A, "Small");
    let Kind::Select { from, .. } = &s.decision().kind else { panic!("no targets") };
    let original = s.game.battlefield()[0];
    assert!(from.len() == 1 && from[0] != Entity::Object(original));
}
// A copy of the back face isn't double-faced itself. [CR 701.27a, 701.27d#1, 701.28d, 707.8]
#[test]
fn clone_of_a_back_face() {
    let s =
        scene().battlefield(A, "Village Ironsmith (transformed); 4 Island").hand(A, "Clone; Flip");
    let mut s = s.start(A, PrecombatMain);
    let original = s.permanent("Ironfang");
    s.cast(A, "Clone").pass().pass().select(&["Ironfang"]);
    let copy = *s
        .game
        .battlefield()
        .iter()
        .find(|o| **o != original && &*s.game.chars(**o).name == "Ironfang")
        .unwrap();
    s.begin_cast(A, "Flip").answer(Answer::Select(vec![Entity::Object(copy)])).resolve();
    assert_eq!(&*s.game.chars(copy).name, "Ironfang");
    assert_eq!(s.game.object(copy).unwrap().side, 0);
}
// Turned over it is still a copy; when that ends, its back face shows.
// [CR 701.27a, 701.27d#2, 712.7]
#[test]
fn copy_of_a_human_transforms() {
    let s = scene()
        .battlefield(A, "Village Ironsmith; Forest; Island; 3 Forest")
        .battlefield(B, "Elite Vanguard");
    let mut s = s.hand(A, "Cytoshape; Moonmist").library(B, "2 Forest").start(A, PrecombatMain);
    let id = s.permanent("Village Ironsmith");
    s.begin_cast(A, "Cytoshape").target(&["Village Ironsmith"]).pay().pass().pass();
    s.select(&["Elite Vanguard"]);
    assert_eq!(&*s.game.chars(id).name, "Elite Vanguard");
    s.cast(A, "Moonmist").resolve();
    assert_eq!(&*s.game.chars(id).name, "Elite Vanguard");
    s.to_turn(B, Upkeep);
    assert_eq!(&*s.game.chars(id).name, "Ironfang");
}
// It comes back with the other face up; in the graveyard only the front face counts.
// [CR 712.6a, 712.11, 712.11a]
#[test]
fn returning_transformed() {
    let s =
        scene().battlefield(A, "Loyal Cathar").hand(A, "2 Kill; Return").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Kill", "Loyal Cathar").resolve().resolve();
    s.to(End).resolve();
    assert_eq!(size(&s, "Unhallowed Cathar"), (2, 1));
    s.cast_at(A, "Kill", "Unhallowed Cathar").resolve();
    assert!(s.names(A, Zone::Graveyard).contains(&"Loyal Cathar".to_string()));
    s.cast_at(A, "Return", "Loyal Cathar").resolve();
    s.permanent("Loyal Cathar");
}
// A sorcery can enter as the creature on its back, but not as itself, and a card without a back
// face stays where it is. [CR 712.11a, 712.11b]
#[test]
fn putting_a_face_onto_the_battlefield() {
    let s = scene().graveyard(A, "Startled Awake; Hill Giant; Scholar").battlefield(A, "5 Island");
    let mut s = s.hand(A, "Return; 2 Raise").start(A, PrecombatMain);
    s.cast_at(A, "Return", "Startled Awake").resolve();
    s.cast_at(A, "Raise", "Hill Giant").resolve();
    s.cast_at(A, "Raise", "Scholar").resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 6);
    s.activate("Startled Awake").pay().resolve();
    assert_eq!(size(&s, "Persistent Nightmare"), (1, 1));
}
// [CR 712.13]
#[test]
fn never_turned_face_down() {
    let mut s = scene().battlefield(A, "Village Messenger").hand(A, "Hide").start(A, PrecombatMain);
    s.cast_at(A, "Hide", "Village Messenger").resolve();
    assert_eq!(size(&s, "Village Messenger"), (1, 1));
    assert!(!s.game.object(s.permanent("Village Messenger")).unwrap().is_face_down());
}
// One that is face down can't transform, and is turned up with its front face. [CR 712.12, 712.12a]
#[test]
fn face_down_it_cannot_transform() {
    let s = scene().battlefield(A, "Village Messenger (manifested); Mountain").hand(A, "Flip");
    let mut s = s.start(A, PrecombatMain);
    let id = s.game.battlefield()[0];
    let hidden = |s: &Play| s.game.object(id).unwrap().is_face_down();
    s.begin_cast(A, "Flip").answer(Answer::Select(vec![id.into()])).resolve();
    assert!(hidden(&s));
    s.turn_up("Village Messenger").pay();
    assert!(!hidden(&s) && size(&s, "Village Messenger") == (1, 1));
}
// So does one that is double-faced itself, but a copy of another back face.
// [CR 202.3b, 202.3b#3, 712.6d]
#[test]
fn mana_value_of_a_back_face_that_is_a_copy() {
    let mine = "Village Ironsmith (transformed); Huntmaster of the Fells (transformed); 3 Forest; 2 Island";
    let mut s = scene().battlefield(A, mine).hand(A, "Cytoshape; Zero").start(A, PrecombatMain);
    let id = s.permanent("Ironfang");
    s.begin_cast(A, "Cytoshape").target(&["Ironfang"]).pay().pass().pass();
    s.select(&["Ravager of the Fells"]);
    assert_eq!(&*s.game.chars(id).name, "Ravager of the Fells");
    // The other one has mana value 4.
    s.begin_cast(A, "Zero").answer(Answer::Select(vec![id.into()])).resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Cytoshape", "Village Ironsmith", "Zero"]);
}
