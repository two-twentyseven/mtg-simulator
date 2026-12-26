//! How a series of games is set up, and what is told of it afterwards.

use mtg_cards::CardDb;
use mtg_engine::{
    Deck, Placement,
    card::CardDef,
    history::Played,
    state::{GameResult, LogEntry, Step, Zone},
    types::{Counters, PlayerId},
};
use mtg_sim::{AgentKind, Matchup, Outcome, Position};
use std::{collections::BTreeMap, sync::Arc};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn card(name: &str) -> Arc<CardDef> {
    CardDb::fixtures().get(name).unwrap_or_else(|| panic!("no card {name}")).clone()
}
fn deck(cards: &[(usize, &str)]) -> Deck {
    CardDb::fixtures().deck(cards).unwrap().into()
}
fn bears() -> Deck {
    deck(&[(17, "Forest"), (12, "Runeclaw Bear"), (11, "Centaur Courser")])
}
fn series(decks: Vec<Deck>, kind: AgentKind) -> Matchup {
    let agents = vec![kind; decks.len()];
    Matchup::new(decks, agents, CardDb::reference())
}

/// Over many games, everybody sits next to everybody else equally often, and in every seat.
// [CR 806.3, 807.3]
#[test]
fn random_seats() {
    let mut m = series(vec![bears(); 4], AgentKind::Random);
    m.random_seats = true;
    let mut seen: BTreeMap<Vec<PlayerId>, u32> = BTreeMap::new();
    for i in 0..2400 {
        let (game, _) = m.game(1, i).unwrap();
        let first = PlayerId((i % 4) as u8);
        let mut done = game;
        done.run();
        for p in 1..4 {
            done.concede(PlayerId(p));
        }
        done.run();
        let out = m.outcome(&done, i);
        assert_eq!(out.first, first);
        assert_eq!(out.result, GameResult::Win(out.seats[0]));
        *seen.entry(out.seats).or_default() += 1;
    }
    // 24 orders with 100 games each expected.
    assert_eq!(seen.len(), 24);
    assert!(seen.values().all(|n| (60..=145).contains(n)), "{seen:?}");
    m.random_seats = false;
    assert_eq!(m.play_one(1, 0).unwrap().seats, [0, 1, 2, 3].map(PlayerId));
}

/// What is told of a player is told of their deck, wherever they sat.
#[test]
fn outcomes_follow_the_decks() {
    // Only the first deck can do anything, so its player wins.
    let mut m = series(
        vec![bears(), deck(&[(40, "Forest")]), deck(&[(60, "Forest")])],
        AgentKind::Heuristic,
    );
    m.random_seats = true;
    (m.config.record_turns, m.config.record_plays) = (true, true);
    let games = m.play_many(3, 12, None).unwrap();
    assert!(games.iter().any(|g| g.seats[0] != A));
    for g in &games {
        assert_eq!(g.result, GameResult::Win(A));
        assert!(g.lost[0].is_none() && g.lost[1].is_some() && g.lost[2].is_some());
        assert!(g.life[0] > 0);
        let spells = g.plays.iter().filter(|p| p.what == Played::Spell);
        assert!(spells.clone().count() > 0 && spells.clone().all(|p| p.player == A));
        for t in &g.turn_ends {
            let cards = |i: usize| t.players[i].library + t.players[i].hand + t.players[i].lands;
            assert!(cards(1) <= 40 && (t.turn > 3 || cards(2) > 50));
            assert!(t.players[1].creatures + t.players[2].creatures == 0);
        }
    }
}

fn position() -> Position {
    let place = |p, zone, name| Placement::new(p, zone, card(name));
    Position {
        placed: vec![
            place(A, Zone::Battlefield, "Mountain"),
            place(A, Zone::Hand, "Lightning Bolt"),
            place(B, Zone::Battlefield, "Hill Giant"),
        ],
        active: A,
        step: Step::PrecombatMain,
        turn: 7,
        life: vec![Some(3), Some(3)],
        counters: vec![Counters::new(); 2],
        random_hand: vec![0, 2],
        lands_played: vec![1, 0],
    }
}

/// Every game begins there, with other cards where they are random.
#[test]
fn games_from_a_position() {
    let library = || deck(&[(10, "Mountain"), (10, "Hill Giant"), (10, "Memnite")]);
    let mut m = series(vec![library(), library()], AgentKind::Heuristic);
    m.position = Some(position());
    let mut hands = BTreeMap::new();
    for i in 0..60 {
        let (mut g, _) = m.game(5, i).unwrap();
        g.run();
        g.check_invariants().unwrap();
        assert_eq!((g.turn().active, g.turn().number, g.turn().step), (A, 7, Step::PrecombatMain));
        assert_eq!([A, B].map(|p| g.player(p).life), [3, 3]);
        assert_eq!((g.player(A).lands_played, g.player(B).lands_played), (1, 0));
        assert_eq!([A, B].map(|p| g.zone(Zone::Library, p).len()), [30, 28]);
        let name = |o| g.chars(o).name.to_string();
        assert_eq!(name(g.zone(Zone::Hand, A)[0]), "Lightning Bolt");
        // Its owner can see what was dealt, and nobody else.
        let seen = |p| g.observe(p).players[1].hand.len();
        assert_eq!((seen(A), seen(B)), (0, 2));
        let mut hand: Vec<_> = g.zone(Zone::Hand, B).iter().map(|o| name(*o)).collect();
        hand.sort();
        *hands.entry(hand).or_insert(0) += 1;
    }
    // Two cards of three kinds make six different hands.
    assert_eq!(hands.len(), 6, "{hands:?}");
    // Both could win now, but it is A's turn.
    m.config.record_turns = true;
    let games = m.play_many(5, 30, None).unwrap();
    assert!(games.iter().all(|g| g.result == GameResult::Win(A) && g.turns == 7));
    // It is A's first turn since the position began.
    let own = |g: &Outcome| [0, 1].map(|i| g.turn_ends[0].players[i].own_turn);
    assert!(games.iter().all(|g| g.turn_ends.len() == 1 && own(g) == [1, 0]));
    m.random_seats = true;
    assert!(m.game(5, 0).is_err());
    m.random_seats = false;
    m.position.as_mut().unwrap().random_hand[1] = 31;
    assert!(m.game(5, 0).is_err());
}

/// The records agree with each other and with how the game ended.
#[test]
fn records() {
    let mut m = series(vec![bears(), bears()], AgentKind::Heuristic);
    let plain = m.play_many(2, 10, None).unwrap();
    assert!(plain.iter().all(|g| g.turn_ends.is_empty() && g.plays.is_empty() && g.log.is_empty()));
    let c = &mut m.config;
    (c.record_turns, c.record_plays, c.record_log) = (true, true, true);
    for (g, plain) in m.play_many(2, 10, None).unwrap().into_iter().zip(plain) {
        // Whether something is recorded makes no difference to the game.
        let nothing = Outcome { turn_ends: vec![], plays: vec![], log: vec![], ..g.clone() };
        assert_eq!(nothing, plain);
        let turns: Vec<_> = g.turn_ends.iter().map(|t| t.turn).collect();
        assert_eq!(turns, (1..=g.turns).collect::<Vec<_>>());
        let last = &g.turn_ends[g.turns as usize - 1];
        assert_eq!([0, 1].map(|i| last.players[i].life), [0, 1].map(|i| g.life[i]));
        for t in &g.turn_ends {
            // They take turns, and nobody can play anything in another's turn with these decks.
            assert_eq!(t.active, PlayerId((g.first.0 + t.turn as u8 - 1) % 2));
            let other = &t.players[1 - t.active.index()];
            assert_eq!((other.drawn, other.spells, other.lands_played), (0, 0, 0));
            let now = &t.players[t.active.index()];
            assert_eq!(now.own_turn, t.turn.div_ceil(2));
            let first = t.turn == 1;
            let over = t.turn == g.turns && now.drawn == 0;
            assert!(over || now.drawn == u32::from(!first));
            let plays = |what| {
                let of = |p: &&mtg_engine::history::Play| (p.turn, p.what) == (t.turn, what);
                g.plays.iter().filter(of).cloned().collect::<Vec<_>>()
            };
            let (lands, spells) = (plays(Played::Land), plays(Played::Spell));
            assert_eq!(lands.len() as u32, now.lands_played);
            assert_eq!(spells.len() as u32, now.spells);
            assert_eq!(spells.iter().map(|p| p.mana_spent).sum::<u32>(), now.mana_spent);
            for p in lands.iter().chain(&spells) {
                assert_eq!((p.player, p.own_turn), (t.active, now.own_turn));
                let costs = card(&p.card).mana_cost.as_ref().map_or(0, |c| c.mana_value(0));
                assert_eq!(p.mana_spent, costs);
            }
        }
        let asked = g.log.iter().filter(|e| matches!(e, LogEntry::Decision { .. })).count();
        assert_eq!(asked as u64, g.decisions);
    }
}
