//! Examples that the rules give about names, parts of cards, melded permanents, and controlling
//! players. CR 201, 202, 205, 709, 710, 713, 723, 724, 728.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::Color;

const CARDS: &str = r#"[
  (name: "Name an Artifact", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [ChooseWord(from: CardNames([Type(Artifact)]), slot: "name")])]),
  (name: "All Artifacts", types: [Enchantment], abilities: [
    Static(what: [Type(Land)], does: [CardTypes(types: [Artifact], keep: true)])]),
  (name: "White Thing", mana_cost: "{2}{W}", types: [Artifact]),
  (name: "Plain Thing", mana_cost: "{2}", types: [Artifact]),
  (name: "Striped Thing", mana_cost: "{2}{W}{B}", types: [Artifact]),
  (name: "Gob", types: [Creature], subtypes: ["Goblin", "Wizard"], power: 1, toughness: 1),
  (name: "Blade", types: [Artifact], subtypes: ["Equipment"]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Twin", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Frog Twin", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0),
      except: [Is([Colors(colors: [Green]), Subtypes(types: ["Frog"]),
                   Base(power: N(1), toughness: N(1))])]))])]),
  (name: "Find a Legend", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Search(what: [Supertype(Legendary)], slot: "it"),
      Move(what: Slot("it"), to: Hand), Shuffle()])]),
  (name: "Heroes", types: [Enchantment], abilities: [
    Static(what: [Type(Creature), Supertype(Legendary)],
      does: [Boost(power: N(2), toughness: N(2))])]),
  (name: "Flip It", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Flip(Target(0))])]),
  (name: "Creature Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Card Counter", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Not(Token), Type(Creature)], to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(10))]))]),
  (name: "Otherworldly Journey", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Move(what: Target(0), to: Exile, slot: "it"),
      Delayed(ability: (when: Step(step: End, whose: Players), body: (effects: [
        Move(what: Slot("it"), to: Battlefield, under: Owner, counters: [("+1/+1", N(1))]),
      ])))])]),
  (name: "False Demise", types: [Enchantment], subtypes: ["Aura"], abilities: [
    Enchant([Type(Creature)]),
    Triggered(when: Moves(what: [Among(Host(This))], from: Battlefield, to: Graveyard),
      body: (effects: [Move(what: Now(Triggering), to: Battlefield, under: You)]))]),
  (name: "Void", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Not(Token), OwnedBy(Opponents)], to: Graveyard),
      does: [To(zone: Exile)])]),
  (name: "Wheel", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Not(Token), OwnedBy(Opponents)], to: Graveyard),
      does: [To(zone: Library, bottom: true)])]),
  (name: "Enslave", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [ControlNextTurn(who: Target(0))])]),
  (name: "Toss", mana_cost: "{0}", types: [Sorcery], abilities: [
    AdditionalCost([Discard(what: [])]),
    Spell(effects: [Choose(from: [Type(Creature)], slot: "it"), Destroy(Slot("it"))])]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Restart(leaving: All([In(Exile), Type(Planeswalker)]))])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}
/// Chittering Host on the battlefield of A.
fn host(scene: Scenario) -> Play {
    let mut s = scene.battlefield(A, "Graf Rats; Midnight Scavengers").start(A, PrecombatMain);
    s.to(BeginCombat).pass().pass().expects(A, Reason::ChooseObjects);
    s.select(&["Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.resolve();
    }
    s.permanent("Chittering Host");
    s
}
fn has(s: &Play, p: PlayerId, zone: Zone, names: [&str; 2]) -> bool {
    let there = s.names(p, zone);
    names.iter().all(|n| there.contains(&n.to_string()))
}
const PARTS: [&str; 2] = ["Graf Rats", "Midnight Scavengers"];

// ---- Names, costs, types ----

// Not Island, though an Island is an artifact now. [CR 201.4a, 201.4a#1]
#[test]
fn an_artifact_card_name() {
    let s = scene().battlefield(A, "All Artifacts; Island").hand(A, "Name an Artifact");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Name an Artifact").pass().pass();
    let names = s.card_names();
    let has = |name: &str| names.iter().any(|n| n == name);
    assert!(has("Memnite") && has("Seat of the Synod"));
    assert!(!has("Island") && !has("Shock"));
}
// [CR 202.2a, 202.2a#1]
#[test]
fn white_colorless_and_both() {
    let s = scene().hand(A, "White Thing; Plain Thing; Striped Thing").start(A, PrecombatMain);
    let colors = |n: &str| s.game.chars(s.find(Zone::Hand, A, n)).colors.iter().collect::<Vec<_>>();
    assert_eq!(colors("White Thing"), [Color::White]);
    assert_eq!(colors("Plain Thing"), []);
    assert_eq!(colors("Striped Thing"), [Color::White, Color::Black]);
}
// [CR 205.3b, 205.3b#1]
#[test]
fn each_word_is_a_subtype() {
    let s = scene().battlefield(A, "Mountain; Gob; Blade").start(A, PrecombatMain);
    let types = |n: &str| {
        let c = s.game.chars(s.permanent(n));
        c.subtypes.iter().map(|t| t.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(types("Mountain"), ["Mountain"]);
    let mut gob = types("Gob");
    gob.sort();
    assert_eq!(gob, ["Goblin", "Wizard"]);
    assert_eq!(types("Blade"), ["Equipment"]);
}
// [CR 709.4b, 709.4b#1]
#[test]
fn assault_and_battery() {
    let s = scene().hand(A, "Assault").battlefield(A, "Mountain").start(A, PrecombatMain);
    let mut s = s;
    let card = s.find(Zone::Hand, A, "Assault // Battery");
    let c = s.game.chars(card);
    assert_eq!(c.colors.iter().collect::<Vec<_>>(), [Color::Red, Color::Green]);
    assert_eq!(s.game.mana_value(card), 5);
    s.cast_side(A, "Assault // Battery", 1).target(&["B"]).pay();
    let spell = *s.game.stack().last().unwrap();
    assert_eq!(s.game.chars(spell).colors.iter().collect::<Vec<_>>(), [Color::Red]);
    assert_eq!(s.game.mana_value(spell), 1);
    assert_eq!(s.resolve().life(B), 18);
}
// It is legendary only once it is flipped. [CR 710.2, 710.2#1]
#[test]
fn akki_lavarunner() {
    let s = Scenario::new().define(CARDS).library(A, "Akki Lavarunner; Disa the Restless");
    let s = s.battlefield(A, "Akki Lavarunner; Heroes").hand(A, "Find a Legend; Flip It");
    let mut s = s.start(A, PrecombatMain);
    let power = |s: &Play, n: &str| s.game.chars(s.permanent(n)).power;
    s.cast(A, "Find a Legend").pass().pass();
    assert_eq!(s.candidates(), ["Disa the Restless"]);
    s.select(&["Disa the Restless"]);
    assert_eq!(power(&s, "Akki Lavarunner"), Some(1));
    s.cast_at(A, "Flip It", "Akki Lavarunner").resolve();
    assert_eq!(power(&s, "Tok-Tok, Volcano Born"), Some(4));
}

// ---- Melded permanents ----

// Exiled, but not melded, and the token is gone. [CR 701.42c, 701.42c#1]
#[test]
fn a_token_of_graf_rats() {
    let s = scene().battlefield(A, "Midnight Scavengers").battlefield(B, "Graf Rats");
    let mut s = s.hand(A, "Twin").start(A, PrecombatMain);
    s.cast_at(A, "Twin", "Graf Rats").resolve();
    s.to(BeginCombat).pass().pass().select(&["Midnight Scavengers"]);
    assert_eq!(s.names(A, Zone::Exile), ["Midnight Scavengers"]);
    assert!(s.names(A, Zone::Battlefield).is_empty());
}
// One creature dies, and two cards are put into a graveyard. [CR 713.8, 713.8#1]
#[test]
fn one_creature_and_two_cards() {
    let s = scene().battlefield(A, "Creature Mourner; Card Counter").hand(A, "Kill");
    let mut s = host(s);
    s.cast_at(A, "Kill", "Chittering Host").pass().pass();
    s.expects(A, Reason::GraveyardOrder).select(&PARTS);
    while s.decision().reason != Reason::Priority {
        s.answer(Answer::Choose(0));
    }
    while !s.stack().is_empty() {
        s.resolve();
    }
    assert_eq!(s.life(A), 20 + 1 + 2 * 10);
}
// [CR 713.8c, 713.8c#1]
#[test]
fn otherworldly_journey() {
    let mut s = host(scene().hand(A, "Otherworldly Journey"));
    s.cast_at(A, "Otherworldly Journey", "Chittering Host").pass().pass();
    s.expects(A, Reason::PartsOrder).select(&PARTS);
    assert!(has(&s, A, Zone::Exile, PARTS));
    s.to(End).resolve();
    assert!(has(&s, A, Zone::Battlefield, PARTS));
    let size = |n: &str| {
        let c = s.game.chars(s.permanent(n));
        (c.power, c.toughness)
    };
    assert_eq!(size("Graf Rats"), (Some(3), Some(2)));
    assert_eq!(size("Midnight Scavengers"), (Some(4), Some(4)));
}
// To whoever controls the Aura. [CR 713.8c, 713.8c#2]
#[test]
fn false_demise() {
    let s = scene().battlefield(A, "Graf Rats; Midnight Scavengers").hand(A, "Kill");
    let s = s.define(
        r#"[(name: "Put On", mana_cost: "{0}", types: [Instant], abilities: [
              Spell(targets: [(what: [Type(Creature)])], effects: [
                Move(what: All([In(Graveyard), Subtype("Aura")]), to: Battlefield, under: You,
                  attached: Target(0))])])]"#,
    );
    let mut s = s.graveyard(B, "False Demise").hand(B, "Put On").start(A, PrecombatMain);
    s.to(BeginCombat).pass().pass().select(&["Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.resolve();
    }
    s.cast_at(B, "Put On", "Chittering Host").resolve();
    s.cast_at(A, "Kill", "Chittering Host").pass().pass();
    s.expects(A, Reason::GraveyardOrder).select(&PARTS);
    s.resolve();
    for part in PARTS {
        assert_eq!(s.game.object(s.permanent(part)).unwrap().controller, Some(B));
    }
}
// One choice for both cards. [CR 713.8c, 713.8c#3]
#[test]
fn mimic_vat_and_a_melded_permanent() {
    for exile in [true, false] {
        let mut s = host(scene().battlefield(A, "Mimic Vat").hand(A, "Kill"));
        s.cast_at(A, "Kill", "Chittering Host").pass().pass();
        s.expects(A, Reason::GraveyardOrder).select(&PARTS).pass().pass();
        s.yes_no(A, Reason::May, exile);
        if s.decision().reason == Reason::PartsOrder {
            s.select(&PARTS);
        }
        s.expects(A, Reason::Priority);
        assert_eq!(has(&s, A, Zone::Exile, PARTS), exile);
        assert_eq!(has(&s, A, Zone::Graveyard, PARTS), !exile);
    }
}
// Its controller chooses one effect for both cards. [CR 713.8d, 713.8d#1]
#[test]
fn two_replacements_for_both() {
    for (by, zone) in [("Void", Zone::Exile), ("Wheel", Zone::Library)] {
        let mut s = host(scene().battlefield(B, "Void; Wheel").hand(A, "Kill"));
        s.cast_at(A, "Kill", "Chittering Host").pass().pass();
        s.replace(A, by).expects(A, Reason::PartsOrder).select(&PARTS);
        // Then the same for Kill.
        s.replace(A, by).expects(A, Reason::Priority);
        assert!(has(&s, A, zone, PARTS), "{by}");
    }
}

// ---- Prepared creatures ----

// The Frog's Jump is blue and no Frog. [CR 723.3c, 723.3c#1]
#[test]
fn a_frog_that_encourages() {
    let s = scene().battlefield(A, "Encouraging Aviator; Island").hand(A, "Frog Twin");
    let mut s = s.start(A, End);
    s.to_turn(B, End).to_turn(A, PrecombatMain);
    s.cast_at(A, "Frog Twin", "Encouraging Aviator").resolve();
    let frog = s.permanent("Encouraging Aviator#2");
    let c = s.game.chars(frog);
    assert_eq!((c.power, c.colors.iter().collect::<Vec<_>>()), (Some(1), vec![Color::Green]));
    s.to_turn(B, End).to_turn(A, BeginCombat);
    s.attack(&["Encouraging Aviator#2"]).resolve();
    let jump = s.game.chars(s.find(Zone::Exile, A, "Jump"));
    assert_eq!(jump.colors.iter().collect::<Vec<_>>(), [Color::Blue]);
    assert!(jump.subtypes.is_empty() && jump.power.is_none() && jump.toughness.is_none());
}

// ---- Controlling another player ----

/// B's turn, with B controlled by A.
fn enslaved(scene: Scenario) -> Play {
    let mut s = scene.hand(A, "Enslave").start(A, PrecombatMain);
    s.cast(A, "Enslave").target(&["B"]).resolve();
    s.to_turn(B, PrecombatMain);
    s
}
// [CR 724.4, 724.4#1]
#[test]
fn seeing_what_they_see() {
    let s = scene().battlefield(B, "Gray Ogre (face down)").hand(B, "Shock");
    let s = s.battlefield(A, "Forest");
    let name = |s: &Play| {
        let seen = s.game.observe(A);
        let ogre = seen.battlefield.iter().find(|o| o.owner == B).unwrap();
        ogre.face.as_ref().map(|c| c.name.to_string())
    };
    let before = s.clone().start(A, PrecombatMain);
    assert_eq!((name(&before), before.game.observe(A).players[1].hand.len()), (None, 0));
    let after = enslaved(s);
    assert_eq!(name(&after).as_deref(), Some("Gray Ogre"));
    assert_eq!(after.game.observe(A).players[1].hand.len(), 2);
}
// Spells and targets, what is chosen as they resolve, and what is discarded for them: all from
// B's cards. [CR 724.5, 724.5#1, 724.5a, 724.5a#1]
#[test]
fn casting_for_them() {
    let s = scene().hand(A, "Memnite").hand(B, "Toss; Shock; Craw Wurm").battlefield(B, "Mountain");
    let s = s.battlefield(B, "Hill Giant; Gray Ogre");
    let mut s = enslaved(s);
    let by_a = |s: &Play| assert_eq!((s.decision().player, s.decision().decider), (B, A));
    s.begin_cast(B, "Toss");
    by_a(&s);
    // The Forest is the card drawn this turn.
    let mut cards = s.candidates();
    cards.sort();
    assert_eq!(cards, ["Craw Wurm", "Forest", "Shock"]);
    s.select(&["Craw Wurm"]).pass();
    s.pass();
    by_a(&s);
    s.expects(B, Reason::ChooseObjects).select(&["Hill Giant"]);
    s.begin_cast(B, "Shock");
    by_a(&s);
    s.target(&["Gray Ogre"]).pay().resolve();
    assert_eq!(s.names(B, Zone::Battlefield), ["Mountain"]);
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    assert_eq!(s.names(B, Zone::Hand), ["Forest"]);
}
// Which creatures attack, whom, and how they deal their damage. [CR 724.5, 724.5#2]
#[test]
fn attacking_for_them() {
    let s = scene().battlefield(B, "Craw Wurm; Hill Giant");
    let s = s.battlefield(A, "Karn Liberated; Runeclaw Bear; Gray Ogre");
    let mut s = enslaved(s);
    let by_a = |s: &Play| assert_eq!((s.decision().player, s.decision().decider), (B, A));
    s.to(BeginCombat).pass().pass();
    by_a(&s);
    s.attack_at(&[("Craw Wurm", "Karn Liberated")]);
    assert!(!s.tapped("Hill Giant"));
    s.block(&[("Runeclaw Bear", "Craw Wurm"), ("Gray Ogre", "Craw Wurm")]).pass().pass();
    by_a(&s);
    s.divide(&[("Runeclaw Bear", 6), ("Gray Ogre", 0)]);
    // Two damage from each of them kills it, and all of its damage was dealt to the Bear.
    assert!(s.names(B, Zone::Graveyard).contains(&"Craw Wurm".to_string()));
    assert_eq!(s.names(A, Zone::Graveyard), ["Enslave", "Runeclaw Bear"]);
}

// ---- Restarting ----

// What was brought in from outside is part of the new game. [CR 728.2, 728.2#1]
#[test]
fn living_wish_and_a_restart() {
    let s = scene().sideboard(A, "Memnite; Craw Wurm").battlefield(A, "2 Forest");
    let mut s = s.hand(A, "Living Wish; Again").start(A, PrecombatMain);
    let all = |s: &Play| [s.names(A, Zone::Library), s.names(A, Zone::Hand)].concat();
    s.cast(A, "Living Wish").pay().pass().pass().select(&["Craw Wurm"]);
    s.cast(A, "Again").pass().pass().expects(A, Reason::Mulligan);
    assert!(all(&s).contains(&"Craw Wurm".to_string()));
    assert_eq!((all(&s).len(), s.names(A, Zone::Outside)), (9 + 2 + 2 + 1, vec!["Memnite".into()]));
}
