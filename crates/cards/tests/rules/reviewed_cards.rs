//! Cases that the reviews of M7 asked for: special card layouts, and rules about names, loops, and
//! the ends of phases.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, Color, ColorSet, Designation, Sector, TimeOfDay},
};

const CARDS: &str = r#"[
  (name: "Nightfall", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [BecomeTime(Night)])]),
  (name: "Sunrise", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [BecomeTime(Day)])]),
  (name: "Double", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Mimic", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Nope", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))])]),
  (name: "Undo", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([]), does: [LoseAbilities])])]),
  (name: "Bury", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [
      Lasting(what: Target(0), does: [CardTypes(types: [Land])])])]),
  (name: "Drake", mana_cost: "{0}", types: [Creature], subtypes: ["Drake"], power: 2,
   toughness: 2, other: Omen(name: "Dive", mana_cost: "{0}", types: [Sorcery],
     subtypes: ["Omen"], abilities: [Spell(effects: [GainLife(who: You, amount: N(1))])])),
  (name: "Whelp", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1,
   other: Modal(name: "Whelp Fire", mana_cost: "{0}", types: [Sorcery], abilities: [
     Spell(effects: [GainLife(who: You, amount: N(5))])])),
  (name: "Reflection", types: [Enchantment], abilities: [
    Replace(would: Enter(what: [Named("Whelp")]), does: [CopyOf(of: All([Named("Bird Admirer")]))]),
    Replace(would: Enter(what: [Named("Kazandu Mammoth")]), does: [CopyOf(of: All([Named("Bird Admirer")]))])]),
  (name: "Tale", mana_cost: "{0}", types: [Enchantment], subtypes: ["Saga"], abilities: [
    Named(word: Chapter, n: N(1), ability: Spell(effects: [Reflexive(body: (effects: [
      GainLife(who: You, amount: Count(All([Type(Enchantment)])))]))]))]),
  (name: "Drum", types: [Artifact], abilities: [
    Triggered(when: Tapped(what: [This]), body: (effects: [
      Damage(to: Opponents, amount: N(1)), Untap(This), Tap(This)])),
    Activated(cost: [Tap], body: (effects: []))]),
  (name: "Cover", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Rules(rules: [Replace(
      would: Damage(to: [Opponent]), next: Damage(N(90)), does: [Prevent(None)])])])]),
  (name: "Wheel", types: [Artifact], abilities: [
    Triggered(when: Tapped(what: [This]), body: (effects: [
      RollDice(sides: 290, slot: "roll"),
      Table(of: Stored("roll"), rows: [
        (from: 290, to: 290, does: [GainLife(who: You, amount: N(7))]),
        (from: 1, to: 289, does: [Untap(This), Tap(This)])])])),
    Activated(cost: [Tap], body: (effects: []))]),
  (name: "Fame", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [Supertypes(add: [Legendary])])]),
  (name: "First Hero", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1),
  (name: "Second Hero", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1,
   same_as: "First Hero"),
  (name: "Slay First", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Named("First Hero")]))])]),
  (name: "Slay Second", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Named("Second Hero")]))])]),
  (name: "Peace", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [EndCombatPhase])]),
  (name: "Bloody Peace", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0)), EndCombatPhase])]),
  (name: "Weak Peace", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Lasting(what: All([Type(Creature)]), does: [Boost(power: N(0), toughness: N(-1))],
        until: Forever),
      EndCombatPhase])]),
  (name: "War Cry", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Lasting(what: All([Type(Creature)]), does: [Boost(power: N(5), toughness: N(5))],
        until: EndOfCombat)])]),
  (name: "Take", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Draw(who: You)]), Keyword(Fuse)],
   other: Split(name: "Give", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Discard(who: You)]), Keyword(Fuse)])),
  (name: "Manifest", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: Top(), to: Battlefield, face_down: (manifest: true))])]),
  (name: "Echo", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [
      CopyCard(what: Target(0), slot: "copy"), CastFree(what: Slot("copy"))])]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "20 Plains").library(B, "20 Plains")
}
fn has(s: &Play, name: &str) -> bool {
    s.names(A, Zone::Battlefield).iter().any(|n| n == name)
}
/// Dreamtail Heron merges with a creature, under it.
#[track_caller]
fn put_heron_under(s: &mut Play, onto: &str) {
    s.begin_cast(A, "Dreamtail Heron");
    if s.decision().reason == Reason::WhichCost {
        let way = s.options().into_iter().find(|c| matches!(c, Choice::AlternativeCost(_)));
        s.choose(way.unwrap());
    }
    s.target(&[onto]).pay().pass().pass().yes_no(A, Reason::MergeOver, false).resolve();
}

// ---- Layouts ----

// It is still prototyped. [CR 719.3b, 731.2a, 702.160a]
#[test]
fn mutating_under_a_prototype() {
    let s =
        scene().battlefield(A, "3 Mountain; 5 Island").hand(A, "Blitz Automaton; Dreamtail Heron");
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, "Blitz Automaton", 1).pay().resolve();
    let robot = s.permanent("Blitz Automaton");
    put_heron_under(&mut s, "Blitz Automaton");
    let c = s.game.chars(robot);
    assert_eq!((&*c.name, c.power, c.toughness), ("Blitz Automaton", Some(3), Some(2)));
    assert_eq!((c.colors, s.game.mana_value(robot)), (ColorSet::from_iter([Color::Red]), 3));
    assert!(c.has(Keyword::Flying) && c.has(Keyword::Haste));
}

// The double-faced component of a merged permanent turns at night and at day.
// [CR 702.145c, 702.145f, 731.2i]
#[test]
fn a_merged_werewolf() {
    let s = scene()
        .battlefield(A, "Bird Admirer; 5 Island")
        .hand(A, "2 Nightfall; Sunrise; Dreamtail Heron");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Nightfall");
    put_heron_under(&mut s, "Wing Shredder");
    s.cast_and_resolve(A, "Sunrise");
    assert_eq!(s.game.time_of_day(), Some(TimeOfDay::Day));
    assert!(has(&s, "Bird Admirer") && !has(&s, "Wing Shredder"));
    s.cast_and_resolve(A, "Nightfall");
    assert!(has(&s, "Wing Shredder") && !has(&s, "Bird Admirer"));
}

// The copy of an Omen spell is shuffled into the library too. It doesn't stay there.
// [CR 721.3c, 721.3d, 707.10a]
#[test]
fn the_copy_of_an_omen_shuffles() {
    let mut s = scene().hand(A, "Drake; Double").start(A, PrecombatMain);
    s.cast_side(A, "Drake", 1).cast_at(A, "Double", "Dive").resolve();
    let shuffles =
        |s: &Play| s.batches().flatten().filter(|e| matches!(e, Event::Shuffle { .. })).count();
    s.resolve();
    assert_eq!((s.life(A), shuffles(&s)), (21, 1));
    assert_eq!(s.names(A, Zone::Library).len(), 20);
    s.resolve();
    assert_eq!((s.life(A), shuffles(&s)), (22, 2));
    assert_eq!(s.names(A, Zone::Library).len(), 21);
    assert_eq!(s.names(A, Zone::Graveyard), ["Double"]);
}

// Also while something resolves that has them cast it, if they can pay for that and not for its
// front face. [CR 702.162a, 724.2]
#[test]
fn converted_by_word_of_command() {
    for (lands, there) in [("Island; Mountain; Plains; 2 Forest", true), ("5 Forest", false)] {
        let s = scene().battlefield(A, "2 Swamp").hand(A, "Word of Command");
        let s = s.battlefield(B, lands).hand(B, "Optimus Prime, Hero");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Word of Command").target(&["B"]).pay().pass().pass();
        s.expects(A, Reason::ChooseObjects).select(&["Optimus Prime, Hero"]);
        if there {
            s.expects(B, Reason::CastNow).select(&["Optimus Prime, Hero"]).pay().resolve();
        }
        let theirs = s.names(B, Zone::Battlefield);
        assert_eq!(theirs.contains(&"Optimus Prime, Autobot Leader".into()), there);
    }
}

// Modal double-faced cards are double-faced: at night they enter as a copy of something with
// daybound with the back face up, or not at all if that is a sorcery.
// [CR 702.145b, 701.27j, 712.11a]
#[test]
fn modal_cards_enter_transformed() {
    let s = scene().battlefield(A, "4 Island; 3 Forest; Bird Admirer; Reflection");
    let s = s.hand(A, "Whelp; Kazandu Mammoth; Nightfall; Clone");
    let mut s = s.start(A, PrecombatMain);
    // The copy isn't double-faced, so it stays what it is.
    s.cast(A, "Clone").pay().pass().pass().select(&["Bird Admirer"]);
    s.cast_and_resolve(A, "Nightfall").cast_and_resolve(A, "Whelp");
    assert!(s.names(A, Zone::Graveyard).contains(&"Whelp".into()));
    let turned =
        |s: &Play| s.batches().flatten().filter(|e| matches!(e, Event::Transform { .. })).count();
    let before = turned(&s);
    s.cast_and_resolve(A, "Kazandu Mammoth");
    assert!(!s.names(A, Zone::Hand).contains(&"Kazandu Mammoth".into()));
    assert_eq!(turned(&s), before);
}

// What a chapter makes trigger isn't a chapter ability, so the Saga is gone before that is put
// onto the stack. [CR 715.4, 603.12]
#[test]
fn a_saga_that_goes_on() {
    let mut s = scene().hand(A, "Tale").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Tale").resolve();
    assert_eq!((s.names(A, Zone::Graveyard), s.stack().len()), (vec!["Tale".to_string()], 1));
    s.resolve();
    assert_eq!(s.life(A), 20);
}

// Exiled from the stack wherever it would go. [CR 702.127a]
#[test]
fn aftermath_that_does_not_resolve() {
    for how in ["Nope", "Undo"] {
        let s = scene().battlefield(A, "5 Plains").graveyard(A, "Dusk").hand(A, how);
        let mut s = s.start(A, PrecombatMain);
        s.cast_side(A, "Dusk // Dawn", 2).pay().cast_at(A, how, "Dawn").resolve();
        assert_eq!(s.names(A, Zone::Exile), ["Dusk // Dawn"], "{how}");
    }
}

// A solved Case stays solved, but its copies aren't. [CR 720.3b]
#[test]
fn solved_for_good() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Case of the Crimson Pulse");
    let mut s = s.library(A, "Mimic; 9 Plains").library(B, "9 Plains").start(A, PrecombatMain);
    let solved = |s: &Play, name: &str| {
        s.game.chars(s.permanent(name)).designations.contains(Designation::Solved)
    };
    s.to(End).resolve();
    s.to_turn(A, Upkeep).resolve().to(PrecombatMain);
    // The condition isn't met any more.
    assert!(!s.names(A, Zone::Hand).is_empty());
    assert!(solved(&s, "Case of the Crimson Pulse"));
    s.cast_at(A, "Mimic", "Case of the Crimson Pulse").resolve();
    assert!(!solved(&s, "Case of the Crimson Pulse#2"));
}

// The power and toughness of a leveler outside the battlefield are those on top, and a station
// card has none there. [CR 711.6, 722.2c]
#[test]
fn sizes_in_other_zones() {
    let s = scene().hand(A, "Student of Warfare; Debris Field Crusher").start(A, PrecombatMain);
    let size = |name| {
        let c = s.game.chars(s.find(Zone::Hand, A, name));
        (c.power, c.toughness)
    };
    assert_eq!(size("Student of Warfare"), (Some(1), Some(1)));
    assert_eq!(size("Debris Field Crusher"), (None, None));
}

// It keeps its level while it isn't a Class. [CR 717.2b]
#[test]
fn a_class_that_is_a_land_for_a_turn() {
    let s = scene().battlefield(A, "Wizard Class; 3 Island").hand(A, "Bury");
    let mut s = s.start(A, PrecombatMain);
    let class = s.permanent("Wizard Class");
    s.activate("Wizard Class").pay().resolve().resolve();
    s.cast_at(A, "Bury", "Wizard Class").resolve();
    assert!(!s.game.chars(class).is(CardType::Enchantment));
    assert_eq!(s.game.object(class).unwrap().level, 2);
    s.to_turn(B, Upkeep);
    assert!(s.game.chars(class).is(CardType::Enchantment));
    assert_eq!(s.game.object(class).unwrap().level, 2);
}

// ---- Loops ----

// It ends by itself when the shield is used up. [CR 104.4b, 733.4]
#[test]
fn a_loop_that_uses_something_up() {
    let mut s = scene().battlefield(A, "Drum").hand(A, "Cover").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Cover").activate("Drum");
    while s.result().is_none() {
        s.pass();
    }
    assert_eq!((s.result(), s.life(B)), (Some(&GameResult::Win(A)), 0));
}

// A roll can end it, so it isn't a draw, however long that takes. [CR 104.4b, 733.4]
#[test]
fn a_loop_that_chance_ends() {
    let mut s = scene().battlefield(A, "Wheel").start(A, PrecombatMain);
    s.activate("Wheel");
    while s.life(A) == 20 && s.result().is_none() {
        s.pass();
    }
    let is_roll = |e: &&Event| matches!(e, Event::Die { .. });
    let rolls = s.batches().flatten().filter(is_roll).count();
    assert!(rolls > 60, "{rolls} {:?}", s.result());
    assert_eq!((s.result(), s.life(A)), (None, 27));
}

// ---- Names ----

// Creatures without a name have no name in common. [CR 704.5j, 201.2a]
#[test]
fn legends_without_names() {
    let s = scene().battlefield(A, "Fame; Memnite (face down); Hill Giant (face down)");
    let mut s = s.start(A, PrecombatMain);
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 3);
}

// Whichever of the two names is written. [CR 201.3a]
#[test]
fn named_like_either_hero() {
    for spell in ["Slay First", "Slay Second"] {
        let s = scene().battlefield(B, "First Hero; Second Hero; Memnite").hand(A, spell);
        let mut s = s.start(A, PrecombatMain);
        s.cast_and_resolve(A, spell);
        assert_eq!(s.names(B, Zone::Battlefield), ["Memnite"], "{spell}");
    }
}

// ---- Permanents ----

// Loyalty is a characteristic of planeswalkers only. [CR 306.5]
#[test]
fn no_loyalty_without_a_planeswalker() {
    let s = scene().battlefield(A, "Space Beleren (3 loyalty)").hand(A, "Bury");
    let mut s = s.start(A, PrecombatMain);
    let it = s.permanent("Space Beleren");
    assert_eq!(s.game.chars(it).loyalty, Some(3));
    s.cast_at(A, "Bury", "Space Beleren").resolve();
    assert_eq!(s.game.chars(it).loyalty, None);
}

// In the cleanup step the creatures have to be divided among sectors again, so players get
// priority in it. [CR 514.3a, 704.3, 704.5u]
#[test]
fn sectors_in_the_cleanup_step() {
    let s = scene().battlefield(A, "Space Beleren (3 loyalty); Memnite").hand(A, "Hush");
    let mut s = s.start(A, PrecombatMain);
    s.expects(A, Reason::AssignSector).choose(Choice::Sector(Sector::Alpha));
    s.cast_and_resolve(A, "Hush");
    s.to(End).pass().pass();
    s.expects(A, Reason::AssignSector).choose(Choice::Sector(Sector::Beta));
    s.expects(A, Reason::Priority);
    assert_eq!((s.game.turn().active, s.game.turn().step), (A, Cleanup));
}

// ---- Ending the combat phase, and night ----

// What has triggered and not been put onto the stack is gone. [CR 725.2a]
#[test]
fn triggers_while_combat_ends() {
    let s = scene().battlefield(A, "Craw Wurm; Memnite; Mourner").hand(A, "Bloody Peace");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Craw Wurm"]).cast_at(A, "Bloody Peace", "Memnite").resolve();
    assert_eq!((s.game.turn().step, s.stack().len()), (PostcombatMain, 0));
    assert_eq!((s.life(A), has(&s, "Memnite")), (20, false));
}

// State-based actions are checked while it ends, without anything being put onto the stack before
// the next phase. [CR 725.2c]
#[test]
fn dying_while_combat_ends() {
    let s = scene().battlefield(A, "Craw Wurm; Memnite; Mourner").hand(A, "Weak Peace");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Craw Wurm"]).cast(A, "Weak Peace").pass().pass();
    assert!(!has(&s, "Memnite"));
    let step_of_death = s.batches().flatten().filter_map(|e| match e {
        Event::Move(m) if m.to == Zone::Graveyard => Some(m.cause),
        _ => None,
    });
    assert!(step_of_death.count() >= 1);
    assert_eq!((s.game.turn().step, s.stack().len()), (PostcombatMain, 1));
}

// Attacked planeswalkers and blockers leave combat as well, and what lasts until end of combat is
// over. [CR 725.2d]
#[test]
fn everything_leaves_combat() {
    let s = scene().battlefield(A, "Craw Wurm; Hill Giant").hand(A, "War Cry; Peace");
    let s = s.battlefield(B, "Space Beleren (3 loyalty); Memnite");
    let mut s = s.start(A, PrecombatMain);
    while s.decision().reason == Reason::AssignSector {
        s.choose(Choice::Sector(Sector::Alpha));
    }
    s.to(BeginCombat);
    s.attack_at(&[("Craw Wurm", "Space Beleren"), ("Hill Giant", "B")]).to(DeclareBlockers);
    s.block(&[("Memnite", "Hill Giant")]);
    s.cast_and_resolve(A, "War Cry");
    let power = |s: &Play| s.game.chars(s.permanent("Craw Wurm")).power;
    assert_eq!(power(&s), Some(11));
    s.cast(A, "Peace").pass().pass();
    assert_eq!((s.game.turn().step, power(&s)), (PostcombatMain, Some(6)));
    let turn = s.game.turn();
    assert!(turn.attackers.is_empty());
    assert_eq!(s.game.chars(s.permanent("Space Beleren")).loyalty, Some(3));
}

// One spell isn't enough to end the night, and two are. [CR 732.2b]
#[test]
fn spells_cast_at_night() {
    for (spells, then) in [(0, TimeOfDay::Night), (1, TimeOfDay::Day)] {
        // Nightfall is the first one.
        let s = scene().battlefield(A, "Bird Admirer").hand(A, "Nightfall; Memnite");
        let mut s = s.start(A, PrecombatMain);
        s.cast_and_resolve(A, "Nightfall");
        if spells == 1 {
            s.cast_and_resolve(A, "Memnite");
        }
        s.to_turn(B, Upkeep);
        assert_eq!(s.game.time_of_day(), Some(then), "{spells}");
    }
}

// The ability of rad counters has no source, and the player whose turn it is controls it.
// [CR 729.1]
#[test]
fn who_controls_the_rad_ability() {
    let s = scene().counters(A, 2, "rad").start(A, Upkeep);
    let mut s = s;
    s.to(PrecombatMain);
    let ability = s.game.object(*s.game.stack().last().unwrap()).unwrap();
    assert_eq!(ability.controller, Some(A));
    let ObjKind::Ability(a) = &ability.kind else { panic!("it is an ability") };
    assert!(s.game.object(a.source).is_none_or(|o| o.zone != Zone::Battlefield));
}

// First the left half is followed, and then the right half. [CR 702.102d, 608.2c]
#[test]
fn fused_from_left_to_right() {
    let s = Scenario::new().define(CARDS).library(A, "Island; Forest").hand(A, "Take");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Take // Give");
    // What is drawn is discarded.
    assert_eq!(s.names(A, Zone::Hand), [""; 0]);
    assert!(s.names(A, Zone::Graveyard).contains(&"Island".into()));
}

// It enters the battlefield face down like any other card, and hidden. [CR 713.7]
#[test]
fn a_meld_card_enters_face_down() {
    let s = Scenario::new().define(CARDS).library(A, "Graf Rats; Forest").hand(A, "Manifest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Manifest");
    let it = s.game.battlefield()[0];
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power, c.toughness), ("", Some(2), Some(2)));
    let seen = s.game.observe(B);
    assert!(!format!("{:?}", seen.battlefield).contains("Graf Rats"));
}

// A copy of a modal double-faced card can be cast as either face. [CR 712.8b, 707.12]
#[test]
fn a_copied_card_with_two_faces() {
    let s = scene().graveyard(A, "Whelp").hand(A, "Echo").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Echo", "Whelp").pass().pass();
    while s.decision().reason == Reason::CastNow {
        s.select(&["Whelp"]);
    }
    s.expects(A, Reason::CastAs);
    let ways = s.options();
    assert_eq!(ways.len(), 2);
    let back = ways.into_iter().find(|c| matches!(c, Choice::CastAs { form: Form::Side(1), .. }));
    s.choose(back.unwrap()).resolve();
    assert_eq!(s.life(A), 25);
}
