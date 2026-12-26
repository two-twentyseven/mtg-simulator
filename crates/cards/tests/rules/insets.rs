//! Cards with several things printed on them that they can be cast as: split cards, adventurer,
//! omen, and prototype cards, and modal double-faced ones. CR 709, 712, 716, 719, 721.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::{CardType, Color, Entity};

const CARDS: &str = r#"[
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Double", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Mimic", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Free", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [CastFree(what: All([In(Hand), OwnedBy(You)]))])]),
  (name: "Return", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Battlefield)])]),
  (name: "Seven", mana_cost: "{7}", types: [Sorcery], abilities: [Keyword(Cascade)]),
  (name: "Drake", mana_cost: "{3}{U}", types: [Creature], subtypes: ["Drake"], power: 2,
   toughness: 2, other: Omen(name: "Dive", mana_cost: "{U}", types: [Sorcery],
     subtypes: ["Omen"], abilities: [Spell(effects: [Draw(who: You)])])),
  (name: "Robot", mana_cost: "{5}", types: [Artifact, Creature], power: 4, toughness: 4,
   abilities: [Named(word: MoreThanMeetsTheEye, cost: [Mana("{1}")]), Triggered(
     when: Step(step: Upkeep, whose: You), body: (effects: [Transform(This)]))],
   other: Back(name: "Truck", types: [Artifact, Creature], power: 2, toughness: 5)),
  (name: "Flip", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Transform(All([Type(Creature)]))])]),
  (name: "Watcher", types: [Enchantment], abilities: [
    Triggered(when: TurnedFaceUp(what: []), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Scepter", types: [Artifact], abilities: [
    Activated(cost: [], body: (effects: [
      CopyCard(what: All([In(Exile)]), slot: "copy"), CastFree(what: Slot("copy"))]))]),
  (name: "Reader", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), HasOmen])], effects: [Destroy(Target(0))])]),
  (name: "Finder", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), HasAdventure])], effects: [Destroy(Target(0))])]),
  (name: "Seeker", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature), Transformed])], effects: [Destroy(Target(0))])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
fn all_named(s: &Play, name: &str) -> Vec<ObjId> {
    let is = |o: &&ObjId| &*s.game.chars(**o).name == name;
    s.game.battlefield().iter().filter(is).copied().collect()
}

// ---- Split cards ----

// It is one card with everything of both halves, but only a half can be cast, and only that half
// counts then. [CR 202.3d, 709.2, 709.3, 709.3a, 709.3b, 709.4, 709.4b, 709.4c]
#[test]
fn halves_of_a_split_card() {
    let s = scene().battlefield(A, "2 Island; Hill Giant").hand(A, "Fire").library(A, "Forest");
    let mut s = s.start(A, PrecombatMain);
    let card = s.find(Zone::Hand, A, "Fire // Ice");
    let c = s.game.chars(card);
    assert_eq!(c.mana_cost.as_ref().unwrap().to_string(), "{1}{R}{1}{U}");
    assert!(c.colors.contains(Color::Red) && c.colors.contains(Color::Blue));
    assert_eq!(s.game.mana_value(card), 4);
    // Fire can't be paid for, and nothing lets them cast both.
    assert!(!s.offers("Fire // Ice") && !s.offers_as("Fire // Ice", Form::Side(1)));
    s.cast_side(A, "Fire // Ice", 2);
    let spell = *s.game.stack().last().unwrap();
    let c = s.game.chars(spell);
    assert_eq!((&*c.name, s.game.mana_value(spell)), ("Ice", 2));
    assert!(!c.colors.contains(Color::Red));
    s.target(&["Hill Giant"]).pay().resolve();
    assert!(s.game.object(s.permanent("Hill Giant")).unwrap().tapped);
    assert_eq!(s.names(A, Zone::Graveyard), ["Fire // Ice"]);
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
}
// Both halves at once from the hand, the left one first, for both costs. Not from elsewhere.
// [CR 202.3d, 702.102a, 702.102b, 702.102c, 702.102d, 709.4d]
#[test]
fn fuse() {
    let s = scene().battlefield(A, "2 Mountain; Plains").battlefield(B, "Memnite; Glorious Anthem");
    let mut s = s.hand(A, "Wear").start(A, PrecombatMain);
    assert!(
        s.offers_as("Wear // Tear", Form::Side(1)) && s.offers_as("Wear // Tear", Form::Side(2))
    );
    s.begin_cast(A, "Wear // Tear").target(&["Memnite"]).target(&["Glorious Anthem"]).pay();
    assert_eq!(s.game.mana_value(*s.game.stack().last().unwrap()), 3);
    s.resolve();
    assert_eq!(s.names(B, Zone::Graveyard).len(), 2);
    assert!(
        s.game.battlefield().iter().filter(|o| s.game.object(**o).unwrap().tapped).count() == 3
    );
}
// [CR 702.102a, 702.102c]
#[test]
fn too_little_mana_to_fuse() {
    let s = scene().battlefield(A, "Mountain; Plains").battlefield(B, "Memnite; Glorious Anthem");
    let s = s.hand(A, "Wear").start(A, PrecombatMain);
    assert!(!s.offers("Wear // Tear") && s.offers_as("Wear // Tear", Form::Side(1)));
}
// Only from a graveyard, and exiled afterwards. [CR 702.127a]
#[test]
fn aftermath() {
    let s = scene().battlefield(A, "9 Plains; Hill Giant; Memnite").hand(A, "Dusk; Zap");
    let mut s = s.start(A, PrecombatMain);
    assert!(!s.offers_as("Dusk // Dawn", Form::Side(2)));
    s.cast_side(A, "Dusk // Dawn", 1).pay().resolve();
    s.permanent("Memnite");
    s.cast_at(A, "Zap", "Memnite").resolve();
    assert!(!s.offers_as("Dusk // Dawn", Form::Side(1)));
    s.cast_side(A, "Dusk // Dawn", 2).pay().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    assert_eq!(s.names(A, Zone::Exile), ["Dusk // Dawn"]);
}

// ---- Adventures and Omens ----

// Exiled as it resolves, and then castable, but not as an Adventure again.
// [CR 716.3, 716.3a, 716.3b, 716.3d, 716.4]
#[test]
fn an_adventure() {
    let s = scene().battlefield(A, "5 Mountain").battlefield(B, "Runeclaw Bear");
    let mut s = s.hand(A, "Bonecrusher Giant").start(A, PrecombatMain);
    s.cast_side(A, "Bonecrusher Giant", 1);
    let spell = *s.game.stack().last().unwrap();
    assert_eq!((&*s.game.chars(spell).name, s.game.mana_value(spell)), ("Stomp", 2));
    s.target(&["Runeclaw Bear"]).pay().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Runeclaw Bear"]);
    assert_eq!(s.names(A, Zone::Exile), ["Bonecrusher Giant"]);
    assert!(!s.offers_as("Bonecrusher Giant", Form::Side(1)));
    s.cast_and_resolve(A, "Bonecrusher Giant");
    s.permanent("Bonecrusher Giant");
}
// One that doesn't resolve goes to the graveyard like any other spell. [CR 716.3d, 608.2b]
#[test]
fn an_adventure_without_a_target() {
    let s = scene().battlefield(A, "2 Mountain").battlefield(B, "Runeclaw Bear");
    let mut s = s.hand(A, "Bonecrusher Giant; Zap").start(A, PrecombatMain);
    s.cast_side(A, "Bonecrusher Giant", 1).target(&["Runeclaw Bear"]).pay();
    s.cast_at(A, "Zap", "Runeclaw Bear").resolve().resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Zap", "Bonecrusher Giant"]);
}
// A copy of the spell is an Adventure too, but no card. [CR 716.3c]
#[test]
fn a_copied_adventure() {
    let s = scene().battlefield(A, "2 Mountain").hand(A, "Bonecrusher Giant; Double");
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, "Bonecrusher Giant", 1).target(&["B"]).pay();
    s.cast_at(A, "Double", "Stomp").resolve();
    assert_eq!(s.stack().len(), 2);
    s.resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Exile).len()), (18, 0));
    s.resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Exile).len()), (16, 1));
}
// It is one card, whatever is printed on it. [CR 716.2c]
#[test]
fn one_card() {
    let s = scene().hand(A, "Bonecrusher Giant; Fire").start(A, PrecombatMain);
    assert_eq!(s.names(A, Zone::Hand), ["Bonecrusher Giant", "Fire // Ice"]);
}
// The permanent has an Adventure without using it, and so does a copy.
// [CR 716.2, 716.2a, 716.2b]
#[test]
fn has_an_adventure() {
    let s = scene().battlefield(A, "Bonecrusher Giant; Hill Giant").hand(A, "Mimic; Finder");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Mimic", "Bonecrusher Giant").resolve().resolve();
    s.begin_cast(A, "Finder");
    assert_eq!(s.candidates(), ["Bonecrusher Giant", "Bonecrusher Giant"]);
}
// It is one card, shuffled into the library as it resolves.
// [CR 721.2, 721.2c, 721.3, 721.3a, 721.3b, 721.3d, 721.4]
#[test]
fn an_omen() {
    let s = scene().battlefield(A, "Island").hand(A, "Drake").library(A, "Forest");
    let mut s = s.start(A, PrecombatMain);
    assert!(!s.offers("Drake"));
    s.cast_side(A, "Drake", 1).pay().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
    assert_eq!(s.names(A, Zone::Library), ["Drake"]);
}

// A copy of one is an Omen too, and a token that is a copy of the Drake has one.
// [CR 721.2a, 721.2b, 721.3c]
#[test]
fn copies_of_an_omen() {
    let s =
        scene().battlefield(A, "Island; Drake; Hill Giant").hand(A, "Drake; Double; Mimic; Reader");
    let mut s = s.library(A, "3 Forest").start(A, PrecombatMain);
    s.cast_side(A, "Drake", 1).pay();
    s.cast_at(A, "Double", "Dive").resolve();
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!(s.names(A, Zone::Library).iter().filter(|n| *n == "Drake").count(), 1);
    s.cast_at(A, "Mimic", "Drake").resolve();
    s.begin_cast(A, "Reader");
    assert_eq!(s.candidates(), ["Drake", "Drake"]);
}

// ---- Prototype ----

// Its own cost, size, and color, on the stack and the battlefield. Everything else stays.
// [CR 702.160a, 719.2, 719.3, 719.3a, 719.3b, 719.4, 719.5]
#[test]
fn a_prototype() {
    let s = scene().battlefield(A, "3 Mountain").hand(A, "Blitz Automaton; Zap; Return");
    let mut s = s.start(A, PrecombatMain);
    assert!(!s.offers("Blitz Automaton"));
    s.cast_side(A, "Blitz Automaton", 1).pay().resolve();
    let robot = s.permanent("Blitz Automaton");
    let c = s.game.chars(robot);
    assert_eq!((c.power, c.toughness, s.game.mana_value(robot)), (Some(3), Some(2), 3));
    assert!(c.colors.contains(Color::Red) && c.is(CardType::Artifact));
    s.cast_at(A, "Zap", "Blitz Automaton").resolve();
    let card = s.find(Zone::Graveyard, A, "Blitz Automaton");
    assert_eq!((s.game.chars(card).power, s.game.mana_value(card)), (Some(6), 7));
    s.cast_at(A, "Return", "Blitz Automaton").resolve();
    assert_eq!(s.game.chars(s.permanent("Blitz Automaton")).power, Some(6));
}
// Copies of the spell and of the permanent are prototyped too. [CR 719.2a, 719.3c, 719.3d]
#[test]
fn copies_of_a_prototype() {
    let s = scene().battlefield(A, "3 Mountain").hand(A, "Blitz Automaton; Double; Mimic");
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, "Blitz Automaton", 1).pay();
    s.cast_at(A, "Double", "Blitz Automaton").resolve().resolve().resolve();
    s.begin_cast(A, "Mimic").target(&["Blitz Automaton"]).resolve();
    let all = all_named(&s, "Blitz Automaton");
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|o| s.game.chars(*o).power == Some(3) && s.game.mana_value(*o) == 3));
}

// ---- Modal double-faced cards ----

// Either face can be played, and the land is what it stays. [CR 712.6e, 712.8b, 712.9, 712.11]
#[test]
fn a_modal_card() {
    let s = scene().battlefield(A, "3 Forest").hand(A, "2 Kazandu Mammoth");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Kazandu Mammoth");
    s.play_back(A, "Kazandu Mammoth");
    let land = s.permanent("Kazandu Valley");
    let o = s.game.object(land).unwrap();
    assert!(o.tapped && s.game.chars(land).is(CardType::Land));
    s.resolve();
    assert_eq!(s.game.chars(s.permanent("Kazandu Mammoth")).power, Some(5));
}
// It can't be played as a second land. [CR 305.2, 712.9]
#[test]
fn a_modal_land_is_a_land_play() {
    let s = scene().hand(A, "Kazandu Mammoth; Forest").start(A, PrecombatMain);
    let mut s = s;
    let backs = |s: &Play| s.options().iter().any(|c| matches!(c, Choice::PlayBack(_)));
    assert!(backs(&s));
    s.play_land(A, "Forest");
    assert!(!backs(&s));
}

// ---- Cast transformed ----

// From the graveyard, for the cost of disturb, going by the back face. Its mana value is that of
// the front. [CR 702.146a, 702.146b, 712.6b, 712.8a, 712.8c, 712.8d, 712.10, 701.27h]
#[test]
fn disturb() {
    let s = scene().battlefield(A, "2 Island; Hill Giant").graveyard(A, "Baithook Angler");
    let mut s = s.hand(A, "Seeker; Zap").start(A, PrecombatMain);
    assert!(!s.offers("Baithook Angler"));
    s.cast_side(A, "Baithook Angler", 1).pay();
    let spell = *s.game.stack().last().unwrap();
    assert_eq!((&*s.game.chars(spell).name, s.game.mana_value(spell)), ("Hook-Haunt Drifter", 2));
    s.resolve();
    s.permanent("Hook-Haunt Drifter");
    s.begin_cast(A, "Seeker");
    assert_eq!(s.candidates(), ["Hook-Haunt Drifter"]);
    s.target(&["Hook-Haunt Drifter"]).resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Baithook Angler"]);
}
// Not from the hand. [CR 702.146a]
#[test]
fn disturb_is_for_the_graveyard() {
    let s = scene().battlefield(A, "2 Island").hand(A, "Baithook Angler").start(A, PrecombatMain);
    assert!(s.offers("Baithook Angler") && !s.offers_as("Baithook Angler", Form::Side(1)));
}
// Only for that cost, and it can convert afterwards. [CR 702.162a, 701.28a, 712.8a, 712.8d]
#[test]
fn more_than_meets_the_eye() {
    let mut s = scene().battlefield(A, "Forest").hand(A, "Robot").start(A, PrecombatMain);
    assert!(!s.offers("Robot"));
    s.cast_side(A, "Robot", 1).pay().resolve();
    s.permanent("Truck");
}

// ---- While something resolves ----

// They choose what to cast it as. [CR 608.2g, 709.3, 712.8b, 716.3]
#[test]
fn cast_free_as_an_adventure() {
    let s = scene().hand(A, "Free; Bonecrusher Giant").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Free").pass().pass().select(&["Bonecrusher Giant"]);
    s.expects(A, Reason::CastAs);
    let card = s.find(Zone::Hand, A, "Bonecrusher Giant");
    s.choose(Choice::CastAs { card, form: Form::Side(1) }).target(&["B"]).resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Exile).len()), (18, 1));
}
// A split card in the library has the combined mana value, so cascade can pass it by, and each
// spell it could be is judged by itself. [CR 702.85a, 709.4b]
#[test]
fn cascade_into_a_split_card() {
    let s = scene().battlefield(A, "7 Mountain").hand(A, "Seven").library(A, "2 Forest; Fire");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Seven").pass().pass().select(&["Fire // Ice"]);
    s.expects(A, Reason::CastAs);
    assert_eq!(s.options().len(), 2);
}

// Copies made as copies of a double-faced permanent or spell have both faces.
// [CR 707.8a, 707.10g, 701.27a]
#[test]
fn tokens_with_two_faces() {
    let s = scene().battlefield(A, "Robot (transformed)").hand(A, "Mimic; Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Mimic", "Truck").resolve();
    let trucks = all_named(&s, "Truck");
    assert_eq!(trucks.len(), 2);
    // By the mana cost of its front face, as it isn't just a copy of the back face.
    assert!(trucks.iter().all(|o| s.game.mana_value(*o) == 5));
    s.cast(A, "Flip").resolve();
    let robots = all_named(&s, "Robot");
    assert_eq!(robots.len(), 2);
    assert!(robots.iter().all(|o| s.game.mana_value(*o) == 5));
}
// [CR 707.10g, 712.10]
#[test]
fn copy_of_a_spell_with_two_faces() {
    let s = scene().battlefield(A, "Forest").hand(A, "Robot; Double; Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, "Robot", 1).pay();
    s.cast_at(A, "Double", "Truck").resolve().resolve().resolve();
    assert_eq!(all_named(&s, "Truck").len(), 2);
    s.cast(A, "Flip").resolve();
    assert_eq!(all_named(&s, "Robot").len(), 2);
}
// A copy of a split card has the same halves, of which one is cast. [CR 709.3c, 707.12]
#[test]
fn casting_a_copy_of_a_split_card() {
    let s = scene().battlefield(A, "Scepter").battlefield(B, "Hill Giant").exile(A, "Fire");
    let mut s = s.library(A, "Forest").start(A, PrecombatMain);
    s.activate("Scepter").pass().pass();
    let copies = match &s.decision().kind {
        Kind::Select { from, .. } => from.clone(),
        k => panic!("{k:?}"),
    };
    s.answer(Answer::Select(copies)).expects(A, Reason::CastAs);
    let ways = s.options();
    assert_eq!(ways.len(), 2);
    s.choose(ways[1]).target(&["Hill Giant"]).resolve();
    assert!(s.game.object(s.permanent("Hill Giant")).unwrap().tapped);
    assert_eq!(s.names(A, Zone::Exile), ["Fire // Ice"]);
}
// [CR 707.8a#1, 701.27a]
#[test]
fn a_token_that_transforms() {
    let s = scene().battlefield(A, "Village Ironsmith").hand(A, "Mimic; Flip; Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Mimic", "Village Ironsmith").resolve();
    assert_eq!(all_named(&s, "Village Ironsmith").len(), 2);
    s.cast(A, "Flip").resolve();
    assert_eq!(all_named(&s, "Ironfang").len(), 2);
    s.cast(A, "Flip").resolve();
    assert_eq!(all_named(&s, "Village Ironsmith").len(), 2);
}
// The token is a Clone that enters as a copy: only the original turns over.
// [CR 707.8a, 707.8a#2, 707.8]
#[test]
fn a_token_of_a_clone() {
    let s = scene().battlefield(A, "Village Ironsmith; 4 Island").hand(A, "Clone; Mimic; Flip");
    let mut s = s.start(A, PrecombatMain);
    let original = s.permanent("Village Ironsmith");
    s.cast(A, "Clone").pass().pass().select(&["Village Ironsmith"]);
    let copy = *all_named(&s, "Village Ironsmith").iter().find(|o| **o != original).unwrap();
    s.begin_cast(A, "Mimic").answer(Answer::Select(vec![Entity::Object(copy)])).resolve();
    assert_eq!(all_named(&s, "Village Ironsmith").len(), 3);
    s.cast(A, "Flip").resolve();
    assert_eq!(all_named(&s, "Ironfang"), [original]);
}
// Transforming isn't turning face up. [CR 701.27b, 701.28b]
#[test]
fn transforming_is_not_turning_face_up() {
    let s = scene().battlefield(A, "Village Ironsmith (transformed); Watcher").hand(A, "Flip");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Flip").resolve();
    s.permanent("Village Ironsmith");
    assert!(s.stack().is_empty());
}
