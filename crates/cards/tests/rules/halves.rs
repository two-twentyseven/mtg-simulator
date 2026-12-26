//! Permanents that have only a part of what is printed on them: Rooms and flip cards. Incubator
//! tokens. CR 111.10i, 701.53, 709.5, 710.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    types::{CardType, Color, Entity, Supertype},
    view::Chars,
};

const CARDS: &str = r#"[
  (name: "Zap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Double", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Mimic", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Return", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Battlefield)])]),
  (name: "Bounce", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Turn", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Flip(Target(0))])]),
  (name: "Become", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: []), (what: [Type(Creature)])],
      effects: [BecomeCopy(what: Target(0), of: Target(1))])]),
  (name: "Shifter", mana_cost: "{0}", types: [Creature], power: 2, toughness: 2, abilities: [
    Activated(cost: [], body: (targets: [(what: [Type(Creature)])],
      effects: [BecomeCopy(what: This, of: Target(0), except: [ThisAbility])]))]),
  (name: "Keys", types: [Artifact], abilities: [
    Activated(cost: [], body: (targets: [(what: [Subtype("Room")])],
      effects: [Door(what: Target(0), unlock: true, lock: true)]))]),
  (name: "Bolt", types: [Artifact], abilities: [
    Activated(cost: [], body: (targets: [(what: [Subtype("Room")])],
      effects: [Door(what: Target(0), lock: true)]))]),
  (name: "Listener", types: [Enchantment], abilities: [
    Triggered(when: UnlocksDoor(), body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: FullyUnlocks(), body: (effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "Cell", mana_cost: "{W}", types: [Enchantment], subtypes: ["Room"], abilities: [
    Activated(cost: [], per_turn: 1, body: (effects: [GainLife(who: You, amount: N(1))]))],
    other: Room(name: "Block", mana_cost: "{R}", types: [Enchantment], subtypes: ["Room"], abilities: [
      Activated(cost: [], per_turn: 1, body: (effects: [GainLife(who: You, amount: N(100))]))])),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS)
}
const POOL: &str = "Bottomless Pool";
const LOCKER: &str = "Locker Room";
const BOTH: &str = "Bottomless Pool // Locker Room";
fn is_a(c: &Chars, subtype: &str) -> bool {
    c.subtypes.iter().any(|t| t.name() == subtype)
}
fn room(s: &Play) -> ObjId {
    let is = |o: &&ObjId| is_a(s.game.chars(**o), "Room");
    *s.game.battlefield().iter().find(is).unwrap()
}
/// Its name, mana value, and how many abilities it has.
fn is(s: &Play, o: ObjId) -> (String, u32, usize) {
    let c = s.game.chars(o);
    let value = c.mana_cost.as_ref().map_or(0, |m| m.mana_value(0));
    (c.name.to_string(), value, c.abilities.len())
}

// ---- Rooms ----

// The half that was cast is unlocked, and the other one is unlocked for its mana cost. Until
// then the permanent has the name, mana cost, and text of only one of them.
// [CR 709.5, 709.5a, 709.5c, 709.5d, 709.5e, 709.5h, 116.2m]
#[test]
fn a_room() {
    let s = scene().battlefield(A, "7 Island; Hill Giant").battlefield(B, "Memnite");
    let mut s = s.hand(A, POOL).library(A, "9 Forest").start(A, PrecombatMain);
    let card = s.find(Zone::Hand, A, BOTH);
    assert_eq!(is(&s, card), (BOTH.into(), 6, 2));
    assert!(!s.offers(BOTH), "only one half can be cast");
    s.cast_side(A, BOTH, 1).pay();
    assert_eq!(s.stack(), [POOL]);
    s.resolve(); // It triggers although it entered like that.
    s.target(&["Memnite"]).resolve();
    assert_eq!(s.names(B, Zone::Hand), ["Memnite"]);
    assert_eq!(is(&s, room(&s)), (POOL.into(), 1, 1));
    assert!(s.game.chars(room(&s)).is(CardType::Enchantment));
    s.door(POOL, 1).pay();
    assert_eq!(s.stack().len(), 0, "unlocking is a special action");
    assert_eq!(is(&s, room(&s)), (BOTH.into(), 6, 2));
    assert!(s.doors().is_empty());
    // And now the ability of the other half works.
    s.attack(&["Hill Giant"]);
    s.to(CombatDamage).resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
}
// With the stack empty in one of their main phases, and for all of the cost.
// [CR 116.2m, 709.5e]
#[test]
fn when_to_unlock() {
    let s = scene().battlefield(A, "5 Island").hand(A, &format!("{POOL}; Zap"));
    let mut s = s.battlefield(B, "Hill Giant").start(A, PrecombatMain);
    s.cast_side(A, BOTH, 1).pay().resolve().target(&[]).resolve();
    assert!(s.doors().is_empty(), "only four mana are left");
    let s = scene().battlefield(A, &format!("6 Island; {POOL}")).hand(A, "Zap");
    let mut s = s.battlefield(B, "Hill Giant").library(A, "9 Forest").start(A, Upkeep);
    assert!(s.doors().is_empty());
    s.to(PrecombatMain);
    assert_eq!(s.doors(), [(room(&s), 0), (room(&s), 1)]);
    s.cast_at(A, "Zap", "Hill Giant");
    assert!(s.doors().is_empty(), "the stack isn't empty");
    s.resolve().to(BeginCombat);
    assert!(s.doors().is_empty());
    s.to(PostcombatMain);
    assert_eq!(s.doors().len(), 2);
}
// One that wasn't cast has neither half: no name and no abilities, but its types.
// It forgets what was unlocked if it leaves. [CR 709.5d, 709.5a]
#[test]
fn an_uncast_room() {
    let s = scene().battlefield(A, "5 Island").graveyard(A, POOL).hand(A, "Return; Bounce");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Return", BOTH).resolve();
    assert_eq!(is(&s, room(&s)), (String::new(), 0, 0));
    let c = s.game.chars(room(&s));
    assert!(c.is(CardType::Enchantment) && c.colors.is_empty());
    // But everybody can see what is locked.
    let seen = s.game.observe(B).battlefield;
    let seen = seen.iter().find(|o| o.id == room(&s)).unwrap();
    assert_eq!((&*seen.whole.as_ref().unwrap().name, seen.doors), (BOTH, 0));
    let obj = room(&s);
    s.choose(Choice::Door { obj, half: 1 }).pay();
    assert_eq!(is(&s, room(&s)), (LOCKER.into(), 5, 1));
    s.cast_at(A, "Bounce", LOCKER).resolve();
    assert_eq!(s.names(A, Zone::Hand), [BOTH]);
}
// A copy of the spell is the same half, and so is the token; it can be unlocked as well. A token
// that is a copy of the permanent has nothing unlocked. [CR 709.5b, 709.5d, 111.13]
#[test]
fn copies_of_rooms() {
    let s = scene().battlefield(A, "7 Island").hand(A, &format!("{POOL}; Double; Mimic"));
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, BOTH, 1).pay().cast_at(A, "Double", POOL).resolve();
    assert_eq!(s.stack(), [POOL, POOL]);
    s.resolve().resolve(); // There are no creatures to target.
    s.resolve().resolve();
    let token = room(&s);
    assert_eq!((s.name(token), s.stack().len()), (POOL.into(), 0));
    assert_eq!(is(&s, token), (POOL.into(), 1, 1));
    s.choose(Choice::Door { obj: token, half: 1 }).pay();
    assert_eq!(is(&s, token), (BOTH.into(), 6, 2));
    s.cast_at(A, "Mimic", BOTH).resolve();
    let last = *s.game.battlefield().last().unwrap();
    assert_eq!(is(&s, last), (String::new(), 0, 0));
}
// Effects lock and unlock too. One more half to unlock means it is fully unlocked, each time.
// [CR 709.5f, 709.5g, 709.5h, 709.5i, 709.5j]
#[test]
fn doors_of_a_room() {
    let s = scene().battlefield(A, &format!("Keys; Bolt; Listener; {POOL}"));
    let mut s = s.start(A, PrecombatMain);
    let obj = room(&s);
    let target = Answer::Select(vec![Entity::Object(obj)]);
    s.activate("Bolt").answer(target.clone()).resolve();
    assert_eq!((s.life(A), s.stack().len()), (20, 0), "nothing to lock");
    s.activate("Keys").answer(target.clone()).pass().pass();
    assert_eq!(s.decision().reason, Reason::WhichDoor);
    s.choose(Choice::Door { obj, half: 1 }).resolve();
    assert_eq!((s.life(A), is(&s, obj).0), (21, LOCKER.into()));
    s.activate("Keys").answer(target.clone()).pass().pass();
    s.choose(Choice::Door { obj, half: 0 }); // "When you unlock this door" triggers as well.
    assert_eq!(s.decision().reason, Reason::TriggerOrder);
}
// The same ability is still the same after the other half is unlocked or locked.
// [CR 709.5, 602.5b]
#[test]
fn abilities_of_halves() {
    let s = scene().battlefield(A, "Plains; Mountain; Cell; Keys").start(A, PrecombatMain);
    let mut s = s;
    let obj = room(&s);
    s.choose(Choice::Door { obj, half: 1 }).pay();
    s.activate("Block").resolve();
    assert_eq!(s.life(A), 120);
    s.choose(Choice::Door { obj, half: 0 }).pay();
    s.activate("Cell // Block").resolve();
    assert_eq!(s.life(A), 121);
    assert!(!s.can_activate("Cell // Block"));
}
#[test] // [CR 709.5i, 608.2d]
fn ghostly_dancers() {
    // With an enchantment card in the graveyard there is a choice, and otherwise there isn't.
    for there in ["Listener", "Memnite"] {
        let s = scene().battlefield(A, "10 Plains; Keys; Cell").hand(A, "Ghostly Dancers");
        let mut s = s.graveyard(A, there).start(A, PrecombatMain);
        let obj = room(&s);
        s.choose(Choice::Door { obj, half: 0 }).pay();
        s.cast(A, "Ghostly Dancers").pay().pass().pass().pass().pass();
        if there == "Listener" {
            let mut back = s.clone();
            back.yes_no(A, Reason::May, true).select(&["Listener"]);
            assert_eq!(back.names(A, Zone::Hand), ["Listener"]);
            s.yes_no(A, Reason::May, false);
        }
        s.expects(A, Reason::ChooseObjects).select(&["Cell"]).resolve();
        let tokens = s.names(A, Zone::Battlefield);
        assert_eq!(tokens.iter().filter(|n| *n == "Spirit Token").count(), 1);
    }
}

// ---- Flip cards ----

// Once, and only on the battlefield. Its color and mana cost stay.
// [CR 710.1a, 710.1b, 710.1c, 710.2, 710.3, 710.4, 110.5, 110.5b]
#[test]
fn a_flip_card() {
    let s = scene().battlefield(A, "2 Swamp; Nezumi Shortfang").hand(A, "Turn; Bounce");
    let s = s.hand(B, "Forest").library(A, "9 Plains").library(B, "9 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Nezumi Shortfang").target(&["B"]).pay().resolve();
    let c = s.game.chars(s.permanent("Stabwhisker the Odious"));
    assert_eq!((c.power, c.toughness), (Some(3), Some(3)));
    assert!(c.supertypes.contains(Supertype::Legendary) && is_a(c, "Shaman") && !is_a(c, "Rogue"));
    assert!(c.colors.contains(Color::Black));
    assert_eq!(c.mana_cost.as_ref().unwrap().to_string(), "{1}{B}");
    s.cast_at(A, "Turn", "Stabwhisker the Odious").resolve();
    s.permanent("Stabwhisker the Odious"); // It can't be turned back.
    s.to_turn(B, Upkeep).resolve();
    assert_eq!(s.life(B), 17);
    s.cast_at(A, "Bounce", "Stabwhisker the Odious").resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Nezumi Shortfang"]);
}
// Being flipped isn't copied, but each has the other half as well.
// [CR 707.3#2, 710.2, 710.4]
#[test]
fn copies_of_flip_cards() {
    let s = scene().battlefield(A, "Jushi Apprentice; Nezumi Shortfang");
    let mut s = s.hand(A, "Turn; Mimic; Become; Turn").start(A, PrecombatMain);
    s.cast_at(A, "Turn", "Jushi Apprentice").resolve();
    s.cast_at(A, "Mimic", "Tomoya the Revealer").resolve();
    s.permanent("Jushi Apprentice"); // The token isn't flipped.
    s.cast(A, "Become").target(&["Tomoya the Revealer"]).target(&["Nezumi Shortfang"]).resolve();
    let c = s.game.chars(s.permanent("Stabwhisker the Odious"));
    assert_eq!((c.power, c.abilities.len()), (Some(3), 1));
    s.cast_at(A, "Turn", "Jushi Apprentice").resolve();
    s.permanent("Tomoya the Revealer");
}
// It stays flipped while that doesn't matter. [CR 110.5c#1]
#[test]
fn still_flipped() {
    let s = scene().battlefield(A, "Shifter; Runeclaw Bear; Nezumi Shortfang; Jushi Apprentice");
    let mut s = s.hand(A, "Turn").start(A, PrecombatMain);
    let this = s.permanent("Shifter");
    let become_like = |s: &mut Play, n: usize, name: &str| {
        let abilities = s.game.chars(this).abilities.len() as u32;
        assert!(n as u32 == abilities);
        s.choose(Choice::Activate { obj: this, ability: abilities - 1 });
        s.target(&[name]).resolve();
    };
    become_like(&mut s, 1, "Jushi Apprentice");
    s.cast(A, "Turn").answer(Answer::Select(vec![Entity::Object(this)])).resolve();
    assert_eq!(s.name(this), "Tomoya the Revealer");
    become_like(&mut s, 2, "Runeclaw Bear");
    assert_eq!(s.name(this), "Runeclaw Bear");
    become_like(&mut s, 1, "Nezumi Shortfang");
    assert_eq!(s.name(this), "Stabwhisker the Odious");
    assert_eq!(s.game.chars(this).abilities.len(), 2);
}

// ---- Incubator tokens ----

// [CR 111.10i, 701.53a, 701.53b]
#[test]
fn incubate() {
    let s = scene().battlefield(A, "5 Island").hand(A, "Eyes of Gitaxias").library(A, "Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Eyes of Gitaxias");
    let token = s.permanent("Incubator Token");
    let c = s.game.chars(token);
    assert!(c.is(CardType::Artifact) && !c.is(CardType::Creature) && c.colors.is_empty());
    assert_eq!(c.power, None);
    s.activate("Incubator Token").pay().resolve();
    let c = s.game.chars(token);
    assert_eq!((&*c.name, c.power, c.toughness), ("Phyrexian Token", Some(3), Some(3)));
    assert!(c.is(CardType::Artifact) && c.is(CardType::Creature) && is_a(c, "Phyrexian"));
    assert!(c.abilities.is_empty() && c.colors.is_empty());
}
