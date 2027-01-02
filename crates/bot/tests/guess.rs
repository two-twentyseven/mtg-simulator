//! Guessing the opponent's hand from what they did.

use mtg_bot::{
    decks,
    guess::{COUNT, Habits, Situation, hands, names},
    memory::{MEMORY, remembered},
};
use mtg_cards::CardDb;
use mtg_engine::{Game, decision::Kind, names::Reference, state::Config};
use mtg_sim::{AgentKind, Matchup, Seat, agent::Agent, heuristic::Heuristic};
use serde_json::json;

const GREEN: &str = "17 Forest\n6 Giant Growth\n17 Runeclaw Bear";

/// Each attack and block of some games between two `Heuristic`s.
fn watch(mut see: impl FnMut(&Game, &Seat)) {
    let deck = decks::read(CardDb::fixtures(), "a test", GREEN).unwrap().deck;
    let config = Config { record_public: true, ..Config::default() };
    for index in 0..3 {
        let both = vec![deck.clone(); 2];
        let m = Matchup::new(both, vec![AgentKind::Heuristic; 2], Reference::default());
        let (mut g, _) = Matchup { config: config.clone(), ..m }.game(5, index).unwrap();
        let mut players = [0, 1].map(Heuristic::new);
        while g.run().is_some() {
            let seat = Seat::deciding(&g).unwrap();
            if matches!(seat.decision().kind, Kind::Attack(_) | Kind::Block(_)) {
                see(&g, &seat);
            }
            let a = players[seat.player().index()].decide(&seat);
            g.submit(a).unwrap();
        }
    }
}

/// The situation is the same in the true game and in all samples, or the guess would use something that nobody can know.
#[test]
fn a_situation_is_what_everybody_sees() {
    let (mut asked, mut varied) = (0, false);
    watch(|g, seat| {
        let me = seat.player();
        let s = Situation::new(g, me);
        for seed in 0..3 {
            let other = seat.sample(seed);
            assert_eq!(s, Situation::new(&other, me));
            varied |= s.facts(g) != s.facts(&other);
        }
        asked += 1;
    });
    assert!(asked > 20 && varied, "{asked} questions");
}

/// What a network remembers is the same in all samples too, each number says something, and without a record it is nothing.
#[test]
fn a_memory_is_what_everybody_saw() {
    let mut seen: [Vec<f32>; MEMORY] = Default::default();
    watch(|g, seat| {
        let me = seat.player();
        let now = remembered(g, me);
        (0..3).for_each(|seed| assert_eq!(now, remembered(&seat.sample(seed), me)));
        for (all, x) in seen.iter_mut().zip(now) {
            assert!((0.0..=3.0).contains(&x), "{now:?}");
            if !all.contains(&x) {
                all.push(x);
            }
        }
    });
    let same: Vec<usize> = (0..MEMORY).filter(|i| seen[*i].len() < 2).collect();
    // All creatures here are equally big, so that nobody can attack into a bigger one: that is the number 7.
    assert_eq!(same, [7], "these never change");
    let deck = decks::read(CardDb::fixtures(), "a test", GREEN).unwrap().deck;
    let g = Game::with_reference(Config::default(), vec![deck; 2], Reference::default()).unwrap();
    assert_eq!(remembered(&g, mtg_engine::types::PlayerId(0)), [0.0; MEMORY]);
}

/// A hand that kept a land instead of playing it is less likely, and one with a trick is more likely, when mana was left.
#[test]
fn habits_make_unused_cards_unlikely() {
    let h = Habits::learned();
    let one = |name: &str| {
        let mut x = [0.0; COUNT];
        x[names().iter().position(|n| n.starts_with(name)).unwrap()] = 1.0;
        h.weight(&x)
    };
    let trick = one("trick, one chance");
    assert!(trick > 5.0 * one("land, and none was played in their last turn"));
    assert!(trick > 5.0 * one("other card they had the mana for, my turn"));
    let text =
        |facts: Vec<String>| json!({"facts": facts, "numbers": vec![0.0; COUNT]}).to_string();
    assert_eq!(Habits::read(&text(names())).unwrap().weight(&[1.0; COUNT]), 1.0);
    let mut other = names();
    other.swap(0, 1);
    assert!(Habits::read(&text(other)).is_err(), "facts in another order");
}

#[test]
fn hands_are_written_down() {
    let decks = vec![decks::read(CardDb::fixtures(), "a test", GREEN).unwrap(); 2];
    let rows = hands(&decks, &Reference::default(), "doubles", 2, 1).unwrap();
    assert!(!rows.is_empty() && rows.len().is_multiple_of(1 + 65 * (COUNT + 1)));
    assert!(hands(&decks, &Reference::default(), "nobody", 1, 1).is_err());
}
