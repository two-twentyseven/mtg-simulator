//! Planechase. CR 311, 312, 701.31, 901.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Game,
    actions::Act,
    decks::{Format, check_communal_planes, problems},
    event::Event,
    planes::{PlanarDecks, PlanarFace},
    types::{CardType, Color},
};

const CARDS: &str = r#"[
  (name: "Grab", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Command)]), to: Hand)])]),
  (name: "Walk", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Planeswalk)])]),
  (name: "All Walk", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Planeswalk, who: Players)])]),
  (name: "Riot", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: ChaosEnsues)])]),
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player], min: N(0), max: N(3))], effects: [LoseGame(Target(0))])]),
  (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Not(Spell)])], effects: [Counter(Target(0))])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
  (name: "Again", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [ExtraTurn()])]),
  (name: "Witness", types: [Enchantment], abilities: [
    Triggered(when: Rolls(who: Players), body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: Rolls(who: Players, result: 1), body: (effects: [GainLife(who: You, amount: N(500))])),
    Triggered(when: Does(act: Planeswalk, who: Players), body: (effects: [GainLife(who: You, amount: N(10))])),
    Triggered(when: Does(act: ChaosEnsues, who: Players), body: (effects: [GainLife(who: You, amount: N(100))]))]),
  (name: "Fountain", types: [Plane], subtypes: ["Ir"], abilities: [
    Triggered(when: Step(step: Upkeep, whose: You), body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: Does(act: ChaosEnsues, who: Players, what: [This]), body: (effects: [GainLife(who: Players, amount: N(5))])),
    Activated(cost: [Mana("{0}")], per_turn: 1, body: (effects: [GainLife(who: You, amount: N(2))]))]),
  (name: "Farewell", types: [Plane], subtypes: ["Ir"], abilities: [
    Triggered(when: Does(act: Planeswalk, who: You, what: [This]), body: (effects: [GainLife(who: You, amount: N(3))])),
    Triggered(when: Does(act: PlaneswalkAway, who: You, what: [This]), body: (effects: [GainLife(who: You, amount: N(7))]))]),
  (name: "Giant World", types: [Plane], subtypes: ["Ir"], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(3), toughness: N(3))])]),
  (name: "Small Enchantment", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(1), toughness: N(1))])]),
  (name: "Disguise", types: [Enchantment], abilities: [
    Static(what: [In(Command)], does: [Colors(colors: [Red]), Subtypes(types: ["Ir"], keep: true)])]),
  (name: "Void", types: [Plane], subtypes: ["Ir"]),
  (name: "Blank Space", types: [Plane], subtypes: ["Xerex"]),
  (name: "Third Place", types: [Plane], subtypes: ["Moag"]),
  (name: "Omen", types: [Phenomenon], abilities: [
    Triggered(when: Does(act: Planeswalk, who: You, what: [This]), body: (effects: [GainLife(who: You, amount: N(40))]))]),
  (name: "Nothing", types: [Phenomenon]),
]"#;
/// The faces of the planar die, as `dice` wants them.
const WALK: u32 = 1;
const CHAOS: u32 = 2;
const BLANK: u32 = 3;

fn scene_like(n: usize, rules: Config, planechase: PlanarDecks) -> Scenario {
    let change = |c: &mut Config| {
        *c = Config {
            auto_forced: c.auto_forced,
            check_invariants: c.check_invariants,
            record_log: c.record_log,
            first: First::Player(A),
            planechase: Some(planechase),
            ..rules
        };
    };
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for i in 0..n {
        s = s.library(PlayerId(i as u8), "30 Wastes");
    }
    s
}
/// Each player has a planar deck.
fn scene(n: usize) -> Scenario {
    scene_like(n, Config::default(), PlanarDecks::Each)
}
/// The planes and phenomena that are face up.
fn face_up(s: &Play) -> Vec<String> {
    s.game.command().iter().map(|o| s.name(*o)).collect()
}
/// The names in a planar deck, the top one first.
fn deck(s: &Play, p: PlayerId) -> Vec<String> {
    s.game.zone(Zone::Planes, p).iter().rev().map(|o| s.name(*o)).collect()
}
fn controller(s: &Play) -> Option<PlayerId> {
    s.game.object(s.game.command()[0]).unwrap().controller
}
fn roll_cost(s: &Play) -> Option<u32> {
    s.options().iter().find_map(|c| match c {
        Choice::RollPlanarDie { cost } => Some(*cost),
        _ => None,
    })
}
/// The player with priority rolls the planar die, and pays for it.
#[track_caller]
fn roll(s: &mut Play, face: u32) {
    let cost = roll_cost(s).expect("it is offered");
    s.dice(6, &[face]);
    s.choose(Choice::RollPlanarDie { cost });
    if cost > 0 {
        s.pay();
    }
}
fn stack_all(s: &mut Play) -> &mut Play {
    while s.decision().reason == Reason::TriggerOrder {
        let first = s.options()[0];
        s.choose(first);
    }
    s
}
/// Everything on the stack resolves.
fn finish(s: &mut Play) {
    while !stack_all(s).stack().is_empty() {
        s.resolve();
    }
}
fn keep_all(s: &mut Play, n: u8) {
    for p in (0..n).map(PlayerId) {
        s.yes_no(p, Reason::Mulligan, false);
    }
}

/// Pass, decline, or discard down to seven cards.
fn idle(s: &mut Play) {
    match s.decision().kind.clone() {
        Kind::Select { from, min, .. } if s.decision().reason == Reason::HandSize => {
            s.answer(Answer::Select(from[..min].to_vec()));
        }
        _ => {
            s.pass_or_decline();
        }
    }
}

// ---- Setup ----

// The starting player turns up a card of their own deck after the mulligans, and nothing triggers.
// Phenomena go to the bottom.
// [CR 103.7, 311.1, 311.2, 312.1, 312.2, 901.1, 901.2, 901.4, 901.5, 901.6]
#[test]
fn starting_a_game() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let rules = Config { seed, ..Config::default() };
        let s = scene_like(2, rules, PlanarDecks::Each);
        let s = s.planes(A, "Omen; Nothing; Farewell; Void").planes(B, "Fountain");
        let mut s = s.new_game();
        s.expects(A, Reason::Mulligan);
        assert_eq!((face_up(&s).len(), deck(&s, A).len()), (0, 4));
        keep_all(&mut s, 2);
        let up = face_up(&s);
        assert_eq!((up.len(), deck(&s, A).len(), deck(&s, B).len()), (1, 3, 1));
        assert!(["Farewell", "Void"].contains(&&*up[0]));
        assert_eq!((controller(&s), s.stack().len(), s.life(A)), (Some(A), 0, 20));
        // How many phenomena are on the bottom depends on the order.
        let up_first =
            s.batches().flatten().filter(|e| matches!(e, Event::Move(m) if m.to == Zone::Command));
        seen.insert(up_first.count());
        s.to(PrecombatMain);
        assert_eq!(s.life(A), 20);
    }
    assert!(seen.contains(&1) && seen.len() > 1, "{seen:?}");
}
// It is after what players do with the cards of their opening hands. [CR 901.5]
#[test]
fn the_starting_plane_comes_last() {
    let mut s = Scenario::of_with(2, |c| {
        (c.first, c.planechase) = (First::Player(B), Some(PlanarDecks::Each));
    });
    for p in [A, B] {
        s = s.library(p, "20 Leyline of Sanctity").planes(p, "Panopticon; Krosa");
    }
    let mut s = s.new_game();
    s.yes_no(B, Reason::Mulligan, false).yes_no(A, Reason::Mulligan, false);
    for p in [B, A] {
        assert!(face_up(&s).is_empty());
        s.expects(p, Reason::OpeningHand).choose(Choice::Done);
    }
    assert_eq!((face_up(&s).len(), deck(&s, B).len(), controller(&s)), (1, 1, Some(B)));
}
// [CR 901.3]
#[test]
fn who_needs_a_planar_deck() {
    let card = |name: &str| CardDb::fixtures().get(name).unwrap().clone();
    let with = |planechase, decks: [&[&str]; 2]| {
        let decks = decks.map(|names| Deck {
            planes: names.iter().map(|n| card(n)).collect(),
            ..Deck::default()
        });
        Game::new(Config { planechase, ..Config::default() }, decks.to_vec()).is_ok()
    };
    let (each, one) = (Some(PlanarDecks::Each), Some(PlanarDecks::One));
    assert!(with(each, [&["Panopticon"], &["Krosa"]]));
    assert!(!with(each, [&["Panopticon"], &[]]));
    assert!(!with(each, [&["Panopticon"], &["Mutual Epiphany"]]));
    assert!(with(one, [&["Panopticon"], &[]]) && !with(one, [&[], &[]]));
    assert!(with(None, [&[], &[]]) && !with(None, [&["Panopticon"], &[]]));
    assert!(!with(each, [&["Panopticon", "Memnite"], &["Krosa"]]));
}
// [CR 100.2d, 901.3, 901.15a]
#[test]
fn how_planar_decks_are_made() {
    let of = |t| CardDb::fixtures().iter().filter(move |c| c.types.contains(t)).cloned();
    let planes: Vec<_> = of(CardType::Plane).collect();
    let phenomena: Vec<_> = of(CardType::Phenomenon).collect();
    let wastes = CardDb::fixtures().get("Wastes").unwrap().clone();
    let wrong = |planes: Vec<_>| {
        let deck = Deck { main: vec![wastes.clone(); 60], planes, ..Deck::default() };
        problems(&deck, &Format::Constructed).len()
    };
    let some = |n: usize, m: usize| [&planes[..n], &phenomena[..m]].concat();
    assert_eq!((wrong(some(8, 2)), wrong(some(10, 0)), wrong(vec![])), (0, 0, 0));
    assert_eq!((wrong(some(7, 2)), wrong(some(8, 3))), (1, 1));
    assert_eq!(wrong([some(9, 0), some(1, 0)].concat()), 1);
    let communal = |deck: &[_], players| check_communal_planes(deck, players).len();
    assert_eq!((communal(&some(14, 0), 2), communal(&some(14, 6), 2)), (1, 1));
    assert_eq!(communal(&[some(14, 4), some(2, 0)].concat(), 2), 2); // Two cards are there twice.
    let many: Vec<_> = (0..41)
        .map(|i| {
            let name = format!("Plane {i}").into();
            std::sync::Arc::new(mtg_engine::card::CardDef { name, ..(*planes[0]).clone() })
        })
        .collect();
    assert_eq!(
        (communal(&many[..39], 4), communal(&many[..40], 4), communal(&many[..40], 9)),
        (1, 0, 0)
    );
    assert_eq!((communal(&many[..19], 2), communal(&many[..20], 2)), (1, 0));
}

// ---- Face-up planes ----

// What abilities do from the command zone, for whom, and that the cards stay there.
// [CR 109.4d, 113.6p, 311.2, 311.4, 311.5, 400.4b, 408.3, 901.4, 901.6, 901.7]
#[test]
fn what_a_plane_does() {
    let s = scene(2).command(A, "Fountain; Giant World").battlefield(A, "Memnite");
    let mut s = s.hand(A, "Grab").start(A, Upkeep);
    assert_eq!(s.stack(), ["Fountain ability"]);
    s.resolve();
    assert_eq!(s.life(A), 21);
    let c = s.game.chars(s.permanent("Memnite"));
    assert_eq!((c.power, c.toughness), (Some(3), Some(3)));
    s.cast_and_resolve(A, "Grab");
    assert_eq!((face_up(&s).len(), s.names(A, Zone::Hand).len()), (2, 0));
    let pull = Choice::Activate { obj: s.game.command()[0], ability: 2 };
    assert!(s.options().contains(&pull));
    s.to_turn(B, Upkeep);
    // The active player controls them now, and A still owns them.
    let o = s.game.object(s.game.command()[0]).unwrap();
    assert_eq!((o.controller, o.owner), (Some(B), A));
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 21));
    s.to(PrecombatMain).priority(B);
    assert!(s.options().contains(&pull));
    s.pass().expects(A, Reason::Priority);
    assert!(!s.options().contains(&pull));
}
// Its timestamp is from when it was turned face up. [CR 613.7h]
#[test]
fn the_timestamp_of_a_plane() {
    for enchanted_first in [true, false] {
        let s = scene(2).planes(A, "Giant World").battlefield(A, "Memnite; Small Enchantment");
        let s = if enchanted_first { s } else { s.command(A, "Void").hand(A, "Small Enchantment") };
        let mut s = s.hand(A, "Walk").start(A, PrecombatMain);
        s.cast_and_resolve(A, "Walk");
        let power = s.game.chars(s.permanent("Memnite")).power;
        assert_eq!((face_up(&s), power), (vec!["Giant World".to_string()], Some(3)));
    }
}
// [CR 205.3n, 311.3, 312.3]
#[test]
fn planar_types() {
    let s = scene(2).command(A, "Pools of Becoming; Mutual Epiphany");
    let s = s.start(A, PrecombatMain);
    let types = |i: usize| s.game.chars(s.game.command()[i]).subtypes.len();
    // All words after the dash together are one subtype.
    assert_eq!(types(0), 1);
    for c in CardDb::fixtures().iter() {
        let phenomenon = c.types.contains(CardType::Phenomenon);
        let plane = c.types.contains(CardType::Plane);
        assert!(!(phenomenon || plane) || c.subtypes.len() == usize::from(plane), "{}", c.name);
    }
}

// ---- The planar die ----

// The first roll in a turn is free, and each one costs more than the last. It is a special action
// for the active player during their main phase while the stack is empty.
// [CR 107.11, 107.12, 116.2i, 901.3a, 901.9, 901.9a]
#[test]
fn rolling_the_planar_die() {
    let s = scene(2).command(A, "Void").planes(A, "Blank Space").battlefield(A, "3 Wastes");
    let mut s = s.hand(A, "Walk").start(A, Upkeep);
    assert_eq!(roll_cost(&s), None);
    s.to(PrecombatMain);
    for cost in 0..3 {
        assert_eq!(roll_cost(&s), Some(cost));
        roll(&mut s, BLANK);
        // Nothing happens, and the same player has priority.
        s.expects(A, Reason::Priority);
        assert!(s.stack().is_empty());
    }
    let tapped = |s: &Play| {
        let there = s.game.battlefield().iter();
        there.filter(|o| s.game.object(**o).unwrap().tapped).count()
    };
    assert_eq!(
        (tapped(&s), roll_cost(&s), s.game.observe(B).players[0].planar_rolls),
        (3, None, 3)
    );
    s.to(PostcombatMain);
    assert_eq!(roll_cost(&s), None);
    s.to_turn(B, PrecombatMain).priority(B);
    assert_eq!(roll_cost(&s), Some(0));
    s.pass().expects(A, Reason::Priority);
    assert_eq!(roll_cost(&s), None);
    // Not while something is on the stack.
    s.to_turn(A, PrecombatMain);
    assert_eq!(roll_cost(&s), Some(0));
    s.cast(A, "Walk").expects(A, Reason::Priority);
    assert_eq!(roll_cost(&s), None);
    // Nor in other games.
    let s = Scenario::new().start(A, PrecombatMain);
    assert_eq!(roll_cost(&s), None);
}
// Rolls that effects ask for don't make the next one cost more. [CR 116.2i, 901.9]
#[test]
fn rolling_because_of_an_effect() {
    let s = scene(2).command(A, "Void").battlefield(A, "Fractured Powerstone; Witness");
    let mut s = s.start(A, PrecombatMain);
    let stone = s.permanent("Fractured Powerstone");
    s.choose(Choice::Activate { obj: stone, ability: 1 });
    s.dice(6, &[BLANK]).resolve();
    finish(&mut s);
    assert_eq!((s.life(A), roll_cost(&s)), (21, Some(0)));
    roll(&mut s, BLANK);
    finish(&mut s);
    assert_eq!((s.life(A), roll_cost(&s)), (22, None));
    let o = s.game.object(stone).unwrap();
    assert!(o.tapped);
}
// Each face comes up as often as there are of it on the die. [CR 901.3a]
#[test]
fn the_faces_of_the_die() {
    let mut counts = [0; 3];
    for seed in 0..600 {
        let rules = Config { seed, ..Config::default() };
        let mut s =
            scene_like(2, rules, PlanarDecks::Each).command(A, "Void").start(A, PrecombatMain);
        s.choose(Choice::RollPlanarDie { cost: 0 });
        let face = s.batches().flatten().find_map(|e| match e {
            Event::PlanarDie { face, special: true, .. } => Some(*face),
            _ => None,
        });
        counts[face.unwrap() as usize] += 1;
    }
    assert!((340..460).contains(&counts[PlanarFace::Blank as usize]), "{counts:?}");
    assert!((60..140).contains(&counts[PlanarFace::Chaos as usize]), "{counts:?}");
    assert!((60..140).contains(&counts[PlanarFace::Planeswalker as usize]), "{counts:?}");
}
// It is a die, but it has no numerical result. [CR 706.7, 901.9d]
#[test]
fn it_is_a_die_without_numbers() {
    let s = scene(2).command(A, "Void").battlefield(B, "Witness");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, 1);
    // One ability of Witness, and the planeswalking ability.
    assert_eq!(stack_all(&mut s).stack().len(), 2);
    finish(&mut s);
    // The other 10 are for the planeswalking.
    assert_eq!(s.life(B), 31);
}
// The active player gets priority again. [CR 311.7, 901.9b]
#[test]
fn chaos_ensues() {
    let s = scene(2).command(A, "Fountain; Void").battlefield(A, "Witness");
    let mut s = s.hand(A, "Riot").start(A, PrecombatMain);
    roll(&mut s, CHAOS);
    finish(&mut s);
    assert_eq!((s.life(A), s.life(B)), (20 + 1 + 100 + 5, 25));
    // An effect can say so as well.
    s.cast_and_resolve(A, "Riot");
    finish(&mut s);
    assert_eq!((s.life(A), s.life(B)), (126 + 105, 30));
    // The planar controller controls the ability, whoever made chaos ensue.
    let s = scene(2).command(A, "Academy at Tolaria West").hand(A, "Memnite; Memnite");
    let mut s = s.hand(B, "Riot; Memnite").start(A, PrecombatMain);
    s.cast_and_resolve(B, "Riot");
    finish(&mut s);
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (0, 1));
}

// ---- Planeswalking ----

// The planeswalking ability has no source, and whoever rolled controls it. The old plane goes to the
// bottom of its owner's deck, as a new object, and the planar controller's next one is turned up.
// [CR 108.3a, 113.8, 311.6, 312.6, 701.31b, 701.31c, 701.31d, 901.7a, 901.8, 901.9c, 901.11]
// [CR 901.11a, 901.11b]
#[test]
fn the_planeswalking_ability() {
    let s = scene(2).planes(A, "Farewell; Void").planes(B, "Blank Space; Third Place");
    let mut s = s.hand(B, "Hush").battlefield(B, "Witness").start(A, PrecombatMain);
    roll(&mut s, WALK);
    stack_all(&mut s);
    let ability =
        *s.game.stack().iter().find(|o| s.game.object(**o).unwrap().controller == Some(A)).unwrap();
    assert_eq!(s.game.object(ability).unwrap().owner, A);
    finish(&mut s);
    // It planeswalked there, which Witness has seen.
    assert_eq!((face_up(&s), s.life(A), s.life(B)), (vec!["Farewell".to_string()], 23, 31));
    let old = s.game.command()[0];
    // In B's turn, B's deck counts.
    s.to_turn(B, PrecombatMain);
    roll(&mut s, WALK);
    finish(&mut s);
    assert_eq!(
        (face_up(&s), deck(&s, A)),
        (vec!["Blank Space".into()], vec!["Void".into(), "Farewell".into()])
    );
    assert_eq!(deck(&s, B), ["Third Place"]);
    // B planeswalked away from it, and has the ability that triggered on that.
    assert_eq!((s.life(A), s.life(B)), (23, 31 + 7 + 11));
    assert!(!s.game.zone(Zone::Planes, A).contains(&old));
    // It can be countered.
    s.to_turn(A, PrecombatMain);
    roll(&mut s, WALK);
    stack_all(&mut s);
    s.cast_at(B, "Hush", " ability").resolve();
    finish(&mut s);
    assert_eq!(face_up(&s), ["Blank Space"]);
}
// Only the planar controller can planeswalk. [CR 701.31a]
#[test]
fn only_the_planar_controller() {
    let s = scene(2).command(A, "Void").planes(A, "Farewell").planes(B, "Fountain");
    let mut s = s.hand(B, "Walk; All Walk").start(A, PrecombatMain);
    s.cast_and_resolve(B, "Walk");
    assert_eq!(face_up(&s), ["Void"]);
    s.cast_and_resolve(B, "All Walk");
    assert_eq!((face_up(&s), deck(&s, B)), (vec!["Farewell".to_string()], vec!["Fountain".into()]));
    // Nor in any other game.
    let s = Scenario::new().define(CARDS).hand(A, "Walk; Riot").battlefield(A, "Witness");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk");
    assert_eq!((s.stack().len(), s.game.command().len()), (0, 0));
}
// An ability of the plane one planeswalks away from looks back in time. [CR 603.10g]
#[test]
fn planeswalking_away() {
    let s = scene(2).command(A, "Sanctum of Serra").planes(A, "Void");
    let s = s.battlefield(B, "Hill Giant; Wastes").battlefield(A, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, WALK);
    s.resolve();
    assert_eq!(
        (face_up(&s), s.stack()),
        (vec!["Void".to_string()], vec!["Sanctum of Serra ability".into()])
    );
    s.resolve();
    assert_eq!(
        (s.names(A, Zone::Battlefield).len(), s.names(B, Zone::Battlefield)),
        (0, vec!["Wastes".to_string()])
    );
}
// "Until a player planeswalks." [CR 901.11]
#[test]
fn until_a_player_planeswalks() {
    let s = scene(2).command(A, "Eloren Wilds").planes(A, "Void").planes(B, "Fountain");
    let mut s = s.hand(B, "Riot").hand(A, "Walk").battlefield(B, "Memnite").start(A, PrecombatMain);
    roll(&mut s, CHAOS);
    s.expects(A, Reason::Targets).target(&["B"]).resolve();
    let can = |s: &mut Play, p| {
        s.priority(p);
        s.options().iter().any(|c| matches!(c, Choice::Cast(_)))
    };
    assert!(!can(&mut s, B));
    // Not only for this turn.
    s.to_turn(B, PrecombatMain);
    assert!(!can(&mut s, B));
    roll(&mut s, WALK);
    s.resolve();
    assert!(can(&mut s, B));
}

// ---- Phenomena ----

// One is encountered, and once its ability has left the stack, the planar controller planeswalks.
// [CR 312.4, 312.5, 312.6, 312.7, 704.6f, 901.7a, 901.11a]
#[test]
fn encountering_a_phenomenon() {
    let s = scene(2).command(A, "Void").planes(A, "Omen; Farewell; Third Place");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, WALK);
    s.resolve();
    assert_eq!((face_up(&s), s.stack()), (vec!["Omen".to_string()], vec!["Omen ability".into()]));
    assert_eq!(controller(&s), Some(A));
    let old = s.game.command()[0];
    s.resolve();
    assert!(!s.game.zone(Zone::Planes, A).contains(&old));
    assert_eq!(
        (face_up(&s), s.stack()),
        (vec!["Farewell".to_string()], vec!["Farewell ability".into()])
    );
    assert_eq!(
        (s.life(A), deck(&s, A)),
        (60, vec!["Third Place".into(), "Void".into(), "Omen".into()])
    );
    // One without an ability is left at once, as is one whose ability is countered.
    let s = scene(2).command(A, "Void").planes(A, "Nothing; Omen; Farewell").hand(B, "Hush");
    let mut s = s.hand(A, "Walk").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk");
    assert_eq!((face_up(&s), s.stack()), (vec!["Omen".to_string()], vec!["Omen ability".into()]));
    s.cast_at(B, "Hush", "Omen ability").resolve();
    assert_eq!((face_up(&s), s.life(A)), (vec!["Farewell".to_string()], 20));
}
// [CR 312.7, 704.6f]
#[test]
fn what_phenomena_do() {
    let start = |phenomenon: &str| {
        let s = scene(2).command(A, "Void").planes(A, &format!("{phenomenon}; Blank Space"));
        s.battlefield(A, "Memnite").battlefield(B, "Hill Giant").hand(A, "Walk; Memnite; Riot")
    };
    let mut s = start("Mutual Epiphany").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk").resolve();
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (6, 4));
    assert_eq!(face_up(&s), ["Blank Space"]);
    let mut s = start("Planewide Disaster").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk").resolve();
    assert_eq!((s.names(A, Zone::Graveyard).len(), s.names(B, Zone::Graveyard).len()), (2, 1));
    let mut s = start("Reality Shaping").hand(B, "Wastes").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk").pass().pass();
    // Riot is an instant.
    assert_eq!(s.expects(A, Reason::ChooseObjects).candidates().len(), 1);
    s.select(&["Memnite"]).expects(B, Reason::ChooseObjects).select(&["Wastes"]);
    assert_eq!((s.names(A, Zone::Battlefield).len(), s.names(B, Zone::Battlefield).len()), (2, 2));
}
// "Until a player planeswalks away from a plane" isn't over as the phenomenon is left.
// [CR 901.9b, 901.11]
#[test]
fn chaotic_aether() {
    let s = scene(2).command(A, "Void").planes(A, "Chaotic Aether; Fountain; Blank Space");
    let mut s = s.hand(A, "Walk; Walk").battlefield(A, "5 Wastes").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk").resolve();
    assert_eq!(face_up(&s), ["Fountain"]);
    roll(&mut s, BLANK);
    assert_eq!(s.stack(), ["Fountain ability"]);
    s.resolve();
    assert_eq!(s.life(B), 25);
    s.cast_and_resolve(A, "Walk");
    assert_eq!(face_up(&s), ["Blank Space"]);
    roll(&mut s, BLANK);
    let faces = s.batches().flatten().filter_map(|e| match e {
        Event::PlanarDie { face, .. } => Some(*face),
        _ => None,
    });
    assert_eq!(faces.collect::<Vec<_>>(), [PlanarFace::Chaos, PlanarFace::Blank]);
}
// Two planes at the same time, both of which are left later. [CR 311.7, 701.31b, 901.11c]
#[test]
fn spatial_merging() {
    let planes = "Spatial Merging; Omen; Farewell; Nothing; Fountain; Blank Space";
    let s = scene(2).command(A, "Void").planes(A, planes).hand(A, "Walk; Walk; Riot");
    let mut s = s.battlefield(B, "Witness").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk");
    stack_all(&mut s);
    while s.decision().reason != Reason::ChooseObjects {
        s.pass();
    }
    // Phenomena were only revealed.
    s.select(&["Nothing", "Omen"]);
    finish(&mut s);
    let mut up = face_up(&s);
    up.sort();
    assert_eq!(up, ["Farewell", "Fountain"]);
    assert_eq!(s.life(A), 23);
    // Witness triggers once for both, and once for the phenomenon.
    assert_eq!(s.life(B), 40);
    let below = deck(&s, A);
    assert_eq!(below, ["Blank Space", "Void", "Spatial Merging", "Nothing", "Omen"]);
    s.cast_and_resolve(A, "Riot");
    finish(&mut s);
    assert_eq!(s.life(A), 28);
    s.cast_and_resolve(A, "Walk");
    finish(&mut s);
    assert_eq!((face_up(&s), s.life(A)), (vec!["Blank Space".to_string()], 35));
}
// Cards of the planar deck are looked for. [CR 901.4]
#[test]
fn interplanar_tunnel() {
    let planes =
        "Interplanar Tunnel; Void; Omen; Blank Space; Fountain; Third Place; Farewell; Krosa";
    let s = scene(2).command(A, "Shiv").planes(A, planes).hand(A, "Walk");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk").pass().pass().expects(A, Reason::ChooseObjects);
    assert_eq!(s.candidates().len(), 5);
    s.select(&["Fountain"]);
    assert_eq!(face_up(&s), ["Fountain"]);
    let deck = deck(&s, A);
    assert_eq!((&deck[..2], deck.len()), (&["Krosa".to_string(), "Shiv".into()][..], 8));
    assert_eq!(deck[7], "Interplanar Tunnel");
}
// Chaos ensues for cards that are only revealed. [CR 311.7]
#[test]
fn chaos_for_revealed_planes() {
    let s = scene(2).command(A, "Pools of Becoming");
    let s = s.planes(A, "Fountain; Omen; Shiv; Fountain; Goldmeadow").battlefield(B, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, CHAOS);
    s.pass().pass();
    s.expects(A, Reason::ChooseObjects).select(&["Shiv", "Fountain", "Omen"]);
    let mut waiting = stack_all(&mut s).stack();
    waiting.sort();
    assert_eq!(waiting, ["Fountain ability", "Shiv ability"]);
    finish(&mut s);
    assert_eq!((s.life(A), s.life(B)), (25, 25));
    assert_eq!(s.names(A, Zone::Battlefield), ["Dragon Token"]);
    assert_eq!(deck(&s, A), ["Fountain", "Goldmeadow", "Shiv", "Fountain", "Omen"]);
    // At the end of the turn the hand goes to the bottom of the library.
    s.to(End).resolve();
    assert!(s.names(A, Zone::Hand).is_empty());
}
// Counters on a plane. [CR 122.1, 311.4]
#[test]
fn aretopolis() {
    let s = scene(2).command(A, "Aretopolis").planes(A, "Void").planes(B, "Fountain");
    let mut s = s.library(A, "40 Wastes").battlefield(A, "60 Wastes").start(A, Upkeep);
    s.resolve();
    assert_eq!(s.life(A), 21);
    s.to(PrecombatMain);
    for _ in 0..9 {
        roll(&mut s, CHAOS);
        s.resolve();
    }
    // One and one more each time, and with the tenth counter it is time to go.
    assert_eq!(s.names(A, Zone::Hand).len(), (2..=10).sum::<usize>() + 1);
    assert_eq!(s.stack(), ["Aretopolis ability"]);
    s.resolve();
    assert_eq!(face_up(&s), ["Void"]);
}
// [CR 402.2, 706.7]
#[test]
fn stairs_to_infinity() {
    let s = scene(2).command(A, "Stairs to Infinity").planes(A, "Void; Fountain");
    let mut s = s.hand(A, "9 Wastes").start(A, PrecombatMain);
    roll(&mut s, CHAOS);
    s.trigger("Stairs to Infinity");
    s.pass().pass();
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.answer(Answer::YesNo(true));
    finish(&mut s);
    assert_eq!((deck(&s, A)[0].clone(), s.names(A, Zone::Hand).len()), ("Fountain".into(), 10));
    s.to_turn(B, Upkeep);
    assert_eq!(s.names(A, Zone::Hand).len(), 10);
}

// ---- More than two players ----

// If the planar controller leaves the game, the next player is it first, until somebody else is the
// active player. [CR 311.5, 312.4, 800.4p, 901.6]
#[test]
fn the_planar_controller_leaves() {
    let s = scene(3).command(B, "Fountain").planes(A, "Void").planes(B, "Blank Space");
    let s = s.planes(C, "Third Place").hand(B, "Riot; Riot");
    let mut s = s.start(A, PrecombatMain);
    s.cast(B, "Riot").resolve();
    assert_eq!((s.stack().len(), controller(&s)), (1, Some(A)));
    s.game.concede(A);
    s.game.run();
    // The ability of the plane left with its controller.
    assert_eq!((controller(&s), s.stack().len(), face_up(&s).len()), (Some(B), 0, 1));
    s.cast_and_resolve(B, "Riot").resolve();
    assert_eq!((s.life(B), s.life(C)), (25, 25));
    s.to_turn(B, PrecombatMain);
    assert_eq!(controller(&s), Some(B));
    s.to_turn(C, PrecombatMain);
    assert_eq!(controller(&s), Some(C));
}
// If a plane leaves with its owner, there is another one at once, to which the planar controller has
// planeswalked. A planeswalking ability is over then. [CR 701.31c, 901.10, 901.10a, 901.11a, 901.11b]
#[test]
fn the_owner_of_a_plane_leaves() {
    let s = scene(3).command(B, "Farewell").planes(A, "Fountain; Void").planes(B, "Blank Space");
    let s = s.planes(C, "Third Place").battlefield(C, "Witness");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, WALK);
    stack_all(&mut s);
    assert_eq!(s.stack().len(), 2);
    s.game.concede(B);
    s.game.run();
    assert_eq!((face_up(&s), controller(&s)), (vec!["Fountain".to_string()], Some(A)));
    assert_eq!(deck(&s, A), ["Void"]);
    finish(&mut s);
    // Farewell's ability looked back, and A controls it. Witness has seen the die and the walk.
    assert_eq!((face_up(&s), s.life(A), s.life(C)), (vec!["Fountain".to_string()], 27, 31));
    // The planar controller may be the owner, and then it is the next player's plane that comes.
    let s = scene(3).command(A, "Farewell").planes(A, "Fountain").planes(B, "Omen; Blank Space");
    let mut s = s.planes(C, "Third Place").start(A, PrecombatMain);
    s.game.concede(A);
    s.game.run();
    assert_eq!((face_up(&s), controller(&s)), (vec!["Omen".to_string()], Some(B)));
    finish(&mut s);
    assert_eq!((face_up(&s), s.life(B)), (vec!["Blank Space".to_string()], 67));
}
// Abilities of phenomena stay on the stack, for the new planar controller. Other abilities of the
// player who left don't. [CR 205.3r, 312.3, 901.10, 901.10b]
#[test]
fn abilities_of_phenomena_stay() {
    let s = scene(3).command(A, "Void").planes(A, "Omen; Fountain").planes(B, "Blank Space");
    let s = s.battlefield(C, "Disguise").planes(C, "Third Place").hand(A, "Walk");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk");
    assert_eq!(s.stack(), ["Omen ability"]);
    // Nothing gives a phenomenon a subtype. [CR 205.3r, 312.3]
    let omen = s.game.chars(s.game.command()[0]);
    assert!(omen.colors.contains(Color::Red) && omen.subtypes.is_empty());
    s.game.concede(A);
    s.game.run();
    assert_eq!(
        (s.stack(), face_up(&s)),
        (vec!["Omen ability".to_string()], vec!["Blank Space".into()])
    );
    s.resolve();
    assert_eq!((s.life(B), s.life(C)), (60, 20));
}
// A planeswalking ability stays if it was only a phenomenon that left. [CR 901.10a]
#[test]
fn a_phenomenon_leaves() {
    let s = scene(3).command(B, "Omen").planes(A, "Fountain; Void").planes(B, "Blank Space");
    let mut s = s.planes(C, "Third Place").hand(A, "Riot").start(A, Upkeep);
    // It was face up with nothing on the stack, so A planeswalks.
    assert_eq!((face_up(&s), s.stack().len()), (vec!["Fountain".to_string()], 0));
    assert_eq!(deck(&s, B), ["Blank Space", "Omen"]);
    s.cast_and_resolve(A, "Riot");
    assert_eq!(s.stack(), ["Fountain ability"]);
    // The ability of the die stays.
    let s = scene(3).command(B, "Omen").command(A, "Fountain").planes(A, "Void");
    let s = s.planes(B, "Blank Space").planes(C, "Third Place");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, WALK);
    assert_eq!(s.stack().len(), 1);
    s.game.concede(B);
    s.game.run();
    assert_eq!(s.stack().len(), 1);
}

// Planes reach everybody, whatever the range of influence. [CR 801.18, 901.13]
#[test]
fn range_of_influence() {
    let rules = || Config { ranges: vec![1], ..Config::default() };
    let s = scene_like(5, rules(), PlanarDecks::Each).command(A, "Fountain; Giant World");
    let mut s = s.battlefield(C, "Memnite").hand(A, "Riot").start(A, PrecombatMain);
    let c = s.game.chars(s.permanent("Memnite"));
    assert_eq!(c.power, Some(3));
    roll(&mut s, CHAOS);
    s.resolve();
    assert_eq!([A, B, C, D].map(|p| s.life(p)), [25; 4]);
    // So do effects of their abilities that need a target.
    let s = scene_like(5, rules(), PlanarDecks::Each).command(A, "Naar Isle");
    let mut s = s.start(A, PrecombatMain);
    roll(&mut s, CHAOS);
    s.expects(A, Reason::Targets).target(&["C"]).resolve();
    assert_eq!(s.life(C), 17);
}

// ---- Two-Headed Giant ----

// The primary player of the active team is the planar controller, "you" is both of them, and each
// can roll the die for what it costs them. [CR 901.12, 901.12a, 901.12b, 901.12c, 901.12d]
#[test]
fn two_headed_giants() {
    let rules = Config::two_headed_giant(2);
    let s = scene_like(4, rules, PlanarDecks::Each).command(A, "Pools of Becoming");
    let s = s.planes(A, "Void; Shiv").planes(B, "Blank Space").planes(C, "Panopticon; Farewell");
    let s = s.planes(D, "Third Place").hand(A, "Memnite").hand(B, "2 Memnite");
    let mut s = s.battlefield(B, "Wastes").start(A, PrecombatMain);
    s.expects(A, Reason::Priority);
    assert_eq!((controller(&s), roll_cost(&s)), (Some(A), Some(0)));
    roll(&mut s, BLANK);
    // The first one of B is free as well.
    assert_eq!(roll_cost(&s), None);
    s.priority(B);
    assert_eq!(roll_cost(&s), Some(0));
    roll(&mut s, BLANK);
    s.priority(B);
    assert_eq!(roll_cost(&s), Some(1));
    // B planeswalks for the team, to a plane of the primary player.
    roll(&mut s, WALK);
    finish(&mut s);
    assert_eq!((face_up(&s), controller(&s)), (vec!["Void".to_string()], Some(A)));
    assert_eq!(deck(&s, B), ["Blank Space"]);
    s.to_turn(C, PrecombatMain);
    assert_eq!(controller(&s), Some(C));
    s.priority(D);
    let hands = |s: &Play| [C, D].map(|p| s.names(p, Zone::Hand).len());
    let before = hands(&s);
    roll(&mut s, WALK);
    finish(&mut s);
    assert_eq!(face_up(&s), ["Panopticon"]);
    assert_eq!(hands(&s), before.map(|n| n + 1));
}
// If a team leaves the game, the primary player of the next one is the planar controller.
// [CR 901.12b]
#[test]
fn a_team_leaves() {
    let teams = vec![0, 0, 1, 1, 2, 2];
    let rules = Config { teams, ..Config::two_headed_giant(2) };
    let s = scene_like(6, rules, PlanarDecks::Each).command(C, "Fountain");
    let s = s.planes(A, "Void").planes(B, "Blank Space").planes(C, "Shiv").planes(D, "Krosa");
    let s = s.planes(PlayerId(4), "Panopticon").planes(PlayerId(5), "Goldmeadow");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(controller(&s), Some(A));
    s.game.concede(B);
    s.game.run();
    assert_eq!((face_up(&s), controller(&s)), (vec!["Fountain".to_string()], Some(C)));
    s.to_turn(PlayerId(4), PrecombatMain);
    assert_eq!(controller(&s), Some(PlayerId(4)));
}

// ---- Grand Melee ----

// Each player who begins with a turn marker has a plane, and it reaches only as far as they do.
// [CR 801.18, 901.13, 901.14, 901.14a]
#[test]
fn grand_melee() {
    let mut s = scene_like(8, Config::grand_melee(), PlanarDecks::Each);
    for i in 0..8 {
        s = s.planes(PlayerId(i), "Fountain; Void");
    }
    let mut s = s.new_game();
    keep_all(&mut s, 8);
    let who = |s: &Play| -> Vec<_> {
        let all = s.game.command().iter();
        all.map(|o| s.game.object(*o).unwrap().controller.unwrap().0).collect()
    };
    assert_eq!((face_up(&s).len(), who(&s)), (2, vec![0, 4]));
    while s.game.turn().step != PrecombatMain || s.game.turn().active != A {
        idle(&mut s);
    }
    let up = face_up(&s);
    s.priority(A);
    roll(&mut s, WALK);
    while !s.stack().is_empty() {
        s.pass();
    }
    // Only their own plane was left.
    let now = face_up(&s);
    assert!(now.len() == 2 && now[0] == up[1] && now[1] != up[0], "{up:?} {now:?}");
    assert_eq!(who(&s), [4, 0]);
}
// If a marker goes with a planar controller, nobody else is one, and the plane is put away.
// [CR 901.14b]
#[test]
fn fewer_planes_in_a_grand_melee() {
    for leaver in [A, B] {
        let mut s = scene_like(8, Config::grand_melee(), PlanarDecks::Each);
        for i in 0..8 {
            s = s.planes(PlayerId(i), "Fountain; Void");
        }
        let mut s = s.new_game();
        keep_all(&mut s, 8);
        while s.game.turn().step != PrecombatMain || s.game.turn().active != A {
            idle(&mut s);
        }
        let left = |s: &Play| {
            let all = s.game.command().iter();
            all.map(|o| s.game.object(*o).unwrap().owner.0).collect::<Vec<_>>()
        };
        s.game.concede(leaver);
        s.game.run();
        // With seven players there is one marker. The one to the right of the player who left goes
        // when the turn is over. If the leaver controlled a plane, it is gone at once.
        let first: &[u8] = if leaver == A { &[4] } else { &[0, 4] };
        assert_eq!((s.game.markers().len(), &left(&s)[..]), (2, first));
        for _ in 0..400 {
            if s.game.markers().len() == 1 {
                break;
            }
            idle(&mut s);
        }
        assert_eq!((s.game.markers().len(), left(&s).len()), (1, 1), "{leaver:?}");
        // Whose turn it is controls it, or the next player.
        let active = s.game.turn().active;
        assert_eq!(controller(&s), Some(if active == A { B } else { active }));
        let away = |e: &&Event| matches!(e, Event::Did { act: Act::PlaneswalkAway, .. });
        assert_eq!(s.batches().flatten().filter(away).count(), 0);
    }
}

// What a plane does ends as soon as it is put away with the marker of a turn that is over.
// [CR 901.14b, 611.3a]
#[test]
fn a_plane_goes_with_a_marker() {
    let mut s = scene_like(8, Config::grand_melee(), PlanarDecks::Each);
    for i in 0..8 {
        s = s.planes(PlayerId(i), if i == 0 { "Shiv" } else { "Fountain" });
    }
    let mut s = s.library(A, "20 Memnite").new_game();
    keep_all(&mut s, 8);
    while s.game.turn().step != PrecombatMain || s.game.turn().active != A {
        idle(&mut s);
    }
    s.cast(A, "Memnite").resolve();
    let memnite = s.find(Zone::Battlefield, A, "Memnite");
    let abilities = |s: &Play| s.game.chars(memnite).abilities.len();
    s.game.concede(B);
    s.game.run();
    assert_eq!((s.game.markers().len(), abilities(&s)), (2, 1));
    while s.game.markers().len() == 2 {
        idle(&mut s);
    }
    assert_eq!(abilities(&s), 0);
    s.game.check_invariants().unwrap();
}

// ---- One planar deck for all ----

// The planar controller counts as the owner of all its cards.
// [CR 108.3a, 901.15, 901.15a, 901.15b, 901.15c]
#[test]
fn a_communal_deck() {
    let s = scene_like(3, Config::default(), PlanarDecks::One);
    let s =
        s.planes(A, "Void; Blank Space").planes(B, "Third Place; Fountain").command(A, "Farewell");
    let mut s = s.battlefield(C, "Witness").start(A, PrecombatMain);
    let owners = |s: &Play| {
        let all = s.game.zone(Zone::Planes, A).iter().chain(s.game.command());
        let mut all: Vec<_> = all.map(|o| s.game.object(*o).unwrap().owner).collect();
        all.dedup();
        all
    };
    assert_eq!((owners(&s), deck(&s, B).len(), deck(&s, C).len()), (vec![A], 4, 4));
    assert_eq!(s.game.observe(C).players[2].planar_deck_size, 4);
    let first = deck(&s, A)[0].clone();
    s.to_turn(B, PrecombatMain);
    assert_eq!((owners(&s), controller(&s)), (vec![B], Some(B)));
    roll(&mut s, WALK);
    finish(&mut s);
    assert_eq!((face_up(&s), deck(&s, C)[3].clone()), (vec![first], "Farewell".into()));
    // Whoever leaves, the deck stays.
    s.game.concede(B);
    s.game.run();
    assert_eq!((owners(&s), controller(&s), deck(&s, A).len()), (vec![C], Some(C), 4));
    s.to_turn(C, PrecombatMain);
    roll(&mut s, WALK);
    finish(&mut s);
    assert_eq!((face_up(&s).len(), deck(&s, C).len()), (1, 4));
}
// [CR 103.7, 901.15a]
#[test]
fn starting_with_a_communal_deck() {
    let s = scene_like(2, Config::default(), PlanarDecks::One).planes(B, "Void; Fountain; Omen");
    let mut s = s.new_game();
    keep_all(&mut s, 2);
    assert_eq!((face_up(&s).len(), controller(&s), deck(&s, A).len()), (1, Some(A), 2));
}

// ---- Other games ----

// The planar decks go along into a subgame, and the plane that is face up doesn't. [CR 730.2a]
#[test]
fn subgames() {
    for option in [PlanarDecks::Each, PlanarDecks::One] {
        let s = scene_like(2, Config::default(), option).command(A, "Void");
        let s = s.planes(A, "Fountain; Blank Space").planes(B, "Third Place; Farewell");
        let mut s = s.hand(A, "Smaller Game").start(A, PrecombatMain);
        let sizes = |s: &Play| [A, B].map(|p| deck(s, p).len());
        let before = sizes(&s);
        s.cast(A, "Smaller Game").pass().pass();
        assert_eq!(s.decision().reason, Reason::Mulligan);
        assert_eq!((sizes(&s), face_up(&s).len()), (before, 0));
        while s.decision().reason == Reason::Mulligan {
            s.answer(Answer::YesNo(false));
        }
        assert_eq!(face_up(&s).len(), 1);
        s.game.concede(A);
        s.game.run();
        assert_eq!((sizes(&s), face_up(&s)), (before, vec!["Void".to_string()]));
    }
}
// [CR 728.2]
#[test]
fn restarting() {
    for option in [PlanarDecks::Each, PlanarDecks::One] {
        let s = scene_like(2, Config::default(), option).command(A, "Void");
        let s = s.planes(A, "Fountain; Blank Space").planes(B, "Third Place; Farewell");
        let mut s = s.hand(B, "Start Over").start(B, PrecombatMain);
        s.cast(B, "Start Over").pass().pass().expects(B, Reason::Mulligan);
        let all = if option == PlanarDecks::One { [5, 5] } else { [3, 2] };
        assert_eq!(([A, B].map(|p| deck(&s, p).len()), face_up(&s).len()), (all, 0));
        s.yes_no(B, Reason::Mulligan, false).yes_no(A, Reason::Mulligan, false);
        assert_eq!((face_up(&s).len(), controller(&s)), (1, Some(B)));
    }
}

// ---- What players know ----

// Nobody knows what is in a planar deck, except for cards that everybody has seen go there.
// [CR 311.2, 901.4]
#[test]
fn what_is_known_of_planar_decks() {
    let s = scene(2).command(A, "Void").planes(A, "Fountain; Blank Space; Third Place; Farewell");
    let mut s = s.planes(B, "Shiv").start(A, PrecombatMain);
    roll(&mut s, WALK);
    s.resolve();
    let mut tops = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let g = s.game.sample(A, seed);
        let names: Vec<_> =
            (g.zone(Zone::Planes, A).iter()).map(|o| g.chars(*o).name.to_string()).collect();
        assert_eq!((names.len(), &*names[0]), (4, "Void"));
        tops.insert(names[3].clone());
    }
    assert_eq!(tops.len(), 3);
}
