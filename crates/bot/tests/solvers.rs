//! Whether the solvers are right, and whether what is asked at the exams really has the answers that it says.

use mtg_bot::{
    exam::{self, ME, exam, pairs, summary},
    scene::{Half, Scene, answers, say},
    solve::{Judge, NotFinished, Solver, Task},
    tiny,
};
use mtg_engine::{
    Game,
    decision::{Answer, Kind, Reason},
    rng::Rng,
    state::{Config, Step},
    types::Entity,
};
use mtg_sim::{Agent, AgentKind, Seat, agent::random_answer};

fn half(life: i32, battlefield: &str, hand: &str, library: &str) -> Half {
    Half { life, battlefield: battlefield.into(), hand: hand.into(), library: library.into() }
}

/// A fight in which both players hold a card.
fn fight() -> Scene {
    let mine = half(5, "Forest, 2 Runeclaw Bear, Centaur Courser", "Giant Growth", "3 Forest");
    let theirs = half(5, "3 Plains, Glory Seeker, Pillarfield Ox", "Rebuke", "3 Plains");
    Scene { turn: 11, active: 0, step: Step::BeginCombat, sides: [mine, theirs] }
}

/// Nobody can block 9 damage, and the opponent can't stop any of it.
#[test]
fn the_best_line_of_a_turn_is_found() {
    let mut scene = fight();
    scene.sides[1].battlefield = "3 Plains, Glory Seeker (tapped)".into();
    scene.sides[1].hand = "Pillarfield Ox".into();
    let g = scene.start(Config::default()).unwrap();
    let s = Solver::new(Task::new(&g, ME)).solve(&g).unwrap();
    assert_eq!(s.value, 1.0);
    // Passing leads to the attack, and that is what wins.
    assert!(s.best().any(|a| say(&g, a) == "pass"), "{s:?}");
    // After combat it is too late.
    scene.step = Step::PostcombatMain;
    let g = scene.start(Config::default()).unwrap();
    let mut solver = Solver::new(Task::new(&g, ME));
    assert_eq!(solver.value(&g).unwrap(), 0.5, "nothing is decided this turn");
}

/// Positions that came about in different ways count as one. That must not change any value.
#[test]
fn forgetting_the_past_changes_nothing() {
    let g = fight().start(Config::default()).unwrap();
    let solve = |judge, forgetful| {
        let mut s = Solver::new(Task { judge, forgetful, ..Task::new(&g, ME) });
        (s.solve(&g).unwrap(), s.positions())
    };
    for judge in [Judge::Result, Judge::Worth] {
        let ((a, few), (b, many)) = (solve(judge, true), solve(judge, false));
        assert_eq!(a.answers, b.answers, "{judge:?}");
        assert!(few <= many);
    }
    // To the end of the game, where everything is decided.
    for pair in
        pairs().iter().filter(|p| ["all or nothing", "why does it attack"].contains(&&*p.name))
    {
        for which in 0..2 {
            let g = pair.position(which).unwrap();
            let solve = |forgetful| {
                let task = Task { until: u32::MAX, forgetful, ..Task::new(&g, ME) };
                Solver::new(task).solve(&g).unwrap().answers
            };
            assert_eq!(solve(true), solve(false), "{}", pair.name);
        }
    }
}

#[test]
fn it_says_so_if_it_gives_up() {
    let g = fight().start(Config::default()).unwrap();
    let mut s = Solver::new(Task { limit: 10, ..Task::new(&g, ME) });
    assert_eq!(s.solve(&g).err(), Some(NotFinished { positions: 10 }));
}

/// The value is certain within the exploitability, however it was found.
#[test]
fn tiny_games_have_the_values_written_down() {
    for game in tiny::all() {
        let (_, s) = game.solve(0.002).unwrap();
        assert!(s.exploitability() < 0.005, "{}: {}", game.name, s.exploitability());
        assert!((s.value - game.value).abs() < 0.002, "{}: {}", game.name, s.value);
    }
}

/// Nobody can be sure of more than the value of a game. Whoever answers at random is sure of much less.
#[test]
fn playing_badly_has_a_price() {
    let game = tiny_game("bluff");
    let random = |seed, _: &Game| AgentKind::Random.build(seed);
    let p = game.price(&random, 30).unwrap();
    assert!(p.lost.iter().all(|x| *x > -0.002), "{:?}", p.lost);
    assert!(p.lost.iter().sum::<f64>() > 0.2, "{:?}", p.lost);
    // It agrees with what is known about the solution: its own price is next to nothing.
    let (tree, s) = game.solve(0.002).unwrap();
    assert_eq!(tree.sets.len(), p.tree.sets.len());
    assert!(game.value - tree.best_against(&s.strategy, 1) < 0.003);
}

fn tiny_game(name: &str) -> tiny::TinyGame {
    tiny::all().into_iter().find(|g| g.name == name).unwrap()
}

/// How much player 0 loses by never doing something in the first turn.
fn price(name: &str, forbids: impl Fn(&str, &str) -> bool) -> f64 {
    let game = tiny_game(name);
    let first = |set: &str| set.starts_with("player 0") && set.contains("in turn 11");
    let s = game.solve_without(|set, option| first(set) && forbids(set, option), 0.002).unwrap();
    game.value - s.value
}

#[test]
fn never_bluffing_has_a_price() {
    let bluffs = |set: &str, option: &str| {
        set.contains("Attackers")
            && set.contains("holding Vastwood Gorger")
            && option != "attack: nobody"
    };
    let p = price("bluff", bluffs);
    assert!((p - 0.15).abs() < 0.005, "{p}");
}

#[test]
fn showing_a_card_or_running_into_one_has_a_price() {
    let waits = |set: &str, option: &str| {
        set.contains("PrecombatMain") && set.contains("holding Savannah Lions") && option == "pass"
    };
    let p = price("hidden card", waits);
    assert!((p - 0.5).abs() < 0.005, "{p}");
    let p = price("stay home", |_, option| option == "attack: nobody");
    assert!((p - 0.6).abs() < 0.005, "{p}");
}

/// Every right answer is confirmed by playing all lines to the end of the game.
#[test]
fn the_exam_is_right() {
    let all = pairs();
    assert_eq!(all.len(), 10);
    for p in &all {
        for which in 0..2 {
            let (g, s) = (p.position(which).unwrap(), p.solve(which).unwrap());
            let mut best: Vec<_> = s.best().map(|a| say(&g, a)).collect();
            let mut right = p.right[which].clone();
            best.sort();
            right.sort();
            assert_eq!(best, right, "{} {which}", p.name);
            assert_eq!(
                (s.value, s.margin()),
                (p.value[which], Some(p.margin[which])),
                "{}",
                p.name
            );
            assert!(p.margin[which] >= 0.5, "{}", p.name);
        }
        assert!(p.right[0].iter().all(|a| !p.right[1].contains(a)), "{}", p.name);
    }
}

/// Whoever has to decide can't tell the two positions of a pair apart, and neither can what they imagine.
#[test]
fn both_positions_of_a_pair_look_the_same() {
    for p in pairs() {
        let [a, b] = [0, 1].map(|which| p.position(which).unwrap());
        assert_ne!(a.state_hash(), b.state_hash(), "{}", p.name);
        assert_eq!(a.observe(ME), b.observe(ME), "{}", p.name);
        assert_eq!(a.decision(), b.decision(), "{}", p.name);
        for seed in 0..20 {
            let same = a.sample(ME, seed).state_hash() == b.sample(ME, seed).state_hash();
            assert!(same, "{}", p.name);
        }
    }
}

/// Gives the answer that is right in one of the two positions, whichever it is asked about.
struct Knows(usize);
impl Agent for Knows {
    fn decide(&mut self, seat: &Seat) -> Answer {
        let seen = seat.observe();
        let sees = |p: &&exam::Pair| p.position(0).unwrap().observe(ME) == seen;
        let Some(pair) = pairs().into_iter().find(|p| sees(&p)) else {
            // What it is cast on, one's own attacker, and how it is paid for.
            let d = seat.decision();
            let fights = |e: &&Entity| seen.combat.iter().any(|a| e.object() == Some(a.obj));
            return match &d.kind {
                Kind::Select { from, .. } if d.reason == Reason::Targets => {
                    Answer::Select(vec![*from.iter().find(fights).unwrap()])
                }
                _ => random_answer(d, &mut Rng::new(1, 0)),
            };
        };
        let g = pair.position(0).unwrap();
        let mut all = answers(&g).unwrap().into_iter();
        all.find(|a| say(&g, a) == pair.right[self.0][0]).unwrap()
    }
}

/// Knowing the hand, all ten pairs can be solved.
#[test]
fn a_cheater_can_pass() {
    let first = |hidden: &str, game: &Game| {
        let same = |p: &exam::Pair| p.position(0).unwrap().observe(ME) == game.observe(ME);
        pairs().into_iter().find(same).unwrap().hidden[0] == hidden
    };
    let marks = exam(|a| Box::new(Knows(usize::from(!first(a.hidden, a.game))))).unwrap();
    assert_eq!(summary(&marks), (10, 0), "{marks:?}");
}

/// Whoever goes by one of the two hands is right in one position of every pair, and pays for it in the other one.
#[test]
fn an_exam_is_marked() {
    let marks = exam(|_| Box::new(Knows(0))).unwrap();
    assert_eq!(summary(&marks), (0, 10));
    for (i, m) in marks.iter().enumerate() {
        assert_eq!((m.right, m.cost), if i % 2 == 0 { (true, 0.0) } else { (false, 1.0) }, "{m:?}");
    }
}

/// A pilot that doesn't look at what is hidden answers both positions of a pair in the same way.
#[test]
fn honest_pilots_give_the_same_answer_twice() {
    for pilot in [AgentKind::Heuristic, AgentKind::Random] {
        let marks = exam(|asked| pilot.build(asked.seed)).unwrap();
        assert_eq!(summary(&marks).1, 10, "{pilot:?}: {marks:?}");
    }
}
