//! Mutate, and permanents that merge. CR 702.140, 731.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::card::Keyword;

const CARDS: &str = r#"[
  (name: "Steal", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Zap Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Cover", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [TurnFaceDown(Target(0))])]),
  (name: "Uncover", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [TurnFaceUp(Target(0))])]),
  (name: "Turn", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Transform(Target(0))])]),
  (name: "Twin", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Create(token: CopyOf(of: Target(0)))])]),
  (name: "Echo", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Become Memnite", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)]), (what: [Named("Memnite")])], effects: [
      BecomeCopy(what: Target(0), of: Target(1))])]),
  (name: "Weigh", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      GainLife(who: You, amount: ManaValue(Target(0)))])]),
  (name: "Grow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Boost(power: N(2), toughness: N(2))])])]),
  (name: "Greeter", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], to: Battlefield),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Tokens Begone", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Token]))])]),
  (name: "Pup", mana_cost: "{1}{R}", types: [Creature], subtypes: ["Wolf"], power: 1,
   toughness: 1, abilities: [Keyword(Haste)], other: Back(
     name: "Big Wolf", color_indicator: [Red], types: [Creature], subtypes: ["Wolf"], power: 5,
     toughness: 5, abilities: [Keyword(Menace)])),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
/// Cast it for its mutate cost, up to the choice of over or under.
#[track_caller]
fn mutate<'a>(s: &'a mut Play, card: &str, onto: &str) -> &'a mut Play {
    s.begin_cast(A, card);
    // Not asked if there isn't enough mana for the mana cost.
    if s.decision().reason == Reason::WhichCost {
        let way = s.options().into_iter().find(|c| matches!(c, Choice::AlternativeCost(_)));
        s.choose(way.unwrap());
    }
    s.target(&[onto]).pay()
}
#[track_caller]
fn merge(s: &mut Play, over: bool) {
    s.pass().pass().yes_no(A, Reason::MergeOver, over);
}
/// Resolve everything, with triggered abilities in any order.
#[track_caller]
fn settle(s: &mut Play) {
    loop {
        if s.decision().reason == Reason::TriggerOrder {
            s.answer(Answer::Choose(0));
        } else if s.stack().is_empty() {
            return;
        } else {
            s.pass().pass();
        }
    }
}
fn view(s: &Play, name: &str) -> (Option<i32>, Option<i32>, Vec<String>) {
    let seen = s.game.observe(A);
    let it = seen.battlefield.iter().find(|o| &*o.chars.name == name);
    let it = it.unwrap_or_else(|| panic!("no {name}"));
    let parts = it.parts.iter().map(|n| n.to_string()).collect();
    (it.chars.power, it.chars.toughness, parts)
}
fn has(s: &Play, name: &str, word: Keyword) -> bool {
    s.game.chars(s.permanent(name)).with(word)
}

// What is on top, plus all abilities. It is the same permanent as before.
// [CR 702.140a, 702.140c, 702.140d, 702.140e, 731.1, 731.2, 731.2a, 731.2b, 731.2c, 608.3d]
#[test]
fn over_and_under() {
    for over in [true, false] {
        let s = scene().hand(A, "Dreamtail Heron; Grow; Weigh").library(A, "3 Forest");
        let s = s.battlefield(A, "Craw Wurm; 4 Island; Greeter; Cubwarden (tapped)");
        let mut s = s.start(A, PrecombatMain);
        let before = s.permanent("Cubwarden");
        s.cast_at(A, "Grow", "Cubwarden").resolve();
        mutate(&mut s, "Dreamtail Heron", "Cubwarden");
        merge(&mut s, over);
        let (top, size, mv) =
            if over { ("Dreamtail Heron", (5, 6), 5) } else { ("Cubwarden", (5, 7), 4) };
        assert_eq!(s.permanent(top), before);
        assert!(s.game.object(before).unwrap().tapped);
        let (power, toughness, parts) = view(&s, top);
        assert_eq!((power.unwrap(), toughness.unwrap()), size);
        assert_eq!(parts, ["Cubwarden", "Dreamtail Heron"]);
        assert!(has(&s, top, Keyword::Flying) && has(&s, top, Keyword::Lifelink));
        // Both "whenever this creature mutates" abilities trigger.
        s.expects(A, Reason::TriggerOrder);
        assert_eq!(s.options().len(), 2);
        settle(&mut s);
        // The Cats entered, but nothing else.
        assert_eq!(s.life(A), 22);
        assert_eq!(s.names(A, Zone::Hand), ["Weigh", "Forest"]);
        s.cast_at(A, "Weigh", top).resolve();
        assert_eq!(s.life(A), 22 + mv);
        s.game.check_invariants().unwrap();
    }
}

// Not a Human, and only a creature with the same owner. [CR 702.140a, 115.1e]
#[test]
fn what_can_be_mutated() {
    let s =
        scene().hand(A, "Dreamtail Heron; Steal").battlefield(A, "Graf Rats; Midnight Scavengers");
    let s = s.battlefield(A, "4 Island").battlefield(B, "Memnite; Hill Giant");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Steal", "Memnite").resolve();
    // Midnight Scavengers are Human, and Memnite is someone else's.
    mutate(&mut s, "Dreamtail Heron", "Graf Rats");
    let s = scene().hand(A, "Dreamtail Heron").battlefield(A, "Midnight Scavengers; 4 Island");
    let s = s.battlefield(B, "Memnite").start(A, PrecombatMain);
    assert!(!s.offers("Dreamtail Heron"));
}

// "If its target is illegal, it ceases to be a mutating creature spell and continues resolving as a
// creature spell". [CR 702.140b, 608.3b]
#[test]
fn without_a_target() {
    let s =
        scene().hand(A, "Dreamtail Heron; Zap Away").battlefield(A, "Memnite; 4 Island; Greeter");
    let mut s = s.start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Memnite").cast_at(A, "Zap Away", "Memnite").resolve();
    s.resolve().resolve();
    let (power, toughness, parts) = view(&s, "Dreamtail Heron");
    assert_eq!((power, toughness, parts.len()), (Some(3), Some(4), 0));
    assert_eq!(s.life(A), 21);
}

// Everything it consists of goes where it goes. [CR 731.3, 731.3a]
#[test]
fn a_merged_permanent_dies() {
    let s = scene().hand(A, "Dreamtail Heron; Gemrazer; Zap Away").library(A, "9 Forest");
    let s = s.battlefield(A, "Memnite; 4 Island; 3 Forest; Mourner").start(A, PrecombatMain);
    let mut s = s;
    mutate(&mut s, "Dreamtail Heron", "Memnite");
    merge(&mut s, true);
    s.resolve();
    mutate(&mut s, "Gemrazer", "Dreamtail Heron");
    merge(&mut s, false);
    settle(&mut s);
    // Three cards by now, with the second one still on top.
    assert_eq!(view(&s, "Dreamtail Heron").2, ["Memnite", "Dreamtail Heron", "Gemrazer"]);
    assert!(has(&s, "Dreamtail Heron", Keyword::Trample));
    s.cast_at(A, "Zap Away", "Dreamtail Heron").pass().pass();
    let order = ["Gemrazer", "Memnite", "Dreamtail Heron"];
    s.expects(A, Reason::GraveyardOrder);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
    s.answer(Answer::Select(vec![from[2], from[0], from[1]])).resolve();
    assert_eq!(s.names(A, Zone::Graveyard)[..3], order);
    assert_eq!(s.life(A), 21);
    s.game.check_invariants().unwrap();
}

// "A token only if the topmost component is a token". The rest of it are cards still.
// [CR 731.2d, 731.3, 111.8]
#[test]
fn merging_with_a_token() {
    for over in [true, false] {
        let s = scene().hand(A, "Twin; Dreamtail Heron; Tokens Begone").library(A, "3 Forest");
        let s = s.battlefield(A, "Craw Wurm; 4 Island").start(A, PrecombatMain);
        let mut s = s;
        s.cast_at(A, "Twin", "Craw Wurm").resolve();
        mutate(&mut s, "Dreamtail Heron", "Craw Wurm#2");
        merge(&mut s, over);
        s.resolve().cast(A, "Tokens Begone").resolve();
        let there = s.names(A, Zone::Battlefield);
        assert_eq!(there.contains(&"Dreamtail Heron".into()), over, "{there:?}");
        let buried = s.names(A, Zone::Graveyard).contains(&"Dreamtail Heron".into());
        assert_eq!(buried, !over);
        s.game.check_invariants().unwrap();
    }
}
// A copy of the spell is mutating too, and becomes part of the creature as a token.
// [CR 702.140c, 707.10, 731.2]
#[test]
fn a_copy_of_the_spell() {
    let s = scene().hand(A, "Dreamtail Heron; Echo; Zap Away").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Memnite; 4 Island").start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Memnite").cast_at(A, "Echo", "Dreamtail Heron").resolve();
    merge(&mut s, true);
    s.resolve();
    merge(&mut s, false);
    settle(&mut s);
    assert_eq!(view(&s, "Dreamtail Heron").2.len(), 3);
    s.cast_at(A, "Zap Away", "Dreamtail Heron").pass().pass();
    s.expects(A, Reason::GraveyardOrder);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
    assert_eq!(from.len(), 3);
    s.answer(Answer::Select(from));
    assert_eq!(s.names(A, Zone::Graveyard).len(), 4);
    s.game.check_invariants().unwrap();
}

// A copy has all the abilities, but is one object. [CR 702.140e, 731.2a, 707.2]
#[test]
fn copying_a_merged_permanent() {
    let s = scene().hand(A, "Dreamtail Heron; Twin").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Craw Wurm; Cubwarden; 4 Island").start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Cubwarden");
    merge(&mut s, true);
    settle(&mut s);
    s.cast_at(A, "Twin", "Dreamtail Heron").resolve();
    let copy = s.permanent("Dreamtail Heron#2");
    let c = s.game.chars(copy);
    assert!(c.with(Keyword::Flying) && c.with(Keyword::Lifelink));
    let seen = s.game.observe(A);
    assert!(seen.battlefield.iter().find(|o| o.id == copy).unwrap().parts.is_empty());
}

// Merging is a copy effect with a timestamp of its own: a copy effect from before it applies to
// what was there, and one from after it to everything. [CR 731.2a, 613.2a]
#[test]
fn merging_and_copy_effects() {
    let new = || {
        let s = scene().hand(A, "Dreamtail Heron; Become Memnite").library(A, "9 Forest");
        let s = s.battlefield(A, "Memnite; Cubwarden; 4 Island");
        s.start(A, PrecombatMain)
    };
    let copy = |s: &mut Play, what: &str| {
        s.begin_cast(A, "Become Memnite").target(&[what]).target(&["Memnite"]).pay().resolve();
    };
    // It has become a copy already: the Heron on top with nothing of Cubwarden.
    let mut s = new();
    copy(&mut s, "Cubwarden");
    mutate(&mut s, "Dreamtail Heron", "Memnite#2");
    merge(&mut s, true);
    s.resolve();
    assert_eq!(view(&s, "Dreamtail Heron").0, Some(3));
    assert!(!has(&s, "Dreamtail Heron", Keyword::Lifelink));
    // Under it: a Memnite that flies.
    let mut s = new();
    copy(&mut s, "Cubwarden");
    let it = s.permanent("Memnite#2");
    mutate(&mut s, "Dreamtail Heron", "Memnite#2");
    merge(&mut s, false);
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power, c.with(Keyword::Flying)), ("Memnite", Some(1), true));
    // It becomes a copy afterwards, of whatever it consists.
    let mut s = new();
    let it = s.permanent("Cubwarden");
    mutate(&mut s, "Dreamtail Heron", "Cubwarden");
    merge(&mut s, true);
    settle(&mut s);
    copy(&mut s, "Dreamtail Heron");
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.with(Keyword::Flying)), ("Memnite", false));
}

// Its status is that of the topmost component, and all of them turn over.
// [CR 731.2e, 731.2f, 708.5]
#[test]
fn face_down_components() {
    let new = |over| {
        let s = scene().hand(A, "Dreamtail Heron; Cover; Uncover").library(A, "9 Forest");
        let s = s.battlefield(A, "Exalted Angel (face down); 4 Island").library(B, "9 Forest");
        let mut s = s.start(A, PrecombatMain);
        let it = s.permanent("Exalted Angel");
        mutate(&mut s, "Dreamtail Heron", "Exalted Angel");
        merge(&mut s, over);
        settle(&mut s);
        (s, it)
    };
    let names = |s: &Play, it, p| {
        let seen = s.game.observe(p);
        let it = seen.battlefield.iter().find(|o| o.id == it).unwrap();
        it.parts.iter().map(|n| n.to_string()).collect::<Vec<_>>()
    };
    // Face up, with nothing of the Angel, which only its controller can look at.
    let (mut s, it) = new(true);
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.with(Keyword::Lifelink)), ("Dreamtail Heron", false));
    assert_eq!(names(&s, it, A), ["Exalted Angel", "Dreamtail Heron"]);
    assert_eq!(names(&s, it, B), ["", "Dreamtail Heron"]);
    // Then face down as a whole, and up as a whole.
    s.cast_at(A, "Cover", "Dreamtail Heron").resolve();
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power, c.with(Keyword::Flying)), ("", Some(2), false));
    s.begin_cast(A, "Uncover").answer(Answer::Select(vec![it.into()])).pay().resolve();
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power), ("Dreamtail Heron", Some(3)));
    assert_eq!(names(&s, it, B), ["Exalted Angel", "Dreamtail Heron"]);
    // Under the Angel: a face-down creature that flies.
    let (s, it) = new(false);
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power, c.with(Keyword::Flying)), ("", Some(2), true));
    assert_eq!(names(&s, it, B), ["", "Dreamtail Heron"]);
}

// It isn't double-faced, but can transform all the same, and not be turned face down.
// [CR 731.2i, 731.2j, 701.27h]
#[test]
fn double_faced_components() {
    let s = scene().hand(A, "Dreamtail Heron; Turn; Cover").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Pup; 4 Island").start(A, PrecombatMain);
    let it = s.permanent("Pup");
    mutate(&mut s, "Dreamtail Heron", "Pup");
    merge(&mut s, true);
    s.resolve();
    assert!(has(&s, "Dreamtail Heron", Keyword::Haste));
    s.cast_at(A, "Turn", "Dreamtail Heron").resolve();
    let c = s.game.chars(it);
    assert_eq!((&*c.name, c.power), ("Dreamtail Heron", Some(3)));
    assert!(c.with(Keyword::Menace) && !c.with(Keyword::Haste));
    assert_eq!(view(&s, "Dreamtail Heron").2, ["Big Wolf", "Dreamtail Heron"]);
    s.cast_at(A, "Cover", "Dreamtail Heron").resolve();
    assert_eq!(&*s.game.chars(it).name, "Dreamtail Heron");
}

// Its owner arranges the cards in a library, whoever exiles it in exile, and what finds it there
// finds all of it. What replaces one move does so for everything. [CR 731.3b, 731.3c, 731.3d]
#[test]
fn leaving_for_other_zones() {
    let more = r#"[
      (name: "Blink", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Type(Creature)])], effects: [
          Move(what: Target(0), to: Exile, slot: "it"),
          Move(what: Slot("it"), to: Battlefield, under: Owner)])]),
      (name: "Void", types: [Enchantment], abilities: [
        Replace(would: Move(what: [Type(Creature)], to: Graveyard), does: [To(zone: Exile)])]),
    ]"#;
    let new = |card: &str, other: &str| {
        let s = scene().define(more).hand(A, &format!("Dreamtail Heron; {card}"));
        let s = s.battlefield(A, &format!("Memnite; 4 Island; {other}")).library(A, "9 Forest");
        let mut s = s.start(A, PrecombatMain);
        mutate(&mut s, "Dreamtail Heron", "Memnite");
        merge(&mut s, true);
        settle(&mut s);
        s.cast_at(A, card, "Dreamtail Heron").pass().pass().expects(A, Reason::PartsOrder);
        let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
        s.answer(Answer::Select(vec![from[1], from[0]]));
        s
    };
    let s = new("Blink", "Island");
    let there = s.names(A, Zone::Battlefield);
    assert!(there.contains(&"Memnite".into()) && there.contains(&"Dreamtail Heron".into()));
    let s = new("Zap Away", "Void");
    assert_eq!(s.names(A, Zone::Exile), ["Dreamtail Heron", "Memnite"]);
}

// "If such a permanent would turn face up, its controller reveals it and leaves it face down."
// [CR 731.2g]
#[test]
fn an_instant_inside() {
    let more = r#"[(name: "Hide", mana_cost: "{0}", types: [Sorcery], abilities: [
        Spell(effects: [Move(what: Top(), to: Battlefield, face_down: (manifest: true))])])]"#;
    let s = scene().define(more).hand(A, "Hide; Dreamtail Heron; Cover; Uncover");
    let s = s.library(A, "Shock; 9 Forest").battlefield(A, "4 Island").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Hide").resolve();
    let it = *s.game.zone(Zone::Battlefield, A).last().unwrap();
    s.begin_cast(A, "Dreamtail Heron").answer(Answer::Select(vec![it.into()])).pay();
    merge(&mut s, true);
    settle(&mut s);
    assert_eq!(view(&s, "Dreamtail Heron").2, ["Shock", "Dreamtail Heron"]);
    s.cast_at(A, "Cover", "Dreamtail Heron").resolve();
    s.begin_cast(A, "Uncover").answer(Answer::Select(vec![it.into()])).pay().resolve();
    assert!(s.game.object(it).unwrap().is_face_down());
}

// A flip card in it is flipped with it. [CR 731.2h]
#[test]
fn a_flip_card_inside() {
    let more = r#"[
      (name: "Student", mana_cost: "{1}", types: [Creature], power: 1, toughness: 1,
       abilities: [Keyword(Haste)], other: Flip(name: "Master", types: [Creature], power: 4,
       toughness: 4, abilities: [Keyword(Menace)])),
      (name: "Teach", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Type(Creature)])], effects: [Flip(Target(0))])]),
    ]"#;
    let s = scene().define(more).hand(A, "Dreamtail Heron; Teach").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Student; 4 Island").start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Student");
    merge(&mut s, false);
    settle(&mut s);
    assert!(has(&s, "Student", Keyword::Haste) && has(&s, "Student", Keyword::Flying));
    s.cast_at(A, "Teach", "Student").resolve();
    assert_eq!(view(&s, "Master").0, Some(4));
    assert!(has(&s, "Master", Keyword::Menace) && has(&s, "Master", Keyword::Flying));
    assert!(!has(&s, "Master", Keyword::Haste));
}

// What affects the spell affects the creature it becomes part of. [CR 702.140f]
#[test]
fn effects_on_the_spell() {
    let more = r#"[(name: "Bless", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [In(Stack)])], effects: [
          Lasting(what: Target(0), does: [Boost(power: N(3), toughness: N(3))])])])]"#;
    let s = scene().define(more).hand(A, "Dreamtail Heron; Bless").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Memnite; 4 Island").start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Memnite").cast_at(A, "Bless", "Dreamtail Heron").resolve();
    merge(&mut s, false);
    assert_eq!(view(&s, "Memnite").0, Some(4));
}

// An Attraction card in it goes to the junkyard, unless it can go where the rest goes. [CR 718.6]
#[test]
fn an_attraction_inside() {
    let more = r#"[
      (name: "Toys", types: [Enchantment], abilities: [Static(what: [Type(Artifact)],
        does: [CardTypes(types: [Creature], keep: true), Base(power: N(2), toughness: N(2))])]),
      (name: "Banish", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Type(Creature)])], effects: [Move(what: Target(0), to: Exile)])]),
    ]"#;
    for (spell, zone) in [("Zap Away", Zone::Command), ("Banish", Zone::Exile)] {
        let s = scene().define(more).battlefield(A, "Toys; Clown Extruder (3 6); 4 Island");
        let s = s.hand(A, &format!("Dreamtail Heron; {spell}")).library(A, "9 Forest");
        let mut s = s.start(A, PrecombatMain);
        // What the Attractions do as this step begins.
        settle(&mut s);
        mutate(&mut s, "Dreamtail Heron", "Clown Extruder");
        merge(&mut s, true);
        settle(&mut s);
        s.cast_at(A, spell, "Dreamtail Heron").pass().pass();
        while matches!(s.decision().reason, Reason::PartsOrder | Reason::GraveyardOrder) {
            let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
            s.answer(Answer::Select(from));
        }
        assert!(s.names(A, zone).contains(&"Clown Extruder".into()), "{spell}");
        let rest = if zone == Zone::Exile { Zone::Exile } else { Zone::Graveyard };
        assert!(s.names(A, rest).contains(&"Dreamtail Heron".into()), "{spell}");
    }
}

// If there is no card in it, nothing is said about it. [CR 731.3e]
#[test]
fn leyline_and_nothing_but_tokens() {
    let s = scene().hand(A, "Twin; Dreamtail Heron; Echo; Zap Away").library(A, "9 Forest");
    let s = s.battlefield(A, "Memnite; 4 Island; Mourner").battlefield(B, "Leyline of the Void");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Twin", "Memnite").resolve();
    mutate(&mut s, "Dreamtail Heron", "Memnite#2");
    s.cast_at(A, "Echo", "Dreamtail Heron").resolve();
    merge(&mut s, false);
    while s.stack().len() > 1 {
        s.pass_or_decline();
    }
    s.cast_at(A, "Zap Away", "Memnite#2").pass().pass();
    while matches!(s.decision().reason, Reason::PartsOrder | Reason::GraveyardOrder) {
        let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
        s.answer(Answer::Select(from));
    }
    settle(&mut s);
    assert_eq!(s.life(A), 21, "it died");
}

// Also if they remember it by themselves. [CR 702.140f]
#[test]
fn effects_that_remember_the_spell() {
    let more = r#"[(name: "Halt", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(effects: [Choose(from: [In(Stack), Type(Creature)], slot: "it"),
          Rules(rules: [Cant(what: Attack(what: [Among(Slot("it"))]))])])])]"#;
    for halted in [false, true] {
        let s = scene().define(more).hand(A, "Dreamtail Heron; Halt").library(A, "9 Forest");
        let mut s = s.battlefield(A, "Memnite; 4 Island").start(A, PrecombatMain);
        mutate(&mut s, "Dreamtail Heron", "Memnite");
        if halted {
            s.cast(A, "Halt").pass().pass().select(&["Dreamtail Heron"]);
        }
        merge(&mut s, false);
        settle(&mut s);
        s.to(DeclareAttackers);
        assert_eq!(s.decision().reason == Reason::Attackers && !s.can_attack().is_empty(), !halted);
    }
}
// A component whose other face is no permanent stays as it is. [CR 731.2i]
#[test]
fn a_component_that_can_not_transform() {
    let more = r#"[(name: "Scholar", mana_cost: "{1}", types: [Creature], power: 1, toughness: 1,
        other: Modal(name: "Lesson", mana_cost: "{0}", types: [Sorcery], abilities: [
          Spell(effects: [Draw(who: You)])]))]"#;
    let s = scene().define(more).hand(A, "Dreamtail Heron; Turn").library(A, "9 Forest");
    let mut s = s.battlefield(A, "Scholar; 4 Island").start(A, PrecombatMain);
    mutate(&mut s, "Dreamtail Heron", "Scholar");
    merge(&mut s, false);
    settle(&mut s);
    s.cast_at(A, "Turn", "Scholar").resolve();
    assert_eq!(view(&s, "Scholar").0, Some(1));
}

// An opponent can't tell which card is the face-down part. [CR 708.5, 731.2e]
#[test]
fn guessing_a_component() {
    let s = scene().hand(A, "Dreamtail Heron; Grinning Demon").library(A, "Forest; Craw Wurm");
    let s = s.battlefield(A, "Exalted Angel (face down); 4 Island").start(A, PrecombatMain);
    let mut s = s;
    let it = s.permanent("Exalted Angel");
    mutate(&mut s, "Dreamtail Heron", "Exalted Angel");
    merge(&mut s, true);
    let inside = |p, seed| {
        let g = s.game.sample(p, seed);
        g.check_invariants().unwrap();
        let seen = g.observe(A);
        seen.battlefield.iter().find(|o| o.id == it).unwrap().parts[0].to_string()
    };
    assert!((0..20).all(|i| inside(A, i) == "Exalted Angel"));
    assert!((0..60).any(|i| inside(B, i) != "Exalted Angel"));
}

// A melded permanent on top still has the mana value of both its cards, and three cards leave.
// [CR 202.3c, 713.8, 731.3]
#[test]
fn melded_and_merged() {
    let s = scene().hand(A, "Dreamtail Heron; Weigh; Zap Away").library(A, "9 Forest");
    let s = s.battlefield(A, "Graf Rats; Midnight Scavengers; 4 Island").start(A, PrecombatMain);
    let mut s = s;
    s.to(BeginCombat).pass().pass().select(&["Midnight Scavengers"]);
    settle(&mut s);
    s.to(PostcombatMain);
    mutate(&mut s, "Dreamtail Heron", "Chittering Host");
    merge(&mut s, false);
    settle(&mut s);
    s.cast_at(A, "Weigh", "Chittering Host").resolve();
    assert_eq!(s.life(A), 27);
    s.cast_at(A, "Zap Away", "Chittering Host").resolve();
    let buried = s.names(A, Zone::Graveyard);
    for card in ["Graf Rats", "Midnight Scavengers", "Dreamtail Heron"] {
        assert!(buried.contains(&card.into()), "{buried:?}");
    }
    s.game.check_invariants().unwrap();
}

// "If a card would be put into a graveyard": for a merged permanent that isn't a token, all of it,
// and for a merged token only the cards in it. [CR 731.3e]
#[test]
fn leyline_and_merged_tokens() {
    for over in [true, false] {
        let s = scene().hand(A, "Twin; Dreamtail Heron; Zap Away").library(A, "9 Forest");
        let s = s.battlefield(A, "Craw Wurm; 4 Island; Mourner; Ruin-Lurker Bat");
        let mut s = s.battlefield(B, "Leyline of the Void").start(A, PrecombatMain);
        s.cast_at(A, "Twin", "Craw Wurm").resolve();
        mutate(&mut s, "Dreamtail Heron", "Craw Wurm#2");
        merge(&mut s, over);
        settle(&mut s);
        let top = if over { "Dreamtail Heron" } else { "Craw Wurm#2" };
        s.cast_at(A, "Zap Away", top).pass().pass();
        while matches!(s.decision().reason, Reason::PartsOrder | Reason::GraveyardOrder) {
            let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
            s.answer(Answer::Select(from));
        }
        settle(&mut s);
        // The Heron is exiled either way. The token has died only if it was one.
        assert!(s.names(A, Zone::Exile).contains(&"Dreamtail Heron".into()), "{over}");
        assert_eq!(s.life(A), if over { 20 } else { 21 });
        s.game.check_invariants().unwrap();
        // No card has been put into the graveyard, so nobody has descended. [CR 700.11]
        s.to(End);
        assert!(s.stack().is_empty());
    }
}
