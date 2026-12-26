//! Rules that don't belong to one keyword or one section.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, CounterKind, ManaType, ObjId, PlayerId},
};

const CARDS: &str = r#"[
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [DestroyForGood(Target(0))])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Counter(Target(0))])]),
  (name: "Fork It", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Hammer", types: [Artifact], subtypes: ["Equipment"], abilities: [
    Named(word: Equip, cost: [Mana("{0}")])]),
  (name: "Blank", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Artifact)])],
      effects: [Lasting(what: Target(0), does: [LoseAbilities], until: Forever)])]),
  (name: "Hone", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [PutCounters(kind: "hone", on: Target(0))])]),
  (name: "Third Time", types: [Enchantment], abilities: [
    Activated(cost: [Mana("{0}")], body: (effects: [
      If(cond: Compare(TimesResolved, Eq, N(3)), then: [Reflexive(body: (
        targets: [(what: [Player])], effects: [LoseLife(who: Target(0), amount: N(5))]))]),
      GainLife(who: You, amount: N(1))])),
    Activated(cost: [Mana("{0}")], body: (effects: [LoseLife(who: You, amount: N(1))]))]),
  (name: "Sure Thing", types: [Creature], power: 1, toughness: 1, mana_cost: "{0}", abilities: [
    Triggered(when: Moves(what: [This], to: Battlefield), body: (
      targets: [(what: [Opponent])], uncounterable: true,
      effects: [LoseLife(who: Target(0), amount: N(2))]))]),
  (name: "Four Winds", types: [Enchantment], abilities: [
    Triggered(when: AnyOf([Does(act: Scry, who: You), Does(act: Surveil, who: You)]),
      body: (effects: [If(cond: HasDone(You, [Scry, Surveil]),
        then: [GainLife(who: You, amount: N(5))])]))]),
  (name: "Look", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Scry, count: N(1))])]),
  (name: "Dig", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Surveil, count: N(1))])]),
  (name: "Duress", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [In(Graveyard), Type(Creature)])],
      effects: [Move(what: Target(0), to: Battlefield, under: You)])]),
  (name: "Coat", mana_cost: "{0}", types: [Enchantment], subtypes: ["Aura"], abilities: [
    Enchant([Type(Creature)])]),
  (name: "Bear Tribute", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Discard(what: [Type(Creature)])]),
    Spell(effects: [GainLife(who: You, amount: N(5))])]),
  (name: "Toll", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Mana("{1}")]), Spell(effects: [GainLife(who: You, amount: N(5))])]),
  (name: "Tithe", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Life(N(1))]), Spell(effects: [Draw(who: You)])]),
  (name: "Burial", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Exile(what: [In(Graveyard), OwnedBy(You), Type(Creature)])]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Forgetting", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Exile(what: [In(Hand), OwnedBy(You), Type(Creature)])]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Lapse", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([Exile(what: [In(Hand), OwnedBy(You), Other])]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Either Beast", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([OneOf([[Discard(what: [Type(Creature)])],
      [Exile(what: [In(Hand), OwnedBy(You), Type(Creature)])]])]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Beast or Blood", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    AdditionalCost([OneOf([[Discard(what: [Type(Creature)])], [Life(N(1))]])]),
    Spell(effects: [Draw(who: You)])]),
  (name: "Blow", mana_cost: "{4}{G}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Artifact)])], effects: [Destroy(Target(0))])]),
  (name: "Rally", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [NextSpell(does: [Gain([Keyword(Convoke)])])])]),
  (name: "Spark", mana_cost: "{4}{R}", types: [Creature], subtypes: ["Elemental"],
    power: 1, toughness: 1, abilities: []),
  (name: "Watcher", mana_cost: "{4}{W}", types: [Creature], power: 1, toughness: 1),
  (name: "Pile Maker", types: [Enchantment], abilities: [
    Activated(cost: [Mana("{0}")], body: (effects: [
      Move(what: Top(count: N(3)), to: Exile, face_down: ())]))]),
  (name: "Open Pile", types: [Enchantment], abilities: [
    Activated(cost: [Mana("{0}")], body: (effects: [
      Move(what: Top(count: N(3)), to: Exile)]))]),
  (name: "Hex", types: [Enchantment], abilities: [
    PlayersHave(have: [Keyword(Hexproof)],
      only_if: Exists([Type(Creature), ControlledBy(You), Power(Ge, N(4))]))]),
  (name: "Swell", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])],
      effects: [Lasting(what: Target(0), does: [Boost(power: N(3))])])]),
]"#;

fn scene(mine: &str, hand: &str) -> Scenario {
    let s = Scenario::new().define(CARDS).battlefield(A, mine).hand(A, hand);
    s.library(A, "20 Plains").library(B, "20 Plains")
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
fn count(s: &Play, p: PlayerId, name: &str) -> usize {
    s.names(p, Zone::Battlefield).iter().filter(|n| *n == name).count()
}
fn counters(s: &Play, name: &str, kind: &str) -> u32 {
    let o = s.game.object(s.permanent(name)).unwrap();
    o.counters.get(&CounterKind::new(kind)).copied().unwrap_or(0)
}
fn all(s: &Play, name: &str) -> Vec<ObjId> {
    let there = s.game.battlefield().iter().copied();
    there.filter(|o| s.name(*o) == name).collect()
}

// ---- Before the game ----

// "Any time you could mulligan": at the time they would declare it, also after a mulligan, and
// then they still declare whether they take one. [CR 103.5b]
#[test]
fn serum_powder() {
    let s = Scenario::with(|c| c.first = First::Player(A)).library(A, "40 Serum Powder");
    let mut s = s.library(B, "40 Plains").new_game();
    s.expects(A, Reason::CouldMulligan);
    let mut kept = s.clone();
    let powder = s.options()[0];
    s.choose(powder);
    assert_eq!(s.names(A, Zone::Exile).len(), 7);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    s.expects(A, Reason::CouldMulligan).choose(Choice::Done);
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, false);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);

    // Declining isn't a mulligan either.
    kept.choose(Choice::Done).yes_no(A, Reason::Mulligan, false);
    kept.yes_no(B, Reason::Mulligan, false).expects(A, Reason::Priority);
    assert_eq!((kept.names(A, Zone::Hand).len(), kept.names(A, Zone::Exile).len()), (7, 0));
}
// Whoever takes a mulligan is asked again, with the new hand. [CR 103.5b, 103.5]
#[test]
fn serum_powder_after_a_mulligan() {
    let s = Scenario::with(|c| c.first = First::Player(A)).library(A, "40 Serum Powder");
    let mut s = s.library(B, "40 Plains").new_game();
    s.expects(A, Reason::CouldMulligan).choose(Choice::Done).yes_no(A, Reason::Mulligan, true);
    s.yes_no(B, Reason::Mulligan, false).select(&["Serum Powder"]);
    s.expects(A, Reason::CouldMulligan);
    let powder = s.options()[0];
    s.choose(powder);
    // As many as were exiled: six. It could be done again with each of the new ones.
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(A, Zone::Exile).len()), (6, 6));
    assert_eq!(s.expects(A, Reason::CouldMulligan).options().len(), 7);
}

// ---- Tokens and counters ----

// [CR 111.10m]
#[test]
fn a_royal_role() {
    let mut s =
        scene("Memnite; Forest", "Royal Treatment; Kill").hand(B, "Kill").start(A, PrecombatMain);
    s.cast_at(A, "Royal Treatment", "Memnite").pay().resolve();
    assert_eq!(pt(&s, "Memnite"), (2, 2));
    s.to_turn(B, PrecombatMain);
    s.cast_at(B, "Kill", "Memnite");
    assert_eq!(s.stack().len(), 2, "ward");
    s.pass().pass(); // B has no mana to pay {1}.
    assert_eq!((s.stack().len(), count(&s, A, "Memnite")), (0, 1));
}
// [CR 111.10w]
#[test]
fn vibranium() {
    let mut s = scene("4 Plains", "Shuri's Fabricator").start(A, PrecombatMain);
    s.cast(A, "Shuri's Fabricator").pay().resolve().resolve();
    let tokens = all(&s, "Vibranium Token");
    assert_eq!(tokens.len(), 2);
    let c = s.game.chars(tokens[0]);
    assert!(c.types.contains(CardType::Artifact) && c.colors.is_empty());
    assert!(c.has(Keyword::Indestructible) && s.tapped("Vibranium Token"));
    s.to_turn(B, Upkeep).to_turn(A, PrecombatMain);
    s.activate("Vibranium Token");
    assert_eq!(s.mana(A), [ManaType::Colorless]);
}
// The counter does it, not an ability of the Equipment. [CR 122.1j]
#[test]
fn hone_counters() {
    let mut s = scene("Hammer; Memnite; Gray Ogre; 2 Mountain", "Dwalin, Weaponmaster; Blank")
        .start(A, PrecombatMain);
    s.activate("Hammer").target(&["Memnite"]).resolve();
    s.cast(A, "Dwalin, Weaponmaster").pay().resolve().resolve();
    assert_eq!((counters(&s, "Hammer", "hone"), pt(&s, "Memnite")), (1, (2, 1)));
    s.cast_at(A, "Blank", "Hammer").resolve();
    assert_eq!(pt(&s, "Memnite"), (2, 1));
    assert_eq!(pt(&s, "Gray Ogre"), (2, 2));
}
// Only on an Equipment, for what that is attached to. [CR 122.1j]
#[test]
fn hone_counters_elsewhere() {
    let mut s = scene("Memnite; Hammer; Gray Ogre", "3 Hone").start(A, PrecombatMain);
    s.cast_at(A, "Hone", "Memnite").resolve();
    assert_eq!(pt(&s, "Memnite"), (1, 1));
    s.cast_at(A, "Hone", "Hammer").resolve().cast_at(A, "Hone", "Hammer").resolve();
    s.activate("Hammer").target(&["Gray Ogre"]).resolve();
    assert_eq!(pt(&s, "Gray Ogre"), (4, 2));
    s.activate("Hammer").target(&["Memnite"]).resolve();
    assert_eq!((pt(&s, "Gray Ogre"), pt(&s, "Memnite")), ((2, 2), (3, 1)));
}

// ---- How often an ability has resolved ----

// Copies count, those countered don't, and only the third time is the third. [CR 603.7h]
#[test]
fn ashling() {
    let mut s = scene("Ashling the Pilgrim; Hill Giant; 8 Mountain", "Hush; Fork It")
        .start(A, PrecombatMain);
    s.activate("Ashling the Pilgrim").pay();
    s.cast_at(A, "Fork It", "Ashling the Pilgrim ability").resolve();
    s.resolve().resolve();
    assert_eq!(pt(&s, "Ashling the Pilgrim"), (3, 3));
    s.activate("Ashling the Pilgrim").pay();
    s.cast_at(A, "Hush", "Ashling the Pilgrim ability").resolve();
    assert!(s.stack().is_empty());
    s.activate("Ashling the Pilgrim").pay().resolve();
    // Three counters, so three damage to everything.
    assert_eq!((s.life(A), s.life(B)), (17, 17));
    assert_eq!((count(&s, A, "Ashling the Pilgrim"), count(&s, A, "Hill Giant")), (0, 0));
}
// "When this resolves for the third time" triggers once, during that resolution, and each
// ability counts for itself, each turn. [CR 603.7h, 608.2p]
#[test]
fn the_third_time() {
    let mut s = scene("Third Time", "").start(A, PrecombatMain);
    s.activate_nth("Third Time", 1).resolve();
    s.activate_nth("Third Time", 0).resolve().activate_nth("Third Time", 0).resolve();
    assert_eq!((s.life(A), s.stack().len()), (21, 0));
    s.activate_nth("Third Time", 0).resolve();
    // All of it has been done before it triggers.
    assert_eq!(s.life(A), 22);
    s.target(&["B"]).resolve();
    assert_eq!(s.life(B), 15);
    s.activate_nth("Third Time", 0).resolve();
    assert!(s.stack().is_empty());
    s.to_turn(B, Upkeep).priority(A);
    s.activate_nth("Third Time", 0).resolve();
    assert!(s.stack().is_empty());
}
// Whether all of them have happened this turn, no matter whether it triggered then.
// [CR 603.1b]
#[test]
fn both_this_turn() {
    let mut s = scene("Four Winds", "2 Look; Dig").start(A, PrecombatMain);
    let done = |s: &mut Play| {
        while let Kind::Select { from, min, .. } = &s.decision().kind {
            let some = from[..*min].to_vec();
            s.answer(Answer::Select(some));
        }
    };
    s.cast(A, "Look").pass().pass();
    done(&mut s);
    s.resolve();
    assert_eq!(s.life(A), 20);
    s.cast(A, "Dig").pass().pass();
    done(&mut s);
    s.resolve();
    assert_eq!(s.life(A), 25);
    s.to_turn(B, Upkeep).to_turn(A, PrecombatMain);
    s.cast(A, "Look").pass().pass();
    done(&mut s);
    s.resolve();
    assert_eq!(s.life(A), 25);
}

// ---- Triggered abilities ----

// [CR 603.1a]
#[test]
fn a_trigger_that_cant_be_countered() {
    let mut s = scene("", "Sure Thing; Hush").start(A, PrecombatMain);
    s.cast(A, "Sure Thing").pass().pass().target(&["B"]);
    s.cast_at(A, "Hush", "Sure Thing ability").resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 18));
}
// "When you pay this cost one or more times": once, however often it was paid.
// [CR 603.12a]
#[test]
fn primal_adversary() {
    let mut s = scene("7 Forest", "Primal Adversary").start(A, PrecombatMain);
    s.cast(A, "Primal Adversary").pay().resolve().pass().pass();
    s.expects(A, Reason::HowOften);
    assert_eq!(s.decision().kind, Kind::Number { min: 0, max: 2 });
    let mut none = s.clone();
    s.answer(Answer::Number(2)).pay();
    assert_eq!(s.candidates().len(), 7);
    let lands: Vec<_> = all(&s, "Forest").into_iter().take(2).map(Entity::Object).collect();
    s.answer(Answer::Select(lands));
    assert_eq!(s.stack().len(), 1);
    assert_eq!(pt(&s, "Primal Adversary"), (4, 3));
    s.resolve();
    assert_eq!(pt(&s, "Primal Adversary"), (6, 5));
    let wolves = all(&s, "Forest").into_iter().filter(|o| {
        let c = s.game.chars(*o);
        c.types.contains(CardType::Creature) && c.types.contains(CardType::Land)
    });
    assert_eq!(wolves.count(), 2);
    none.answer(Answer::Number(0));
    assert!(none.stack().is_empty());
    assert_eq!(pt(&none, "Primal Adversary"), (4, 3));
}

// ---- Where abilities work ----

// Everywhere but on the battlefield. [CR 113.6c]
#[test]
fn grist_is_an_insect_elsewhere() {
    let s = scene("3 Swamp; Forest", "Grist, the Hunger Tide; Duress; Kill");
    let mut s = s.graveyard(A, "Grist, the Hunger Tide").start(A, PrecombatMain);
    let is_creature = |s: &Play, o| {
        let c = s.game.chars(o);
        c.types.contains(CardType::Creature) && c.power == Some(1)
    };
    let hand = s.find(Zone::Hand, A, "Grist, the Hunger Tide");
    assert!(is_creature(&s, hand));
    s.cast(A, "Grist, the Hunger Tide").pay();
    assert!(is_creature(&s, s.game.stack()[0]));
    s.resolve();
    let there = s.permanent("Grist, the Hunger Tide");
    let c = s.game.chars(there);
    assert!(!c.types.contains(CardType::Creature) && c.types.contains(CardType::Planeswalker));
    s.cast_at(A, "Kill", "Grist, the Hunger Tide").resolve();
    s.begin_cast(A, "Duress");
    assert_eq!(s.candidates(), ["Grist, the Hunger Tide", "Grist, the Hunger Tide"]);
}
// "Repeat this process", for as long as Insects are milled.
#[test]
fn grist_repeats() {
    let s = Scenario::new().define(CARDS).battlefield(A, "Grist, the Hunger Tide");
    let s = s.library(A, "2 Grist, the Hunger Tide; 10 Plains");
    let mut s = s.start(A, PrecombatMain);
    s.activate_nth("Grist, the Hunger Tide", 0).resolve();
    assert_eq!(count(&s, A, "Insect Token"), 3);
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
    assert_eq!(counters(&s, "Grist, the Hunger Tide", "loyalty"), 3 + 1 + 2);
}

// ---- Linked abilities ----

// "Exiled with it" are the cards that paid for the spell. [CR 607.2q]
#[test]
fn murktide_regent() {
    let s = scene("4 Island", "Murktide Regent").graveyard(A, "Shock; Divination; Plains; Opt");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Murktide Regent");
    // Three cards and four Islands: {5}{U}{U}.
    let cards = ["Shock", "Divination", "Plains"].map(|n| s.find(Zone::Graveyard, A, n));
    while !matches!(s.decision().reason, Reason::Priority) {
        let all = s.options();
        let mana = |c: &&Choice| !matches!(c, Choice::Pay | Choice::Instead(_));
        let instead = |c: &&Choice| matches!(c, Choice::Instead(o) if cards.contains(o));
        let next = match s.decision().reason {
            Reason::SpendMana => all.iter().find(instead).or(all.iter().find(mana)),
            _ => all.iter().find(mana).or(all.first()),
        };
        s.choose(*next.unwrap());
    }
    s.resolve();
    assert_eq!(pt(&s, "Murktide Regent"), (5, 5));
}
// The X chosen for the additional cost. [CR 607.2j, 601.2b]
#[test]
fn skeletal_scrying() {
    let s = scene("4 Swamp", "Skeletal Scrying").graveyard(A, "Plains; Island; Forest");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Skeletal Scrying").x(2).pay();
    s.select(&["Plains", "Forest"]).pay().resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (18, 2));
    assert_eq!(s.names(A, Zone::Graveyard), ["Island", "Skeletal Scrying"]);
}
// [CR 607.2c]
#[test]
fn tetravus() {
    let mut s = scene("Tetravus (3 +1/+1)", "Kill; Coat").start(A, Upkeep);
    let first = |s: &mut Play, n| {
        while !matches!(s.decision().reason, Reason::Priority) || !s.stack().is_empty() {
            if s.decision().reason == Reason::TriggerOrder {
                let c = s.options()[0];
                s.choose(c);
                continue;
            }
            match &s.decision().kind {
                Kind::Number { .. } => s.answer(Answer::Number(n)),
                Kind::Select { .. } => s.answer(Answer::Select(vec![])),
                _ => s.pass(),
            };
        }
    };
    first(&mut s, 2);
    assert_eq!((count(&s, A, "Tetravite Token"), pt(&s, "Tetravus")), (2, (2, 2)));
}
// The tokens know which one they are from. [CR 607.1d, 607.2c]
#[test]
fn saproling_burst() {
    let s = scene("Saproling Burst (7 fade)", "Kill").battlefield(B, "Saproling Burst (3 fade)");
    let mut s = s.start(A, PrecombatMain);
    s.activate("A's Saproling Burst").resolve();
    assert_eq!(pt(&s, "Saproling Token"), (6, 6));
    s.activate("A's Saproling Burst").resolve();
    assert_eq!(pt(&s, "Saproling Token"), (5, 5));
    s.priority(B).activate("B's Saproling Burst").resolve();
    assert_eq!(count(&s, B, "Saproling Token"), 1);
    s.priority(A).cast_at(A, "Kill", "A's Saproling Burst").resolve();
    assert_eq!((count(&s, A, "Saproling Token"), count(&s, B, "Saproling Token")), (0, 1));
}
// The last noted number, noted by either ability. [CR 607.2e]
#[test]
fn sigardas_splendor() {
    let mut s = scene("4 Plains", "Sigarda's Splendor").start(A, PrecombatMain);
    s.cast(A, "Sigarda's Splendor").pay().resolve();
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    let before = s.names(A, Zone::Hand).len();
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), before + 1);
}

// ---- As though, and as it is cast ----

// A sorcery with flashback in another player's graveyard, as though it were in theirs and had
// flash. [CR 609.4a, 609.4a#1]
#[test]
fn shamans_trance() {
    let s = scene("Vedalken Orrery; 6 Mountain", "Shaman's Trance");
    let s = s.graveyard(B, "Faithless Looting; Shock; Forest").battlefield(B, "3 Mountain");
    let mut s = s.start(A, Upkeep);
    assert!(!s.offers("Faithless Looting"));
    s.cast(A, "Shaman's Trance").pay().resolve();
    // Nothing lets them cast Shock from their own graveyard, nor play the land.
    assert!(s.offers("Faithless Looting") && !s.offers("Shock"));
    s.cast(A, "Faithless Looting").pay();
    // Its owner can't, even once they could otherwise.
    assert_eq!(s.stack(), ["Faithless Looting"]);
    s.pass().pass().expects(A, Reason::GraveyardOrder);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { unreachable!() };
    s.answer(Answer::Select(from));
    assert_eq!(s.names(B, Zone::Exile), ["Faithless Looting"]);
}
#[test] // [CR 609.4a]
fn shamans_trance_stops_the_others() {
    let s = scene("3 Mountain", "Shaman's Trance").graveyard(B, "Think Twice");
    let mut s = s.battlefield(B, "3 Island").start(A, PrecombatMain);
    s.priority(B);
    assert!(s.offers("Think Twice"));
    s.pass();
    s.priority(A).cast(A, "Shaman's Trance").pay().resolve().priority(B);
    assert!(!s.offers("Think Twice"));
}
// The spell has evoke from when it is put on the stack, and keeps it when Ashling leaves.
// [CR 610.5, 601.2a]
#[test]
fn ashling_the_limitless() {
    let s = scene("Ashling, the Limitless; 4 Mountain", "Spark; Kill; Watcher");
    let mut s = s.start(A, PrecombatMain);
    // Five mana for its mana cost, but four are enough now.
    assert!(s.offers("Spark") && !s.offers("Watcher"));
    s.cast(A, "Spark").pay();
    s.cast_at(A, "Kill", "Ashling, the Limitless").resolve();
    s.resolve();
    assert_eq!((count(&s, A, "Spark"), s.stack().len()), (1, 1));
    s.resolve();
    assert_eq!(count(&s, A, "Spark"), 0);
}
// Only from their hand. [CR 610.5]
#[test]
fn ashling_the_limitless_elsewhere() {
    let s = scene("4 Mountain", "Spark").start(A, PrecombatMain);
    assert!(!s.offers("Spark"));
    let s = scene("4 Mountain", "Spark").battlefield(B, "Ashling, the Limitless");
    assert!(!s.start(A, PrecombatMain).offers("Spark"));
}
// Without the convoke it is about to gain, they couldn't pay for it. [CR 611.2f, 601.2a]
#[test]
fn the_next_spell_has_convoke() {
    let mut s = scene("3 Memnite; 2 Plains", "Rally; Watcher").start(A, PrecombatMain);
    assert!(!s.offers("Watcher"));
    s.cast(A, "Rally").resolve();
    assert!(s.offers("Watcher"));
}

// ---- "If able" ----

fn evoked(hand: &str, mine: &str) -> Play {
    let s = scene("Wild Evocation", hand).battlefield(A, mine);
    let mut s = s.start(A, Upkeep);
    s.pass().pass();
    s
}
#[test] // [CR 118.8c]
fn wild_evocation() {
    let s = evoked("Forest", "");
    assert_eq!(count(&s, A, "Forest"), 1);
    // They have to.
    let mut s = evoked("Watcher", "");
    let Kind::Select { min, .. } = s.decision().kind else { panic!("{:?}", s.decision()) };
    assert_eq!((s.decision().reason, min), (Reason::CastNow, 1));
    s.select(&["Watcher"]);
    assert_eq!(s.stack(), ["Watcher"]);
    // They can't.
    let mut s = evoked("Blow", "");
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand), ["Blow"]);
}
// Not if it would show that they have a creature card, nor if they would have to use mana
// abilities. [CR 118.8c, 118.3c]
#[test]
fn not_that_able() {
    let mut s = evoked("Toll", "Forest");
    let min = |s: &Play| match s.decision().kind {
        Kind::Select { min, .. } => min,
        _ => panic!("{:?}", s.decision()),
    };
    assert_eq!(min(&s), 0);
    s.select(&[]);
    assert_eq!(s.names(A, Zone::Hand), ["Toll"]);
    // Whichever is revealed: the creature has to be cast, the sorcery doesn't.
    let mut seen = vec![];
    for seed in 0..20 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS);
        let s = s.battlefield(A, "Wild Evocation").hand(A, "Bear Tribute; Watcher");
        let mut s = s.library(A, "20 Plains").library(B, "20 Plains").start(A, Upkeep);
        s.pass().pass();
        seen.push((s.candidates()[0].clone(), min(&s)));
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen, [("Bear Tribute".to_string(), 0), ("Watcher".to_string(), 1)]);
}

// They have to, unless every way to pay the additional cost would show that they have a card
// with a certain quality in a hidden zone. [CR 118.8c]
#[test]
fn which_costs_show_something() {
    for (card, forced) in [
        ("Tithe", 1),
        ("Burial", 1),
        ("Lapse", 1),
        ("Beast or Blood", 1),
        ("Forgetting", 0),
        ("Either Beast", 0),
    ] {
        let mut seen = false;
        for seed in 0..20 {
            let s = Scenario::with(|c| c.seed = seed).define(CARDS).graveyard(A, "Memnite");
            let s = s.battlefield(A, "Wild Evocation").hand(A, &format!("{card}; Watcher"));
            let mut s = s.library(A, "20 Plains").library(B, "20 Plains").start(A, Upkeep);
            s.pass().pass();
            if s.candidates()[0] == card {
                let Kind::Select { min, .. } = s.decision().kind else { panic!() };
                assert_eq!(min, forced, "{card}");
                seen = true;
            }
        }
        assert!(seen, "{card}");
    }
}

// ---- Face-down cards in exile ----

// They choose a pile, and which card of it that is, is random. What they can see they choose
// themselves. [CR 406.4]
#[test]
fn choosing_from_a_pile() {
    let mut got = std::collections::BTreeSet::new();
    for seed in 0..30 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS);
        let s = s.battlefield(A, "Cryptic Cruiser; 3 Island; Memnite").exile(B, "Shock");
        let s = s.battlefield(B, "Pile Maker").library(B, "Opt; Murder; Forest; 9 Plains");
        let mut s = s.library(A, "20 Plains").start(A, PrecombatMain);
        s.priority(B).activate("Pile Maker").resolve();
        s.priority(A).activate("Cryptic Cruiser").target(&["Memnite"]).pay();
        let down: Vec<_> = s.game.exile().to_vec();
        let hidden = |o: &&ObjId| s.game.object(**o).unwrap().is_face_down();
        let first = *down.iter().find(hidden).unwrap();
        s.answer(Answer::Select(vec![first.into()]));
        got.extend(s.names(B, Zone::Graveyard));
    }
    assert_eq!(got.into_iter().collect::<Vec<_>>(), ["Forest", "Murder", "Opt"]);
}
#[test] // [CR 406.4]
fn choosing_what_they_can_see() {
    let s = scene("Cryptic Cruiser; 3 Island; Memnite", "").exile(B, "Shock; Opt");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Cryptic Cruiser").target(&["Memnite"]).pay().select(&["Opt"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Opt"]);
}

// Cards exiled at the same time, but face up, are no pile. [CR 406.4]
#[test]
fn choosing_among_cards_exiled_face_up() {
    for seed in 0..10 {
        let s = Scenario::with(|c| c.seed = seed).define(CARDS);
        let s = s.battlefield(A, "Cryptic Cruiser; 3 Island; Memnite");
        let s = s.battlefield(B, "Open Pile").library(B, "Opt; Murder; Shock; 9 Plains");
        let mut s = s.library(A, "20 Plains").start(A, PrecombatMain);
        s.priority(B).activate("Open Pile").resolve();
        s.priority(A).activate("Cryptic Cruiser").target(&["Memnite"]).pay().select(&["Murder"]);
        assert_eq!(s.names(B, Zone::Graveyard), ["Murder"]);
    }
}

// ---- Abilities of players ----

// Players have what effects give them, worked out after the characteristics of objects.
// [CR 113.1b, 613.10]
#[test]
fn what_players_have() {
    let s = Scenario::new().define(CARDS).battlefield(B, "Hex; Gray Ogre");
    let mut s = s.hand(A, "Shock").hand(B, "Swell").battlefield(A, "Mountain");
    let mut s = std::mem::take(&mut s).start(A, PrecombatMain);
    let mut before = s.clone();
    before.begin_cast(A, "Shock");
    assert!(before.candidates().contains(&"B".to_string()));
    s.priority(B).cast_at(B, "Swell", "Gray Ogre").resolve();
    s.priority(A).begin_cast(A, "Shock");
    assert!(!s.candidates().contains(&"B".to_string()));
}
// How to pay for {R/W}{R/W} is chosen just before paying for the special action.
// [CR 118.13c]
#[test]
fn hybrid_mana_in_a_disguise_cost() {
    let s = scene("Dog Walker (face down); Mountain; Plains", "").start(A, PrecombatMain);
    let mut s = s;
    s.turn_up("Dog Walker").expects(A, Reason::HowToPay);
    let ways = s.options();
    let either = [ManaType::White, ManaType::Red].map(Choice::PayMana);
    assert!(ways.len() == 2 && either.iter().all(|w| ways.contains(w)), "{ways:?}");
    s.choose(Choice::PayMana(ManaType::White)).pay();
    assert!(!s.game.object(s.permanent("Dog Walker")).unwrap().is_face_down());
}

// Each Tetravus takes back only the tokens it made. [CR 607.2c]
#[test]
fn tetravus_takes_back_its_own() {
    let mut s = scene("Tetravus (3 +1/+1); Tetravus (1 +1/+1)", "").start(A, Upkeep);
    // The first makes three, the second one; nobody can take back another's.
    let mut offered = vec![];
    let mut turns = 0;
    while turns < 2 {
        let d = s.decision();
        match (&d.reason, &d.kind) {
            (Reason::TriggerOrder, _) => {
                let c = s.options()[0];
                s.choose(c);
            }
            (_, Kind::Number { max, .. }) => {
                let all = *max;
                s.answer(Answer::Number(all));
            }
            (Reason::ChooseObjects, Kind::Select { from, .. }) => {
                offered.push(from.len());
                let from = from.clone();
                s.answer(Answer::Select(from));
            }
            (Reason::Priority, _) if s.stack().is_empty() => {
                turns += 1;
                if turns == 1 {
                    // All four are there, or have gone back already.
                    assert!(count(&s, A, "Tetravite Token") <= 4);
                    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
                }
            }
            _ => {
                s.pass();
            }
        }
    }
    assert!(!offered.is_empty() && offered.iter().all(|n| [1, 3].contains(n)), "{offered:?}");
}
// Lower than what was noted last, and that is what is noted then. [CR 607.2e]
#[test]
fn sigardas_splendor_notes_again() {
    let s = scene("4 Plains", "Sigarda's Splendor").battlefield(B, "Mountain").hand(B, "Shock");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Sigarda's Splendor").pay().resolve();
    s.to_turn(B, Upkeep).priority(B).cast_at(B, "Shock", "A").pay().resolve();
    s.to_turn(A, Upkeep);
    let before = s.names(A, Zone::Hand).len();
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), before);
    s.to_turn(B, Upkeep).to_turn(A, Upkeep);
    let before = s.names(A, Zone::Hand).len();
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), before + 1);
}

// Cast when only its own ability allows it, its source is the permanent, and whoever controls
// that sacrifices it. [CR 603.7g, 307.5a]
#[test]
fn armor_of_thorns() {
    let there = |s: &Play| count(s, A, "Armor of Thorns");
    let begin = |mine: &str, step| {
        let mut s = scene(mine, "Armor of Thorns").start(A, step);
        s.cast_at(A, "Armor of Thorns", "Memnite").pay().resolve();
        assert_eq!((there(&s), pt(&s, "Memnite")), (1, (3, 3)));
        s.to(End);
        assert_eq!(there(&s), 1);
        s.to_turn(B, Upkeep);
        there(&s)
    };
    assert_eq!(begin("Memnite; 2 Forest", Upkeep), 0);
    assert_eq!(begin("Memnite; 2 Forest", PrecombatMain), 1);
    // Something else would have allowed it, by the ruling.
    assert_eq!(begin("Memnite; 2 Forest; Vedalken Orrery", Upkeep), 1);
}
