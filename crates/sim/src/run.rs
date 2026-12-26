//! Playing whole games, one or many at a time.

use crate::agent::{Agent, AgentKind, Seat};
use mtg_engine::{
    Deck, Game, GameBuilder, Placement,
    decision::Answer,
    history::{Play, TurnEnd},
    names::Reference,
    rng::Rng,
    state::{Config, First, GameResult, LogEntry, LossReason, Step},
    types::{Counters, PlayerId},
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Play until the game ends.
pub fn play(game: &mut Game, agents: &mut [Box<dyn Agent>]) {
    while game.run().is_some() {
        let seat = Seat::deciding(game).expect("a decision is pending");
        let answer = agents[seat.player().index()].decide(&seat);
        if let Err(e) = game.submit(answer.clone()) {
            panic!("illegal answer {answer:?}: {e}; decision: {:?}", game.decision());
        }
    }
}

/// Repeat a game from its recorded answers. Fails if one is not legal or left over.
pub fn replay(game: &mut Game, answers: &[Answer]) -> Result<(), String> {
    for (i, a) in answers.iter().enumerate() {
        game.run();
        game.submit(a.clone()).map_err(|e| format!("answer {i}: {e}"))?;
    }
    game.run();
    Ok(())
}

/// Where to begin if not at the beginning. The decks have what isn't placed, such as the libraries.
#[derive(Clone, Debug)]
pub struct Position {
    pub placed: Vec<Placement>,
    pub active: PlayerId,
    /// The game goes on at the beginning of this step.
    pub step: Step,
    pub turn: u32,
    /// In the order of the players, as is all that follows.
    pub life: Vec<Option<i32>>,
    pub counters: Vec<Counters>,
    /// How many cards of their library each has in hand besides those that are placed there: others
    /// in each game.
    pub random_hand: Vec<usize>,
    /// In this turn.
    pub lands_played: Vec<u32>,
}

/// Everything needed to play a series of games.
#[derive(Clone, Debug)]
pub struct Matchup {
    pub decks: Vec<Deck>,
    pub agents: Vec<AgentKind>,
    /// The seed is replaced for each game.
    pub config: Config,
    /// Take turns going first, overriding `config.first`.
    pub alternate_first: bool,
    /// This player, by the number of their deck, always goes first, overriding both.
    pub always_first: Option<PlayerId>,
    /// Seat the players at random in each game, instead of in the order of the decks.
    /// [CR 806.3, 807.3]
    pub random_seats: bool,
    pub position: Option<Position>,
    /// All cards there are, for effects that let players choose the name of one.
    pub reference: Reference,
}

/// How a game went. Players have the numbers of their decks here, wherever they sat.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Outcome {
    /// Number of the game in its series.
    pub index: u64,
    pub seed: u64,
    pub first: PlayerId,
    /// Everybody whose turn the first one was: a whole team if it shares its turns.
    pub began: Vec<PlayerId>,
    /// Who sat in each seat, in the order of the seats.
    pub seats: Vec<PlayerId>,
    pub result: GameResult,
    pub lost: Vec<Option<LossReason>>,
    pub life: Vec<i32>,
    pub mulligans: Vec<u32>,
    pub turns: u32,
    pub decisions: u64,
    /// If the config says so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turn_ends: Vec<TurnEnd>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plays: Vec<Play>,
    /// The log has the numbers of the seats.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<LogEntry>,
}

/// The seed of game `index` in a series.
pub fn game_seed(series: u64, index: u64) -> u64 {
    Rng::new(series, index).next_u64()
}

/// Agents draw from streams that no game uses.
pub fn agent_seed(game_seed: u64, player: usize) -> u64 {
    Rng::new(game_seed, (1 << 32) + player as u64).next_u64()
}

impl Matchup {
    /// These decks, played from the beginning in this order.
    pub fn new(decks: Vec<Deck>, agents: Vec<AgentKind>, reference: Reference) -> Self {
        Matchup {
            decks,
            agents,
            config: Config::default(),
            alternate_first: true,
            always_first: None,
            random_seats: false,
            position: None,
            reference,
        }
    }
    /// Who sits in each seat.
    fn seats(&self, seed: u64) -> Vec<PlayerId> {
        let mut seats: Vec<_> = (0..self.decks.len()).map(|i| PlayerId(i as u8)).collect();
        if self.random_seats {
            Rng::new(seed, SEATS).shuffle(&mut seats);
        }
        seats
    }

    /// Set up game `index` of a series, and its agents, in the order of the seats.
    pub fn game(&self, series: u64, index: u64) -> Result<(Game, Vec<Box<dyn Agent>>), String> {
        let n = self.decks.len();
        if self.agents.len() != n {
            return Err(format!("{} agents for {n} decks", self.agents.len()));
        }
        let seed = game_seed(series, index);
        let seats = self.seats(seed);
        let next = self.alternate_first && n > 0;
        let next = next.then(|| PlayerId((index % n as u64) as u8));
        let first = self.always_first.or(next).map(|first| {
            let seat = seats.iter().position(|p| *p == first).expect("there is such a player");
            First::Player(PlayerId(seat as u8))
        });
        // They go with the decks, so that neither depends on the seat.
        let agent = |p: &PlayerId| self.agents[p.index()].build(agent_seed(seed, p.index()));
        Ok((self.begin_with(seed, first)?, seats.iter().map(agent).collect()))
    }
    /// A game with this seed, which begins as the config says.
    pub fn begin(&self, seed: u64) -> Result<Game, String> {
        self.begin_with(seed, None)
    }
    fn begin_with(&self, seed: u64, first: Option<First>) -> Result<Game, String> {
        let n = self.decks.len();
        // These are about seats, and not about decks.
        let c = &self.config;
        if self.random_seats
            && !(c.teams.is_empty() && c.ranges.is_empty() && c.archenemies.is_empty())
        {
            return Err("with teams, ranges, or archenemies, players can't sit at random".into());
        }
        let seats = self.seats(seed);
        let first = first.unwrap_or(self.config.first);
        let config = Config { seed, first, ..self.config.clone() };
        let decks = seats.iter().map(|p| self.decks[p.index()].clone()).collect();
        let mut builder =
            GameBuilder::new(config, n).reference(self.reference.clone()).decks(decks);
        if let Some(at) = &self.position {
            if self.random_seats {
                return Err("in a position, everybody sits somewhere already".into());
            }
            let lengths =
                [at.life.len(), at.counters.len(), at.random_hand.len(), at.lands_played.len()];
            if lengths != [n; 4] {
                return Err("a position needs to be about all players".into());
            }
            builder = builder.start_at(at.active, at.step, at.turn);
            for card in &at.placed {
                builder = builder.place(card.clone());
            }
            for i in 0..n {
                let p = PlayerId(i as u8);
                builder = builder
                    .counters(p, at.counters[i].clone())
                    .random_hand(p, at.random_hand[i])
                    .lands_played(p, at.lands_played[i]);
                if let Some(life) = at.life[i] {
                    builder = builder.life(p, life);
                }
            }
        }
        builder.build()
    }

    pub fn play_one(&self, series: u64, index: u64) -> Result<Outcome, String> {
        let (mut game, mut agents) = self.game(series, index)?;
        play(&mut game, &mut agents);
        Ok(self.outcome(&game, index))
    }

    /// Play games `0..games`. The results do not depend on the number of threads.
    pub fn play_many(
        &self,
        series: u64,
        games: u64,
        threads: Option<usize>,
    ) -> Result<Vec<Outcome>, String> {
        in_pool(threads, || (0..games).into_par_iter().map(|i| self.play_one(series, i)).collect())
    }

    /// How game `index`, which is over, has gone.
    pub fn outcome(&self, game: &Game, index: u64) -> Outcome {
        outcome(game, index).seated(self.seats(game.config().seed))
    }
}

/// The stream that the seats come from, which no game uses.
const SEATS: u64 = 1 << 33;

/// Run `f` with this many threads for parallel iterators. By default everything shares one pool with
/// a thread per core, so that several series at once don't compete for the cores.
pub fn in_pool<T: Send>(
    threads: Option<usize>,
    f: impl FnOnce() -> Result<T, String> + Send,
) -> Result<T, String> {
    let Some(threads) = threads else { return f() };
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build();
    pool.map_err(|e| e.to_string())?.install(f)
}

/// How a game has gone whose players sit in the order of their decks.
pub fn outcome(game: &Game, index: u64) -> Outcome {
    let each = game.players().iter();
    Outcome {
        index,
        seed: game.config().seed,
        first: game.first_player(),
        began: game.first_players(),
        seats: (0..game.players().len()).map(|i| PlayerId(i as u8)).collect(),
        result: game.result().expect("the game is over").clone(),
        lost: each.clone().map(|p| p.lost).collect(),
        life: each.clone().map(|p| p.life).collect(),
        mulligans: each.map(|p| p.mulligans).collect(),
        turns: game.turn().number,
        decisions: game.decisions(),
        turn_ends: game.turn_ends(),
        plays: game.plays().to_vec(),
        log: game.log().to_vec(),
    }
}

impl Outcome {
    /// The same with the numbers of the decks for those of the seats.
    fn seated(mut self, seats: Vec<PlayerId>) -> Self {
        if seats == self.seats {
            return self;
        }
        fn sorted<T: Clone>(all: &mut [T], seats: &[PlayerId]) {
            let by_seat = all.to_vec();
            for (p, x) in seats.iter().zip(by_seat) {
                all[p.index()] = x;
            }
        }
        let who = |p: &mut PlayerId| *p = seats[p.index()];
        who(&mut self.first);
        self.began.iter_mut().for_each(who);
        match &mut self.result {
            GameResult::Win(p) => who(p),
            GameResult::TeamWin(all) => {
                all.iter_mut().for_each(who);
                all.sort();
            }
            GameResult::Draw | GameResult::Aborted(_) => {}
        }
        sorted(&mut self.lost, &seats);
        sorted(&mut self.life, &seats);
        sorted(&mut self.mulligans, &seats);
        for t in &mut self.turn_ends {
            who(&mut t.active);
            sorted(&mut t.players, &seats);
        }
        self.plays.iter_mut().for_each(|p| who(&mut p.player));
        self.seats = seats;
        self
    }
}
