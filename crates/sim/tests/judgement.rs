//! What the built-in players think of positions and cards. The numbers are rules of thumb, so that
//! only what has to hold for any sensible ones is tested here.

use mtg_cards::CardDb;
use mtg_engine::{
    Game, GameBuilder, Placement,
    decision::{Answer, Choice, Decision, Kind, Reason},
    rng::Rng,
    state::{Config, Step, Zone},
    types::{CounterKind, Entity, ObjId, PlayerId},
};
use mtg_sim::{
    AgentKind, Matchup, Seat,
    check::wrong_answers,
    quick::{self, Memory, Pace},
    worth,
};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// The first main phase of A, with these on the battlefield and in hand.
fn builder(a: [&[&str]; 2], b: [&[&str]; 2]) -> GameBuilder {
    let card = |n: &str| CardDb::fixtures().find(n).unwrap_or_else(|| panic!("no card {n}"));
    let mut g = GameBuilder::new(Config::default(), 2).start_at(A, Step::PrecombatMain, 9);
    for (p, has) in [(A, a), (B, b)] {
        g = g.deck(p, vec![card("Wastes"); 20]);
        for (zone, names) in [Zone::Battlefield, Zone::Hand].into_iter().zip(has) {
            for n in names {
                g = g.place(Placement::new(p, zone, card(n)));
            }
        }
    }
    g
}
fn position(a: [&[&str]; 2], b: [&[&str]; 2]) -> Game {
    builder(a, b).build().unwrap()
}
fn value(field: &[&str], hand: &[&str]) -> f64 {
    worth::worth(&position([field, hand], [&[], &[]]), A)
}
fn find(g: &Game, name: &str) -> ObjId {
    let all = g.battlefield().iter().chain(&g.player(A).hand);
    *all.into_iter().find(|o| &*g.chars(**o).name == name).unwrap_or_else(|| panic!("no {name}"))
}
/// Do this and pass until something else is asked for this reason.
fn until(g: &mut Game, reason: Reason) -> Decision {
    for _ in 0..200 {
        let d = g.run().expect("the game goes on").clone();
        if d.reason == reason {
            return d;
        }
        let a = quick::answer(g, Pace::Pass, &mut Rng::new(1, 0));
        g.submit(a).unwrap();
    }
    panic!("nobody was asked for {reason:?}");
}

// ---- Positions ----

#[test]
fn the_last_points_of_life_matter_most() {
    let at = |n| {
        let g = builder([&[], &[]], [&[], &[]]).life(A, n).build().unwrap();
        worth::worth(&g, A)
    };
    let step = |n| at(n) - at(n - 1);
    let steps = [3, 8, 15, 25].map(step);
    assert!(steps.windows(2).all(|w| w[0] > w[1] + 0.01), "{steps:?}");
    assert!(steps[3] > 0.0);
    // One more is never worse.
    assert!((2..40).all(|n| step(n) > 0.0));
}
#[test]
fn what_is_good_and_bad_for_a_player() {
    let start = || builder([&[], &[]], [&[], &[]]);
    let worth = |g: GameBuilder| worth::worth(&g.build().unwrap(), A);
    let even = worth(start());
    let poison = |p| start().counters(p, [(CounterKind::new("poison"), 3)].into());
    assert!(worth(poison(A)) < even && worth(poison(B)) > even);
    let few = |p| {
        let mut g = GameBuilder::new(Config::default(), 2).start_at(A, Step::PrecombatMain, 9);
        for q in [A, B] {
            let n = if p == q { 2 } else { 20 };
            g = g.deck(q, vec![CardDb::fixtures().find("Wastes").unwrap(); n]);
        }
        worth(g)
    };
    assert!(few(A) < even && few(B) > even);
}
#[test]
fn what_permanents_are_worth() {
    let lands = |n: usize| value(&vec!["Forest"; n], &[]);
    let (second, eighth) = (lands(2) - lands(1), lands(8) - lands(7));
    assert!(second > eighth && eighth > 0.0, "{second} {eighth}");
    let creature = |n: &str| value(&[n], &[]);
    assert!(creature("Craw Wurm") > creature("Hill Giant"));
    assert!(creature("Hill Giant") > creature("Runeclaw Bear"));
    assert!(creature("Wind Drake") > creature("Runeclaw Bear"));
    assert!(
        creature("Runeclaw Bear") > value(&[], &["Runeclaw Bear"]),
        "it could still be stopped"
    );
}
#[test]
fn what_cards_are_worth_in_hand() {
    let card = |n: &str, lands| {
        let g = position([&[], &[n]], [&[], &[]]);
        worth::card(g.chars(find(&g, n)), lands)
    };
    assert!(card("Hex", 10) > card("Shock", 10));
    assert!(card("Hex", 1) < card("Hex", 5), "it can't be cast for many turns");
    assert!(card("Forest", 1) > card("Forest", 5) && card("Forest", 5) > card("Forest", 9));
}
#[test]
fn whose_things_are_liked() {
    let g = position([&["Hill Giant"], &["Forest"]], [&["Craw Wurm"], &[]]);
    let likes = |e: Entity| quick::likes(&g, A, e);
    assert!(likes(find(&g, "Hill Giant").into()) > 0.0);
    assert!(likes(find(&g, "Craw Wurm").into()) < 0.0);
    assert!(likes(A.into()) > 0.0 && likes(B.into()) < 0.0);
    // A land in hand matters more to somebody who has few of them.
    let many = position([&["Forest"; 9], &["Island"]], [&[], &[]]);
    let none = position([&[], &["Island"]], [&[], &[]]);
    let island = |g: &Game| quick::likes(g, A, find(g, "Island").into());
    assert!(island(&none) > island(&many));
}

// ---- Quick answers ----

#[test]
fn whom_a_quick_player_makes_bigger() {
    let mut g = position([&["Forest", "Hill Giant"], &["Giant Growth"]], [&["Craw Wurm"], &[]]);
    let d = until(&mut g, Reason::Priority);
    let Kind::Choose { options, .. } = &d.kind else { panic!("{d:?}") };
    let cast = options.iter().position(|c| matches!(c, Choice::Cast(_))).unwrap();
    g.submit(Answer::Choose(cast)).unwrap();
    until(&mut g, Reason::Targets);
    let giant = find(&g, "Hill Giant");
    let a = quick::answer(&g, Pace::Aim, &mut Rng::new(1, 0));
    assert_eq!(a, Answer::Select(vec![giant.into()]));
}
#[test]
fn how_a_quick_player_blocks() {
    // Damage 6 and 2, and one creature that could stop either.
    for (life, blocked) in [(20, None), (8, Some("Craw Wurm")), (6, Some("Craw Wurm"))] {
        let mine = ["Craw Wurm", "Runeclaw Bear"];
        let g = builder([&mine, &[]], [&["Llanowar Elves"], &[]]).life(B, life);
        let mut g = g.build().unwrap();
        until(&mut g, Reason::Attackers);
        let all = mine.map(|n| (find(&g, n), B.into())).to_vec();
        g.submit(Answer::Attack(all)).unwrap();
        until(&mut g, Reason::Blockers);
        let elves = find(&g, "Llanowar Elves");
        let expected = blocked.map(|n| (elves, find(&g, n))).into_iter().collect();
        assert_eq!(
            quick::answer(&g, Pace::Pass, &mut Rng::new(1, 0)),
            Answer::Block(expected),
            "at {life}"
        );
    }
}
#[test]
fn how_a_quick_player_divides_damage() {
    let theirs = ["Runeclaw Bear", "Hill Giant", "Craw Wurm"];
    let mut g = position([&["Craw Wurm"], &[]], [&theirs, &[]]);
    until(&mut g, Reason::Attackers);
    let of = |g: &Game, p, n: &str| {
        let mut all = g.battlefield().iter();
        *all.find(|o| g.object(**o).unwrap().owner == p && &*g.chars(**o).name == n).unwrap()
    };
    let wurm = of(&g, A, "Craw Wurm");
    g.submit(Answer::Attack(vec![(wurm, B.into())])).unwrap();
    until(&mut g, Reason::Blockers);
    let blocks = theirs.map(|n| (of(&g, B, n), wurm)).to_vec();
    g.submit(Answer::Block(blocks)).unwrap();
    while !matches!(g.run().unwrap().kind, Kind::Divide { .. }) {
        let a = quick::answer(&g, Pace::Pass, &mut Rng::new(1, 0));
        g.submit(a).unwrap();
    }
    let Kind::Divide { among, .. } = g.decision().unwrap().kind.clone() else { unreachable!() };
    let Answer::Divide(plan) = quick::answer(&g, Pace::Pass, &mut Rng::new(1, 0)) else { panic!() };
    // Six damage: the Wurm itself takes four, and the Bear the other two.
    let name = |e: &Entity| g.chars(e.object().unwrap()).name.to_string();
    let mut got: Vec<_> = among.iter().map(name).zip(plan).collect();
    got.sort();
    let expected = [("Craw Wurm", 4), ("Hill Giant", 0), ("Runeclaw Bear", 2)];
    assert_eq!(got, expected.map(|(n, x)| (n.to_string(), x)));
}

/// What was tried in vain isn't tried again, unless it was never said after all.
#[test]
fn what_a_player_remembers() {
    let mut g = position([&["Forest", "Forest", "Hill Giant"], &["Runeclaw Bear"]], [&[], &[]]);
    let d = until(&mut g, Reason::Priority);
    let Kind::Choose { options, .. } = &d.kind else { panic!("{d:?}") };
    let cast = options.iter().position(|c| matches!(c, Choice::Cast(_))).unwrap();
    let mut memory = Memory::default();
    assert!(!memory.has_failed(&options[cast]));
    memory.note(&d, &Answer::Choose(cast));
    assert!(memory.has_failed(&options[cast]));
    // A question of another kind has nothing to do with that.
    let other = Decision { reason: Reason::May, kind: Kind::YesNo, ..d.clone() };
    memory.forget_last(&other);
    assert!(memory.has_failed(&options[cast]));
    memory.forget_last(&d);
    assert!(!memory.has_failed(&options[cast]));

    let d = until(&mut g, Reason::Attackers);
    let nobody = Answer::Attack(vec![]);
    memory.note(&d, &nobody);
    assert!(!memory.is_repeating());
    memory.note(&d, &nobody);
    assert!(memory.is_repeating());
    memory.forget_last(&d);
    assert!(!memory.is_repeating());
}

// ---- The rest ----

#[test]
fn an_idle_player_does_not_fight() {
    for (reason, nothing) in
        [(Reason::Attackers, Answer::Attack(vec![])), (Reason::Blockers, Answer::Block(vec![]))]
    {
        let mut g = position([&["Hill Giant"], &[]], [&["Craw Wurm"], &[]]);
        if reason == Reason::Blockers {
            until(&mut g, Reason::Attackers);
            let giant = find(&g, "Hill Giant");
            g.submit(Answer::Attack(vec![(giant, B.into())])).unwrap();
        }
        until(&mut g, reason);
        for seed in 0..20 {
            let seat = Seat::deciding(&g).unwrap();
            assert_eq!(AgentKind::Idle.build(seed).decide(&seat), nothing);
        }
    }
}
/// None of those with which the engine is tested fits the question.
#[test]
fn wrong_answers_are_wrong() {
    let mut g = position([&["Forest", "Hill Giant"], &["Giant Growth"]], [&["Craw Wurm"], &[]]);
    for reason in [Reason::Priority, Reason::Attackers] {
        let d = until(&mut g, reason);
        let wrong = wrong_answers(&d);
        assert!(wrong.len() > 1);
        for a in wrong {
            assert!(d.check(&a).is_err(), "{a:?}");
        }
    }
}
/// Any one of these is about seats.
#[test]
fn who_can_sit_at_random() {
    let deck = CardDb::fixtures().deck(&[(40, "Forest")]).unwrap();
    let configs = [
        (Config::default(), true),
        (Config { teams: vec![0, 0, 1, 1], ..Config::default() }, false),
        (Config { ranges: vec![1], ..Config::default() }, false),
        (Config::supervillain_rumble(4), false),
    ];
    for (config, fine) in configs {
        let decks = vec![deck.clone().into(); 4];
        let mut m = Matchup::new(decks, vec![AgentKind::Random; 4], CardDb::reference());
        (m.config, m.random_seats) = (config, true);
        let error = m.begin(1).err().unwrap_or_default();
        assert_eq!(!error.contains("can't sit at random"), fine, "{error}");
    }
}
