//! How fast games are, on one thread: `cargo run --release -p mtg-sim --example speed`. With a number
//! after `--`, it fails if random games on any of these decks are slower than that per second.

use mtg_cards::CardDb;
use mtg_engine::{Deck, Game};
use mtg_sim::{AgentKind, Matchup, agent::random_answer};
use std::{hint::black_box, time::Instant};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let required = std::env::args().nth(1).map_or(0.0, |n| n.parse().expect("a number"));
    let mut slowest = f64::INFINITY;
    let db = CardDb::fixtures();
    let deck = |list: &[(usize, &str)]| Deck::from(db.deck(list).unwrap());
    let bears = deck(&[(17, "Forest"), (12, "Runeclaw Bear"), (11, "Centaur Courser")]);
    let anthems = deck(&[
        (17, "Plains"),
        (10, "Savannah Lions"),
        (6, "Serra Angel"),
        (4, "Glorious Anthem"),
        (3, "Honor of the Pure"),
    ]);
    let burn =
        deck(&[(17, "Mountain"), (8, "Lightning Bolt"), (8, "Gray Ogre"), (7, "Hill Giant")]);
    let matchup = |decks: [&Deck; 2], agents: [AgentKind; 2]| {
        let decks = decks.map(Clone::clone).to_vec();
        Matchup::new(decks, agents.to_vec(), CardDb::reference())
    };
    for (name, deck) in [("vanilla creatures", &bears), ("anthems", &anthems), ("burn", &burn)] {
        let agents = [
            (AgentKind::Random, 2000),
            (AgentKind::Heuristic, 300),
            (AgentKind::MonteCarlo(40), 4),
        ];
        for (agent, n) in agents {
            let m = matchup([deck, deck], [agent; 2]);
            let start = Instant::now();
            let games = m.play_many(1, n, Some(1)).unwrap();
            let per_second = n as f64 / start.elapsed().as_secs_f64();
            if agent == AgentKind::Random {
                slowest = slowest.min(per_second);
            }
            let turns: u32 = games.iter().map(|g| g.turns).sum();
            let turns = f64::from(turns) / n as f64;
            println!("{name}, {agent:?}: {per_second:.3} games per second, {turns:.1} turns each");
        }
    }

    // In the middle of a game.
    let (mut g, _) = matchup([&bears, &anthems], [AgentKind::Random; 2]).game(1, 0).unwrap();
    let mut rng = mtg_engine::rng::Rng::new(1, 1);
    while g.turn().number < 9 && g.run().is_some() {
        let answer = random_answer(g.decision().unwrap(), &mut rng);
        g.submit(answer).unwrap();
    }
    let each = |what: &str, f: &dyn Fn(u64) -> Game| {
        let (n, start) = (200_000, Instant::now());
        for i in 0..n {
            black_box(f(i));
        }
        println!("{what}: {:.0} per second", n as f64 / start.elapsed().as_secs_f64());
    };
    each("copies of a game", &|_| g.clone());
    each("sampled games", &|i| g.sample(mtg_engine::types::PlayerId(0), i));
    assert!(slowest >= required, "random games: {slowest:.0} per second, {required} required");
}
