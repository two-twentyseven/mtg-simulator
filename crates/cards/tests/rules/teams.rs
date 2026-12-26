//! Games between teams whose players take their own turns. CR 102.3, 102.4, 804, 808, 809, 811.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Game,
    card::Keyword,
    decision::Reason,
    decks::team_problems,
    state::{Attacks, Config, First, LossReason},
};
use std::collections::BTreeSet;

const CARDS: &str = r#"[
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Doom All", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseGame(Players)])]),
  (name: "Drain", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseLife(who: Opponents, amount: N(1))])]),
  (name: "Rise", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: Team, amount: N(1))])]),
  (name: "Hit", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Watch", types: [Artifact], abilities: [
    Triggered(when: Does(act: CommitCrime, who: You),
      body: (effects: [GainLife(who: You, amount: N(5))]))]),
  (name: "Truce", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [DrawGame])]),
  (name: "Victory", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [WinGame(You)])]),
  (name: "Siege", mana_cost: "{0}", types: [Battle], subtypes: ["Siege"], defense: 3),
  (name: "Hollow", types: [Enchantment], abilities: [
    Static(what: [Type(Creature)], does: [LoseAbilities])]),
  (name: "Verdict", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      LoseGame(Target(0)),
      Choose(who: Target(0), from: [Player], slot: "it"),
      LoseLife(who: Slot("it"), amount: N(3))])]),
  (name: "Fort", types: [Creature], power: 1, toughness: 9),
  (name: "Swift", types: [Creature], power: 2, toughness: 2, abilities: [Keyword(Haste)]),
]"#;
const E: PlayerId = PlayerId(4);
const F: PlayerId = PlayerId(5);
const ALL: [PlayerId; 6] = [A, B, C, D, E, F];

fn scene(rules: Config) -> Scenario {
    let n = rules.teams.len();
    let change = |c: &mut Config| {
        c.teams = rules.teams;
        c.emperors = rules.emperors;
        c.deploy_creatures = rules.deploy_creatures;
        c.attacks = rules.attacks;
        c.ranges = rules.ranges;
    };
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for p in ALL.into_iter().take(n) {
        s = s.library(p, "20 Island");
    }
    s
}
/// A and B against C and D.
fn pairs() -> Scenario {
    scene(Config::team_vs_team(&[2, 2]))
}
/// A, B, and C against D, E, and F. B and E are the emperors.
fn emperors() -> Scenario {
    scene(Config::emperor(2, 3))
}
/// A and C against B and D, sitting in that order.
fn alternating() -> Scenario {
    scene(Config::alternating_teams(2, 2))
}
fn forests(players: usize) -> Vec<Deck> {
    vec![CardDb::fixtures().deck(&[(40, "Forest")]).unwrap().into(); players]
}
fn lives(s: &Play) -> Vec<i32> {
    s.game.players().iter().map(|p| p.life).collect()
}
fn doom(s: &mut Play, who: &str) {
    let p = s.decision().player;
    s.cast_at(p, "Doom", who);
    while s.result().is_none() && !s.stack().is_empty() {
        s.pass();
    }
}
fn playing(s: &Play) -> Vec<PlayerId> {
    ALL.into_iter().take(s.game.players().len()).filter(|p| s.game.is_playing(*p)).collect()
}
/// Whom this attacker can't attack, as attackers are declared.
fn out_of_reach(s: &Play, attacker: &str) -> Vec<PlayerId> {
    let it = s.permanent(attacker);
    let d = s.decision().clone();
    let all = playing(s).into_iter();
    all.filter(|p| d.check(&Answer::Attack(vec![(it, (*p).into())])).is_err()).collect()
}

// ---- Teammates and opponents ----

// [CR 102.3, 808.1]
#[test]
fn opponents_are_on_other_teams() {
    let mut s = pairs().hand(A, "Drain; Rise").start(A, PrecombatMain);
    s.cast(A, "Drain").resolve();
    assert_eq!(lives(&s), [20, 20, 19, 19]);
    // [CR 102.4]
    s.cast(A, "Rise").resolve();
    assert_eq!(lives(&s), [21, 21, 19, 19]);
    // Without teams, that is the player alone.
    let mut s = Scenario::of(3).define(CARDS).hand(A, "Rise").start(A, PrecombatMain);
    s.cast(A, "Rise").resolve();
    assert_eq!(lives(&s), [21, 20, 20]);
}

// "Warriors your team controls have haste." [CR 102.4]
#[test]
fn rushblade_commander() {
    let s = pairs().battlefield(A, "Rushblade Commander (sick)");
    let s = s.battlefield(B, "Aurora Champion (sick)").battlefield(C, "Aurora Champion (sick)");
    let s = s.start(A, PrecombatMain);
    let has = |name: &str| s.game.chars(s.permanent(name)).has(Keyword::Haste);
    assert!(has("Rushblade Commander") && has("B's Aurora Champion"));
    assert!(!has("C's Aurora Champion"));
}

// "If your team controls another Warrior." [CR 102.4]
#[test]
fn aurora_champion() {
    for (other, taps) in [(B, true), (C, false)] {
        let s = pairs().battlefield(A, "Aurora Champion; Memnite");
        let mut s = s.battlefield(other, "Rushblade Commander").start(A, BeginCombat);
        s.attack_at(&[("Aurora Champion", "D")]);
        assert_eq!(s.decision().reason == Reason::Targets, taps);
        if taps {
            s.target(&["Memnite"]).resolve();
            assert!(s.tapped("Memnite"));
        }
    }
}

// Both creatures deal damage equal to their own power, at once. [CR 102.4, 120.2b]
#[test]
fn combo_attack() {
    let s = pairs().battlefield(A, "3 Forest; Hill Giant").battlefield(B, "Runeclaw Bear");
    let s = s.battlefield(C, "Fort");
    let mut s = s.hand(A, "Combo Attack").start(A, PrecombatMain);
    s.begin_cast(A, "Combo Attack");
    assert_eq!(s.candidates(), ["Hill Giant", "Runeclaw Bear"]);
    s.target(&["Hill Giant", "Runeclaw Bear"]).target(&["Fort"]).pay().resolve();
    assert_eq!(s.damage("Fort"), 5);
}

// "Each of your teammates creates a token that's a copy of this enchantment." Those are tokens, and
// so create no more. [CR 102.3]
#[test]
fn imperial_mask() {
    let s = pairs().battlefield(A, "5 Plains").hand(A, "Imperial Mask").hand(C, "Hit");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Imperial Mask").resolve().resolve();
    assert_eq!(s.names(B, Zone::Battlefield), ["Imperial Mask"]);
    assert!(s.names(D, Zone::Battlefield).is_empty());
    s.priority(C).begin_cast(C, "Hit");
    assert_eq!(s.candidates(), ["C", "D"]);
}

// Doing something to a teammate is no crime. [CR 102.3, 700.13]
#[test]
fn crimes_are_against_opponents() {
    let mut s = pairs().battlefield(A, "Watch").hand(A, "2 Hit").start(A, PrecombatMain);
    s.cast_at(A, "Hit", "B").resolve();
    assert!(s.stack().is_empty());
    s.cast_at(A, "Hit", "C");
    assert_eq!(s.stack().len(), 2);
}

// Its protector is an opponent. [CR 102.3, 310.12a]
#[test]
fn a_siege_among_teams() {
    let mut s = pairs().hand(A, "Siege").start(A, PrecombatMain);
    s.cast(A, "Siege");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(A, Reason::Protector);
    assert_eq!(s.candidates(), ["C", "D"]);
}

// Another opponent chooses instead of one who has left, but any player can for a teammate.
// [CR 800.4g]
#[test]
fn choices_of_departed_opponents_and_teammates() {
    let mut s = pairs().hand(A, "Verdict").start(A, PrecombatMain);
    s.cast_at(A, "Verdict", "D");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(C, Reason::ChooseObjects);
    let mut s = pairs().hand(A, "Verdict").start(A, PrecombatMain);
    s.cast_at(A, "Verdict", "B");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(A, Reason::StandIn);
    assert_eq!(s.options(), [Choice::Player(C), Choice::Player(D)]);
}

// ---- Winning and losing ----

// A team is in the game as long as one of its players is, and wins with all of them.
// [CR 104.2a, 104.2c, 104.3g]
#[test]
fn a_team_wins() {
    let mut s = pairs().hand(A, "3 Doom").start(A, PrecombatMain);
    doom(&mut s, "B");
    doom(&mut s, "C");
    assert_eq!((s.result(), playing(&s)), (None, vec![A, D]));
    doom(&mut s, "D");
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A, B])));
    assert_eq!(s.game.player(B).lost, Some(LossReason::Effect));
}

// Nobody who is left on a team is alone if their opponents are gone. [CR 104.2a, 104.2c]
#[test]
fn both_players_of_a_team_are_left() {
    let mut s = pairs().hand(A, "2 Doom").start(A, PrecombatMain);
    doom(&mut s, "C");
    doom(&mut s, "D");
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A, B])));
}

// [CR 104.4d]
#[test]
fn all_teams_lose_at_once() {
    let mut s = pairs().hand(A, "Doom; Doom All").start(A, PrecombatMain);
    doom(&mut s, "D");
    s.cast(A, "Doom All");
    while s.result().is_none() {
        s.pass();
    }
    assert_eq!(s.result(), Some(&GameResult::Draw));
}

// The game is a draw for the first team, and one player of the second plays on with the third.
// [CR 104.4e, 104.4g]
#[test]
fn a_draw_for_a_team() {
    let s = scene(Config { ranges: vec![1], ..Config::team_vs_team(&[2, 2, 2]) });
    let mut s = s.hand(B, "Truce").start(B, PrecombatMain);
    s.cast(B, "Truce");
    while !s.stack().is_empty() {
        s.pass();
    }
    let lost = |s: &Play| ALL.map(|p| s.game.player(p).lost);
    let drawn = Some(LossReason::Drawn);
    assert_eq!(lost(&s), [drawn, drawn, drawn, None, None, None]);
    assert_eq!(s.result(), None);
}

// ---- Team vs. Team ----

// Several opponents can be attacked at once, and teammates never. [CR 102.3, 808.3, 808.3a]
#[test]
fn attacking_the_other_team() {
    let mut s = pairs().battlefield(A, "Memnite; Hill Giant").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    assert_eq!(out_of_reach(&s, "Memnite"), [A, B]);
    s.attack_at(&[("Memnite", "C"), ("Hill Giant", "D")]).to_turn(B, Upkeep);
    assert_eq!(lives(&s), [20, 20, 19, 17]);
}

// The player in the middle of a random team goes first, or the one to the left of its midpoint.
// Nobody chooses. The seats are in the order in which the decks are given.
// [CR 808.2, 808.4, 809.4]
#[test]
fn who_goes_first() {
    let first = |rules: Config, seed: u64| {
        let config = Config { seed, first: First::RandomChooser, ..rules };
        let n = config.teams.len();
        let mut game = Game::new(config, forests(n)).unwrap();
        let reason = game.run().unwrap().reason;
        assert_ne!(reason, Reason::StartingPlayer);
        game.turn().active
    };
    let seen =
        |rules: Config| -> BTreeSet<_> { (0..20).map(|i| first(rules.clone(), i)).collect() };
    assert_eq!(seen(Config::team_vs_team(&[2, 2])), [B, D].into());
    assert_eq!(seen(Config::team_vs_team(&[3, 2])), [B, E].into());
    assert_eq!(seen(Config::emperor(2, 3)), [B, E].into());
}

// Teammates may look at each other's hands. A card one of them draws or puts back is no secret to the
// other. [CR 808.5, 809.7]
#[test]
fn hands_of_teammates() {
    let s = pairs().hand(A, "Memnite; Hill Giant").hand(C, "Gray Ogre");
    let mut s = s.start(A, Upkeep);
    let hand = |s: &Play, viewer: PlayerId, of: PlayerId| {
        s.game.observe(viewer).players[of.index()].hand.len()
    };
    assert_eq!((hand(&s, B, A), hand(&s, C, A), hand(&s, B, C)), (2, 0, 0));
    s.to(Draw);
    assert_eq!((hand(&s, B, A), hand(&s, C, A)), (3, 0));
    for i in 0..10 {
        assert_eq!(s.game.sample(B, i).observe(B), s.game.observe(B));
    }
}

// ---- Emperor ----

// Emperors reach two seats far and generals one, and everybody attacks only those next to them.
// [CR 809.1, 809.2, 809.3, 809.3a, 809.3c, 809.3c#1]
#[test]
fn reach_in_an_emperor_game() {
    let mut s = emperors().battlefield(A, "Memnite").start(A, BeginCombat);
    let reach = |s: &Play, p: PlayerId| s.game.observe(A).players[p.index()].reach.clone();
    assert_eq!(reach(&s, A), [A, B, F]);
    assert_eq!(reach(&s, B), [A, B, C, D, F]);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    assert_eq!(out_of_reach(&s, "Memnite"), [A, B, C, D, E]);
    // The emperor's range is farther than they can attack.
    for emperor in [B, E] {
        let mut s = emperors().battlefield(emperor, "Memnite").start(emperor, BeginCombat);
        s.to(DeclareAttackers).expects(emperor, Reason::Attackers);
        assert_eq!(out_of_reach(&s, "Memnite"), ALL);
    }
}

// Generals can lose, but without its emperor a team has lost. [CR 104.3i, 809.5, 809.5b]
#[test]
fn an_emperor_loses() {
    let mut s = emperors().hand(A, "Doom").hand(D, "Doom").start(A, PrecombatMain);
    doom(&mut s, "F");
    assert_eq!((s.result(), playing(&s)), (None, vec![A, B, C, D, E]));
    s.game.concede(E);
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A, B, C])));
    assert_eq!(s.game.player(D).lost, Some(LossReason::Emperor));
}

// With three teams, the others go on. [CR 104.3i, 809.5b, 809.6]
#[test]
fn one_of_three_emperors_loses() {
    let rules = Config::emperor(3, 3);
    let mut s = Scenario::of_with(9, |c| {
        (c.teams, c.emperors, c.ranges, c.attacks) =
            (rules.teams, rules.emperors, rules.ranges, rules.attacks);
    });
    for i in 0..9 {
        s = s.library(PlayerId(i), "20 Island");
    }
    let mut s = s.start(A, PrecombatMain);
    s.game.concede(E);
    s.game.run();
    let left: Vec<_> = (0..9).filter(|i| s.game.is_playing(PlayerId(*i))).collect();
    assert_eq!((left, s.result()), (vec![0, 1, 2, 6, 7, 8], None));
    s.game.concede(B);
    let winners = vec![PlayerId(6), PlayerId(7), PlayerId(8)];
    assert_eq!(s.result(), Some(&GameResult::TeamWin(winners)));
}

// [CR 104.2d, 809.5a]
#[test]
fn an_emperor_wins() {
    // All opponents within range lose, which are only the generals. [CR 801.14]
    let mut s = emperors().hand(B, "Victory").start(B, PrecombatMain);
    s.cast(B, "Victory").resolve();
    assert_eq!((s.result(), playing(&s)), (None, vec![A, B, C, E]));
    // If the emperor wins, so does the team, even if the generals had lost.
    s.game.concede(A);
    s.game.concede(E);
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A, B, C])));
}

// It is a draw for the generals too, even for one who is out of range. [CR 104.4h, 809.5c]
#[test]
fn a_draw_for_an_emperor() {
    let rules = Config { ranges: vec![1, 1, 1, 1, 1, 1, 1, 1, 1, 1], ..Config::emperor(2, 5) };
    let mut s = Scenario::of_with(10, |c| {
        (c.teams, c.emperors, c.ranges) = (rules.teams, rules.emperors, rules.ranges);
    });
    for i in 0..10 {
        s = s.library(PlayerId(i), "20 Island");
    }
    let mut s = s.define(CARDS).hand(C, "Truce").start(C, PrecombatMain);
    s.cast(C, "Truce");
    while s.result().is_none() {
        s.pass();
    }
    let lost = [0, 1, 2, 3, 4].map(|i| s.game.player(PlayerId(i)).lost);
    assert_eq!(lost, [Some(LossReason::Drawn); 5]);
}

// ---- Deploying creatures ----

// "{T}: Target teammate gains control of this creature. Activate only as a sorcery."
// [CR 804.1, 804.2, 809.3b]
#[test]
fn deploying_a_creature() {
    let s = emperors().battlefield(B, "Memnite; Hill Giant (sick); Swift (sick)");
    let mut s = s.start(B, PrecombatMain);
    assert!(s.can_activate("Memnite") && s.can_activate("Swift"));
    assert!(!s.can_activate("Hill Giant"));
    s.activate("Memnite").expects(B, Reason::Targets);
    assert_eq!(s.candidates(), ["C", "A"]);
    s.target(&["C"]);
    assert!(!s.can_activate("Swift"), "only as a sorcery");
    s.resolve();
    assert_eq!(s.names(C, Zone::Battlefield), ["Memnite"]);
    assert!(s.tapped("Memnite"));
    // It stays there.
    s.to_turn(C, PrecombatMain);
    assert!(s.can_activate("Memnite"));
    assert!(!s.can_activate("Swift"), "it isn't B's turn");
}

// Something that becomes a creature gets the ability, and a creature can lose it. [CR 804.2]
#[test]
fn only_creatures_can_be_deployed() {
    let mut s = emperors().battlefield(B, "Mutavault; 2 Forest").start(B, PrecombatMain);
    let abilities = |s: &Play| s.game.chars(s.permanent("Mutavault")).abilities.len();
    let before = abilities(&s);
    s.activate("Mutavault").pay().resolve();
    assert_eq!(abilities(&s), before + 1);
    let s = emperors().battlefield(B, "Memnite; Hollow").start(B, PrecombatMain);
    assert!(!s.can_activate("Memnite"));
}

// The other games between teams don't have it, and Team vs. Team has no limited range of influence.
// [CR 808.3b, 811.2c]
#[test]
fn creatures_that_cant_be_deployed() {
    for s in [pairs(), alternating()] {
        let s = s.battlefield(A, "Memnite").start(A, PrecombatMain);
        assert!(!s.can_activate("Memnite"));
    }
    let s = scene(Config::team_vs_team(&[3, 3])).start(A, PrecombatMain);
    assert_eq!(s.game.observe(A).players[0].reach, ALL);
}

// ---- Alternating Teams ----

// Nobody sits next to a teammate, and one attacks only those next to them.
// [CR 811.1, 811.2, 811.2a, 811.2b, 811.3, 811.3#1, 811.4]
#[test]
fn attacking_in_alternating_teams() {
    assert_eq!(Config::alternating_teams(3, 3).teams, [0, 1, 2, 0, 1, 2, 0, 1, 2]);
    let six = || scene(Config::alternating_teams(2, 3));
    let mut s = six().battlefield(A, "Memnite").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    assert_eq!(out_of_reach(&s, "Memnite"), [A, C, D, E]);
    assert_eq!(s.game.observe(A).players[0].reach, [A, B, C, E, F]);
    let left = Config { attacks: Attacks::Left, ..Config::alternating_teams(2, 3) };
    let mut s = scene(left).battlefield(A, "Memnite").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    assert_eq!(out_of_reach(&s, "Memnite"), [A, C, D, E, F]);
}

// Next to a teammate on the left, nobody can be attacked there. [CR 803.1a, 803.1b]
#[test]
fn a_teammate_in_between() {
    for (attacks, active, can) in
        [(Attacks::Left, A, vec![]), (Attacks::Left, B, vec![C]), (Attacks::Right, A, vec![D])]
    {
        let s = scene(Config { attacks, ..Config::team_vs_team(&[2, 2]) });
        let mut s = s.battlefield(active, "Memnite").start(active, BeginCombat);
        s.to(DeclareAttackers).expects(active, Reason::Attackers);
        let not = out_of_reach(&s, "Memnite");
        let all = [A, B, C, D].into_iter().filter(|p| !not.contains(p)).collect::<Vec<_>>();
        assert_eq!(all, can);
    }
}

// Teammates who don't sit next to each other can't look at each other's hands, until the player
// between them has left. [CR 811.5]
#[test]
fn hands_in_alternating_teams() {
    let mut s = alternating().hand(A, "Memnite").start(A, PrecombatMain);
    let seen = |s: &Play| s.game.observe(C).players[0].hand.len();
    assert_eq!(seen(&s), 0);
    s.game.concede(B);
    s.game.run();
    assert_eq!(seen(&s), 1);
}

// ---- What isn't possible ----

// [CR 804.1, 806.2c, 809.1, 809.2, 809.6]
#[test]
fn teams_that_cant_play() {
    let build = |config: Config, players: usize| Game::new(config, forests(players)).map(|_| ());
    let default = Config::default;
    assert!(build(Config::emperor(2, 3), 6).is_ok());
    assert!(build(Config { deploy_creatures: true, ..default() }, 4).is_err());
    assert!(build(Config { emperors: true, ..default() }, 6).is_err());
    assert!(build(Config::team_vs_team(&[2, 2]), 3).is_err());
    assert!(build(Config::team_vs_team(&[4]), 4).is_err());
    assert!(build(Config { emperors: true, ..Config::team_vs_team(&[3, 4]) }, 7).is_err());
    assert!(build(Config { emperors: true, ..Config::team_vs_team(&[2, 2]) }, 4).is_err());
    assert!(build(Config { emperors: true, ..Config::alternating_teams(2, 3) }, 6).is_err());
}

// All cards of a shared pool are in some deck or sideboard of the team. [CR 100.4c, 100.4d]
#[test]
fn limited_decks_of_a_team() {
    let cards = |list: &[(usize, &str)]| CardDb::fixtures().deck(list).unwrap();
    let pool = cards(&[(10, "Memnite"), (3, "Hill Giant")]);
    let deck = |main: &[(usize, &str)], side: &[(usize, &str)]| Deck {
        main: cards(main),
        sideboard: cards(side),
        ..Deck::default()
    };
    let first = deck(&[(33, "Forest"), (7, "Memnite")], &[]);
    let good = [first.clone(), deck(&[(37, "Forest"), (3, "Hill Giant")], &[(3, "Memnite")])];
    assert!(team_problems(&good, pool.clone()).is_empty());
    let twice = [first.clone(), deck(&[(36, "Forest"), (4, "Memnite")], &[(3, "Hill Giant")])];
    assert_eq!(team_problems(&twice, pool.clone()), ["11 Memnite, and 10 in the card pool"]);
    let few = [first, deck(&[(36, "Forest"), (3, "Memnite")], &[(2, "Hill Giant")])];
    let expected = [
        "deck 2: a deck needs 40 cards and this one has 39",
        "1 Hill Giant of the card pool isn't in the sideboard",
    ];
    assert_eq!(team_problems(&few, pool), expected);
}
