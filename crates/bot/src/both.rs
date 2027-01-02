//! Bot 4: the network plays, and a search looks over its attacks and blocks, or whatever its setup says (`docs/BOT_OUTLINE.md`, 4). In the imagined games the
//! network plays both sides, each of which sees only its own cards, and its own forecast is the judge at the end.

use crate::{
    cards::Book,
    compare::Worth,
    decks::Named,
    input::Encoder,
    mind::Net,
    play::NetAgent,
    scripts::everything,
    search::{Setup, best_of, different, plays, without_copies},
};
use mtg_engine::{
    Deck, Game,
    decision::{Answer, Kind, Next, Reason},
    rng::Rng,
    state::GameResult,
    types::PlayerId,
};
use mtg_sim::{Seat, agent::Agent};

/// How many answers it compares. If there are more, it asks the network for likely ones.
const MOST: usize = 10;
/// How many decisions an imagined game goes on for at most.
const LENGTH: usize = 1500;

pub struct Both<'a> {
    how: Setup,
    rng: Rng,
    player: NetAgent<'a>,
    /// Stands for the opponent, with the opponent's deck.
    other: NetAgent<'a>,
    /// The two in the imagined games.
    inside: [NetAgent<'a>; 2],
}

/// What it remembers from one decision to the next, without what it has worked out about the cards. So it can be copied
/// with the game, and be used by another thread.
#[derive(Clone)]
pub struct Memory<'a> {
    rng: Rng,
    player: (Encoder<'a>, Rng),
    other: (Encoder<'a>, Rng),
}

impl<'a> Memory<'a> {
    /// Before the game. `decks` as for `Both::new`.
    pub fn new(book: &'a Book, decks: [&Deck; 2], seed: u64) -> Self {
        let [player, other] = decks.map(|d| (Encoder::new(book, d), Rng::new(seed, 1)));
        Memory { rng: Rng::new(seed, 16), player, other }
    }
}

impl<'a> Both<'a> {
    /// The same as if it had been there all the time.
    pub fn resume(how: Setup, net: &'a Net, book: &'a Book, memory: Memory<'a>) -> Self {
        let Memory { rng, player, other } = memory;
        let inside = [&player, &other].map(|it| NetAgent::resume(net, book, it.clone()));
        let [player, other] = [player, other].map(|it| NetAgent::resume(net, book, it));
        Both { how, rng, player, other, inside }
    }
    pub fn memory(self) -> Memory<'a> {
        Memory { rng: self.rng, player: self.player.seen(), other: self.other.seen() }
    }

    /// `decks`: its own, and the opponent's. Both players know both.
    pub fn new(how: Setup, net: &'a Net, book: &'a Book, decks: [&'a Named; 2], seed: u64) -> Self {
        let [player, other] = decks.map(|d| NetAgent::new(net, book, d, seed));
        let inside = decks.map(|d| NetAgent::new(net, book, d, seed));
        Both { how, rng: Rng::new(seed, 16), player, other, inside }
    }

    fn tries(&mut self, seat: &Seat, first: &Answer) -> Vec<Answer> {
        let d = seat.decision();
        let nothing = match d.kind {
            Kind::Attack(_) if self.how.attacks => Answer::Attack(vec![]),
            Kind::Block(_) if self.how.blocks => Answer::Block(vec![]),
            Kind::Choose { .. } if self.how.casts && d.reason == Reason::Priority => {
                let g = seat.sample(self.rng.next_u64());
                let mut all = vec![first.clone()];
                all.extend(plays(&g, d, first));
                return all;
            }
            _ => return vec![first.clone()],
        };
        let g = seat.sample(self.rng.next_u64());
        let mut all = vec![first.clone()];
        all.extend(different(&g, d, MOST).unwrap_or_else(|| {
            let mut likely = vec![nothing];
            if matches!(d.kind, Kind::Attack(_)) {
                likely.push(everything(d));
            }
            let draw = |_| {
                self.inside[0].follow(&self.player, self.rng.next_u64());
                self.inside[0].decide(seat)
            };
            likely.extend((0..2 * MOST).map(draw));
            likely.retain(|a| d.check(a).is_ok());
            likely
        }));
        without_copies(&g, &mut all, MOST);
        all
    }

    /// What the network does, and if it is asked to look closely, with so many imagined games: what each answer is worth.
    pub(crate) fn compare(&mut self, seat: &Seat, worlds: Option<u32>) -> (Answer, Vec<Worth>) {
        // As it was before it decided.
        let before = worlds.map(|_| self.player.sight());
        let first = self.player.decide(seat);
        let (Some(before), Some(worlds)) = (before, worlds) else { return (first, vec![]) };
        if let Next::Done(_) = seat.decision().next(&[]) {
            return (first, vec![]);
        }
        let mut all = vec![];
        for a in self.tries(seat, &first) {
            let steps = self.player.steps_for(seat, before.clone(), &a);
            if !steps.is_empty() {
                all.push((a, Worth { steps, wins: 0.0 }));
            }
        }
        if all.len() < 2 {
            return (first, vec![]);
        }
        for _ in 0..worlds {
            let (g, luck) = (seat.sample(self.rng.next_u64()), self.rng.next_u64());
            for (a, w) in &mut all {
                let mut luck = Rng::new(luck, 17);
                for (it, real) in self.inside.iter_mut().zip([&self.player, &self.other]) {
                    it.follow(real, luck.next_u64());
                }
                let turns = self.how.turns[0];
                let wins = play_out(g.clone(), seat.player(), a, turns, &mut self.inside);
                w.wins += wins as f32 / worlds as f32;
            }
        }
        (first, all.into_iter().map(|(_, w)| w).collect())
    }
}

/// How likely `me`, the first of the players, is to win after this answer, from one imagined game.
fn play_out(
    mut g: Game,
    me: PlayerId,
    first: &Answer,
    turns: u32,
    players: &mut [NetAgent; 2],
) -> f64 {
    if g.submit(first.clone()).is_err() {
        return 0.0;
    }
    let end = g.turn().number + turns;
    for _ in 0..LENGTH {
        if g.run().is_none() {
            break;
        }
        let seat = Seat::deciding(&g).expect("a decision is pending");
        let (answer, chance) = players[usize::from(seat.player() != me)].think(&seat);
        if let Some(chance) = chance.filter(|_| seat.player() == me && g.turn().number >= end) {
            return chance;
        }
        if g.submit(answer).is_err() {
            break;
        }
    }
    match g.result() {
        Some(GameResult::Win(p)) => f64::from(u8::from(*p == me)),
        _ => 0.5,
    }
}

impl Agent for Both<'_> {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let first = self.player.decide(seat);
        if let Next::Done(only) = seat.decision().next(&[]) {
            return only;
        }
        let tries = self.tries(seat, &first);
        if tries.len() == 1 {
            return first;
        }
        let Both { how, rng, player, other, inside } = self;
        let play = |g: Game, a: &Answer, _, luck| {
            let mut luck = Rng::new(luck, 17);
            for (it, real) in inside.iter_mut().zip([&*player, &*other]) {
                it.follow(real, luck.next_u64());
            }
            play_out(g, seat.player(), a, how.turns[0], inside)
        };
        let best = best_of(how, rng, seat, &tries, play);
        tries[best].clone()
    }
}
