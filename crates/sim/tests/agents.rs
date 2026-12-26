//! What the built-in players do in situations where it is clear what is right.

use mtg_cards::CardDb;
use mtg_engine::{
    Deck, Game, GameBuilder, Placement,
    decision::{Answer, Kind, Pick, Reason},
    state::{Config, First, GameResult, Step, Zone},
    types::{CardType, ObjId, PlayerId},
};
use mtg_sim::{Agent, AgentKind, Matchup, Seat, quick::pick, run::play};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// What a player has on the battlefield, and in hand.
type Has<'a> = (&'a [&'a str], &'a [&'a str]);

/// The first main phase of A's fifth turn. Nothing was drawn yet that isn't here, and libraries are
/// all Wastes, which are of no use to anybody.
fn position(a: Has, b: Has, life: [i32; 2]) -> Game {
    let db = CardDb::fixtures();
    let card = |n: &str| db.find(n).unwrap_or_else(|| panic!("no card {n}"));
    let mut g = GameBuilder::new(Config::default(), 2).start_at(A, Step::PrecombatMain, 9);
    for (p, (field, hand)) in [(A, a), (B, b)] {
        g = g.life(p, life[p.index()]).deck(p, vec![card("Wastes"); 20]);
        for (zone, names) in [(Zone::Battlefield, field), (Zone::Hand, hand)] {
            for n in names {
                g = g.place(Placement::new(p, zone, card(n)));
            }
        }
    }
    g.build().unwrap()
}

/// Attacks with everything, and otherwise does what the heuristic player does.
struct Reckless(Box<dyn Agent>);
impl Agent for Reckless {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let d = seat.decision();
        match d.kind {
            Kind::Attack(_) => pick(d, |p, _| f64::from(u8::from(matches!(p, Pick::Attack(..))))),
            _ => self.0.decide(seat),
        }
    }
}

/// Play on until this turn is over, or the game.
fn finish_turn(mut g: Game, mut agents: [Box<dyn Agent>; 2]) -> Game {
    let turn = g.turn().number;
    while g.run().is_some() && g.turn().number == turn {
        let seat = Seat::deciding(&g).expect("something is asked");
        let answer = agents[seat.player().index()].decide(&seat);
        g.submit(answer).unwrap();
    }
    g
}
fn heuristic() -> Box<dyn Agent> {
    AgentKind::Heuristic.build(7)
}
fn sensible(g: Game) -> Game {
    finish_turn(g, [heuristic(), heuristic()])
}
fn after_attack(g: Game) -> Game {
    finish_turn(g, [Box::new(Reckless(heuristic())), heuristic()])
}

fn names(g: &Game, zone: Zone, p: PlayerId) -> Vec<String> {
    let all = g.zone(zone, p).iter().filter(|o| {
        let o = g.object(**o).expect("it is there");
        o.controller.unwrap_or(o.owner) == p
    });
    let mut all: Vec<_> = all.map(|o| g.chars(*o).name.to_string()).collect();
    all.sort();
    all
}
fn has(g: &Game, zone: Zone, p: PlayerId, name: &str) -> bool {
    names(g, zone, p).iter().any(|n| n == name)
}

#[test]
fn it_attacks_when_that_wins() {
    let bears = ["Runeclaw Bear"; 3];
    let g = sensible(position((&bears, &[]), (&["Craw Wurm"], &[]), [20, 4]));
    assert_eq!(g.result(), Some(&GameResult::Win(A)));
    // One damage short of that, and only the Wurm's controller would gain from it.
    let g = sensible(position((&bears, &[]), (&["Craw Wurm"], &[]), [20, 5]));
    assert_eq!((g.result(), g.player(B).life), (None, 5));
}

#[test]
fn it_attacks_past_what_cannot_block_well() {
    let g = sensible(position((&["Serra Angel"], &[]), (&["Runeclaw Bear"], &[]), [20, 20]));
    assert_eq!(g.player(B).life, 16);
    // Once it is tapped, the Wurm would win.
    let left_at = |life| {
        let g = sensible(position((&["Assault Griffin"], &[]), (&["Craw Wurm"], &[]), [life, 20]));
        g.player(B).life
    };
    assert_eq!((left_at(6), left_at(7)), (20, 17));
}

#[test]
fn it_blocks_what_it_can_stop() {
    let g = after_attack(position((&["Hill Giant"], &[]), (&["Craw Wurm"], &[]), [20, 20]));
    assert!(has(&g, Zone::Graveyard, A, "Hill Giant"));
    assert_eq!(g.player(B).life, 20);
    // Not if that only loses a creature.
    let g = after_attack(position((&["Craw Wurm"], &[]), (&["Runeclaw Bear"], &[]), [20, 20]));
    assert!(has(&g, Zone::Battlefield, B, "Runeclaw Bear"));
    assert_eq!(g.player(B).life, 14);
    // Except to stay alive.
    let g = after_attack(position((&["Craw Wurm"], &[]), (&["Runeclaw Bear"], &[]), [20, 6]));
    assert!(has(&g, Zone::Graveyard, B, "Runeclaw Bear"));
    assert_eq!(g.player(B).life, 6);
}

#[test]
fn it_removes_the_best_creature() {
    let mine: Has = (&["Swamp", "Swamp"], &["Terror"]);
    let g = sensible(position(mine, (&["Llanowar Elves", "Serra Angel"], &[]), [20, 20]));
    assert!(has(&g, Zone::Graveyard, B, "Serra Angel"));
    // It keeps the spell if only its own creature could be the target.
    let mine: Has = (&["Swamp", "Swamp", "Serra Angel"], &["Terror"]);
    let g = sensible(position(mine, (&[], &[]), [20, 20]));
    assert!(has(&g, Zone::Hand, A, "Terror"));
}

/// It thinks of what its spells will need: with two white mana to make in the next turn, a Forest
/// would be the wrong land now.
#[test]
fn it_plays_the_land_it_will_need() {
    for land in ["Plains", "Forest"] {
        let hand = ["Forest", land, "Plains", "White Knight"];
        let g = sensible(position((&[], &hand), (&[], &[]), [20, 20]));
        assert!(has(&g, Zone::Battlefield, A, "Plains"), "{hand:?}");
    }
    // Not even for many that cost more.
    let hand =
        ["Forest", "Plains", "Plains", "White Knight", "Craw Wurm", "Craw Wurm", "Craw Wurm"];
    let g = sensible(position((&[], &hand), (&[], &[]), [20, 20]));
    assert!(has(&g, Zone::Battlefield, A, "Plains"));
    // One that enters tapped comes first if there is nothing to cast yet.
    let hand = ["Forest", "Cryptic Spires (W G)", "Watchwolf"];
    let g = sensible(position((&[], &hand), (&[], &[]), [20, 20]));
    assert!(has(&g, Zone::Battlefield, A, "Cryptic Spires"));
}

#[test]
fn it_sees_that_a_spell_wins() {
    let mine: Has = (&["Mountain"], &["Lightning Bolt"]);
    let g = sensible(position(mine, (&["Hill Giant"], &[]), [20, 3]));
    assert_eq!(g.result(), Some(&GameResult::Win(A)));
    let g = sensible(position(mine, (&["Hill Giant"], &[]), [20, 20]));
    assert!(has(&g, Zone::Graveyard, B, "Hill Giant"));
}

#[test]
fn it_pays_so_that_the_rest_can_be_cast_too() {
    let mine: Has = (&["Forest", "Mountain", "Forest"], &["Runeclaw Bear", "Lightning Bolt"]);
    let g = sensible(position(mine, (&["Hill Giant"], &[]), [20, 20]));
    assert_eq!(names(&g, Zone::Hand, A), Vec::<String>::new());
    assert!(has(&g, Zone::Battlefield, A, "Runeclaw Bear"));
    assert!(has(&g, Zone::Graveyard, B, "Hill Giant"));
}

#[test]
fn it_plays_the_land_it_needs() {
    for hand in [["Mountain", "Forest", "Runeclaw Bear"], ["Forest", "Mountain", "Runeclaw Bear"]] {
        let g = sensible(position((&["Mountain"], &hand), (&[], &[]), [20, 20]));
        assert_eq!(names(&g, Zone::Hand, A), ["Mountain"]);
        assert!(has(&g, Zone::Battlefield, A, "Runeclaw Bear"));
    }
}

#[test]
fn it_keeps_what_is_for_combat_until_then() {
    let mine: Has = (&["Forest", "Runeclaw Bear"], &["Giant Growth"]);
    let g = sensible(position(mine, (&["Craw Wurm"], &[]), [20, 20]));
    assert!(has(&g, Zone::Hand, A, "Giant Growth"));
    let g = after_attack(position(mine, (&["Centaur Courser"], &[]), [20, 20]));
    assert!(has(&g, Zone::Battlefield, A, "Runeclaw Bear"));
    assert!(has(&g, Zone::Graveyard, B, "Centaur Courser"));
}

fn matchup(cards: &[(usize, &str)], agents: [AgentKind; 2]) -> Matchup {
    let decks = vec![Deck::from(CardDb::fixtures().deck(cards).unwrap()); 2];
    Matchup::new(decks, agents.to_vec(), CardDb::reference())
}
const MIXED: &[(usize, &str)] = &[
    (9, "Mountain"),
    (8, "Forest"),
    (4, "Lightning Bolt"),
    (4, "Giant Growth"),
    (8, "Runeclaw Bear"),
    (7, "Centaur Courser"),
];

#[test]
fn it_only_keeps_hands_it_can_play() {
    for deck in [[(60, "Forest")], [(60, "Runeclaw Bear")]] {
        let mut m = matchup(&deck, [AgentKind::Heuristic, AgentKind::Idle]);
        m.config.first = First::Player(A);
        let (mut g, mut agents) = m.game(1, 0).unwrap();
        while g.run().is_some_and(|d| d.reason != Reason::Priority) {
            let seat = Seat::deciding(&g).expect("something is asked");
            let answer = agents[seat.player().index()].decide(&seat);
            g.submit(answer).unwrap();
        }
        // Five cards are always kept.
        assert_eq!([A, B].map(|p| g.player(p).mulligans), [2, 0]);
    }
    // What it puts on the bottom leaves it with some of each.
    let m = matchup(MIXED, [AgentKind::Heuristic; 2]);
    let mut smaller = 0;
    for i in 0..60 {
        let (mut g, mut agents) = m.game(2, i).unwrap();
        while g.run().is_some_and(|d| d.reason != Reason::Priority) {
            let seat = Seat::deciding(&g).expect("something is asked");
            let answer = agents[seat.player().index()].decide(&seat);
            g.submit(answer).unwrap();
        }
        for p in [A, B].into_iter().filter(|p| g.player(*p).mulligans == 1) {
            smaller += 1;
            let lands = |o: &&ObjId| g.chars(**o).is(CardType::Land);
            let lands = g.player(p).hand.iter().filter(lands).count();
            assert!((2..=4).contains(&lands), "it kept {lands} lands of six cards");
        }
    }
    assert!(smaller > 5);
}

#[test]
fn it_beats_a_random_player() {
    let m = matchup(MIXED, [AgentKind::Heuristic, AgentKind::Random]);
    let games = m.play_many(1, 60, None).unwrap();
    let won = games.iter().filter(|g| g.result == GameResult::Win(A)).count();
    assert!(won >= 58, "it won only {won} of 60 games");
}

/// Its answers depend on nothing its player can't see: with the hidden cards exchanged, they are the
/// same ones.
#[test]
fn it_does_not_look_at_hidden_cards() {
    let few = AgentKind::MonteCarlo(4);
    for kind in [AgentKind::Heuristic, AgentKind::Idle, AgentKind::Random, few] {
        let m = matchup(MIXED, [kind; 2]);
        for i in 0..if kind == few { 2 } else { 6 } {
            let (mut g, mut agents) = m.game(3, i).unwrap();
            let (_, mut others) = m.game(3, i).unwrap();
            let mut asked = 0;
            while g.run().is_some() {
                asked += 1;
                let seat = Seat::deciding(&g).expect("something is asked");
                let p = seat.player();
                let answer = agents[p.index()].decide(&seat);
                let other = g.sample(p, asked);
                let seat = Seat::deciding(&other).expect("the same is asked");
                assert_eq!(others[p.index()].decide(&seat), answer, "{:?}", g.decision());
                g.submit(answer).unwrap();
            }
        }
    }
}

/// Playing games to the end in one's head is better than looking one step ahead.
#[test]
fn searching_beats_looking_one_step_ahead() {
    let creatures = [(17, "Forest"), (12, "Runeclaw Bear"), (11, "Centaur Courser")];
    let m = matchup(&creatures, [AgentKind::MonteCarlo(40), AgentKind::Heuristic]);
    let games = m.play_many(1, 100, None).unwrap();
    let won = games.iter().filter(|g| g.result == GameResult::Win(A)).count();
    // 65 expected, with a standard deviation of 5.
    assert!(won > 52, "it won {won} of 100");
}

#[test]
fn searching_finds_what_wins_now() {
    let search = || AgentKind::MonteCarlo(20).build(1);
    let mine: Has = (&["Mountain"], &["Lightning Bolt"]);
    let g = position(mine, (&["Hill Giant"], &[]), [20, 3]);
    assert_eq!(finish_turn(g, [search(), search()]).result(), Some(&GameResult::Win(A)));
}

#[test]
fn an_idle_player_does_nothing() {
    let m = matchup(MIXED, [AgentKind::Idle, AgentKind::Heuristic]);
    let (mut g, mut agents) = m.game(1, 0).unwrap();
    play(&mut g, &mut agents);
    assert_eq!(g.result(), Some(&GameResult::Win(B)));
    assert!(g.zone(Zone::Battlefield, A).iter().all(|o| g.object(*o).unwrap().owner == B));
    assert!(g.player(B).life == 20);
}
