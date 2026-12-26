//! Commander games. CR 903, and what other rules say about commanders.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    commanders::CommanderGame,
    decision::Reason,
    state::{Config, LossReason},
    types::{Color, ManaType},
};

const CARDS: &str = r#"[
  (name: "Lead", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 7,
   toughness: 7),
  (name: "Second", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 7,
   toughness: 7),
  (name: "Slay", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "Banish", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Exile)])]),
  (name: "Return", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Move(what: Target(0), to: Hand)])]),
  (name: "Tuck", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [Move(what: Target(0), to: Library, bottom: true)])]),
  (name: "Lose", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])],
      effects: [Move(what: Target(0), to: Library), Shuffle()])]),
  (name: "Tuck Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [In(Hand), OwnedBy(You), Supertype(Legendary)], slot: "it"),
      Move(what: Slot("it"), to: Library)])]),
  (name: "Split Up", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Destroy(All([Type(Creature), Has(Partner)]))])]),
  (name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Grasp", types: [Enchantment], abilities: [
    Replace(would: Move(to: Hand, from: Battlefield), does: [To(zone: Library)])]),
  (name: "Raise", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard), Type(Creature)])],
      effects: [Move(what: Target(0), to: Battlefield)])]),
  (name: "Again", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Restart(leaving: All([In(Exile)]))])]),
  (name: "Subgame", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Win", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [WinGame(You)])]),
  (name: "Fetch", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [In(Outside), OwnedBy(You)], slot: "it"),
      Move(what: Slot("it"), to: Hand)])]),
  (name: "Small Friend", mana_cost: "{1}", types: [Creature], power: 1, toughness: 1, abilities: [
    Companion(each: [Type(Creature)], is: [ManaValue(Le, N(2))])]),
  (name: "Small Vampire", mana_cost: "{B}", types: [Creature], subtypes: ["Vampire"], power: 1,
   toughness: 1),
]"#;

fn scene_with(n: usize, change: impl FnOnce(&mut Config)) -> Scenario {
    let s = Scenario::of_with(n, |c| {
        c.commander = Some(CommanderGame::Commander);
        change(c);
    });
    let mut s = s.define(CARDS);
    for p in [A, B, C, D].into_iter().take(n) {
        s = s.library(p, "20 Wastes");
    }
    s
}
fn scene() -> Scenario {
    scene_with(2, |_| {})
}
fn stats(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
/// The top of the stack begins to resolve, up to its first question.
fn begin(s: &mut Play) -> &mut Play {
    s.pass().pass()
}
fn command(s: &Play) -> Vec<String> {
    s.game.command().iter().map(|o| s.name(*o)).collect()
}
/// The owner lets their commander go to the command zone, or not.
fn home(s: &mut Play, p: PlayerId, names: &[&str]) {
    s.expects(p, Reason::CommandZone).select(names);
}

// ---- Starting ----

// Each commander is put into the command zone from the deck, face up, before the rest is shuffled.
// The starting life total is 40.
// [CR 103.2c, 103.4c, 119.1c, 903.1, 903.2, 903.6, 903.7]
#[test]
fn starting_a_game() {
    for n in [2, 4] {
        let mut s = scene_with(n, |_| {}).commander(A, "Lead").commander(B, "Second").new_game();
        s.expects(A, Reason::Mulligan);
        assert_eq!(command(&s), ["Lead", "Second"]);
        assert_eq!((s.life(A), s.life(B)), (40, 40));
        assert_eq!(s.names(A, Zone::Hand).len(), 7);
        assert_eq!(s.names(A, Zone::Library).len(), 13);
        // Everybody can see them.
        let view = s.game.observe(B);
        assert_eq!(view.command.len(), 2);
        assert!(view.command.iter().all(|o| o.commander));
        assert_eq!(&*view.players[0].commanders[0].name, "Lead");
    }
}

// A companion is chosen by what is in the deck together with the commander. [CR 702.139b, 702.139d]
#[test]
fn a_companion_and_a_commander() {
    for (leader, fits) in [("Lead", true), ("Craw Wurm", false)] {
        let s = scene_with(2, |c| c.hand_size = 3);
        let s = s.commander(A, leader).sideboard(A, "Small Friend");
        let mut s = s.new_game();
        assert_eq!(s.decision().reason == Reason::Companion, fits);
        if fits {
            s.select(&["Small Friend"]);
            while s.decision().reason == Reason::Mulligan {
                s.answer(Answer::YesNo(false));
            }
            for _ in 0..3 {
                s.to(PrecombatMain).play_land(A, "Wastes").to_turn(B, Upkeep).to_turn(A, Upkeep);
            }
            s.to(PrecombatMain).special("Small Friend").pay();
            assert!(s.names(A, Zone::Hand).contains(&"Small Friend".to_string()));
        }
    }
}

// [CR 103.4d, 119.1d, 903.12a, 903.12f, 903.12g]
#[test]
fn starting_a_game_of_brawl() {
    let brawl = |c: &mut Config| c.commander = Some(CommanderGame::Brawl);
    let mut s = scene_with(2, brawl).commander(A, "Lead").new_game();
    assert_eq!((s.life(A), s.life(B)), (25, 25));
    assert_eq!(scene_with(3, brawl).new_game().life(C), 30);
    // The first mulligan is free, also with two players.
    s.answer(Answer::YesNo(true)).answer(Answer::YesNo(false));
    s.expects(A, Reason::Mulligan).answer(Answer::YesNo(false));
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    // In other Commander games of two it isn't.
    let mut s = scene().commander(A, "Lead").new_game();
    s.answer(Answer::YesNo(true)).answer(Answer::YesNo(false));
    s.expects(A, Reason::MulliganBottom);
}

// ---- Casting them ----

// It costs {2} more for each time before, and only casts from the command zone count.
// [CR 903.8]
#[test]
fn the_commander_tax() {
    let s = scene().commander(A, "Lead").hand(A, "2 Slay; Return").battlefield(A, "8 Wastes");
    let mut s = s.start(A, PrecombatMain);
    let untapped = |s: &Play| {
        s.game.battlefield().iter().filter(|o| !s.game.object(**o).unwrap().tapped).count()
    };
    s.cast(A, "Lead").pay().resolve();
    assert_eq!(untapped(&s), 7 + 1);
    s.cast_at(A, "Slay", "Lead").resolve();
    home(&mut s, A, &["Lead"]);
    s.cast(A, "Lead").pay().resolve();
    assert_eq!(untapped(&s), 4 + 1);
    // From a hand it costs what it always does, and that doesn't count.
    begin(s.cast_at(A, "Return", "Lead")).yes_no(A, Reason::May, false);
    s.cast(A, "Lead").pay().resolve();
    assert_eq!(untapped(&s), 3 + 1);
    s.cast_at(A, "Slay", "Lead").resolve();
    home(&mut s, A, &["Lead"]);
    // Now it would cost five, and there are three lands.
    assert!(!s.offers("Lead"));
    assert_eq!(s.game.observe(B).players[0].commanders[0].casts, 2);
}

// Nobody else may cast it, and there is no other use for it there. [CR 903.8, 113.6]
#[test]
fn only_its_owner_can_cast_it() {
    let s = scene().commander(A, "Lead").battlefield(B, "3 Wastes").battlefield(A, "3 Wastes");
    let mut s = s.start(B, PrecombatMain);
    assert!(!s.offers("Lead"));
    s.to_turn(A, PrecombatMain);
    assert!(s.offers("Lead"));
}

// ---- Back to the command zone ----

// The owner can choose that as a state-based action, once. [CR 704.6d, 903.9, 903.9a]
#[test]
fn from_a_graveyard_or_exile() {
    for spell in ["Slay", "Banish"] {
        for goes in [true, false] {
            let s =
                scene().battlefield(A, "Lead (commander); Memnite").hand(B, &format!("2 {spell}"));
            let mut s = s.start(A, PrecombatMain);
            s.priority(B).cast_at(B, spell, "Lead").resolve();
            home(&mut s, A, if goes { &["Lead"] } else { &[] });
            assert_eq!(command(&s).len(), usize::from(goes));
            // They aren't asked again as something else goes there.
            s.priority(B).cast_at(B, spell, "Memnite").resolve();
            s.expects(A, Reason::Priority);
        }
    }
}

// It dies first, so what triggers on that does. [CR 903.9a]
#[test]
fn a_commander_that_dies_is_in_the_graveyard_first() {
    let s = scene().battlefield(A, "Toothy, Imaginary Friend (commander)").hand(A, "Slay");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Slay", "Toothy, Imaginary Friend").resolve();
    home(&mut s, A, &["Toothy, Imaginary Friend"]);
    assert_eq!(s.stack().len(), 1);
}

// Its owner may put it there instead, whoever controls it. [CR 903.9b]
#[test]
fn instead_of_a_hand_or_library() {
    for spell in ["Return", "Tuck"] {
        for goes in [true, false] {
            let s = scene().battlefield(A, "Lead (commander)").hand(B, &format!("Seize; {spell}"));
            let mut s = s.start(B, PrecombatMain);
            s.cast_at(B, "Seize", "Lead").resolve();
            begin(s.cast_at(B, spell, "Lead")).yes_no(A, Reason::May, goes);
            assert_eq!(command(&s).len(), usize::from(goes));
            s.expects(B, Reason::Priority);
        }
    }
}

// Something else can apply first, and then this still can, even if it was declined to begin with.
// [CR 903.9b]
#[test]
fn a_hand_that_becomes_a_library() {
    let s = scene().battlefield(A, "Lead (commander); Grasp").hand(A, "Return");
    let mut s = s.start(A, PrecombatMain);
    begin(s.cast_at(A, "Return", "Lead")).replace(A, "Grasp").yes_no(A, Reason::May, true);
    assert_eq!(command(&s), ["Lead"]);
}

// Only the card that is a commander goes there. [CR 903.3c, 903.9c]
#[test]
fn a_merged_commander() {
    let s = scene().battlefield(A, "Runeclaw Bear (commander)").hand(A, "Gemrazer; Return");
    let mut s = s.battlefield(A, "4 Forest").start(A, PrecombatMain);
    s.begin_cast(A, "Gemrazer").expects(A, Reason::WhichCost);
    let mutate = |c: &Choice| matches!(c, Choice::AlternativeCost(_));
    let way = s.options().into_iter().find(mutate).unwrap();
    begin(s.choose(way).target(&["Runeclaw Bear"]).pay()).yes_no(A, Reason::MergeOver, true);
    while !s.stack().is_empty() {
        s.pass_or_decline();
    }
    let it = s
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|o| s.game.observe(A).battlefield.iter().any(|v| v.id == *o && v.commander));
    let name = s.name(it.expect("it is still a commander"));
    begin(s.cast_at(A, "Return", &name)).yes_no(A, Reason::May, true);
    assert_eq!(command(&s), ["Runeclaw Bear"]);
    assert_eq!(s.names(A, Zone::Hand), ["Gemrazer"]);
}

// A card with the name of one of its components can't come in. [CR 903.11a, 731.2]
#[test]
fn another_one_of_a_component() {
    let s = scene().battlefield(A, "Runeclaw Bear; 4 Forest").hand(A, "2 Fetch");
    let mut s = s.sideboard(A, "2 Gemrazer; Memnite").start(A, PrecombatMain);
    begin(s.cast(A, "Fetch"));
    assert_eq!(s.candidates(), ["Gemrazer", "Gemrazer", "Memnite"]);
    let one = s.find(Zone::Outside, A, "Gemrazer");
    s.answer(Answer::Select(vec![one.into()])).begin_cast(A, "Gemrazer");
    s.expects(A, Reason::WhichCost);
    let mutate = |c: &Choice| matches!(c, Choice::AlternativeCost(_));
    let way = s.options().into_iter().find(mutate).unwrap();
    begin(s.choose(way).target(&["Runeclaw Bear"]).pay()).yes_no(A, Reason::MergeOver, true);
    while !s.stack().is_empty() {
        s.pass_or_decline();
    }
    begin(s.to_turn(A, Upkeep).cast(A, "Fetch"));
    assert_eq!(s.candidates(), ["Memnite"]);
}

// ---- Combat damage ----

// 21 from one of them over the whole game, whoever controls it. Two count separately.
// [CR 104.3j, 702.124d, 704.6c, 903.10, 903.10a]
#[test]
fn commander_damage() {
    let s = scene().battlefield(A, "Lead (commander); Second (commander)");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Lead", "Second"]).to_turn(B, Upkeep);
    assert_eq!(s.life(B), 26);
    s.to_turn(A, BeginCombat).attack(&["Lead", "Second"]).to_turn(B, Upkeep);
    assert_eq!((s.life(B), s.result()), (12, None));
    assert_eq!(s.game.observe(B).players[0].commanders[0].dealt, [0, 14]);
    s.to_turn(A, BeginCombat).attack(&["Lead"]);
    while s.result().is_none() {
        s.pass_or_decline();
    }
    assert_eq!((s.life(B), s.result()), (5, Some(&GameResult::Win(A))));
    assert_eq!(s.game.player(B).lost, Some(LossReason::CommanderDamage));
}

// What everybody knows about commanders stays true of them where they can't be seen. Once, a sampled
// game could give the damage dealt by one to another card. [CR 903.8, 903.10a]
#[test]
fn commanders_in_a_hidden_zone() {
    let s = scene().battlefield(A, "Lead (commander); Second (commander)");
    let mut s = s.hand(A, "2 Lose").start(A, BeginCombat);
    s.attack(&["Lead"]).to_turn(A, PostcombatMain);
    for name in ["Lead", "Second"] {
        begin(s.cast_at(A, "Lose", name)).yes_no(A, Reason::May, false);
    }
    let seen = s.game.observe(B);
    assert_eq!(seen.players[0].commanders[0].dealt, [0, 7]);
    for i in 0..20 {
        assert_eq!(s.game.sample(B, i).observe(B), seen);
    }
}

// It is the same commander after it has been somewhere else. [CR 903.3, 903.10a]
#[test]
fn damage_before_and_after_it_died() {
    let s = scene().battlefield(A, "Lead (commander)").hand(A, "2 Slay; 2 Raise").life(B, 90);
    let mut s = s.start(A, BeginCombat);
    for i in 0..3 {
        s.attack(&["Lead"]);
        if i == 2 {
            break;
        }
        s.to(PostcombatMain).cast_at(A, "Slay", "Lead").resolve();
        home(&mut s, A, &[]);
        s.cast_at(A, "Raise", "Lead").resolve();
        s.to_turn(B, Upkeep).to_turn(A, BeginCombat);
    }
    while s.result().is_none() {
        s.pass_or_decline();
    }
    assert_eq!((s.life(B), s.result()), (69, Some(&GameResult::Win(A))));
}

// [CR 903.12h]
#[test]
fn no_commander_damage_in_brawl() {
    let s = scene_with(2, |c| c.commander = Some(CommanderGame::Brawl)).life(B, 60);
    let mut s = s.battlefield(A, "Lead (commander)").start(A, BeginCombat);
    for _ in 0..3 {
        s.attack(&["Lead"]).to_turn(B, Upkeep).to_turn(A, BeginCombat);
    }
    assert_eq!((s.life(B), s.result()), (39, None));
}

// ---- Color identity ----

// [CR 207.5, 903.4, 903.4#1, 903.4c, 903.4d, 903.4d#1, 903.4e]
#[test]
fn color_identities() {
    use mtg_engine::commanders::color_identity;
    let of = |name: &str| {
        let card = mtg_cards::CardDb::fixtures().find(name).unwrap();
        color_identity(&card).iter().collect::<Vec<_>>()
    };
    assert_eq!(of("Derevi, Empyrial Tactician"), [Color::White, Color::Blue, Color::Green]);
    // Of a color indicator, in the text, in reminder text, and on the back of a card.
    assert_eq!(of("Rograkh, Son of Rohgahh"), [Color::Red]);
    assert_eq!(of("Freyalise, Llanowar's Fury"), [Color::Green]);
    assert_eq!(of("Memnite"), []);
    assert_eq!(of("Llanowar Elves"), [Color::Green]);
    assert_eq!(of("Doubling Cube"), []);
    assert_eq!(of("Bosh, Iron Golem"), [Color::Red]);
    // On another face.
    assert_eq!(of("Civilized Scholar"), [Color::Blue, Color::Red]);
}

// Nothing is made without a commander, and what counts colors then can't be paid.
// [CR 903.4a, 903.4f]
#[test]
fn command_tower_and_war_room() {
    let lands = "Command Tower; War Room; 3 Wastes";
    let s = scene().commander(A, "Derevi, Empyrial Tactician").battlefield(A, lands);
    let mut s = s.battlefield(B, lands).start(A, PrecombatMain);
    s.activate("A's Command Tower");
    let made = |c: &Choice| match c {
        Choice::Mana(k) => *k,
        c => panic!("{c:?}"),
    };
    let from: Vec<_> = s.options().iter().map(made).collect();
    assert_eq!(from, [ManaType::White, ManaType::Blue, ManaType::Green]);
    let first = s.options()[0];
    s.choose(first);
    s.activate("A's War Room").pay().resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (37, 1));
    s.priority(B);
    assert!(s.can_activate("B's War Room"));
    let draws = |c: &Choice| matches!(c, Choice::Activate { ability: 1, .. });
    assert!(!s.options().iter().any(draws));
    s.activate("B's Command Tower").expects(B, Reason::Priority);
    assert!(s.mana(B).is_empty());
}

// Two commanders stand for the colors of both. [CR 702.124c]
#[test]
fn the_identity_of_two_commanders() {
    let two = "Pir, Imaginative Rascal; Toothy, Imaginary Friend";
    let s = scene().commander(A, two).battlefield(A, "Command Tower");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Command Tower");
    assert_eq!(s.options(), [Choice::Mana(ManaType::Blue), Choice::Mana(ManaType::Green)]);
}

// The color chosen before the game goes along wherever the card goes.
// [CR 607.2p, 903.4b, 702.124c]
#[test]
fn the_prismatic_piper() {
    let s = scene().commander(A, "The Prismatic Piper: Blue; Rograkh, Son of Rohgahh");
    let s = s.hand(A, "The Prismatic Piper").battlefield(A, "Command Tower; 5 Wastes");
    let mut s = s.start(A, PrecombatMain);
    let colors = |s: &Play, o: ObjId| s.game.chars(o).colors.iter().collect::<Vec<_>>();
    let there = s.game.command()[0];
    assert_eq!(colors(&s, there), [Color::Blue]);
    let other = s.find(Zone::Hand, A, "The Prismatic Piper");
    assert_eq!(colors(&s, other), []);
    s.activate("Command Tower");
    assert_eq!(s.options(), [Choice::Mana(ManaType::Blue), Choice::Mana(ManaType::Red)]);
    let first = s.options()[0];
    s.choose(first);
}

// ---- What refers to them ----

// A commander that another player controls isn't "your commander" under your control.
// [CR 903.3d]
#[test]
fn controlling_your_commander() {
    let s = scene().battlefield(A, "Lead (commander); Loyal Drake").battlefield(B, "Loyal Drake");
    let mut s = s.hand(B, "Seize").start(A, PrecombatMain);
    s.to(BeginCombat);
    assert_eq!(s.stack().len(), 1);
    s.resolve().priority(B).cast_at(B, "Seize", "Lead").resolve();
    s.to_turn(B, BeginCombat);
    assert!(s.stack().is_empty());
    s.to_turn(A, BeginCombat);
    assert!(s.stack().is_empty());
}

// What turns it face down or makes it a copy of something doesn't change that it is a commander,
// and copying one doesn't make a commander. [CR 903.3, 903.3#1]
#[test]
fn a_commander_that_looks_different() {
    let is_commander = |s: &Play, o: ObjId| {
        let view = s.game.observe(A);
        view.battlefield.iter().find(|v| v.id == o).unwrap().commander
    };
    let ready = |hand: &str| {
        let s = scene().battlefield(A, "Runeclaw Bear (commander); 5 Island; Forest; Memnite");
        s.hand(A, hand).start(A, PrecombatMain)
    };
    let mut s = ready("Ixidron");
    let bear = s.permanent("Runeclaw Bear");
    s.cast(A, "Ixidron").pay().resolve();
    assert_eq!((s.game.chars(bear).name.as_ref(), s.game.chars(bear).power), ("", Some(2)));
    assert!(is_commander(&s, bear));
    let mut s = ready("Cytoshape");
    let bear = s.permanent("Runeclaw Bear");
    s.cast_at(A, "Cytoshape", "Runeclaw Bear").pay();
    begin(&mut s).select(&["Memnite"]);
    assert_eq!(s.name(bear), "Memnite");
    assert!(is_commander(&s, bear));
    let mut s = ready("Slay; Body Double");
    s.cast_at(A, "Slay", "Runeclaw Bear").resolve();
    home(&mut s, A, &[]);
    begin(s.cast(A, "Body Double").pay()).select(&["Runeclaw Bear"]);
    let copy = s.permanent("Runeclaw Bear");
    assert!(!is_commander(&s, copy));
}

// "If you control a commander": anybody's. [CR 903.3d]
#[test]
fn fierce_guardianship() {
    for whose in [None, Some(A), Some(B)] {
        let s = scene().hand(A, "Fierce Guardianship; Seize").hand(B, "Return; Slay");
        let s = match whose {
            Some(p) => s.battlefield(p, "Lead (commander); Memnite"),
            None => s.battlefield(B, "Lead; Memnite"),
        };
        let mut s = s.start(A, PrecombatMain);
        if whose == Some(B) {
            s.cast_at(A, "Seize", "Lead").resolve();
        }
        s.priority(B).cast_at(B, "Slay", "Memnite").priority(A);
        assert_eq!(s.offers("Fierce Guardianship"), whose.is_some());
    }
}

// A copy of a commander isn't one. [CR 903.3]
#[test]
fn a_copy_of_a_commander() {
    let s = scene().battlefield(A, "Runeclaw Bear (commander); Raised by Giants; 4 Island");
    let mut s = s.hand(A, "Clone").start(A, PrecombatMain);
    begin(s.cast(A, "Clone").pay()).select(&["Runeclaw Bear"]);
    let power = |o: &ObjId| s.game.chars(*o).power;
    let mut all: Vec<_> = s.game.battlefield().iter().filter_map(power).collect();
    all.sort();
    assert_eq!(all, [2, 10]);
}

// With two, a player chooses which one an effect that acts on "your commander" means.
// [CR 702.124e, 903.3d]
#[test]
fn command_beacon() {
    let s = scene().commander(A, "Lead; Second").battlefield(A, "Command Beacon; Wastes");
    let mut s = s.commander(B, "Craw Wurm").start(A, PrecombatMain);
    begin(s.activate("Command Beacon"));
    let mut from = s.candidates();
    from.sort();
    assert_eq!(from, ["Lead", "Second"]);
    s.select(&["Second"]).yes_no(A, Reason::May, false);
    assert_eq!(s.names(A, Zone::Hand), ["Second"]);
}

// [CR 903.8]
#[test]
fn commanders_insignia() {
    let s = scene().commander(A, "Lead").battlefield(A, "Commander's Insignia; Wastes");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Lead").pay().resolve();
    assert_eq!(stats(&s, "Lead"), (8, 8));
}

// Abilities that say so work in the command zone, for the owner. [CR 113.6b, 109.4]
#[test]
fn abilities_in_the_command_zone() {
    let s = scene().commander(A, "Derevi, Empyrial Tactician; Edgar Markov");
    let s = s.battlefield(A, "Forest; Plains; 2 Island; Swamp").hand(A, "Small Vampire");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Small Vampire").pay();
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    s.activate("Derevi, Empyrial Tactician").pay().resolve();
    assert!(s.game.battlefield().iter().any(|o| s.name(*o) == "Derevi, Empyrial Tactician"));
    // It wasn't cast, so casting it later costs nothing more.
    assert_eq!(s.game.observe(A).players[0].commanders[0].casts, 0);
}

// [CR 702.49d]
#[test]
fn commander_ninjutsu() {
    for in_hand in [false, true] {
        let s = scene().battlefield(A, "Memnite; Island; Swamp");
        let name = "Yuriko, the Tiger's Shadow";
        let s = if in_hand { s.hand(A, name) } else { s.commander(A, name) };
        let mut s = s.start(A, BeginCombat);
        s.attack(&["Memnite"]).block(&[]);
        s.priority(A).activate(name).pay().resolve();
        assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
        s.to(EndCombat);
        assert_eq!(s.life(B), 39);
    }
}

// Combat damage by a commander counts for freerunning as well. [CR 702.173a]
#[test]
fn freerunning_after_a_commander_has_hit() {
    let s = scene().battlefield(A, "Lead (commander); Island; Swamp").hand(A, "Achilles Davenport");
    let mut s = s.start(A, BeginCombat);
    assert!(!s.offers("Achilles Davenport"));
    s.attack(&["Lead"]).to(PostcombatMain);
    assert!(s.offers("Achilles Davenport"));
}

// Its creature types matter even while it is in a hidden zone. [CR 903.3e]
#[test]
fn path_of_ancestry() {
    for (zone, spell) in [("command", true), ("library", true), ("library", false)] {
        let s = scene().battlefield(A, "Path of Ancestry; Memnite");
        let s = match zone {
            "command" => s.commander(A, "Edgar Markov"),
            _ => s.hand(A, "Edgar Markov (commander); Tuck Away"),
        };
        let name = if spell { "Small Vampire" } else { "Small Friend" };
        let mut s = s.hand(A, name).start(A, PrecombatMain);
        if zone == "library" {
            begin(s.cast(A, "Tuck Away")).select(&["Edgar Markov"]).yes_no(A, Reason::May, false);
        }
        s.activate("Path of Ancestry");
        let black = |c: &Choice| matches!(c, Choice::Mana(ManaType::Black));
        let black = s.options().into_iter().find(black).unwrap();
        s.choose(black).cast(A, name).pay();
        let scry = s.stack().iter().filter(|x| x.contains("Path of Ancestry")).count();
        assert_eq!(scry, usize::from(spell), "{zone} {name}");
    }
}

// Only what fits the commander, and what the deck doesn't have already. [CR 903.11, 903.11a]
#[test]
fn cards_from_outside_the_game() {
    let side = "Memnite; Lightning Bolt; Runeclaw Bear; Craw Wurm";
    let s = scene().library(A, "Memnite").hand(A, "Fetch; Craw Wurm").sideboard(A, side);
    let mut s = s.commander(A, "Derevi, Empyrial Tactician").start(A, PrecombatMain);
    begin(s.cast(A, "Fetch"));
    assert_eq!(s.candidates(), ["Runeclaw Bear"]);
    s.select(&["Runeclaw Bear"]);
    assert!(s.names(A, Zone::Hand).contains(&"Runeclaw Bear".to_string()));
    // In other games all of them can come.
    let s = Scenario::new().define(CARDS).hand(A, "Fetch; Craw Wurm").sideboard(A, side);
    let mut s = s.start(A, PrecombatMain);
    begin(s.cast(A, "Fetch"));
    assert_eq!(s.candidates().len(), 4);
}

// The melded permanent is the commander, and then only its own card goes to the command zone.
// [CR 903.3b, 903.9c]
#[test]
fn a_melded_commander() {
    let s = scene().battlefield(A, "Graf Rats (commander); Midnight Scavengers").hand(A, "Return");
    let mut s = s.start(A, PrecombatMain);
    s.to(BeginCombat).pass().pass().expects(A, Reason::ChooseObjects);
    s.select(&["Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.pass_or_decline();
    }
    let it = s.permanent("Chittering Host");
    let view = s.game.observe(B);
    assert!(view.battlefield.iter().find(|o| o.id == it).unwrap().commander);
    begin(s.cast_at(A, "Return", "Chittering Host")).yes_no(A, Reason::May, true);
    assert_eq!(command(&s), ["Graf Rats"]);
    assert_eq!(s.names(A, Zone::Hand), ["Midnight Scavengers"]);
}

// ---- Partners ----

// [CR 702.124j]
#[test]
fn partner_with() {
    let s = scene().library(B, "Toothy, Imaginary Friend").hand(A, "Pir, Imaginative Rascal");
    let mut s = s.battlefield(A, "3 Forest").start(A, PrecombatMain);
    s.cast(A, "Pir, Imaginative Rascal").pay().resolve().target(&["B"]);
    begin(&mut s).yes_no(B, Reason::May, true).select(&["Toothy, Imaginary Friend"]);
    assert_eq!(s.names(B, Zone::Hand), ["Toothy, Imaginary Friend"]);
}

// "Partner" by itself is any of the abilities with that in their name, but not the others that
// allow two commanders. [CR 702.124n]
#[test]
fn creatures_with_partner() {
    let with =
        ["Rograkh, Son of Rohgahh", "Toothy, Imaginary Friend", "Bjorna, Nightfall Alchemist"];
    let without = ["Wilson, Refined Grizzly", "Clara Oswald"];
    let s = scene().battlefield(A, &[&with[..], &without].concat().join("; ")).hand(A, "Split Up");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Split Up").resolve();
    let mut left = s.names(A, Zone::Battlefield);
    left.sort();
    assert_eq!(left, ["Clara Oswald", "Wilson, Refined Grizzly"]);
}

// ---- Other games ----

// A commander that stays in exile doesn't begin in the command zone, but is still the commander.
// [CR 728.5a, 903.3]
#[test]
fn restarting() {
    let s = scene().battlefield(A, "Lead (commander)").exile(B, "Second (commander)");
    let mut s = s.hand(A, "Again").start(A, PrecombatMain);
    s.cast(A, "Again").pass().pass();
    s.expects(A, Reason::Mulligan);
    assert_eq!(command(&s), ["Lead"]);
    assert_eq!(s.names(B, Zone::Exile), ["Second"]);
    assert_eq!(s.game.observe(A).players[1].commanders.len(), 1);
    assert_eq!((s.life(A), s.life(B)), (40, 40));
}

// Commanders go along from the command zone, and back. [CR 730.2c, 730.5c]
#[test]
fn a_subgame() {
    let s = scene().commander(A, "Lead").battlefield(B, "Second (commander)");
    let mut s = s.hand(A, "Subgame").hand(B, "Win").library(A, "Win").start(A, PrecombatMain);
    s.cast(A, "Subgame").resolve();
    s.expects(s.game.turn().active, Reason::Mulligan);
    assert_eq!(command(&s), ["Lead"]);
    let main = s.game.observe(A).main.expect("this is a subgame");
    assert!(main.command.is_empty());
    s.game.concede(B);
    s.game.run();
    assert!(s.game.observe(A).main.is_none());
    assert_eq!(command(&s), ["Lead"]);
}
