//! The native half of the `mtg_sim` Python package. Structured values cross the
//! boundary as JSON; `mtg_sim/types.py` gives them Python types.

mod variants;

use pyo3::prelude::*;

#[pymodule]
mod _native {
    use mtg_cards::CardDb;
    use mtg_engine::{
        Leads, PlacedFaceDown, PlacedOn, Placement,
        card::CardDef,
        decision::{Answer, Decision, Next},
        drafts::{DraftNote, Noted},
        state::{Config, First, LogEntry, Step, Zone},
        types::{CardType, Counters, PlayerId},
    };
    use mtg_sim::{AgentKind, Matchup, Outcome, Seat, agent::Agent, check};
    use pyo3::{exceptions::PyValueError, prelude::*};
    use serde::{Deserialize, Serialize, de::DeserializeOwned};
    use std::sync::Arc;

    /// The cards of a deck, of its sideboard, and of its Attraction deck, scheme deck, and planar
    /// deck, its vanguard, and the names of its sticker sheets.
    type List = Vec<(String, usize)>;
    /// And its commanders, each perhaps with the color chosen for it, and what was noted in a draft: a
    /// number or a word, for cards with a certain name.
    type Deck = (
        List,
        List,
        List,
        List,
        List,
        Option<String>,
        Vec<String>,
        Vec<(String, Option<String>)>,
        Vec<(String, Option<u32>, Option<String>)>,
    );

    fn error(e: impl ToString) -> PyErr {
        PyValueError::new_err(e.to_string())
    }
    fn json(x: &impl Serialize) -> PyResult<String> {
        serde_json::to_string(x).map_err(error)
    }
    fn parse<T: DeserializeOwned>(s: &str) -> PyResult<T> {
        serde_json::from_str(s).map_err(error)
    }
    fn decks(lists: &[Deck]) -> PyResult<Vec<mtg_engine::Deck>> {
        let cards = |d: &List| {
            let names: Vec<_> = d.iter().map(|(name, n)| (*n, name.as_str())).collect();
            CardDb::fixtures().deck(&names).map_err(error)
        };
        let sheet = |name: &String| {
            let found = mtg_cards::sticker_sheets().get(name.as_str()).cloned();
            found.ok_or_else(|| error(format!("unknown sticker sheet {name}")))
        };
        let card = |name: &String| {
            let unknown = || error(format!("unknown card {name}"));
            CardDb::fixtures().find(name).ok_or_else(unknown)
        };
        let leader = |(name, color): &(String, Option<String>)| {
            Ok(mtg_engine::Leader { card: card(name)?, color: parse(&json(color)?)? })
        };
        let note = |(card, number, word): &(String, Option<u32>, Option<String>)| {
            let noted = match (number, word) {
                (Some(n), None) => Noted::Number(*n),
                (None, Some(w)) => Noted::Word(w.as_str().into()),
                _ => return Err(error("a note is a number or a word")),
            };
            Ok(DraftNote { card: card.as_str().into(), noted })
        };
        let deck = |(
            main,
            sideboard,
            attractions,
            schemes,
            planes,
            vanguard,
            stickers,
            commanders,
            notes,
        ): &Deck| {
            Ok(mtg_engine::Deck {
                main: cards(main)?,
                sideboard: cards(sideboard)?,
                attractions: cards(attractions)?,
                schemes: cards(schemes)?,
                planes: cards(planes)?,
                vanguard: vanguard.as_ref().map(card).transpose()?,
                stickers: stickers.iter().map(sheet).collect::<PyResult<_>>()?,
                commanders: commanders.iter().map(leader).collect::<PyResult<_>>()?,
                notes: notes.iter().map(note).collect::<PyResult<_>>()?,
            })
        };
        lists.iter().map(deck).collect()
    }

    /// How a series is set up, apart from the decks, the agents, and the config.
    #[derive(Deserialize)]
    struct Setup {
        alternate_first: bool,
        always_first: Option<PlayerId>,
        random_seats: bool,
        position: Option<Position>,
    }
    /// `mtg_sim::Position` with the names of the cards. See `mtg_sim/positions.py`.
    #[derive(Deserialize)]
    struct Position {
        placed: Vec<Placed>,
        active: PlayerId,
        step: Step,
        turn: u32,
        life: Vec<Option<i32>>,
        counters: Vec<Counters>,
        random_hand: Vec<usize>,
        lands_played: Vec<u32>,
    }
    #[derive(Deserialize)]
    struct Placed {
        player: PlayerId,
        zone: Zone,
        card: String,
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        sick: bool,
        #[serde(default)]
        damage: u32,
        #[serde(default)]
        counters: Counters,
        #[serde(default)]
        face_down: Option<PlacedFaceDown>,
        #[serde(default)]
        transformed: bool,
        #[serde(default)]
        on: Option<PlacedOn>,
        #[serde(default)]
        commander: bool,
    }
    fn position(at: &Position, players: usize) -> PyResult<mtg_sim::Position> {
        if at.active.index() >= players {
            return Err(error(format!("no player {}", at.active.0)));
        }
        let place = |p: &Placed| {
            let card = CardDb::fixtures().find(&p.card);
            let card = card.ok_or_else(|| error(format!("unknown card {}", p.card)))?;
            let aura = card.subtypes.iter().any(|s| s.is_aura());
            if aura && p.zone == Zone::Battlefield && p.on.is_none() && p.face_down.is_none() {
                return Err(error(format!("{} has to be on something", p.card)));
            }
            Ok(Placement {
                leads: p.commander.then_some(Leads(None)),
                tapped: p.tapped,
                sick: p.sick,
                damage: p.damage,
                counters: p.counters.clone(),
                face_down: p.face_down,
                transformed: p.transformed,
                on: p.on,
                ..Placement::new(p.player, p.zone, card)
            })
        };
        Ok(mtg_sim::Position {
            placed: at.placed.iter().map(place).collect::<PyResult<_>>()?,
            active: at.active,
            step: at.step,
            turn: at.turn,
            life: at.life.clone(),
            counters: at.counters.clone(),
            random_hand: at.random_hand.clone(),
            lands_played: at.lands_played.clone(),
        })
    }
    fn matchup(
        lists: &[Deck],
        agents: Vec<AgentKind>,
        config: Config,
        setup: &str,
    ) -> PyResult<Matchup> {
        let setup: Setup = parse(setup)?;
        let at = setup.position.as_ref().map(|at| position(at, lists.len()));
        Ok(Matchup {
            config,
            alternate_first: setup.alternate_first,
            always_first: setup.always_first,
            random_seats: setup.random_seats,
            position: at.transpose()?,
            ..Matchup::new(decks(lists)?, agents, CardDb::reference())
        })
    }

    /// A game in progress, always at a decision or finished.
    #[pyclass]
    struct Game(mtg_engine::Game);

    impl Game {
        fn player(&self, p: u8) -> PyResult<PlayerId> {
            let n = self.0.players().len();
            if usize::from(p) < n { Ok(PlayerId(p)) } else { Err(error(format!("no player {p}"))) }
        }
    }

    #[pymethods]
    impl Game {
        #[new]
        fn new(lists: Vec<Deck>, config: &str, setup: &str) -> PyResult<Self> {
            let agents = vec![AgentKind::Random; lists.len()];
            let m = matchup(&lists, agents, parse(config)?, setup)?;
            let mut g = m.begin(m.config.seed).map_err(error)?;
            g.run();
            Ok(Game(g))
        }
        fn decision(&self) -> PyResult<Option<String>> {
            self.0.decision().map(json).transpose()
        }
        fn submit(&mut self, answer: &str) -> PyResult<()> {
            self.0.submit(parse(answer)?).map_err(error)?;
            self.0.run();
            Ok(())
        }
        /// The answer a built-in agent would give.
        fn suggest(&self, agent: &str, seed: u64) -> PyResult<String> {
            let kind: AgentKind = parse(agent)?;
            let seat = Seat::deciding(&self.0).ok_or_else(|| error("the game is over"))?;
            let mut agent: Box<dyn Agent> = kind.build(seed);
            let answer: Answer = agent.decide(&seat);
            json(&answer)
        }
        fn concede(&mut self, player: u8) -> PyResult<()> {
            let p = self.player(player)?;
            self.0.concede(p);
            self.0.run();
            Ok(())
        }
        fn observe(&self, player: u8) -> PyResult<String> {
            json(&self.0.observe(self.player(player)?))
        }
        fn sample(&self, player: u8, seed: u64) -> PyResult<Self> {
            let mut g = self.0.sample(self.player(player)?, seed);
            g.run();
            Ok(Game(g))
        }
        fn copy(&self) -> Self {
            Game(self.0.clone())
        }
        fn save(&self) -> PyResult<String> {
            json(&self.0)
        }
        #[staticmethod]
        fn load(saved: &str) -> PyResult<Self> {
            Ok(Game(parse(saved)?))
        }
        fn state_hash(&self) -> u64 {
            self.0.state_hash()
        }
        fn check_invariants(&self) -> PyResult<()> {
            self.0.check_invariants().map_err(error)
        }
        /// The outcome so far; `None` until the game is over.
        fn outcome(&self) -> PyResult<Option<String>> {
            self.0.result().map(|_| json(&mtg_sim::run::outcome(&self.0, 0))).transpose()
        }
        fn log(&self) -> PyResult<String> {
            json(&self.0.log().iter().collect::<Vec<&LogEntry>>())
        }
    }

    /// The options for the next small step towards an answer, or the finished answer.
    #[pyfunction]
    fn next_picks(decision: &str, picks: Vec<usize>) -> PyResult<String> {
        let d: Decision = parse(decision)?;
        // `Decision::next` panics on a bad pick; check them one at a time.
        for i in 0..picks.len() {
            match d.next(&picks[..i]) {
                Next::Pick(options) if picks[i] < options.len() => {}
                _ => return Err(error(format!("pick {i} is out of range"))),
            }
        }
        json(&d.next(&picks))
    }
    #[pyfunction]
    fn allows(decision: &str, answer: &str) -> PyResult<bool> {
        Ok(parse::<Decision>(decision)?.check(&parse(answer)?).is_ok())
    }

    #[pyfunction]
    fn default_config() -> PyResult<String> {
        json(&Config::default())
    }

    /// Names of the variants of an engine type, to check the Python types against.
    #[pyfunction]
    fn variants(name: &str) -> PyResult<Vec<&'static str>> {
        use mtg_engine::decision::{Choice, Kind, Reason};
        match name {
            "Choice" => Ok(crate::variants::of::<Choice>()),
            "Kind" => Ok(crate::variants::of::<Kind>()),
            "Reason" => Ok(crate::variants::of::<Reason>()),
            _ => Err(error(format!("no list of {name}"))),
        }
    }

    /// Those that can be in a deck only if the game is played for ante. [CR 407.3]
    #[pyfunction]
    fn ante_names() -> Vec<String> {
        let all = CardDb::fixtures().iter().filter(|c| c.is_for_ante());
        all.map(|c| c.name.to_string()).collect()
    }
    #[pyfunction]
    fn card_names() -> Vec<String> {
        // Dungeon cards are in no deck, and Attractions in one of their own. Others are only for
        // certain variants. [CR 309.2, 315.1, 718.2, 902.3, 904.3]
        let in_decks = |c: &&Arc<CardDef>| {
            let elsewhere = c.types.contains(CardType::Dungeon) || c.is_attraction();
            !elsewhere && !c.stays_in_command_zone() && !c.is_for_ante()
        };
        // One with circled colors needs some. [CR 207.5]
        let name = |c: &Arc<CardDef>| match c.circles {
            0 => c.name.to_string(),
            n => format!("{} ({})", c.name, ["W", "U", "B", "R", "G"][..n].join(" ")),
        };
        CardDb::fixtures().iter().filter(in_decks).map(name).collect()
    }

    #[pyfunction]
    fn attraction_names() -> Vec<String> {
        let all = CardDb::fixtures().iter().filter(|c| c.is_attraction());
        all.map(|c| c.name.to_string()).collect()
    }

    /// The names of all cards of a type, such as "Scheme".
    #[pyfunction]
    fn names_of(kind: &str) -> PyResult<Vec<String>> {
        let kind: CardType = parse(&format!("{kind:?}"))?;
        let all = CardDb::fixtures().iter().filter(|c| c.types.contains(kind));
        Ok(all.map(|c| c.name.to_string()).collect())
    }

    #[pyfunction]
    fn sticker_sheet_names() -> Vec<String> {
        mtg_cards::sticker_sheets().keys().map(|name| name.to_string()).collect()
    }

    /// What makes a game one between teams, as part of the options.
    #[pyfunction]
    fn team_options(variant: &str, sizes: Vec<usize>) -> PyResult<String> {
        let same = || match sizes.first() {
            Some(first) if sizes.iter().all(|n| n == first && *n > 0) => Ok((sizes.len(), *first)),
            _ => Err(error("these teams need to have the same size")),
        };
        let c = match variant {
            "TeamVsTeam" => Config::team_vs_team(&sizes),
            "Emperor" => {
                let (teams, size) = same()?;
                if teams < 2 || size < 3 {
                    return Err(error("teams with emperors have at least three players"));
                }
                Config::emperor(teams, size)
            }
            // [CR 810.1, 810.11]
            "TwoHeadedGiant" => match same()? {
                (2, size) => Config::two_headed_giant(size),
                _ => return Err(error("there are two teams")),
            },
            "AlternatingTeams" => {
                same().map(|(teams, size)| Config::alternating_teams(teams, size))?
            }
            // [CR 904.2, 904.13]
            "Archenemy" | "ArchenemyCommander" => match sizes[..] {
                [1, others] if others > 0 && variant == "Archenemy" => Config::archenemy(others),
                [1, others] if others > 0 => Config::archenemy_commander(others),
                _ => return Err(error("there are one archenemy and a team of others")),
            },
            // [CR 904.12]
            "SupervillainRumble" => match same()? {
                (players, 1) => Config::supervillain_rumble(players),
                _ => return Err(error("everybody plays for themselves")),
            },
            _ => return Err(error(format!("no variant {variant}"))),
        };
        let mut options = serde_json::json!({
            "teams": c.teams, "emperors": c.emperors, "deploy_creatures": c.deploy_creatures,
            "shared_turns": c.shared_turns, "shared_life": c.shared_life,
            "attacks": c.attacks, "ranges": c.ranges, "archenemies": c.archenemies,
        });
        // Otherwise it can be chosen besides these.
        if c.commander.is_some() {
            options["commander"] = serde_json::json!(c.commander);
        }
        json(&options)
    }

    /// What is wrong with a deck for a format, made from the cards of `pool` if that matters.
    #[pyfunction]
    fn deck_problems(
        deck: Deck,
        format: &str,
        pool: List,
        boosters: Vec<String>,
    ) -> PyResult<Vec<String>> {
        use mtg_engine::decks::{Format, problems};
        let pool = || {
            let names: Vec<_> = pool.iter().map(|(name, n)| (*n, name.as_str())).collect();
            CardDb::fixtures().deck(&names).map_err(error)
        };
        let format = match format {
            "Constructed" => Format::Constructed,
            "Limited" => Format::Limited { pool: pool()? },
            "Commander" => Format::Commander,
            "Brawl" => Format::Brawl,
            "CommanderDraft" => {
                Format::CommanderDraft { pool: pool()?, boosters: parse(&json(&boosters)?)? }
            }
            _ => return Err(error(format!("no format {format}"))),
        };
        Ok(problems(&decks(&[deck])?[0], &format))
    }

    /// Play a series of games in parallel, without holding the GIL. If `check` is
    /// not 0, verify the engine's promises at one in `check` decisions.
    #[pyfunction]
    #[pyo3(signature = (lists, agents, config, setup, games, seed, threads, check))]
    #[allow(clippy::too_many_arguments)]
    fn play_many(
        py: Python<'_>,
        lists: Vec<Deck>,
        agents: &str,
        config: &str,
        setup: &str,
        games: u64,
        seed: u64,
        threads: Option<usize>,
        check: usize,
    ) -> PyResult<String> {
        let agents: Vec<AgentKind> = parse(agents)?;
        let config = Config { first: First::RandomChooser, ..parse(config)? };
        let m = matchup(&lists, agents, config, setup)?;
        let out: Result<Vec<Outcome>, String> = py.detach(|| match check {
            0 => m.play_many(seed, games, threads),
            every => check::check_many(&m, seed, games, every, threads),
        });
        json(&out.map_err(error)?)
    }
}
