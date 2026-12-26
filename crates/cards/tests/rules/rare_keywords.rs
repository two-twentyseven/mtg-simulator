//! Keywords of a few spells and Auras that need rules of their own.
//! CR 702.47, 702.50, 702.65, 702.99, 702.103, 702.132, 702.148, 702.150, 701.12e.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::{Body, Keyword},
    decision::Form,
    types::{CardType, Color, CounterKind, PlayerId},
};
use std::sync::Arc;

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Nope", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Counter(Target(0))])]),
  (name: "Take", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Enchantment)])],
      effects: [Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Petrify", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [CardTypes(types: [Artifact])])])]),
  (name: "Copycat", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Copy(what: Target(0))])]),
  (name: "Doubler", types: [Enchantment], abilities: [
    Replace(would: PutCounters(on: [ControlledBy(You)], by_effect: true),
      does: [Amount(Times(2, TriggeringAmount))])]),
  (name: "Freebie", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(3))]), Keyword(Cipher)]),
  (name: "Saga", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseLife(who: Target(0), amount: N(2))]),
    Keyword(Epic)]),
  (name: "Green Coat", types: [Enchantment], subtypes: ["Aura"], mana_cost: "{G}", abilities: [
    Enchant([Type(Creature), Color(Green)])]),
  (name: "Storm", types: [Enchantment], abilities: [
    Cant(what: Use(Spells(what: [Type(Creature)])))]),
  (name: "Fists", types: [Enchantment], abilities: [
    Static(what: [In(Hand), OwnedBy(You)], zone: Battlefield,
      does: [Gain([AlternativeCost(cost: [Mana("{W}{U}{B}{R}{G}")])])])]),
  (name: "Fade", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Phase(out: Target(0))])]),
  (name: "Mirror", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Guard", mana_cost: "{W}", types: [Creature], power: 1, toughness: 5, abilities: [
    Named(word: Protection, what: [Color(Red)])]),
  (name: "Bargain", mana_cost: "{0}", types: [Instant], subtypes: ["Arcane"], abilities: [
    AdditionalCost([Discard(what: [])]), Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Spirit Guide", mana_cost: "{2}{R}", types: [Creature], power: 2, toughness: 2, abilities: [
    Activated(cost: [Exile(what: [This])], zone: Hand, body: (effects: [AddMana([Red])]))]),
  (name: "Big Coat", types: [Enchantment], subtypes: ["Aura"], mana_cost: "{G}", abilities: [
    Enchant([Type(Creature)]),
    Static(what: [Among(Host(This))], does: [Boost(power: N(3), toughness: N(3))])]),
]"#;

fn scene(mine: &str, theirs: &str) -> Scenario {
    let s = Scenario::new().define(CARDS).battlefield(A, mine).battlefield(B, theirs);
    s.library(A, "20 Forest").library(B, "20 Forest")
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}

// ---- Cipher ----

// It goes from the stack to exile, encoded on a creature. When that hits a player, a copy can be
// cast. [CR 702.99a, 702.99b]
#[test]
fn cipher() {
    let s = scene("4 Island; Hill Giant; Runeclaw Bear", "").hand(A, "Last Thoughts");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Last Thoughts").pass().pass();
    // It has drawn the card already.
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
    s.select(&["Hill Giant"]);
    let [card] = s.game.exile()[..] else { panic!("one card") };
    assert_eq!(s.game.object(card).unwrap().tied, Some(s.permanent("Hill Giant")));
    assert!(s.names(A, Zone::Graveyard).is_empty());
    s.to(DeclareAttackers).attack(&["Hill Giant", "Runeclaw Bear"]).to(CombatDamage);
    assert_eq!(s.stack().len(), 1);
    s.pass().pass().select(&["Last Thoughts"]).resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
    // The copy isn't represented by a card, so it isn't encoded on anything.
    assert_eq!(s.game.exile(), [card]);
}
// Without choosing a creature, or if it doesn't resolve, it goes to the graveyard.
// [CR 702.99a, 608.2n]
#[test]
fn not_encoded() {
    let s = scene("Hill Giant", "").hand(A, "2 Freebie; Nope").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Freebie").pass().pass().select(&[]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Freebie"]);
    s.cast(A, "Freebie").cast_at(A, "Nope", "Freebie").resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
    assert!(s.game.exile().is_empty());
}
// A copy of the spell isn't a card. [CR 702.99a]
#[test]
fn a_copy_is_not_encoded() {
    let s = scene("Hill Giant", "").hand(A, "Freebie; Copycat");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Freebie").cast_at(A, "Copycat", "Freebie").resolve().resolve();
    assert_eq!(s.life(A), 23);
    assert!(s.game.exile().is_empty());
}
// It stays encoded when somebody else controls the creature or when that is no creature for a
// while, and whoever controls the creature casts the copy. [CR 702.99a, 702.99c]
#[test]
fn encoded_whatever_happens() {
    let s = scene("Hill Giant", "").hand(A, "Freebie; Petrify").hand(B, "Take");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Freebie").pass().pass().select(&["Hill Giant"]);
    s.cast_at(A, "Petrify", "Hill Giant").resolve();
    let giant = s.permanent("Hill Giant");
    assert_eq!(s.game.chars(giant).triggered().count(), 1);
    s.to_turn(B, Upkeep).cast_at(B, "Take", "Hill Giant").resolve();
    s.to_turn(A, Upkeep).to_turn(B, DeclareAttackers);
    s.attack(&["Hill Giant"]).to(CombatDamage).pass().pass().select(&["Freebie"]).resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 23));
}
// When the creature leaves, the card stays in exile, encoded on nothing. [CR 702.99c]
#[test]
fn the_creature_leaves() {
    let s = scene("Hill Giant; Runeclaw Bear", "").hand(A, "Freebie; Kill");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Freebie").pass().pass().select(&["Hill Giant"]);
    s.cast_at(A, "Kill", "Hill Giant").resolve();
    assert_eq!(s.game.exile().len(), 1);
    s.to_turn(B, Upkeep).to_turn(A, DeclareAttackers).attack(&["Runeclaw Bear"]).to(CombatDamage);
    assert!(s.stack().is_empty());
}

// ---- Cleave ----

// For its cleave cost, the words in brackets aren't there. [CR 702.148a, 702.148b]
#[test]
fn cleave() {
    for (cleaved, left) in [(false, 1), (true, 0)] {
        let s = scene("5 Swamp; Plains", "Hill Giant; Runeclaw Bear").hand(A, "Path of Peril");
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Path of Peril");
        let i = s.options().iter().position(|c| matches!(c, Choice::AlternativeCost(_)) == cleaved);
        let c = s.options()[i.expect("there are both")];
        s.choose(c).pay().resolve();
        assert_eq!(s.names(B, Zone::Battlefield).len(), left);
    }
}
// Also in what is chosen while it resolves. [CR 702.148a]
#[test]
fn cleaving_a_choice() {
    let s = scene("Swamp", "").hand(A, "Dread Fugue").hand(B, "Hill Giant; Shock; Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Dread Fugue", "B").pass().pass();
    assert_eq!(s.candidates().len(), 1);
    s.select(&["Shock"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Shock"]);
    let s = scene("3 Swamp", "").hand(A, "Dread Fugue").hand(B, "Hill Giant; Shock; Forest");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Dread Fugue");
    let way = s.options().iter().copied().find(|c| matches!(c, Choice::AlternativeCost(_)));
    s.choose(way.expect("it can be cleaved")).target(&["B"]).pay().pass().pass();
    assert_eq!(s.candidates().len(), 2);
    s.select(&["Hill Giant"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant"]);
}

// ---- Compleated ----

fn loyalty(s: &Play) -> u32 {
    let jace = s.game.object(s.permanent("Jace, the Perfected Mind")).unwrap();
    jace.counters.get(&CounterKind::new("loyalty")).copied().unwrap_or(0)
}
/// Cast it from four lands or three, which decides how the last symbol is paid for.
fn jace(lands: &str, more: &str) -> Play {
    let mine = format!("{lands}{more}");
    let s = scene(&mine, "").hand(A, "Jace, the Perfected Mind");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Jace, the Perfected Mind");
    if s.decision().reason == Reason::HowToPay {
        let mana = s.options()[0];
        s.choose(mana);
    }
    s.pay().resolve();
    s
}
// Two fewer counters if life was paid. [CR 702.150a, 107.4f]
#[test]
fn compleated() {
    let s = jace("4 Island", "");
    assert_eq!((loyalty(&s), s.life(A)), (5, 20));
    let s = jace("3 Island", "");
    assert_eq!((loyalty(&s), s.life(A)), (3, 18));
}
// Other effects about the counters apply as well, in the order its controller chooses.
// [CR 702.150a, 616.1]
#[test]
fn compleated_and_doubled() {
    let s = jace("4 Island", "; Doubler");
    assert_eq!(loyalty(&s), 10);
    for (first, n) in [("Doubler", 5 * 2 - 2), ("Jace, the Perfected Mind", (5 - 2) * 2)] {
        let s = scene("3 Island; Doubler", "").hand(A, "Jace, the Perfected Mind");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Jace, the Perfected Mind").pass().pass().replace(A, first);
        assert_eq!(loyalty(&s), n, "{first}");
    }
}
// Only as it enters: counters it gets later are what they are. [CR 702.150a]
#[test]
fn compleated_later() {
    let mut s = jace("3 Island", "");
    s.activate_nth("Jace, the Perfected Mind", 0);
    if s.decision().reason == Reason::Targets {
        s.select(&[]);
    }
    assert_eq!(loyalty(&s), 4);
}

// ---- Epic ----

// No more spells, but copies of this one in each of their upkeeps, without epic and with new
// targets if they like. [CR 702.50a, 702.50b]
#[test]
fn epic() {
    let s = scene("", "").hand(A, "Saga; Kill; Freebie").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Saga", "B").resolve();
    assert_eq!(s.life(B), 18);
    assert!(!s.offers("Freebie"));
    s.to_turn(B, Upkeep);
    assert!(s.stack().is_empty());
    for (turn, life) in [(1, 16), (2, 14)] {
        s.to_turn(A, Upkeep);
        assert_eq!(s.stack().len(), 1, "one trigger in turn {turn}");
        s.pass().pass();
        if s.decision().reason != Reason::Priority {
            s.target(&["B"]);
        }
        let copy = s.stack()[0].clone();
        assert_eq!(copy, "Saga");
        let id = s.game.zone(Zone::Stack, A)[0];
        assert!(!s.game.chars(id).with(Keyword::Epic));
        s.resolve();
        assert!(s.stack().is_empty());
        assert_eq!(s.life(B), life);
        s.to_turn(B, Upkeep);
    }
}
// A real one: an enchantment every turn. [CR 702.50a]
#[test]
fn enduring_ideal() {
    let s = Scenario::new().battlefield(A, "7 Plains").hand(A, "Enduring Ideal");
    let s = s.library(A, "5 Forest; 3 Glorious Anthem; 5 Forest").library(B, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Enduring Ideal").pass().pass().select(&["Glorious Anthem#1"]);
    s.to_turn(B, Upkeep).to_turn(A, Upkeep).resolve().pass().pass();
    s.select(&["Glorious Anthem#1"]);
    let n = s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Glorious Anthem").count();
    assert_eq!(n, 2);
}

// ---- Aura swap ----

// The other Aura is attached to what this one was attached to. [CR 702.65a, 701.12e]
#[test]
fn aura_swap() {
    let s = scene("3 Island; Hill Giant; Arcanum Wings (on Hill Giant)", "").hand(A, "Big Coat");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Arcanum Wings").pay().pass().pass().select(&["Big Coat"]);
    assert_eq!(pt(&s, "Hill Giant"), (6, 6));
    assert!(!s.game.chars(s.permanent("Hill Giant")).has(Keyword::Flying));
    let coat = s.permanent("Big Coat");
    let giant: Entity = s.permanent("Hill Giant").into();
    assert_eq!(s.game.object(coat).unwrap().attached, Some(giant));
    assert_eq!(s.names(A, Zone::Hand), ["Arcanum Wings"]);
}
// The only Aura can't enchant that creature. [CR 702.65b, 702.65b#1]
#[test]
fn an_aura_that_does_not_fit() {
    let s = scene("3 Island; Hill Giant; Arcanum Wings (on Hill Giant)", "").hand(A, "Green Coat");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Arcanum Wings").pay().pass().pass();
    if s.decision().reason != Reason::Priority {
        s.select(&["Green Coat"]);
    }
    assert_eq!(s.names(A, Zone::Hand), ["Green Coat"]);
    assert!(s.game.chars(s.permanent("Hill Giant")).has(Keyword::Flying));
}
// Its owner is another player. [CR 702.65b, 702.65b#2, 701.12d]
#[test]
fn an_aura_of_somebody_else() {
    let s = scene("3 Island; Hill Giant", "Arcanum Wings (on Hill Giant)");
    let mut s = s.hand(A, "Big Coat; Steal").start(A, PrecombatMain);
    s.cast_at(A, "Steal", "Arcanum Wings").resolve();
    s.activate("Arcanum Wings").pay().pass().pass();
    if s.decision().reason != Reason::Priority {
        s.select(&["Big Coat"]);
    }
    assert_eq!(s.names(A, Zone::Hand), ["Big Coat"]);
    assert_eq!(pt(&s, "Hill Giant"), (3, 3));
}

// ---- Bestow ----

/// Cast it bestowed on this creature, up to where it is on the stack.
fn bestow<'a>(s: &'a mut Play, card: &str, on: &str) -> &'a mut Play {
    s.cast_bestowed(A, card);
    if s.decision().reason == Reason::Targets {
        s.target(&[on]);
    }
    s.pay()
}
fn types_of(s: &Play, name: &str) -> (bool, bool) {
    let id = s.game.stack().first().copied();
    let id = id.unwrap_or_else(|| s.permanent(name));
    (s.game.chars(id).is(CardType::Creature), s.game.chars(id).is_aura())
}
// It is an Aura spell, not a creature spell, and becomes an Aura.
// [CR 702.103a, 702.103b]
#[test]
fn bestowed() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    assert_eq!(types_of(&s, "Boon Satyr"), (false, true));
    let c = s.game.chars(s.game.stack()[0]);
    // It has no creature types left, but the same mana cost, and until it is a permanent the
    // power that is printed on it. [CR 208.3]
    assert_eq!((c.subtypes.len(), c.power, c.mana_value(0)), (1, Some(4), 3));
    s.resolve();
    assert_eq!(s.game.chars(s.permanent("Boon Satyr")).power, None);
    assert_eq!(types_of(&s, "Boon Satyr"), (false, true));
    assert_eq!(pt(&s, "Hill Giant"), (7, 5));
}
// Or it is an ordinary creature. [CR 702.103a]
#[test]
fn not_bestowed() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr");
    let mut s = s.start(A, PrecombatMain);
    // Its bestow cost isn't offered for that.
    s.cast(A, "Boon Satyr").resolve();
    assert_eq!(types_of(&s, "Boon Satyr"), (true, false));
    assert_eq!((pt(&s, "Boon Satyr"), pt(&s, "Hill Giant")), ((4, 2), (3, 3)));
}
// Without a creature to enchant or the mana, it can't be. [CR 702.103b, 601.2c]
#[test]
fn nothing_to_bestow_it_on() {
    for (mine, bestowed, cast) in [
        ("5 Forest", false, true),
        ("3 Forest; Hill Giant", false, true),
        ("5 Forest; Hill Giant", true, true),
    ] {
        let s = scene(mine, "").hand(A, "Boon Satyr").start(A, PrecombatMain);
        assert_eq!(s.offers_as("Boon Satyr", Form::Bestowed), bestowed, "{mine}");
        assert_eq!(s.offers("Boon Satyr"), cast, "{mine}");
    }
}
// Only what it is when bestowed matters for whether it can be cast like that.
// [CR 702.103d, 702.103d#1]
#[test]
fn bestowed_under_aether_storm() {
    let s = scene("5 Forest; Hill Giant; Storm", "").hand(A, "Boon Satyr");
    let s = s.start(A, PrecombatMain);
    assert!(!s.offers("Boon Satyr"));
    assert!(s.offers_as("Boon Satyr", Form::Bestowed));
}
// [CR 702.103d, 702.103d#2]
#[test]
fn bestowed_from_the_library() {
    let s = Scenario::new().battlefield(A, "5 Forest; Garruk's Horde");
    let s = s.library(A, "Boon Satyr; 5 Forest").library(B, "5 Forest");
    let s = s.start(A, PrecombatMain);
    assert!(s.offers("Boon Satyr"));
    assert!(!s.offers_as("Boon Satyr", Form::Bestowed));
}
// It can't be cast for another alternative cost as well. [CR 702.103a, 118.9a]
#[test]
fn bestowing_is_the_only_alternative() {
    let s = scene("5 Forest; Hill Giant; Fists", "").hand(A, "Boon Satyr");
    let mut s = s.start(A, PrecombatMain);
    s.cast_bestowed(A, "Boon Satyr");
    if s.decision().reason == Reason::Targets {
        s.target(&["Hill Giant"]);
    }
    s.expects(A, Reason::ManaAbilities).pay().resolve();
    assert_eq!(s.game.battlefield().iter().filter(|o| s.tapped(&s.name(**o))).count(), 5);
}
// A copy of the spell is bestowed too, and so is the token. [CR 702.103c]
#[test]
fn a_copy_is_bestowed() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr; Copycat");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.cast_at(A, "Copycat", "Boon Satyr").resolve();
    assert_eq!(s.stack().len(), 2);
    let both: Vec<_> = s.game.stack().iter().map(|o| s.game.chars(*o).is_aura()).collect();
    assert_eq!(both, [true, true]);
    s.resolve().resolve();
    assert_eq!(pt(&s, "Hill Giant"), (11, 7));
}
// If the target is gone, it goes on as a creature spell. [CR 702.103e, 608.3b]
#[test]
fn bestowed_on_nothing() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr; Kill");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.cast_at(A, "Kill", "Hill Giant").resolve().resolve();
    assert_eq!(types_of(&s, "Boon Satyr"), (true, false));
    assert_eq!(pt(&s, "Boon Satyr"), (4, 2));
    assert_eq!(s.game.chars(s.permanent("Boon Satyr")).subtypes.len(), 1);
}
// When the creature leaves, it becomes a creature instead of going to the graveyard. It can
// attack if it has been there since the turn began. [CR 702.103f, 704.5m, 302.6]
#[test]
fn the_bestowed_creature_leaves() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr").hand(B, "Kill");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.resolve().to_turn(B, Upkeep).to_turn(A, Upkeep);
    s.cast_at(B, "Kill", "Hill Giant").resolve();
    let satyr = s.permanent("Boon Satyr");
    assert_eq!(types_of(&s, "Boon Satyr"), (true, false));
    assert_eq!(s.game.object(satyr).unwrap().attached, None);
    s.to(DeclareAttackers).attack(&["Boon Satyr"]).to(CombatDamage);
    assert_eq!(s.life(B), 16);
}
// The same if the creature can't be enchanted any more. [CR 702.103f]
#[test]
fn bestowed_on_something_illegal() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr; Petrify");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.resolve().cast_at(A, "Petrify", "Hill Giant").resolve();
    assert_eq!(types_of(&s, "Boon Satyr"), (true, false));
}
// If it phases in and what it was attached to is gone. [CR 702.103g, 702.26i]
#[test]
fn bestowed_and_phased_in() {
    let s = scene("5 Forest; Hill Giant", "").hand(A, "Boon Satyr; Fade; Kill");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.resolve().cast_at(A, "Fade", "Boon Satyr").resolve();
    s.cast_at(A, "Kill", "Hill Giant").resolve();
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    assert_eq!(types_of(&s, "Boon Satyr"), (true, false));
}
// One that is copied on the battlefield or enters without being cast is a creature.
// [CR 702.103b, 707.2]
#[test]
fn a_clone_is_not_bestowed() {
    let s = scene("5 Forest; 4 Island; Hill Giant", "").hand(A, "Boon Satyr; Mirror");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Boon Satyr", "Hill Giant");
    s.resolve().cast_at(A, "Mirror", "Boon Satyr").resolve();
    let all = s.game.battlefield().iter();
    let satyrs = all.filter(|o| s.name(**o) == "Boon Satyr");
    let mut auras: Vec<_> = satyrs.map(|o| s.game.chars(*o).is_aura()).collect();
    auras.sort_unstable();
    assert_eq!(auras, [false, true]);
}
// The other real ones. [CR 702.103b]
#[test]
fn siren_and_dryad() {
    let s = scene("7 Island; 4 Forest", "Hill Giant").hand(A, "Hypnotic Siren; Leafcrown Dryad");
    let mut s = s.start(A, PrecombatMain);
    bestow(&mut s, "Hypnotic Siren", "Hill Giant").resolve();
    let giant = s.permanent("Hill Giant");
    assert_eq!(s.game.object(giant).unwrap().controller, Some(A));
    bestow(&mut s, "Leafcrown Dryad", "Hill Giant").resolve();
    assert_eq!(pt(&s, "Hill Giant"), (6, 6));
    assert!(s.game.chars(giant).has(Keyword::Reach) && s.game.chars(giant).has(Keyword::Flying));
}

// ---- Splice ----

fn splice<'a>(s: &'a mut Play, card: &str) -> &'a mut Play {
    s.expects(A, Reason::Splice);
    let is = |c: &&Choice| matches!(c, Choice::Splice(o) if s.name(*o) == card);
    let c = s.options().iter().find(is).copied().unwrap_or_else(|| panic!("no {card}"));
    s.choose(c)
}
// The spell does what it says and then what the card says, for its splice cost too. The card
// stays in the hand, and everybody has seen it.
// [CR 612.10, 702.47a, 702.47b, 601.2b]
#[test]
fn splicing() {
    let s = scene("2 Island; Mountain", "").hand(A, "Reach Through Mists; Glacial Ray");
    let mut s = s.start(A, PrecombatMain);
    let ray = s.find(Zone::Hand, A, "Glacial Ray");
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Glacial Ray").target(&["B"]).pay();
    assert!(s.game.object(ray).unwrap().known_by.contains(B));
    s.resolve();
    // It has drawn a card, and the other is still there.
    assert_eq!((s.names(A, Zone::Hand).len(), s.life(B)), (2, 18));
    assert_eq!(s.names(A, Zone::Graveyard), ["Reach Through Mists"]);
    let tapped = s.game.battlefield().iter().filter(|o| s.game.object(**o).unwrap().tapped);
    assert_eq!(tapped.count(), 3);
}
// Not without the mana for both, not onto something else, and it is up to the player.
// [CR 702.47a, 118.8b]
#[test]
fn what_can_be_spliced() {
    for (lands, card, offered) in [
        ("3 Island; Mountain", "Reach Through Mists", true),
        ("Island; Mountain", "Reach Through Mists", false),
        ("3 Island; Mountain", "Opt", false),
    ] {
        let s = scene(lands, "").hand(A, &format!("{card}; Glacial Ray"));
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, card);
        assert_eq!(s.decision().reason == Reason::Splice, offered, "{lands} {card}");
        if offered {
            s.choose(Choice::Done).pay().resolve();
            assert_eq!(s.life(B), 20);
        }
    }
}
// The spell deals the damage, and it is still blue. [CR 702.47c, 702.47c#1]
#[test]
fn a_blue_glacial_ray() {
    let s = scene("3 Island; Mountain", "Guard").hand(A, "Reach Through Mists; Glacial Ray");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Glacial Ray").target(&["Guard"]).pay();
    let c = s.game.chars(s.game.stack()[0]);
    assert_eq!((&*c.name, c.mana_value(0)), ("Reach Through Mists", 1));
    assert_eq!(c.colors, [Color::Blue].into_iter().collect());
    s.resolve();
    assert_eq!(s.damage("Guard"), 2);
}
// Not if there is nothing to choose for it. [CR 702.47b]
#[test]
fn no_target_for_the_spliced_text() {
    let s = scene("Island; 2 Mountain", "").hand(A, "Reach Through Mists; Torrent of Stone");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists").expects(A, Reason::ManaAbilities);
}
// Several cards, in the order chosen, each once, and for something else than mana.
// [CR 702.47a, 702.47b, 702.47d]
#[test]
fn splicing_several() {
    let s = scene("3 Island; 2 Mountain", "Hill Giant");
    let s = s.hand(A, "Reach Through Mists; Glacial Ray; Torrent of Stone; Evermind");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Torrent of Stone");
    assert_eq!(s.options().len(), 2 + 1, "each only once");
    splice(&mut s, "Evermind");
    let spell = s.game.stack()[0];
    s.choose(Choice::Done).target(&["Hill Giant"]).pay();
    let draws = |b: &Arc<Body>| b.targets.is_empty();
    let all: Vec<_> = s.game.chars(spell).spells().iter().map(draws).collect();
    assert_eq!(all, [true, false, true]);
    s.resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 3 + 2);
    assert_eq!(s.names(A, Zone::Graveyard).len(), 1 + 2);
}
// If all targets are illegal, nothing happens, not even what has none. [CR 702.47d, 608.2b]
#[test]
fn a_spliced_target_is_gone() {
    let s = scene("3 Island; Mountain", "Hill Giant");
    let s = s.hand(A, "Reach Through Mists; Glacial Ray; Kill");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Glacial Ray").target(&["Hill Giant"]).pay();
    s.cast_at(A, "Kill", "Hill Giant").resolve().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Glacial Ray"]);
}
// The card can be discarded for the spell it is spliced onto, or be cast later.
// [CR 702.47a#1]
#[test]
fn a_spliced_card_is_discarded() {
    let s = scene("2 Mountain", "").hand(A, "Bargain; Glacial Ray");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Bargain");
    splice(&mut s, "Glacial Ray").target(&["B"]).pay();
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 18));
    assert_eq!(s.names(A, Zone::Graveyard).len(), 2);
    let s = scene("3 Island; 3 Mountain", "").hand(A, "Reach Through Mists; Glacial Ray");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Glacial Ray").target(&["B"]).pay().resolve();
    s.cast_at(A, "Glacial Ray", "B").resolve();
    assert_eq!(s.life(B), 16);
}
// The text is gone when the spell has left the stack. [CR 612.10, 702.47e]
#[test]
fn splice_changes_are_lost() {
    let s = scene("3 Island; Mountain", "").hand(A, "Reach Through Mists; Glacial Ray; Nope");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Reach Through Mists");
    splice(&mut s, "Glacial Ray").target(&["B"]).pay();
    s.cast_at(A, "Nope", "Reach Through Mists").resolve();
    let card = s.find(Zone::Graveyard, A, "Reach Through Mists");
    assert_eq!(s.game.chars(card).spells().len(), 1);
}
// Copies have the spliced text, by the rulings for Everdream and Fork. [CR 707.10, 702.47c]
#[test]
fn copying_a_spliced_spell() {
    for how in ["Copycat", "Fork"] {
        let s = scene("3 Island; 4 Mountain", "");
        let s = s.hand(A, &format!("Reach Through Mists; Glacial Ray; {how}"));
        let mut s = s.start(A, PrecombatMain);
        s.begin_cast(A, "Reach Through Mists");
        splice(&mut s, "Glacial Ray").target(&["B"]).pay();
        s.cast_at(A, how, "Reach Through Mists").pass().pass();
        while s.decision().reason != Reason::Priority {
            s.target(&["B"]);
        }
        s.resolve().resolve();
        assert_eq!((s.life(B), s.names(A, Zone::Hand).len()), (16, 3), "{how}");
    }
}
// Onto other spells than Arcane ones, even one that is cast without paying. [CR 702.47a, 118.9d]
#[test]
fn everdream() {
    let s = scene("Mountain; 3 Island", "").hand(A, "Shock; Everdream");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Shock");
    splice(&mut s, "Everdream").target(&["B"]).pay().resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Hand).len()), (18, 2));
}

// ---- Assist ----

fn binox(mine: &str, theirs: &str) -> Play {
    let s = scene(mine, theirs).hand(A, "Charging Binox").start(A, PrecombatMain);
    let mut s = s;
    s.begin_cast(A, "Charging Binox").expects(A, Reason::WhoAssists);
    s
}
fn tap_for(s: &mut Play, p: PlayerId, reason: Reason, n: usize) {
    for _ in 0..n {
        s.expects(p, reason);
        let c = s.options()[0];
        s.choose(c);
    }
}
// The other player taps lands first, and then pays before the caster does.
// [CR 702.132a, 601.2g, 601.2h]
#[test]
fn assist() {
    let mut s = binox("4 Forest", "6 Plains");
    s.choose(Choice::Player(B));
    tap_for(&mut s, B, Reason::AssistMana, 5);
    s.choose(Choice::Done);
    tap_for(&mut s, A, Reason::ManaAbilities, 4);
    s.choose(Choice::Pay);
    // As much of it as they like: they keep one.
    tap_for(&mut s, B, Reason::Assist, 4);
    s.choose(Choice::Done);
    while s.decision().reason == Reason::SpendMana {
        let c = s.options()[0];
        s.choose(c);
    }
    assert_eq!(s.game.player(B).mana.len(), 1);
    assert!(s.game.player(A).mana.is_empty());
    s.resolve();
    assert_eq!(s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Charging Binox").count(), 1);
}
// Not for the colored part. [CR 702.132a]
#[test]
fn assist_pays_only_generic_mana() {
    let s = scene("4 Island", "9 Forest").hand(A, "Charging Binox").start(A, PrecombatMain);
    assert!(!s.offers("Charging Binox"));
    let s = scene("Forest", "7 Forest").hand(A, "Charging Binox").start(A, PrecombatMain);
    assert!(s.offers("Charging Binox"));
    let s = scene("Forest", "6 Forest").hand(A, "Charging Binox").start(A, PrecombatMain);
    assert!(!s.offers("Charging Binox"));
}
// They needn't help, and then the spell is taken back. What each player tapped for is theirs
// to undo. [CR 702.132a, 734.1]
#[test]
fn help_that_does_not_come() {
    let mut s = binox("4 Forest", "6 Plains");
    s.choose(Choice::Player(B));
    tap_for(&mut s, B, Reason::AssistMana, 4);
    s.choose(Choice::Done);
    tap_for(&mut s, A, Reason::ManaAbilities, 4);
    s.choose(Choice::Pay).expects(B, Reason::Assist).choose(Choice::Done);
    let mut asked = vec![];
    while s.decision().reason == Reason::UndoMana {
        asked.push(s.decision().player);
        let undo = s.options()[0];
        s.choose(undo);
    }
    assert_eq!([A, B].map(|p| asked.iter().filter(|q| **q == p).count()), [4, 4]);
    assert!(s.stack().is_empty());
    assert_eq!(s.names(A, Zone::Hand), ["Charging Binox"]);
    assert!(s.game.player(B).mana.is_empty() && !s.tapped("Plains"));
}
// Nobody has to be chosen. [CR 702.132a]
#[test]
fn without_assistance() {
    let mut s = binox("8 Forest", "6 Plains");
    s.choose(Choice::Done).pay().resolve();
    assert!(!s.tapped("Plains"));
    let s = scene("6 Plains", "2 Plains; Hill Giant").hand(A, "Play of the Game");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Play of the Game").choose(Choice::Player(B)).pay().resolve();
    assert_eq!(s.names(B, Zone::Battlefield).iter().filter(|n| *n == "Hill Giant").count(), 0);
}
// What the other player could do with cards in their hand is no secret given away by what is
// offered. [CR 702.132a]
#[test]
fn hidden_help() {
    let offers = |hand| {
        let s = scene("Forest", "6 Forest").hand(A, "Charging Binox").hand(B, hand);
        s.start(A, PrecombatMain).offers("Charging Binox")
    };
    assert_eq!(offers("Spirit Guide"), offers("Hill Giant"));
}
// The caster's own mana is no help, and isn't counted twice. [CR 702.132a]
#[test]
fn assisting_oneself() {
    let s = scene("4 Forest", "3 Forest").hand(A, "Charging Binox").start(A, PrecombatMain);
    assert!(!s.offers("Charging Binox"));
    let s = binox("4 Forest", "4 Forest");
    assert_eq!(s.options(), [Choice::Player(B), Choice::Done]);
}
// Mana of several colors is spent one by one, and no more of it than the spell needs.
// [CR 702.132a]
#[test]
fn assisting_with_several_colors() {
    let mut s = binox("Forest", "3 Island; 6 Plains");
    s.choose(Choice::Player(B));
    tap_for(&mut s, B, Reason::AssistMana, 9);
    tap_for(&mut s, A, Reason::ManaAbilities, 1);
    s.choose(Choice::Pay);
    tap_for(&mut s, B, Reason::Assist, 7);
    while s.decision().reason == Reason::SpendMana {
        let c = s.options()[0];
        s.choose(c);
    }
    s.expects(A, Reason::Priority);
    // Whichever they spent first, they had 9 and spent 7.
    assert_eq!((s.stack(), s.game.player(B).mana.len()), (vec!["Charging Binox".into()], 2));
}
