//! What no test noticed when it was changed on purpose: see "Mutation run" in `docs/PROGRESS.md`.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Game, GameBuilder, PlacedOn, Placement,
    commanders::CommanderGame,
    state::Config,
    types::{CardType, ManaType::*},
};

const CARDS: &str = r#"[
  (name: "Nothing", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [])]),
  (name: "Double", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Copy(what: Target(0))])]),
  (name: "Free", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [CastFree(what: All([In(Hand), OwnedBy(You), Type(Creature)]))])]),
  (name: "Student", mana_cost: "{1}", types: [Creature], power: 1, toughness: 1,
   other: Flip(name: "Master", types: [Creature], power: 4, toughness: 4)),
  (name: "Spender", types: [Enchantment], abilities: [
    Triggered(when: Expends(who: You, n: 2), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Toll", types: [Enchantment], abilities: [
    Triggered(when: PlaysLand(who: Players), body: (effects: [
      LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Doorman", types: [Enchantment], abilities: [
    Triggered(when: UnlocksDoor(who: Players), body: (effects: [
      LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Hall", mana_cost: "{0}", types: [Enchantment], subtypes: ["Room"], abilities: [
    Triggered(when: UnlocksThis(), body: (effects: [GainLife(who: You, amount: N(1))]))],
   other: Room(name: "Stairs", mana_cost: "{0}", types: [Enchantment], subtypes: ["Room"], abilities: [
    Triggered(when: UnlocksThis(), body: (effects: [GainLife(who: You, amount: N(10))]))])),
  (name: "Bigger", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [If(cond: Compare(Life(You), Gt, N(20)),
      then: [GainLife(who: You, amount: N(5))], or_else: [LoseLife(who: You, amount: N(1))])])]),
  (name: "Shuffler", types: [Enchantment], abilities: [
    Triggered(when: Shuffles(who: Players), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Half", mana_cost: "{1}{R}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])],
   other: Split(name: "Other Half", mana_cost: "{U}", types: [Sorcery], abilities: [
    Spell(effects: [Draw(who: You)])])),
  (name: "Lead", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 1,
   toughness: 1, abilities: [Cant(what: GainLife(Players))]),
  (name: "Heal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Well", types: [Artifact], abilities: [
    Activated(cost: [], per_turn: 1, body: (effects: [AddMana([Red])])),
    Activated(cost: [Life(N(1))], body: (effects: [AddMana([Blue])]))]),
  (name: "Prism", types: [Artifact], abilities: [
    Activated(cost: [Tap], body: (effects: [AddManaOf(choices: These([Red]), count: N(2))]))]),
  (name: "Glue", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [PutSticker(on: Target(0), slot: "it")])]),
  (name: "Peel", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)]), (what: [In(Battlefield), Not(Among(Target(0)))])],
      effects: [PutSticker(from: Target(0), on: Target(1))])]),
  (name: "Count Names", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: Stickers(kind: Name, on: All([Type(Creature)])))])]),
  (name: "Bearer", types: [Creature], subtypes: ["Flagbearer"], power: 1, toughness: 1, abilities: [
    Must(what: Target(who: Opponents, what: [Subtype("Flagbearer")]))]),
  (name: "Lure", types: [Artifact], subtypes: ["Clue"], abilities: [
    Must(what: Target(who: Opponents, what: [Subtype("Clue")]))]),
  (name: "Both Lures", types: [Artifact, Creature], subtypes: ["Clue", "Flagbearer"], power: 1,
   toughness: 1),
  (name: "Zap One", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Not(Player)])], effects: [Destroy(Target(0))])]),
  (name: "Zap Two", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Not(Player)], min: N(0), max: N(2))], effects: [Destroy(Target(0))])]),
  (name: "Void", types: [Enchantment], abilities: [
    Replace(would: Move(what: [Not(Token), Type(Creature)], to: Graveyard), does: [To(zone: Exile)])]),
  (name: "Mourner", types: [Enchantment], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Clone Army", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Create(token: New(types: [Creature], power: N(1), toughness: N(1)))])]),
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Destroy(All([Type(Creature)]))])]),
  (name: "Revenge", types: [Enchantment], abilities: [
    Triggered(when: AttacksWith(who: You, whom: [Player], least: 2), body: (effects: [
      LoseLife(who: TriggeringOther, amount: N(5))]))]),
  (name: "Banish", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Move(what: Target(0), to: Exile, slot: "it"),
      PutCounters(kind: "+1/+1", count: N(2), on: Slot("it"))])]),
  (name: "Over Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Restart(leaving: This)])]),
]"#;
fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}

// ---- Casting ----

// The flipped half is nothing that it can be cast as, not even without paying. [CR 710.1b, 723.3]
#[test]
fn a_flip_card_has_one_way_to_be_cast() {
    let s = scene().battlefield(A, "Forest").hand(A, "Student; Free");
    let mut s = s.start(A, PrecombatMain);
    assert!(s.offers("Student") && !s.offers_as("Student", Form::Side(1)));
    s.cast(A, "Free").pass().pass().select(&["Student"]);
    assert_eq!(s.stack(), ["Student"]);
}
// Two mana, and then one more: it was at two before that. [CR 700.14, 700.14#1]
#[test]
fn expending_more_than_enough() {
    let s = scene().battlefield(A, "Spender; 3 Forest").hand(A, "Runeclaw Bear; Llanowar Elves");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Runeclaw Bear");
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve().cast(A, "Llanowar Elves");
    assert_eq!(s.stack(), ["Llanowar Elves"]);
    assert_eq!(s.life(A), 21);
}
// A copy of an ordinary spell is neither an Adventure nor an Omen. [CR 707.10, 721.3c]
#[test]
fn a_copy_that_does_not_shuffle() {
    let s = scene().battlefield(A, "Shuffler").hand(A, "Heal; Double");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Heal").cast_at(A, "Double", "Heal").pass().pass().pass().pass();
    assert_eq!((s.stack(), s.life(A)), (vec!["Heal".to_string()], 21));
    s.pass().pass();
    assert_eq!((s.stack().len(), s.life(A)), (0, 22));
}
// Both halves count, also for its types. [CR 709.4]
#[test]
fn the_types_of_two_halves() {
    let s = scene().hand(A, "Half").start(A, PrecombatMain);
    let c = s.game.chars(s.find(Zone::Hand, A, "Half // Other Half"));
    assert!(c.is(CardType::Instant) && c.is(CardType::Sorcery));
}
// Each half of a Room sees to its own door. [CR 709.5h]
#[test]
fn unlocking_the_right_half() {
    let s = scene().battlefield(B, "Doorman").hand(A, "Hall");
    let mut s = s.start(A, PrecombatMain);
    s.cast_side(A, "Hall // Stairs", 1).pay().resolve().resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 20));
    s.door("Hall", 1).pay();
    while !s.stack().is_empty() {
        s.resolve();
    }
    assert_eq!((s.life(A), s.life(B)), (29, 20));
}

// ---- Triggers and conditions ----

// "That player" is whoever played it. [CR 305.1, 603.2]
#[test]
fn who_played_a_land() {
    let s = scene().battlefield(B, "Toll").hand(A, "Forest");
    let mut s = s.start(A, PrecombatMain);
    s.play_land(A, "Forest").resolve();
    assert_eq!((s.life(A), s.life(B)), (19, 20));
}
#[test]
fn more_than() {
    for (life, then) in [(19, 18), (20, 19), (21, 26)] {
        let mut s = scene().life(A, life).hand(A, "Bigger").start(A, PrecombatMain);
        s.cast_and_resolve(A, "Bigger");
        assert_eq!(s.life(A), then);
    }
}

// Both attack the same player, and it is that player who loses the life. [CR 508.3d]
#[test]
fn whom_they_attacked() {
    let s = Scenario::of(3).define(CARDS).battlefield(A, "Revenge; Memnite; Hill Giant");
    let mut s = s.start(A, PrecombatMain);
    s.attack_at(&[("Memnite", "C"), ("Hill Giant", "C")]);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!([A, B, C].map(|p| s.life(p)), [20, 20, 15]);
}
// What is said of nontoken creatures isn't about a token without any card in it. [CR 111.7, 731.3e]
#[test]
fn a_token_is_no_card() {
    let s = scene().battlefield(A, "Void; Mourner").hand(A, "Clone Army; Doom; Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Clone Army").cast_and_resolve(A, "Memnite").cast_and_resolve(A, "Doom");
    assert_eq!(s.stack().len(), 1, "the token died, and the card was exiled");
}

// Also in another zone than the battlefield. [CR 122.1a]
#[test]
fn counters_on_a_card_in_exile() {
    let s = scene().battlefield(B, "Hill Giant").hand(A, "Banish").start(A, PrecombatMain);
    let mut s = s;
    s.cast_at(A, "Banish", "Hill Giant").resolve();
    let c = s.game.chars(s.find(Zone::Exile, B, "Hill Giant"));
    assert_eq!((c.power, c.toughness), (Some(5), Some(5)));
}

// ---- Targets that must be chosen ----

// Only one of them sees to both. [CR 601.2c]
#[test]
fn one_target_for_two_requirements() {
    let s = scene().battlefield(B, "Bearer; Lure; Both Lures; Memnite").hand(A, "Zap One");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Zap One");
    assert_eq!(s.candidates(), ["Both Lures"]);
}
// What has to be a target comes first, and then anything. [CR 601.2c]
#[test]
fn one_target_of_two_is_required() {
    let s = scene().battlefield(B, "Bearer; Memnite; Hill Giant").hand(A, "Zap Two");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Zap Two");
    if s.decision().reason != Reason::Targets {
        s.x(2);
    }
    assert_eq!(s.candidates(), ["Bearer"]);
}

// ---- Stickers ----

fn with_stickers() -> Scenario {
    scene().stickers(A, "Ancestral Hot Dog Minotaur").counters(A, 20, "ticket")
}
// [CR 123.1]
#[test]
fn counting_stickers_of_one_kind() {
    let s = with_stickers().battlefield(A, "Memnite").hand(A, "3 Glue; Count Names");
    let mut s = s.start(A, PrecombatMain);
    for what in ["art", "art", "Minotaur"] {
        let on = s.game.chars(s.game.battlefield()[0]).name.to_string();
        s.cast_at(A, "Glue", &on).pass().pass().sticker(what);
        if s.decision().reason == Reason::WhereInName {
            s.after_words(0);
        }
    }
    s.cast_and_resolve(A, "Count Names");
    assert_eq!(s.life(A), 21);
}
// Tickets are only for a sticker that isn't on anything yet. [CR 123.3a, 123.3c]
#[test]
fn moving_a_sticker_is_free() {
    let s = with_stickers().battlefield(A, "Memnite; Hill Giant").hand(A, "Glue; Peel");
    let mut s = s.start(A, PrecombatMain);
    let tickets = |s: &Play| s.game.observe(B).players[0].counters.values().sum::<u32>();
    s.cast_at(A, "Glue", "Memnite").pass().pass().sticker("1/4");
    let left = tickets(&s);
    assert!(left < 20);
    s.begin_cast(A, "Peel").target(&["Memnite"]).target(&["Hill Giant"]).pay().pass().pass();
    if s.decision().reason == Reason::WhichSticker {
        s.sticker("1/4");
    }
    assert_eq!((s.game.chars(s.permanent("Hill Giant")).power, tickets(&s)), (Some(1), left));
}

// ---- Commanders ----

// Its abilities do nothing in the command zone. [CR 113.6]
#[test]
fn a_commander_at_home() {
    for (at_home, life) in [(true, 41), (false, 40)] {
        let s = Scenario::of_with(2, |c| c.commander = Some(CommanderGame::Commander));
        let s = s.define(CARDS).life(A, 40).hand(A, "Heal");
        let lead = "Lead (commander)";
        let s = if at_home { s.command(A, lead) } else { s.battlefield(A, lead) };
        let mut s = s.start(A, PrecombatMain);
        s.cast_and_resolve(A, "Heal");
        assert_eq!(s.life(A), life);
    }
}

// ---- Combat ----

// In turn order, which begins with whoever comes after the active player. [CR 101.4, 802.4]
#[test]
fn blocks_in_turn_order_from_anywhere() {
    let s = Scenario::of(4).battlefield(B, "Hill Giant; Runeclaw Bear; Memnite");
    let s = s.battlefield(A, "Memnite").battlefield(C, "Memnite").battlefield(D, "Memnite");
    let mut s = s.start(B, PrecombatMain);
    s.attack_at(&[("Hill Giant", "A"), ("Runeclaw Bear", "D"), ("B's Memnite", "C")]);
    s.pass().pass().pass().pass();
    for p in [C, D, A] {
        s.expects(p, Reason::Blockers).answer(Answer::Block(vec![]));
    }
}

// ---- Mana ----

// [CR 602.5b, 605.1a]
#[test]
fn a_mana_ability_once_each_turn() {
    let mut s = scene().battlefield(A, "Well").start(A, PrecombatMain);
    s.activate_nth("Well", 1);
    let uses =
        |s: &Play| s.options().iter().filter(|c| matches!(c, Choice::Activate { .. })).count();
    assert_eq!(uses(&s), 2, "the other one can be used any number of times");
    s.activate_nth("Well", 0);
    assert_eq!(uses(&s), 1);
}
// [CR 106.1, 605.1a]
#[test]
fn two_mana_of_a_color_are_enough() {
    let s = scene().battlefield(A, "Prism").hand(A, "Half").start(A, PrecombatMain);
    assert!(s.offers_as("Half // Other Half", Form::Side(1)));
}

// What costs something else as well is left alone. [CR 601.2g]
#[test]
fn advice_about_paying() {
    let s = scene().battlefield(A, "Well; Forest").hand(A, "Llanowar Elves");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Llanowar Elves");
    let forest = s.permanent("Forest");
    let advice = s.game.payment_advice();
    assert!(matches!(advice, Some(Choice::Activate { obj, .. }) if obj == forest), "{advice:?}");
}

// Two mana at once are two, however many colors that is. [CR 106.12b, 614.1a]
#[test]
fn two_mana_at_once_are_replaced() {
    let more = r#"[
      (name: "Twin Peaks", types: [Land], abilities: [
        Activated(cost: [Tap], body: (effects: [AddManaOf(choices: These([Red]), count: N(2))]))]),
      (name: "Damper", types: [Artifact], abilities: [
        Replace(would: Mana(from: [Type(Land)], at_least: 2), does: [ManaOf(of: These([Colorless]))])]),
      (name: "Mirror", types: [Artifact], abilities: [
        Activated(cost: [Tap], body: (effects: [
          AddManaOf(choices: CouldProduce(what: All([Type(Land)])))]))]),
    ]"#;
    for (field, kind) in [("Mirror; Twin Peaks", Red), ("Mirror; Twin Peaks; Damper", Colorless)] {
        let mut s = scene().define(more).battlefield(A, field).start(A, PrecombatMain);
        s.activate("Mirror");
        assert_eq!(s.mana(A), [kind]);
    }
}

// ---- Setting up and records ----

/// Every card can be written down and read again.
#[test]
fn cards_as_text() {
    for c in CardDb::fixtures().iter() {
        let text = serde_json::to_string(&**c).unwrap();
        let again: mtg_engine::card::CardDef = serde_json::from_str(&text).unwrap();
        assert!(again == **c, "{}", c.name);
    }
}
// Each player is one, or one of them is. [CR 904.2, 904.12b]
#[test]
fn who_can_be_the_archenemies() {
    let build = |archenemies: &[PlayerId], teams: Vec<u8>| {
        let archenemies = archenemies.to_vec();
        let config = Config { archenemies, teams, ..Config::default() };
        GameBuilder::new(config, 3).build().err().unwrap_or_default()
    };
    let wrong = "there is one archenemy, or everybody plays for themselves as one";
    assert_ne!(build(&[A, B, C], vec![]), wrong);
    for bad in [&[A, B, C, B][..], &[A, B]] {
        assert_eq!(build(bad, vec![]), wrong);
    }
    assert_eq!(build(&[A, B, C], vec![0, 1, 2]), wrong);
}
#[test]
fn a_game_that_ends_before_its_first_turn() {
    let s = Scenario::with(|c| c.record_turns = true);
    let mut s = s.library(A, "9 Forest").library(B, "9 Forest").new_game();
    assert_eq!(s.game.turn().number, 0);
    s.game.concede(B);
    s.game.run();
    assert!(s.result().is_some() && s.game.turn_ends().is_empty());
}
// The turn in which that happens is over, and the count begins again. [CR 728.1]
#[test]
fn records_of_a_game_that_begins_again() {
    let s = Scenario::with(|c| (c.record_turns, c.record_plays) = (true, true)).define(CARDS);
    let s = s.library(A, "30 Forest").library(B, "30 Forest").hand(A, "Heal; Over Again");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Heal").cast(A, "Over Again").pass().pass();
    let all = s.game.turn_ends();
    assert_eq!((all.len(), all[0].restarts, all[0].players[0].spells), (1, 0, 2));
    s.game.concede(B);
    s.game.run();
    assert!(s.game.turn_ends()[1..].iter().all(|t| t.restarts == 1 && t.players[0].spells == 0));
}

#[test]
fn cards_and_players_that_do_not_go_there() {
    let new = || GameBuilder::new(Config::default(), 2);
    let why = |g: Result<Game, String>| g.err().unwrap_or_default();
    let card = |name| CardDb::fixtures().find(name).unwrap();
    let only = "cards can only be placed when starting from a position";
    assert_eq!(why(new().random_hand(B, 3).build()), only);
    let bear = Placement::new(A, Zone::Battlefield, card("Memnite"));
    assert_eq!(why(new().place(bear).build()), only);
    for (who, wrong) in [(B, ""), (C, "no player 2")] {
        let mut curse = Placement::new(A, Zone::Battlefield, card("Curse of Thirst"));
        curse.on = Some(PlacedOn::Player(who));
        assert_eq!(why(new().start_at(A, PrecombatMain, 1).place(curse).build()), wrong);
    }
}
#[test]
fn the_last_turn_is_among_them_once_the_game_is_over() {
    let s = Scenario::with(|c| (c.record_turns, c.record_plays) = (true, true));
    let s = s.define(CARDS).hand(A, "2 Heal; Forest").library(A, "Forest").library(B, "9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.play_land(A, "Forest").cast_and_resolve(A, "Heal").cast_and_resolve(A, "Heal");
    assert!(s.game.turn_ends().is_empty());
    s.game.concede(B);
    s.game.run();
    let all = s.game.turn_ends();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].players[0].spells, all[0].players[0].lands_played), (2, 1));
}
