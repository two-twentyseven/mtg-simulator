//! The tool for the bot: `cargo run --release -p mtg-bot -- COMMAND`.
//!
//! `speed [GAMES]`: how fast games with real decks are, on one thread.
//!
//! `unread FOLDER`: the decks that can't be played, and why: most often, a card isn't there yet.
//!
//! `play KEY=VALUE...`: games between two pilots, two for each pair of decks: the second one with the pilots
//! exchanged, or if they have decks of their own, the other one beginning. A pilot is `random`, `heuristic`, `idle`, `montecarlo:N`, or the file of a network.
//! - `a=PILOT b=PILOT`, and `best=1` if networks always take what they find likeliest
//! - `decks=FOLDER`, or several with commas between them; `against=FOLDER` for those of the second pilot
//! - `pairs=N seed=N`, and `turns=N` for games that end without a winner after so many turns
//! - `copy=PILOT` with a network as both `a` and `b`: that one plays instead, or a library, and it is written down as if
//!   the network had. `copy=both:SETUP`: the network with a search over it is its own teacher
//! - `cards=FILE` with `out`: the definitions of the cards in it, for comparing networks
//! - `doubles` is the heuristic player with double blocks, `thrifty` the same without wasted tricks, and `search:80,hand,attacks` a search (`search.rs`): so many
//!   imagined games; `list` (fair), `hand`, `next2` (and two draws), or `all` (these cheat); and what it searches, if not everything;
//!   `answers,targets` as in the playtester (`Setup`)
//! - `both:80,attacks,blocks,2+0@FILE` is a network with a search for its attacks and blocks (`both.rs`), for two turns
//! - `always`, `never`, `holds`: attacks with everything, never attacks first, or keeps instants for the other player's
//!   turn (`scripts.rs`)
//! - a file that ends with `.json` is a library of rules (`playbook.rs`); `look=FILE every=N playouts=N` plays on from
//!   one of N of its decisions, and writes down what came of each answer; with `full=1` to the end by the heuristic
//!   player, and with `overruled=1` only where the library doesn't do what that one would
//! - `own=1` for random numbers that go with the pilot and not with the seat: two that are the same then play differently
//! - `each=1` for what the referee needs: the result of every pair for the first pilot, its decks, the pairs with a game
//!   that wasn't finished (once for each such game), and how long each pilot thinks for a decision in which it has a choice
//! - `out=FILE` for all that the networks saw and chose; `record=a` for the first one only
//!
//! `leak PILOT KEY=VALUE...`: whether a pilot decides otherwise if what it can't know is exchanged. It plays itself, with
//! the same words as for `play`. For trying it, and the referee, there are bots with a fault: `planted:hand`,
//! `planted:library`, `planted:crash`, `planted:illegal`, `planted:slow` (`planted.rs`).
//!
//! `prior FOLDER,...`: what is in these decks, for `crates/bot/data/prior.json`. Only decks for training.
//!
//! `beliefs FOLDER,...`: whether what is thought of the opponent's hand is true as often as it says.
//!
//! `tiny`: solves the tiny games with hidden cards. `tiny PILOT TIMES`: what a perfect opponent gains against a pilot there.
//! `exam PILOT TIMES`: asks a pilot what has a certain answer.
//! `twins ask PILOT TIMES`: whether it attacks less into untapped lands where that is right; `twins find SEED TRIES` looks
//! for such positions, and `twins controls SEED TRIES` for similar ones where attacking is right in any case.
//!
//! `positions FOLDER GAMES SEED OUT`: what the judge of bot 2 learns from, `judged`: the names of its facts.
//! `agree FOLDER CASES TRUTH SEED SETUP...`: what the choices of searches gain if the games are really played to the end,
//! `TRUTH` times for each answer (`judge.rs`).
//!
//! `hands FOLDER PLAYER GAMES SEED OUT`: what the habits are learned from, by which a search guesses the opponent's hand,
//! `guessed`: the names of their facts (`guess.rs`).
//!
//! `nerve NET FOLDER CASES TRUTH SEED`: whether a network would win more by attacking more, or less, in games against itself
//! (`nerve.rs`). `TRUTH` is how often each attack is played on to the end.
//!
//! `compare NET FOLDER GAMES EVERY WORLDS TURNS SEED OUT`: what each of several answers is worth, for one of `EVERY` attacks,
//! blocks, and casts of its games against itself (`compare.rs`).
//!
//! `facts`: what rules can ask about.
//!
//! It prints a line of JSON.

use mtg_bot::{
    both::Both,
    cards::Book,
    compare::{Closely, compare},
    decks::{self, Named},
    exam, guess,
    input::Encoder,
    judge,
    mind::Net,
    nerve,
    planted::{Fault, leaks},
    play::{NetAgent, Pilot, Played, Terms, pack, play_many},
    playbook::{self, Look, Playbook},
    scripts::{Script, Style},
    search::{Doubles, Search, Setup},
    think,
};
use mtg_cards::CardDb;
use mtg_engine::{names::Reference, rng::Rng};
use mtg_sim::{AgentKind, Matchup, Seat, play};
use rayon::prelude::*;
use serde_json::json;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
    time::Instant,
};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// All cards there are, as `python/mtg_sim/library.py` finds them: the version of a card
/// that is there already comes first.
fn library() -> (CardDb, Reference) {
    let (mut db, mut reference) = (CardDb::fixtures().clone(), CardDb::reference());
    let mut written = vec![];
    for folder in std::fs::read_dir(format!("{ROOT}/python/mtg_sim/cards")).expect("the cards") {
        let Ok(files) = std::fs::read_dir(folder.expect("a folder").path()) else { continue };
        for file in files {
            let text = std::fs::read_to_string(file.expect("a file").path()).expect("a card");
            written.extend(text.lines().find(|l| l.starts_with('(')).map(|l| format!("{l},")));
        }
    }
    written.sort();
    let lines: Arc<str> = format!("[\n{}\n]\n", written.join("\n")).into();
    db.add_lines(&lines, false, &mut reference);
    let path = format!("{ROOT}/python/mtg_sim/library.ron");
    let text: Arc<str> = std::fs::read_to_string(path).expect("the library").into();
    db.add_lines(&text, true, &mut reference);
    (db, reference)
}

fn deck(db: &CardDb, path: &Path) -> Result<Named, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_stem().expect("it is a file").to_string_lossy();
    decks::read(db, &name, &text)
}

/// The three decks for Limited, against each other.
fn speed(games: u64) -> Result<(), String> {
    let (db, reference) = library();
    let of =
        |name: &str| deck(&db, Path::new(&format!("{ROOT}/crates/bot/decks/limited/{name}.txt")));
    let all = [of("white-black")?, of("red-green")?, of("blue-black")?];
    for agent in [AgentKind::Random, AgentKind::Heuristic] {
        let (mut ends, mut turns, mut decisions) = (0u64, 0, 0);
        let start = Instant::now();
        for (i, j) in [(0, 1), (0, 2), (1, 2)] {
            let decks = vec![all[i].deck.clone(), all[j].deck.clone()];
            let m = Matchup::new(decks, vec![agent; 2], reference.clone());
            for index in 0..games {
                let (mut game, mut agents) = m.game(3, index)?;
                play(&mut game, &mut agents);
                turns += u64::from(game.turn().number);
                decisions += game.decisions();
                ends = ends.rotate_left(1) ^ game.state_hash();
            }
        }
        let (n, seconds) = ((3 * games) as f64, start.elapsed().as_secs_f64());
        println!(
            "{agent:?}: {:.1} games per second, {:.1} turns and {:.0} decisions each, ENDS {ends:016x}",
            n / seconds,
            turns as f64 / n,
            decisions as f64 / n,
        );
    }
    Ok(())
}

/// The files of all lists in these folders, in the order of their names.
fn lists(paths: &str) -> Result<Vec<PathBuf>, String> {
    let mut found = vec![];
    for path in paths.split(',') {
        let files = std::fs::read_dir(path).map_err(|e| format!("{path}: {e}"))?;
        found.extend(files.filter_map(|f| Some(f.ok()?.path())));
    }
    found.retain(|p| p.extension().is_some_and(|e| e == "txt"));
    found.sort();
    if found.is_empty() {
        return Err(format!("there are no decks in {paths}"));
    }
    Ok(found)
}

fn folder(db: &CardDb, paths: &str) -> Result<Vec<Named>, String> {
    lists(paths)?.iter().map(|p| deck(db, p)).collect()
}

fn unread(paths: &str) -> Result<(), String> {
    let (db, _) = library();
    let all = lists(paths)?;
    let wrong: HashMap<_, _> =
        all.iter().filter_map(|p| Some((p.display().to_string(), deck(&db, p).err()?))).collect();
    println!("{}", json!(wrong));
    Ok(())
}

/// One of those that were there before the bot.
fn built(name: &str) -> Result<AgentKind, String> {
    Ok(match name.split_once(':') {
        Some(("montecarlo", n)) => {
            AgentKind::MonteCarlo(n.parse().map_err(|_| format!("{n} isn't a number"))?)
        }
        None if name == "random" => AgentKind::Random,
        None if name == "heuristic" => AgentKind::Heuristic,
        None if name == "idle" => AgentKind::Idle,
        _ => return Err(format!("{name} is no pilot, and no file")),
    })
}

/// Seconds since it was first asked.
fn clock() -> f64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64()
}

fn games(args: &[&str]) -> Result<(), String> {
    let mut given = HashMap::new();
    for a in args {
        let (k, v) = a.split_once('=').ok_or_else(|| format!("{a} isn't KEY=VALUE"))?;
        given.insert(k, v);
    }
    let mut take = |k: &str, or: &'static str| given.remove(k).unwrap_or(or);
    let number = |s: &str| s.parse::<u64>().map_err(|_| format!("{s} isn't a number"));
    let who = [take("a", "heuristic"), take("b", "heuristic")];
    // `both:SETUP@NETWORK`
    let both = who.map(|w| w.strip_prefix("both:").and_then(|w| w.split_once('@')));
    let who = [0, 1].map(|i| both[i].map_or(who[i], |b| b.1));
    let (mine, theirs) = (take("decks", ""), take("against", ""));
    let (pairs, seed, turns) = (take("pairs", "100"), take("seed", "1"), take("turns", "0"));
    let (out, best, record) = (take("out", ""), take("best", "0") == "1", take("record", "ab"));
    let (copy, cards) = (take("copy", ""), take("cards", ""));
    let (real, overruled) = (take("real", "0"), take("overruled", "0") == "1");
    let (look, every, playouts) = (take("look", ""), take("every", "10"), take("playouts", "16"));
    let (own, each, leak) = (take("own", "0"), take("each", "0") == "1", take("leak", "0") == "1");
    if let Some(k) = given.keys().next() {
        return Err(format!("what is {k}?"));
    }
    let (pairs, seed, turns) = (number(pairs)?, number(seed)?, number(turns)? as u32);
    let (db, reference) = library();
    let mut decks = folder(&db, mine)?;
    let first = decks.len();
    if !theirs.is_empty() {
        decks.extend(folder(&db, theirs)?);
    }
    let read = |who: &str| -> Result<Option<Net>, String> {
        if !Path::new(who).is_file() || who.ends_with(".json") {
            return Ok(None);
        }
        let bytes = std::fs::read(who).map_err(|e| e.to_string())?;
        Net::read(&bytes).map(Some).map_err(|e| format!("{who}: {e}"))
    };
    let nets = [read(who[0])?, read(who[1])?];
    let rules = |who: &str| -> Result<Option<Playbook>, String> {
        if !who.ends_with(".json") {
            return Ok(None);
        }
        let text = std::fs::read_to_string(who).map_err(|e| format!("{who}: {e}"))?;
        Playbook::read(&text).map(Some).map_err(|e| format!("{who}: {e}"))
    };
    let (teacher, rules) = (rules(copy)?, [rules(who[0])?, rules(who[1])?]);
    let how = Look {
        every: number(every)?.max(1) as usize,
        playouts: number(playouts)? as u32,
        real: number(real)? as u32,
        overruled,
    };
    // Each has its own book, because which cards are known by name can differ.
    let books = [0, 1].map(|i| {
        let (known, words) = nets[i].as_ref().map_or((&[][..], &[][..]), |n| (&n.cards, &n.words));
        Book::new(db.clone(), known, words)
    });
    let same = nets.iter().flatten().count() == 2 && who[0] == who[1];
    let pilot = |i: usize| -> Result<Pilot, String> {
        if let Some(net) = &nets[i] {
            let record = !out.is_empty() && record.contains(["a", "b"][i]);
            // If both are the same network, all that is written down has to be about one book.
            let book = &books[if same { 0 } else { i }];
            if let Some(how) = copy.strip_prefix("both:") {
                return Ok(Pilot::Both { how: Setup::read(how)?, net, book, record: true });
            }
            if !copy.is_empty() {
                let from = if teacher.is_some() { AgentKind::Heuristic } else { built(copy)? };
                return Ok(Pilot::Copied { from, rules: teacher.as_ref(), net, book });
            }
            if let Some((how, _)) = both[i] {
                return Ok(Pilot::Both { how: Setup::read(how)?, net, book, record: false });
            }
            return Ok(Pilot::Net { net, book, best, record });
        }
        if let Some(rules) = &rules[i] {
            return Ok(Pilot::Rules { rules, look: (!look.is_empty()).then_some(how) });
        }
        if who[i] == "doubles" {
            return Ok(Pilot::Doubles);
        }
        if who[i] == "thrifty" {
            return Ok(Pilot::Thrifty);
        }
        if let Some(style) = Style::named(who[i]) {
            return Ok(Pilot::Script(style));
        }
        if let Some(how) = who[i].strip_prefix("search:") {
            return Ok(Pilot::Search(Setup::read(how)?));
        }
        if let Some(fault) = Fault::named(who[i]) {
            return Ok(Pilot::Planted(fault));
        }
        Ok(Pilot::Built(built(who[i])?))
    };
    let pilots = [pilot(0)?, pilot(1)?];
    if !out.is_empty() && !same && record == "ab" && nets.iter().all(Option::is_some) {
        return Err("two different networks can't be written down together".into());
    }
    let mut rng = Rng::new(seed, 2);
    let pairings: Vec<_> = (0..pairs)
        .map(|_| {
            let a = rng.below(first);
            let from = if theirs.is_empty() { 0 } else { first };
            (a, from + rng.below(decks.len() - from))
        })
        .collect();
    let start = Instant::now();
    let own = (own == "1").then_some([0, 1]);
    let clock = each.then_some(clock as fn() -> f64);
    let terms = Terms { turns, own, clock, ..Terms::default() };
    if leak {
        println!("{}", leaks(&decks, &pairings, pilots, &reference, terms, seed)?);
        return Ok(());
    }
    // Whoever plays itself would play the same game twice, and nothing new would be learned from the second one.
    let written = !out.is_empty() || !look.is_empty();
    let apart = !theirs.is_empty() || (written && who[0] == who[1]);
    let played = play_many(&decks, &pairings, pilots, &reference, terms, seed, apart)?;
    let seconds = start.elapsed().as_secs_f64();
    let n = played.len() as f64;
    let wins: f32 = played.iter().map(|p| p.1.result[0]).sum();
    // By pairs, because the two games of one aren't independent.
    let by_pair: Vec<f64> =
        played.chunks(2).map(|p| f64::from(p[0].1.result[0] + p[1].1.result[0]) / 2.0).collect();
    let mean = f64::from(wins) / n;
    let spread = by_pair.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n / 2.0 - 1.0).max(1.0);
    let mut by_deck: HashMap<&str, (f32, u32)> = HashMap::new();
    for ((a, _), p) in &played {
        let d = by_deck.entry(&decks[*a].name).or_default();
        *d = (d.0 + p.result[0], d.1 + 1);
    }
    let by_deck: HashMap<_, _> = by_deck.iter().map(|(k, d)| (k, d.0 / d.1 as f32)).collect();
    if !out.is_empty() {
        let writer = usize::from(!record.contains('a') || nets[0].is_none());
        std::fs::write(out, pack(&played, &books[writer])).map_err(|e| e.to_string())?;
        if !cards.is_empty() {
            let all: Vec<_> = books[writer].rows().iter().map(|r| r.definition.clone()).collect();
            std::fs::write(cards, json!(all).to_string()).map_err(|e| e.to_string())?;
        }
    }
    if !look.is_empty() {
        std::fs::write(look, looked(&played, &decks)).map_err(|e| e.to_string())?;
    }
    let mut about = json!({
        "games": played.len(),
        "wins": mean,
        "margin": 1.96 * (spread / (n / 2.0)).sqrt(),
        "by_deck": by_deck,
        "turns": played.iter().map(|p| f64::from(p.1.turns)).sum::<f64>() / n,
        "undecided": played.iter().filter(|p| p.1.result[0] == 0.5).count(),
        "endless": played.iter().filter(|p| p.1.endless).count(),
        "broken": played.iter().filter(|p| p.1.broken).count(),
        "huge": played.iter().filter(|p| p.1.huge).count(),
        "steps": played.iter().map(|p| p.1.steps[0].len() + p.1.steps[1].len()).sum::<usize>(),
        "seconds": seconds,
        "nets": nets.iter().flatten().map(|n| &n.about).collect::<Vec<_>>(),
    });
    if each {
        about["each"] = json!(by_pair);
        about["between"] = played
            .iter()
            .step_by(2)
            .map(|((a, b), _)| json!([decks[*a].name, decks[*b].name]))
            .collect();
        let unfinished = |p: &Played| p.broken || p.endless || p.huge;
        let which = (0..played.len()).filter(|n| unfinished(&played[*n].1)).map(|n| n / 2);
        about["unfinished"] = which.collect();
        about["ms"] = json!([0, 1].map(|i| {
            let seconds: f64 = played.iter().map(|p| p.1.watched.seconds[i]).sum();
            let free: u32 = played.iter().map(|p| p.1.watched.free[i]).sum();
            1000.0 * seconds / f64::from(free.max(1))
        }));
    }
    println!("{about}");
    Ok(())
}

/// A line of JSON, and then numbers: the facts of each answer, and how much better it did in each half of the games.
fn looked(played: &[((usize, usize), Played)], decks: &[Named]) -> Vec<u8> {
    let (mut told, mut facts, mut better) = (vec![], vec![], vec![]);
    for (game, ((a, b), p)) in played.iter().enumerate() {
        for c in &p.cases {
            told.push(json!({
                "game": game / 2,
                "decks": [decks[*a].name, decks[*b].name],
                "answers": c.facts.len(),
                "text": c.text,
            }));
            facts.extend(c.facts.iter().flatten().flat_map(|x| x.to_le_bytes()));
            better.extend(c.better.iter().flatten().flat_map(|x| x.to_le_bytes()));
        }
    }
    let mut out =
        format!("{}\n", json!({ "facts": playbook::names(), "cases": told })).into_bytes();
    out.extend(facts);
    out.extend(better);
    out
}

/// Plays games between heuristic players, and looks at the hand that the one who is asked can't see.
fn beliefs(folders: &str) -> Result<(), String> {
    let (db, reference) = library();
    let decks = folder(&db, folders)?;
    let book = Book::new(db, &[], &[]);
    let all: Vec<(String, f32, bool)> = (0..300u64)
        .into_par_iter()
        .map(|n| -> Result<_, String> {
            let mut rng = Rng::new(n, 5);
            let two = [0, 1].map(|_| &decks[rng.below(decks.len())].deck);
            let agents = vec![AgentKind::Heuristic; 2];
            let m = Matchup::new(two.map(Clone::clone).to_vec(), agents, reference.clone());
            let (mut g, mut players) = m.game(17, n)?;
            let mut sees = two.map(|d| Encoder::new(&book, d));
            let mut out = vec![];
            while g.run().is_some() && g.turn().number < 40 {
                let seat = Seat::deciding(&g).expect("somebody is asked");
                let me = seat.player();
                let thoughts = sees[me.index()].thoughts(&g, me);
                // Decisions of one turn are nearly the same.
                if rng.below(8) == 0 {
                    out.extend(think::truth(&g, me, &thoughts));
                }
                let answer = players[me.index()].decide(&seat);
                g.submit(answer).map_err(|e| e.to_string())?;
            }
            Ok(out)
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    let mut by: std::collections::BTreeMap<(&str, u32), (f32, f32, f32)> = Default::default();
    for (name, said, was) in &all {
        let b = by.entry((name, (said * 5.0).min(4.0) as u32)).or_default();
        *b = (b.0 + 1.0, b.1 + said, b.2 + f32::from(*was));
    }
    for ((name, _), (n, said, was)) in by {
        println!(
            "{name:36} {n:6} times  said {:3.0}%  was {:3.0}%",
            100.0 * said / n,
            100.0 * was / n
        );
    }
    Ok(())
}

/// Builds the pilot with this name for an exam. Networks play with the deck of rung 1 that has the lands on the table.
fn asked(
    who: &str,
    exam: &mut dyn FnMut(&exam::Pilots) -> Result<(), String>,
) -> Result<(), String> {
    if let Some(how) = who.strip_prefix("search:") {
        let how = Setup::read(how)?;
        return exam(&|seed, _| Box::new(Search::new(how, seed)));
    }
    if who == "doubles" {
        return exam(&|seed, _| Box::new(Doubles::new(seed)));
    }
    if who == "thrifty" {
        return exam(&|seed, _| Box::new(Doubles::new(seed).thrifty()));
    }
    if let Some(style) = Style::named(who) {
        return exam(&|seed, _| Box::new(Script::new(style, seed)));
    }
    let both = who.strip_prefix("both:").and_then(|w| w.split_once('@'));
    let how = both.map(|b| Setup::read(b.0)).transpose()?;
    let who = both.map_or(who, |b| b.1);
    if Path::new(who).is_file() {
        let bytes = std::fs::read(who).map_err(|e| e.to_string())?;
        let net = Net::read(&bytes).map_err(|e| format!("{who}: {e}"))?;
        let (db, _) = library();
        let decks = folder(&db, &format!("{ROOT}/crates/bot/decks/tricks"))?;
        let book = Book::new(db, &net.cards, &net.words);
        return exam(&|seed, g| {
            let me = g.decision().expect("there is a question").decider;
            let forest = g.controlled_by(me).any(|o| &*g.chars(o).name == "Forest");
            let its = |d: &&Named| d.name.contains("green") == forest;
            let deck = decks.iter().find(its).expect("green and white");
            let Some(how) = how else { return Box::new(NetAgent::new(&net, &book, deck, seed)) };
            let other = decks.iter().find(|d| !its(d)).expect("green and white");
            Box::new(Both::new(how, &net, &book, [deck, other], seed))
        });
    }
    let kind = built(who)?;
    exam(&|seed, _| kind.build(seed))
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let number = |s: &str| s.parse().map_err(|_| format!("{s} isn't a number"));
    match args[..] {
        ["speed"] => speed(300),
        ["speed", games] => speed(number(games)?),
        ["unread", folder] => unread(folder),
        ["facts"] => {
            println!("{}", json!(playbook::names()));
            Ok(())
        }
        ["beliefs", folders] => beliefs(folders),
        ["prior", folders] => {
            let decks: Vec<_> =
                folder(&library().0, folders)?.into_iter().map(|d| d.deck).collect();
            println!("{}", json!(mtg_bot::think::Prior::of(&decks)));
            Ok(())
        }
        ["words"] => {
            println!("{}", json!(mtg_bot::cards::vocabulary(library().0.iter())));
            Ok(())
        }
        ["tiny"] => mtg_bot::tiny::report(),
        ["tiny", pilot, times] => {
            let times = number(times)?;
            asked(pilot, &mut |pilots| mtg_bot::tiny::prices(pilots, times))
        }
        ["exam", pilot, ref times @ ..] => {
            let times = times.first().map_or(Ok(1), |t| number(t))?;
            asked(pilot, &mut |pilots| exam::report(pilots, times))
        }
        ["twins", "ask", pilot, times] => {
            let times = number(times)?;
            asked(pilot, &mut |pilots| {
                let _ = mtg_bot::twins::report(pilots, times);
                Ok(())
            })
        }
        ["twins", what @ ("find" | "controls"), seed, tries] => {
            mtg_bot::twins::find(number(seed)?, number(tries)?, what == "controls");
            Ok(())
        }
        ["compare", net, decks, games, every, worlds, turns, seed, out] => {
            let (db, reference) = library();
            let decks = folder(&db, decks)?;
            let bytes = std::fs::read(net).map_err(|e| format!("{net}: {e}"))?;
            let net = Net::read(&bytes)?;
            let book = Book::new(db.clone(), &net.cards, &net.words);
            let how = Closely {
                every: number(every)?.max(1) as usize,
                worlds: number(worlds)?.max(1) as u32,
                turns: number(turns)? as u32,
            };
            let (games, seed, start) = (number(games)?, number(seed)?, Instant::now());
            let all = compare(&net, &book, &decks, &reference, games, how, seed);
            let decisions = all.last().map_or(0, |a| a.0.0 + 1);
            std::fs::write(out, pack(&all, &book)).map_err(|e| e.to_string())?;
            let seconds = start.elapsed().as_secs_f64();
            println!(
                "{}",
                json!({ "decisions": decisions, "answers": all.len(), "seconds": seconds })
            );
            Ok(())
        }
        ["nerve", net, decks, cases, truth, seed] => {
            let (db, reference) = library();
            let decks = folder(&db, decks)?;
            let bytes = std::fs::read(net).map_err(|e| format!("{net}: {e}"))?;
            let net = Net::read(&bytes)?;
            let book = Book::new(db.clone(), &net.cards, &net.words);
            let (cases, truth, seed) = (number(cases)?, number(truth)? as u32, number(seed)?);
            let all = nerve::look(&net, &book, &decks, &reference, cases, truth, seed);
            for (name, warned) in [("a trick is possible", true), ("no trick", false)] {
                for home in [None, Some(true), Some(false)] {
                    let here = |c: &&nerve::Case| {
                        c.warned == warned && home.is_none_or(|h| h == (c.sent[0] == 0))
                    };
                    let here: Vec<_> = all.iter().filter(here).collect();
                    let what = ["all", "it stays home", "it attacks"]
                        [home.map_or(0, |h| if h { 1 } else { 2 })];
                    if here.len() < 2 {
                        continue;
                    }
                    let n = here.len() as f64;
                    let sent =
                        [0, 1, 2].map(|i| here.iter().map(|c| c.sent[i] as f64).sum::<f64>() / n);
                    print!("{name}, {what}: {n} cases, sends {sent:.1?}; more than its own:");
                    for (i, other) in nerve::OTHERS.iter().enumerate() {
                        let [mean, error] = nerve::points(here.iter().map(|c| c.more[i]));
                        print!(" {other} {mean:+.1} +-{error:.1};");
                    }
                    println!();
                }
            }
            Ok(())
        }
        ["judged"] => {
            println!("{}", json!(judge::names()));
            Ok(())
        }
        ["positions", decks, count, seed, out] => {
            let (db, reference) = library();
            let rows =
                judge::positions(&folder(&db, decks)?, &reference, number(count)?, number(seed)?);
            let bytes: Vec<u8> = rows.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(out, bytes).map_err(|e| e.to_string())?;
            println!(
                "{}",
                json!({"facts": judge::names(), "rows": rows.len() / (judge::FACTS + 2)})
            );
            Ok(())
        }
        ["guessed"] => {
            println!("{}", json!(guess::names()));
            Ok(())
        }
        ["hands", decks, who, count, seed, out] => {
            let (db, reference) = library();
            let decks = folder(&db, decks)?;
            let rows = guess::hands(&decks, &reference, who, number(count)?, number(seed)?)?;
            let bytes: Vec<u8> = rows.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(out, bytes).map_err(|e| e.to_string())
        }
        ["agree", decks, cases, truth, seed, ref setups @ ..] if !setups.is_empty() => {
            let (db, reference) = library();
            let how = setups.iter().map(|s| Setup::read(s)).collect::<Result<Vec<_>, _>>()?;
            let (cases, truth) = (number(cases)?, number(truth)? as u32);
            let decks = folder(&db, decks)?;
            let found = judge::agree(&decks, &reference, &how, cases, truth, number(seed)?);
            for (name, [real, error, more, its_error, promised]) in setups.iter().zip(found) {
                let [error, its_error] = [error, its_error].map(|x| 1.96 * x);
                println!(
                    "{name}: gains {real:.2} +-{error:.2} points, {more:+.2} +-{its_error:.2} to the first, promised {promised:.2}"
                );
            }
            Ok(())
        }
        ["play", ref rest @ ..] => games(rest),
        ["leak", who, ref rest @ ..] => {
            let both = [format!("a={who}"), format!("b={who}"), "leak=1".into()];
            games(&[&both.each_ref().map(String::as_str), rest].concat())
        }
        _ => Err("see the top of crates/bot/src/main.rs for what it can do".into()),
    }
}
