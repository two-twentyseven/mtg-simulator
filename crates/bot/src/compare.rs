//! What each answer to a decision is worth: the lesson of experiment 20. In games of a network against itself, now and then
//! an attack, block, or cast is looked into: each of several answers is played on in the same imagined games with the same luck,
//! for some turns, and then the network's forecast is the judge. In self-play, only the one answer that was given is judged,
//! by one game.

use crate::{
    both::Both,
    cards::Book,
    decks::Named,
    mind::Net,
    play::{Pairing, Played, Step, Watched},
    search::Setup,
};
use mtg_engine::{names::Reference, rng::Rng, types::PlayerId};
use mtg_sim::{AgentKind, Matchup, Seat};
use rayon::prelude::*;

/// How many decisions are looked into, and how closely.
#[derive(Clone, Copy, Debug)]
pub struct Closely {
    /// One of so many decisions that could be.
    pub every: usize,
    /// How many imagined games for each answer.
    pub worlds: u32,
    pub turns: u32,
}

/// One answer: the picks that lead to it, and how likely the player was to win after it, on average.
pub struct Worth {
    pub steps: Vec<Step>,
    pub wins: f32,
}

/// Every answer that was compared, as if it were a game of its own, for `pack`: in place of its decks are the number of its
/// decision, and 0. Its result is what the answer is worth.
pub fn compare(
    net: &Net,
    book: &Book,
    decks: &[Named],
    reference: &Reference,
    games: u64,
    how: Closely,
    seed: u64,
) -> Vec<(Pairing, Played)> {
    let setup = Setup {
        turns: [how.turns; 2],
        ..Setup::read("1,attacks,blocks,casts").expect("it is one")
    };
    let one = |index: u64| {
        let mut rng = Rng::new(seed ^ index, 20);
        let two = [0, 1].map(|_| &decks[rng.below(decks.len())]);
        let both = two.iter().map(|d| d.deck.clone()).collect();
        let mut m = Matchup::new(both, vec![AgentKind::Random; 2], reference.clone());
        m.config.record_public = net.remembers();
        let (mut g, _) = m.game(seed, index).expect("the decks can be played");
        let mut players =
            [0, 1].map(|i| Both::new(setup, net, book, [two[i], two[1 - i]], rng.next_u64()));
        let mut found = vec![];
        while g.run().is_some() && g.decisions() < 5_000 && g.battlefield().len() <= 500 {
            let seat = Seat::deciding(&g).expect("a decision is pending");
            let PlayerId(me) = seat.player();
            let look = rng.below(how.every) == 0;
            let (answer, all) = players[usize::from(me)].compare(&seat, look.then_some(how.worlds));
            if all.len() > 1 {
                found.push(all);
            }
            if g.submit(answer).is_err() {
                break;
            }
        }
        found
    };
    // One game of thousands in which the engine breaks down shouldn't end a training.
    let one = |index: u64| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(index))).unwrap_or_else(|_| {
            eprintln!("BROKEN: comparing in game {index} of seed {seed}");
            vec![]
        })
    };
    let found: Vec<Vec<Worth>> = (0..games).into_par_iter().flat_map_iter(one).collect();
    let told = |w: Worth| Played {
        steps: [w.steps, vec![]],
        result: [w.wins, 1.0 - w.wins],
        turns: 0,
        endless: false,
        huge: false,
        broken: false,
        cases: vec![],
        watched: Watched::default(),
    };
    let numbered = found.into_iter().enumerate();
    numbered.flat_map(|(n, all)| all.into_iter().map(move |w| ((n, 0), told(w)))).collect()
}
