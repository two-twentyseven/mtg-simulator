//! What the engine promises its callers, beyond the rules.

use mtg_cards::scenario::*;

fn field(g: &Game, name: &str) -> serde_json::Value {
    serde_json::to_value(g).unwrap()[name].clone()
}

#[test]
fn summoning_sickness_is_visible() {
    let s = Scenario::new()
        .battlefield(A, "Forest (sick); Memnite; Hill Giant (sick)")
        .hand(A, "Gray Ogre")
        .start(A, Step::PrecombatMain);
    let o = s.game.observe(A);
    let sick = |v: &[mtg_engine::observe::ObjectView]| -> Vec<_> {
        v.iter().filter(|x| x.summoning_sick).map(|x| x.chars.name.to_string()).collect()
    };
    assert_eq!(sick(&o.battlefield), ["Hill Giant"]);
    assert!(sick(&o.players[0].hand).is_empty());
}

/// Taking back a spell must not reveal the truth to a search in a sampled game,
/// nor give decisions back.
// [CR 734.1]
#[test]
fn reversal_in_a_sampled_game() {
    let mut s = Scenario::new()
        .hand(A, "Gray Ogre")
        .library(A, "Memnite; Hill Giant; Coral Eel; Watchwolf; Craw Wurm; Forest; Swamp")
        .library(B, "Memnite; Hill Giant; Coral Eel; Watchwolf; Craw Wurm; Forest; Swamp")
        .battlefield(A, "3 Mountain")
        .start(A, Step::PrecombatMain);
    s.begin_cast(A, "Gray Ogre");
    let mut g = s.game.sample(B, 5);
    assert_ne!(field(&g, "cards"), field(&s.game, "cards"));
    let kept = ["cards", "rng", "shufflers"];
    let sampled = kept.map(|f| field(&g, f));
    let truth = kept.map(|f| field(&s.game, f));
    assert!(sampled.iter().zip(&truth).all(|(a, b)| a != b));

    let decisions = |g: &Game| field(g, "decisions").as_u64().unwrap();
    let Some(Decision { kind: Kind::Choose { options, .. }, .. }) = g.run().cloned() else {
        panic!("mana should be asked for")
    };
    let (count, log) = (decisions(&g), g.log().len());
    let pay = options.iter().position(|c| *c == Choice::Pay).unwrap();
    g.submit(Answer::Choose(pay)).unwrap();
    assert_eq!(g.run().unwrap().reason, Reason::Priority, "it was taken back");
    assert_eq!(kept.map(|f| field(&g, f)), sampled);
    assert_eq!(decisions(&g), count + 1, "the one it asks now");
    assert!(g.log().len() > log);
}

/// What has really happened is no part of a sampled game: it would tell what was drawn.
#[test]
fn a_sampled_game_does_not_remember() {
    let mut s = Scenario::with(|c| {
        (c.record_log, c.record_turns, c.record_plays) = (true, true, true);
    })
    .hand(A, "Memnite")
    .library(A, "9 Forest")
    .library(B, "9 Forest")
    .start(A, Step::PrecombatMain);
    s.cast_and_resolve(A, "Memnite").to_turn(B, Step::PrecombatMain);
    assert_eq!((s.game.turn_ends().len(), s.game.plays().len()), (1, 1));
    assert!(!s.game.log().is_empty());
    for p in [A, B] {
        let g = s.game.sample(p, 1);
        assert!(g.log().is_empty() && g.turn_ends().is_empty() && g.plays().is_empty());
        // The seed would tell how the real libraries were shuffled.
        assert_ne!(g.config().seed, s.game.config().seed);
    }
}

/// Players can't tell from a sampled game in which order their cards really are, not even if
/// somebody compares samples.
#[test]
fn samples_do_not_depend_on_what_is_hidden() {
    let start = |a: &str, b: &str| {
        let s = Scenario::new().library(A, a).library(B, b).hand(B, "Opt");
        s.start(A, Step::PrecombatMain).game
    };
    let one = start("Memnite; Forest; Hill Giant", "Swamp; Craw Wurm");
    let two = start("Hill Giant; Memnite; Forest", "Craw Wurm; Swamp");
    let names = |g: &Game| {
        let zones = [(A, Zone::Library), (B, Zone::Library), (B, Zone::Hand)];
        let all = zones.iter().flat_map(|(p, z)| g.zone(*z, *p));
        all.map(|o| g.printed(*o).name.to_string()).collect::<Vec<_>>()
    };
    assert_ne!(names(&one), names(&two));
    let all = (0..20).map(|i| (names(&one.sample(A, i)), names(&two.sample(A, i))));
    let all: Vec<_> = all.collect();
    assert!(all.iter().all(|(a, b)| a == b));
    assert!(all.iter().any(|(a, _)| *a != all[0].0));
}

#[test]
fn equal_hashes_only_for_equal_states() {
    let start = || Scenario::new().battlefield(A, "Forest").start(A, Step::PrecombatMain);
    let (mut a, mut b) = (start(), start());
    assert_eq!(a.game.state_hash(), b.game.state_hash());
    a.activate("Forest");
    assert_ne!(a.game.state_hash(), b.game.state_hash());
    b.activate("Forest");
    assert_eq!(a.game.state_hash(), b.game.state_hash());
}

#[test]
fn the_log_can_be_turned_off() {
    let run = |record_log| {
        let mut s = Scenario::with(|c| c.record_log = record_log)
            .battlefield(A, "Forest")
            .start(A, Step::PrecombatMain);
        assert_eq!(s.game.config().record_log, record_log);
        s.activate("Forest");
        s.game.log().to_vec()
    };
    assert!(run(false).is_empty());
    let log = run(true);
    assert!(!log.is_empty());
    let nothing = |e: &LogEntry| matches!(e, LogEntry::Events(v) if v.is_empty());
    assert!(!log.iter().any(nothing), "empty batches are not worth recording");
}

/// Library order is only what the caller says if they ask for that.
#[test]
fn placed_libraries_are_shuffled_unless_kept() {
    let db = mtg_cards::CardDb::fixtures();
    let names = ["Memnite", "Hill Giant", "Coral Eel", "Watchwolf", "Craw Wurm", "Forest"];
    let top_first = |keep: bool| -> Vec<String> {
        let mut b = GameBuilder::new(Config::default(), 2).start_at(A, Step::PrecombatMain, 1);
        if keep {
            b = b.keep_library_order();
        }
        b = b.deck(A, names.map(|n| db.get(n).unwrap().clone()));
        let mut g = b.build().unwrap();
        g.run();
        let ids = g.zone(Zone::Library, A).iter().rev();
        ids.map(|o| g.chars(*o).name.to_string()).collect()
    };
    assert_eq!(top_first(true), names);
    let mut shuffled = top_first(false);
    assert_ne!(shuffled, names);
    shuffled.sort();
    let mut sorted = names;
    sorted.sort_unstable();
    assert_eq!(shuffled, sorted);
}

/// A single card gives nothing to order, so there is not even an automatic choice.
// [CR 404.3]
#[test]
fn no_order_for_a_single_card() {
    let mut s = Scenario::new()
        .battlefield(A, "Memnite")
        .battlefield(B, "Hill Giant")
        .start(A, Step::BeginCombat);
    s.attack(&["Memnite"]).block(&[("Hill Giant", "Memnite")]).to(Step::EndCombat);
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    let ordering =
        |e: &LogEntry| matches!(e, LogEntry::Decision { reason: Reason::GraveyardOrder, .. });
    assert!(!s.game.log().iter().any(ordering));
}

/// The property tests are only worth something if the checker notices damage.
#[test]
fn broken_states_are_noticed() {
    let s = Scenario::new()
        .battlefield(A, "Forest; Memnite")
        .hand(A, "Hill Giant")
        .start(A, Step::PrecombatMain);
    assert_eq!(s.game.battlefield().len(), 2);
    assert!(s.game.exile().is_empty());
    assert!(s.game.decisions() > 0);
    assert_eq!(s.game.check_invariants(), Ok(()));
    let whole = serde_json::to_value(&s.game).unwrap();
    let broken = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut v = whole.clone();
        change(&mut v);
        serde_json::from_value::<Game>(v).unwrap().check_invariants().is_err()
    };
    assert!(!broken(&|_| {}));
    assert!(broken(&|v| v["battlefield"].as_array_mut().unwrap().truncate(1)), "a lost card");
    assert!(broken(&|v| {
        let twice = v["battlefield"][0].clone();
        v["battlefield"].as_array_mut().unwrap().push(twice);
    }));
    assert!(broken(&|v| {
        let moved = v["battlefield"].as_array_mut().unwrap().pop().unwrap();
        v["exile"].as_array_mut().unwrap().push(moved);
    }));
}

/// Bob knows a card in Alice's hand. When she puts cards back unseen, he can't tell
/// whether it was among them.
// [CR 400.2, 401.2, 402.3]
#[test]
fn a_known_card_put_back_unseen() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Brainstorm; Hill Giant")
            .library(A, "3 Forest; Swamp")
            .battlefield(A, "Island; Memnite")
            .hand(B, "Unsummon")
            .battlefield(B, "Island")
            .start(A, Step::PrecombatMain);
        s.cast_at(B, "Unsummon", "Memnite").resolve();
        let hand = &s.game.observe(B).players[0].hand;
        assert_eq!(hand.iter().map(|o| &*o.chars.name).collect::<Vec<_>>(), ["Memnite"]);
        s.cast(A, "Brainstorm").pass().pass();
        s
    };
    let (mut one, mut two) = (start(), start());
    one.select(&["Memnite", "Forest"]);
    two.select(&["Hill Giant", "Forest"]);
    let seen = |s: &Play| s.game.observe(B);
    assert_eq!(seen(&one), seen(&two));
    // Alice knows what she put there, also when she draws it again.
    assert_eq!(one.game.observe(A).players[0].library.len(), 2);
}

/// What has been in a graveyard is known to everybody afterward; what goes from a library
/// to a hand unseen only to its owner.
// [CR 400.2, 401.2, 402.3]
#[test]
fn who_knows_a_card_in_hand() {
    let card = r#"[(name: "Gate", types: [Artifact], abilities: [
        Activated(cost: [Mana("{0}")], body: (effects: [Mill(who: You, count: N(1))])),
        Activated(cost: [Mana("{0}")], body: (effects: [
            Move(what: All([In(Graveyard), OwnedBy(You)]), to: Hand),
        ])),
        Activated(cost: [Mana("{0}")], body: (effects: [Move(what: Top(count: N(1)), to: Hand)])),
    ])]"#;
    let mut s = Scenario::new()
        .define(card)
        .battlefield(A, "Gate")
        .library(A, "Hill Giant; Gray Ogre")
        .start(A, Step::PrecombatMain);
    let hand = |s: &Play, p| -> Vec<String> {
        let hand = &s.game.observe(p).players[0].hand;
        hand.iter().map(|o| o.chars.name.to_string()).collect()
    };
    s.activate_nth("Gate", 0).resolve();
    s.activate_nth("Gate", 1).resolve();
    assert_eq!((hand(&s, A), hand(&s, B)), (vec!["Hill Giant".into()], vec!["Hill Giant".into()]));
    s.activate_nth("Gate", 2).resolve();
    assert_eq!(hand(&s, A), ["Hill Giant", "Gray Ogre"]);
    assert_eq!(hand(&s, B), ["Hill Giant"]);
}

/// Once the owner has put the top cards back in any order, nobody else knows which is which.
// [CR 401.2, 401.4]
#[test]
fn rearranging_known_cards() {
    let card = r#"[(name: "Gate", types: [Artifact], abilities: [
        Activated(cost: [Mana("{0}")], body: (effects: [Reveal(what: Top(count: N(1)))])),
        Activated(cost: [Mana("{0}")], body: (effects: [Arrange(Top(count: N(2)))])),
    ])]"#;
    let mut s = Scenario::new()
        .define(card)
        .battlefield(A, "Gate")
        .library(A, "Hill Giant; Gray Ogre; Forest")
        .start(A, Step::PrecombatMain);
    let known = |s: &Play, p| s.game.observe(p).players[0].library.len();
    s.activate_nth("Gate", 0).resolve();
    assert_eq!((known(&s, A), known(&s, B)), (1, 1));
    s.activate_nth("Gate", 1).resolve();
    assert_eq!((known(&s, A), known(&s, B)), (2, 0));
}
