//! What the bot sees and does. The most important of these: nothing that is hidden reaches it.

use mtg_bot::{
    both::{Both, Memory},
    cards::Book,
    compare::{Closely, compare},
    decks::{self, Named},
    input::{BONDS, Encoder, GROUPS, Input, Link, MEMORY_GLOBALS, OBJECT, OPTION},
    mind::{Mind, Net},
    nerve,
    planted::leaks,
    play::{Pilot, Terms, pack, picks_for, play_many, play_one},
    playbook::{Look, Playbook, facts_about, names},
    search::Setup,
};
use mtg_cards::CardDb;
use mtg_engine::{
    Game,
    decision::Next,
    rng::Rng,
    state::Config,
    types::{CardType, PlayerId},
    view::Chars,
};
use mtg_sim::{
    Matchup, Seat,
    agent::{Agent, AgentKind, random_answer},
};
use serde_json::json;

const CREATURES: &str =
    "9 Forest\n8 Plains\n4 Llanowar Elves\n4 Runeclaw Bear\n4 Serra Angel\n4 Centaur Courser\n
    4 Savannah Lions\n3 Glorious Anthem";
const SPELLS: &str = "17 Mountain\n8 Lightning Bolt\n8 Gray Ogre\n7 Hill Giant";

fn deck(text: &str) -> Named {
    decks::read(CardDb::fixtures(), "a test", text).unwrap()
}

/// A network with all parts whose numbers are chance, as `python/mtg_bot/net.py` would write it.
fn net(seed: u64) -> Net {
    let mut rng = Rng::new(seed, 0);
    let shapes = [
        ("word.weight", vec![5, 8]),
        ("up.weight", vec![5, 8]),
        ("upper.weight", vec![5, 8]),
        ("place.weight", vec![8, 8]),
        ("number.weight", vec![6, 8]),
        ("number.bias", vec![8]),
        ("mix.weight", vec![8, 8]),
        ("mix.bias", vec![8]),
        ("plain.weight", vec![24, 8]),
        ("plain.bias", vec![8]),
        ("bonds.weight", vec![2 * BONDS * 8, 8]),
        ("players.weight", vec![2, 8]),
        ("even.weight", vec![GROUPS * 16]),
        ("even.bias", vec![GROUPS * 16]),
        ("side1.weight", vec![8, 12]),
        ("side2.weight", vec![8, 12]),
        ("deeper.weight", vec![12, 12]),
        ("deeper.bias", vec![12]),
        ("which.weight", vec![8, 12]),
        ("ask.weight", vec![12, 8]),
        ("ask.bias", vec![8]),
        ("keys.weight", vec![8, 8]),
        ("keys.bias", vec![8]),
        ("values.weight", vec![8, 8]),
        ("values.bias", vec![8]),
        ("told.weight", vec![8, 12]),
        ("told.bias", vec![12]),
        ("identity.weight", vec![2, 8]),
        ("object1.weight", vec![8 + OBJECT, 12]),
        ("object1.bias", vec![12]),
        ("object2.weight", vec![12, 8]),
        ("object2.bias", vec![8]),
        ("state1.weight", vec![MEMORY_GLOBALS + GROUPS * 16, 16]),
        ("state1.bias", vec![16]),
        ("state2.weight", vec![16, 16]),
        ("state2.bias", vec![16]),
        ("value1.weight", vec![16, 8]),
        ("value1.bias", vec![8]),
        ("value2.weight", vec![8, 1]),
        ("value2.bias", vec![1]),
        ("query.weight", vec![16, 12]),
        ("query.bias", vec![12]),
        ("option.weight", vec![OPTION + 16, 12]),
        ("taken.weight", vec![8, 12]),
        ("score.weight", vec![12, 1]),
        ("score.bias", vec![1]),
    ];
    let words = ["amount", "Damage", "Keyword", "Flying"];
    let head =
        json!({ "tensors": shapes[..], "cards": ["Serra Angel"], "words": words, "about": {} });
    let mut bytes = format!("{head}\n").into_bytes();
    for (_, shape) in &shapes {
        for _ in 0..shape.iter().product::<usize>() {
            let x = rng.below(2001) as f32 / 1000.0 - 1.0;
            bytes.extend((x / (shape[0] as f32).sqrt()).to_le_bytes());
        }
    }
    Net::read(&bytes).unwrap()
}

/// All that reaches the network for the first pick.
fn seen(see: &mut Encoder, g: &Game, viewer: PlayerId) -> Input {
    let (mut input, places) = see.state(g, viewer);
    if let Next::Pick(options) = g.decision().unwrap().next(&[]) {
        see.options(g, &mut input, &places, &options, &[], viewer);
    }
    // The order of objects means nothing, but which of them an option is about does.
    let mut order: Vec<_> = (0..input.objects.len()).collect();
    order.sort_by_key(|i| {
        let o = &input.objects[*i];
        (o.group, o.card, o.about, o.count)
    });
    let to = |at: u32| order.iter().position(|i| *i == at as usize).unwrap() as u32;
    // Which of several that are the same makes no difference either.
    let first = |at: u32| {
        let o = &input.objects[order[at as usize]];
        order.iter().position(|i| input.objects[*i] == *o).unwrap() as u32
    };
    let options = input.options.iter().map(|o| {
        let mut o = o.clone();
        o.objects = o.objects.map(|at| at.map(|at| first(to(at))));
        o
    });
    Input {
        options: options.collect(),
        objects: order.iter().map(|i| input.objects[*i].clone()).collect(),
        globals: input.globals.clone(),
        taken: vec![],
        links: {
            let there = |at: u32| if (at as usize) < order.len() { first(to(at)) } else { at };
            let each =
                input.links.iter().map(|l| Link { from: there(l.from), to: there(l.to), ..*l });
            let mut all: Vec<_> = each.collect();
            all.sort();
            all
        },
        lasting: input.lasting,
    }
}

/// Exchanges everything that the player doesn't know, and looks again.
#[test]
fn hidden_cards_make_no_difference() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let book = Book::new(CardDb::fixtures().clone(), &["Lightning Bolt".into()], &[]);
    let mut looked = 0;
    for seed in 0..12 {
        let config = Config { seed, record_public: true, ..Config::default() };
        let both = decks.iter().map(|d| d.deck.clone()).collect();
        let mut g = Game::with_reference(config, both, CardDb::reference()).unwrap();
        let mut rng = Rng::new(seed, 1);
        let mut sees = [0, 1].map(|i: usize| Encoder::new(&book, &decks[i].deck).remembering(true));
        while g.run().is_some() && g.turn().number < 14 {
            let viewer = g.decision().unwrap().decider;
            let see = &mut sees[viewer.index()];
            let now = seen(see, &g, viewer);
            for other in 0..2 {
                let mut sampled = g.sample(viewer, other);
                sampled.run();
                assert_eq!(
                    seen(see, &sampled, viewer),
                    now,
                    "seed {seed}, turn {}",
                    g.turn().number
                );
                looked += 1;
            }
            let answer = random_answer(g.decision().unwrap(), &mut rng);
            g.submit(answer).unwrap();
        }
    }
    assert!(looked > 2000, "only {looked}");
}

/// The test above would mean nothing if it couldn't fail: one's own hand has to make a difference.
#[test]
fn known_cards_make_a_difference() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let book = Book::new(CardDb::fixtures().clone(), &[], &[]);
    let hand = |seed| {
        let config = Config { seed, ..Config::default() };
        let both = decks.iter().map(|d| d.deck.clone()).collect();
        let mut g = Game::with_reference(config, both, CardDb::reference()).unwrap();
        while g.run().unwrap().decider != PlayerId(0) {
            g.submit(random_answer(g.decision().unwrap(), &mut Rng::new(1, 1))).unwrap();
        }
        seen(&mut Encoder::new(&book, &decks[0].deck), &g, PlayerId(0))
    };
    assert!((1..20).any(|s| hand(s).objects != hand(0).objects));
}

#[test]
fn a_deck_and_a_net_that_are_wrong_are_refused() {
    let wrong = |text| decks::read(CardDb::fixtures(), "x", text).unwrap_err();
    assert!(wrong("Forest").contains("isn't a number and a card"));
    assert!(wrong("4 No Such Card").contains("No Such Card"));
    assert!(Net::read(b"{}").is_err());
    assert!(
        Net::read(b"{\"tensors\": [[\"card.weight\", [280, 8]]], \"cards\": []}\n1234").is_err()
    );
}

/// Whatever the threads do, a seed always gives the same games. With the pilots exchanged, all of it is.
#[test]
fn games_can_be_repeated_and_seats_are_fair() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let net = net(1);
    let reference = CardDb::reference();
    let games = || {
        let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
        let p = Pilot::Net { net: &net, book: &book, best: false, record: true };
        let terms = Terms { turns: 12, ..Terms::default() };
        let all = play_many(&decks, &[(0, 1), (1, 1)], [p, p], &reference, terms, 5, false);
        let all = all.unwrap();
        let steps = |s: usize| all.iter().map(move |g| g.1.steps[s].len()).collect::<Vec<_>>();
        let results: Vec<_> = all.iter().map(|g| (g.0, g.1.result, g.1.turns)).collect();
        assert!(!pack(&all, &book).is_empty());
        (results, steps(0), steps(1))
    };
    let (results, first, second) = games();
    assert_eq!(games(), (results.clone(), first.clone(), second.clone()));
    // The same network on both sides: the second game of a pair is the first one, seen by the other pilot.
    for i in [0, 2] {
        assert_eq!((first[i], second[i]), (second[i + 1], first[i + 1]));
        assert_eq!(results[i].1[0], results[i + 1].1[1]);
        assert_eq!(results[i].0, (results[i + 1].0.1, results[i + 1].0.0));
    }
}

/// What was worked out before is used again, and that must not change anything.
#[test]
fn remembering_changes_nothing() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let net = net(2);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let p = Pilot::Net { net: &net, book: &book, best: false, record: true };
    let terms = Terms { turns: 10, ..Terms::default() };
    let both = [&decks[0], &decks[1]];
    let game = play_one(both, [p, p], &CardDb::reference(), terms, 3, 0).unwrap();
    assert!(game.steps[0].len() > 10);
    for s in game.steps.iter().flatten() {
        let fresh = Mind::new(&net, &book).judge(&s.input);
        assert_eq!((fresh.chances[s.chosen as usize], fresh.value), (s.chance, s.value));
        assert!((fresh.chances.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
}

/// A copy of another pilot would learn something else than what that one does.
#[test]
fn answers_can_be_taken_apart() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let (mut found, mut all) = (0, 0);
    for seed in 0..12 {
        let config = Config { seed, ..Config::default() };
        let both = decks.iter().map(|d| d.deck.clone()).collect();
        let mut g = Game::with_reference(config, both, CardDb::reference()).unwrap();
        let mut rng = Rng::new(seed, 1);
        while g.run().is_some() && g.turn().number < 14 {
            let d = g.decision().unwrap();
            let answer = random_answer(d, &mut rng);
            all += 1;
            if let Some(picks) = picks_for(d, &answer) {
                let mut left = picks.iter();
                let (again, next) = d.walk(|options| {
                    let p = left.next().unwrap();
                    options.iter().position(|o| o == p)
                });
                assert!(matches!(next, Next::Done(_)) && again == picks);
                found += 1;
            }
            g.submit(answer).unwrap();
        }
    }
    assert!(found * 100 >= all * 99, "{found} of {all}");
}

/// An army of thousands keeps the engine busy for hours, and with it the whole training.
#[test]
fn a_huge_game_is_stopped() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let net = net(3);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let p = Pilot::Net { net: &net, book: &book, best: false, record: true };
    let terms = Terms { permanents: 6, ..Terms::default() };
    let both = [&decks[0], &decks[1]];
    let game = play_one(both, [p, p], &CardDb::reference(), terms, 3, 0).unwrap();
    assert!(game.huge && game.steps.iter().all(Vec::is_empty) && game.result == [0.5; 2]);
}

/// Amounts stay with what they are amounts of, and each ability is known by its number.
#[test]
fn a_definition_keeps_its_structure() {
    let words = ["amount", "Damage", "power", "N", "number"].map(String::from);
    let book = Book::new(CardDb::fixtures().clone(), &[], &words);
    let nodes = |name: &str| {
        let card = CardDb::fixtures().get(name).unwrap();
        book.row(book.find(name, &Chars::printed(card))).nodes
    };
    let three = nodes("Lightning Bolt").iter().filter(|n| n.kind[5] == 30).count();
    assert_eq!(three, 1, "the 3 of the damage");
    let bolt = nodes("Lightning Bolt");
    let three = bolt.iter().find(|n| n.kind[5] == 30).unwrap();
    assert_eq!((three.kind[..3].to_vec(), three.ability), (vec![5, 4, 1], 0));
}

/// A library that uses something the player can't see would win in tests and be worth nothing.
#[test]
fn hidden_cards_make_no_difference_to_the_library() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let mut looked = 0;
    for seed in 0..12 {
        let config = Config { seed, ..Config::default() };
        let both = decks.iter().map(|d| d.deck.clone()).collect();
        let mut g = Game::with_reference(config, both, CardDb::reference()).unwrap();
        let mut rng = Rng::new(seed, 1);
        while g.run().is_some() && g.turn().number < 14 {
            let d = g.decision().unwrap().clone();
            let tries: Vec<_> = (0..4).map(|_| random_answer(&d, &mut rng)).collect();
            let [one, two] = [0, 1].map(|other| {
                let mut sampled = g.sample(d.decider, other);
                sampled.run();
                facts_about(&sampled, &d, &tries)
            });
            assert_eq!(one, two, "seed {seed}, turn {}", g.turn().number);
            assert_eq!(one[0].len(), names().len());
            looked += 1;
            g.submit(tries[0].clone()).unwrap();
        }
    }
    assert!(looked > 1000, "only {looked}");
}

/// What is gained by rules is measured from here: without any, it has to be the heuristic player itself.
#[test]
fn an_empty_library_plays_like_the_heuristic_player() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let reference = CardDb::reference();
    let results = |first: Pilot| {
        let pilots = [first, Pilot::Built(AgentKind::Heuristic)];
        let terms = Terms::default();
        let all = play_many(&decks, &[(0, 1), (1, 0)], pilots, &reference, terms, 5, false);
        all.unwrap().iter().map(|g| (g.1.result, g.1.turns)).collect::<Vec<_>>()
    };
    let usual = results(Pilot::Built(AgentKind::Heuristic));
    let with = |text: &str| {
        let rules = Playbook::read(text).unwrap();
        results(Pilot::Rules { rules: &rules, look: None })
    };
    assert_eq!(with("{}"), usual);
    // And rules do something: here, whatever isn't usual.
    assert_ne!(with(r#"{"rules": [{"when": [["turn", ">=", 1]], "add": 1}]}"#), usual);
}

#[test]
fn a_library_that_is_wrong_is_refused() {
    let wrong = |text| Playbook::read(text).err().expect("it is wrong");
    assert!(wrong(r#"{"rules": [{"when": [["no_such", "=", 1]], "add": 1}]}"#).contains("no_such"));
    assert!(wrong(r#"{"rules": [{"when": [["turn", "<", 1]], "add": 1}]}"#).contains(">="));
    // This one would go round in circles.
    assert!(
        wrong(r#"{"trees": [{"nodes": [["turn", 1, 0, -1]], "leaves": [1]}]}"#).contains("broken")
    );
}

/// Looking into decisions is about what would have been: the game itself goes on as without it.
#[test]
fn decisions_can_be_looked_into() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let rules = Playbook::read("{}").unwrap();
    let look = Look { every: 3, playouts: 2, real: 1, overruled: false };
    let p = Pilot::Rules { rules: &rules, look: Some(look) };
    let pilots = [p, Pilot::Built(AgentKind::Heuristic)];
    let game =
        play_one([&decks[0], &decks[1]], pilots, &CardDb::reference(), Terms::default(), 5, 0);
    let cases = game.unwrap().cases;
    assert!(!cases.is_empty());
    for c in cases {
        assert_eq!(c.facts.len(), c.better.len());
        assert!(c.better.iter().flatten().all(|b| (-1.0..=1.0).contains(b)));
    }
}

/// Numbers without names can be wrong for months. These are looked at by name.
#[test]
fn what_is_worked_out_is_right() {
    let decks = [deck(CREATURES), deck(SPELLS)];
    let book = Book::new(CardDb::fixtures().clone(), &[], &[]);
    let config = Config { seed: 3, ..Config::default() };
    let both = decks.iter().map(|d| d.deck.clone()).collect();
    let mut g = Game::with_reference(config, both, CardDb::reference()).unwrap();
    let mut rng = Rng::new(3, 1);
    let mut looked = 0;
    while g.run().is_some() && g.turn().number < 12 {
        let viewer = g.decision().unwrap().decider;
        let mut see = Encoder::new(&book, &decks[viewer.index()].deck);
        let all: std::collections::HashMap<_, _> = see.thoughts(&g, viewer).into_iter().collect();
        // By hand: how many lands are left in the library, which the engine knows.
        let library = &g.player(viewer).library;
        let lands = library.iter().filter(|o| g.chars(**o).is(CardType::Land)).count();
        let wanted = lands as f32 / library.len() as f32;
        assert!((all["draws a land"] - wanted).abs() < 1e-5, "{} {wanted}", all["draws a land"]);
        assert!(all.values().all(|x| x.is_finite() && (-8.0..=40.0).contains(x)), "{all:?}");
        for (name, x) in &all {
            if name.starts_with("they can") || name.starts_with("draws") {
                assert!((0.0..=1.0).contains(x), "{name}: {x}");
            }
        }
        // Without mana, nobody answers.
        let them = PlayerId(1 - viewer.0);
        let open = g
            .controlled_by(them)
            .filter(|o| g.chars(*o).is(CardType::Land) && !g.object(*o).unwrap().tapped);
        if open.count() == 0 && g.player(them).mana.is_empty() {
            assert!(all["they can use a counterspell now"] == 0.0);
        }
        looked += 1;
        let answer = random_answer(g.decision().unwrap(), &mut rng);
        g.submit(answer).unwrap();
    }
    assert!(looked > 50, "only {looked}");
}

/// Bot 4, a network with a search: the same seed gives the same games, and it doesn't see what it can't know.
#[test]
fn a_network_can_search() {
    let net = net(3);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let how = Setup { playouts: 8, ..Setup::read("attacks,blocks,1+0").unwrap() };
    let both = Pilot::Both { how, net: &net, book: &book, record: false };
    let decks = [deck(CREATURES), deck(SPELLS)];
    let (pairs, terms) = ([(0, 1), (1, 0)], Terms { turns: 12, ..Terms::default() });
    let play = || {
        let all =
            play_many(&decks, &pairs, [both; 2], &CardDb::reference(), terms, 5, false).unwrap();
        assert!(all.iter().all(|p| !p.1.broken));
        all.iter().map(|p| (p.1.result, p.1.turns)).collect::<Vec<_>>()
    };
    assert_eq!(play(), play());
    // Whoever writes down what it chose plays the same.
    let taught = Pilot::Both { how, net: &net, book: &book, record: true };
    let reference = CardDb::reference();
    let all = play_many(&decks, &pairs, [taught; 2], &reference, terms, 5, false).unwrap();
    assert_eq!(all.iter().map(|p| (p.1.result, p.1.turns)).collect::<Vec<_>>(), play());
    assert!(all.iter().all(|p| p.1.steps.iter().all(|s| !s.is_empty())));
    let found = leaks(&decks, &pairs, [both; 2], &CardDb::reference(), terms, 6).unwrap();
    assert!(found["decisions"].as_u64().unwrap() > 50, "{found}");
    assert_eq!(found["leaks"], 0);
}

/// In the playtester, its memory is put away after each decision.
#[test]
fn a_network_with_a_search_decides_the_same_as_a_guest() {
    let how = Setup::read("8,attacks,blocks,casts,1+0").unwrap();
    let net = net(3);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let d = deck(CREATURES);
    let m = Matchup::new(vec![d.deck.clone(); 2], vec![AgentKind::Random; 2], CardDb::reference());
    let (mut game, _) = m.game(5, 0).unwrap();
    let mut whole = [1, 2].map(|seed| Both::new(how, &net, &book, [&d, &d], seed));
    let mut parts = [1, 2].map(|seed| Some(Memory::new(&book, [&d.deck; 2], seed)));
    let mut decided = 0;
    while decided < 150 && game.run().is_some() {
        let seat = Seat::deciding(&game).unwrap();
        let i = seat.player().index();
        let mut it = Both::resume(how, &net, &book, parts[i].take().unwrap());
        let answer = it.decide(&seat);
        parts[i] = Some(it.memory());
        assert_eq!(answer, whole[i].decide(&seat));
        game.submit(answer).unwrap();
        decided += 1;
    }
    assert!(decided > 50);
}

/// Attacks are compared in positions from the network's own games, and doing the same gains nothing.
#[test]
fn a_networks_nerve_is_tested() {
    let net = net(3);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let decks = [deck(CREATURES), deck(SPELLS)];
    let all = nerve::look(&net, &book, &decks, &CardDb::reference(), 4, 2, 1);
    assert!(!all.is_empty());
    for c in all {
        assert!((0.0..=1.0).contains(&c.wins) && c.sent[0] <= c.sent[2]);
        assert!(c.sent[0] > 0 || c.more[0] == 0.0, "staying home is what it does");
    }
}

/// Several answers to one decision are written down with what each is worth, in the same way each time.
#[test]
fn answers_are_compared() {
    let net = net(3);
    let book = Book::new(CardDb::fixtures().clone(), &net.cards, &net.words);
    let decks = [deck(CREATURES), deck(SPELLS)];
    let how = Closely { every: 3, worlds: 2, turns: 1 };
    let look = || compare(&net, &book, &decks, &CardDb::reference(), 4, how, 1);
    let all = look();
    let last = all.last().expect("something was compared").0.0;
    for n in 0..=last {
        let here: Vec<_> = all.iter().filter(|a| a.0.0 == n).map(|a| &a.1).collect();
        assert!(here.len() > 1, "one answer alone says nothing");
        for p in &here {
            assert!(!p.steps[0].is_empty() && (0.0..=1.0).contains(&p.result[0]));
        }
        let picks = |p: &mtg_bot::play::Played| {
            p.steps[0].iter().map(|s| (s.input.options.len(), s.chosen)).collect::<Vec<_>>()
        };
        for (i, p) in here.iter().enumerate() {
            assert!(here[..i].iter().all(|q| picks(q) != picks(p)), "the same answer twice");
        }
    }
    assert_eq!(pack(&all, &book), pack(&look(), &book));
}
