use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::keywords::Keyword;

// [CR 104.1, 104.2a, 104.3b, 119.6, 704.5a, 704.3]
#[test]
fn zero_life_loses() {
    let mut s = Scenario::new().battlefield(A, "Hill Giant").life(B, 3).start(A, BeginCombat);
    s.attack(&["Hill Giant"]).block(&[]).pass().pass();
    assert_eq!(s.life(B), 0);
    assert_eq!(s.result(), Some(&GameResult::Win(A)));
    assert_eq!(s.game.player(B).lost, Some(LossReason::Life));
    assert_eq!(s.game.turn().step, CombatDamage, "at once, not at the end of the step");
    assert!(s.game.submit(Answer::Choose(0)).is_err(), "nothing happens after the end");
}

// [CR 104.3b, 704.5a]
#[test]
fn negative_life_loses() {
    let mut s = Scenario::new().battlefield(A, "Hill Giant").life(B, 2).start(A, BeginCombat);
    s.attack(&["Hill Giant"]).block(&[]).pass().pass();
    assert_eq!((s.life(B), s.result()), (-1, Some(&GameResult::Win(A))));
}

// One life left is enough.
// [CR 104.3b, 704.5a]
#[test]
fn one_life_does_not_lose() {
    let mut s = Scenario::new().battlefield(A, "Hill Giant").life(B, 4).start(A, BeginCombat);
    s.attack(&["Hill Giant"]).to(EndCombat);
    assert_eq!((s.life(B), s.result()), (1, None));
}

// Drawing the last card is fine; the next draw is not.
// [CR 104.3c, 121.4, 704.5b]
#[test]
fn drawing_from_an_empty_library_loses() {
    let mut s = Scenario::new().library(A, "Forest").library(B, "9 Forest").start(A, Upkeep);
    s.to(Draw);
    assert!(s.names(A, Zone::Library).is_empty());
    s.to_turn(B, Upkeep);
    s.to_turn(A, Upkeep);
    s.pass().pass();
    assert_eq!(s.result(), Some(&GameResult::Win(B)));
    assert_eq!(s.game.player(A).lost, Some(LossReason::EmptyLibrary));
    assert_eq!(s.game.turn().step, Draw);
}

// Decks smaller than the opening hand: both players try to draw too many, and
// lose together the first time anyone would get priority.
// [CR 104.3c, 104.4a, 704.3, 104.1]
#[test]
fn losing_together_is_a_draw() {
    let mut s = Scenario::new().library(A, "6 Forest").library(B, "6 Forest").new_game();
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (6, 6));
    s.yes_no(A, Reason::Mulligan, false);
    assert_eq!(s.result(), None);
    s.yes_no(B, Reason::Mulligan, false);
    assert_eq!(s.result(), Some(&GameResult::Draw));
}

// Conceding works at any time, also on the opponent's decision and in the middle
// of casting a spell.
// [CR 104.3a, 405.6g, 101.1, 104.2a]
#[test]
fn conceding() {
    let mut s = Scenario::new().hand(A, "Memnite").start(A, PrecombatMain);
    let mut other = s.clone();
    s.game.concede(B);
    assert_eq!(s.result(), Some(&GameResult::Win(A)));
    assert_eq!(s.game.player(B).lost, Some(LossReason::Conceded));
    s.game.concede(A);
    assert_eq!(s.result(), Some(&GameResult::Win(A)), "it is already over");

    other.begin_cast(A, "Memnite");
    other.game.concede(A);
    assert_eq!(other.result(), Some(&GameResult::Win(B)));
}

/// Not a rule: the simulation's own limit must not look like a draw.
#[test]
fn decision_limit_aborts() {
    let mut s = Scenario::with(|c| c.decision_limit = 10)
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .start(A, Upkeep);
    let mut answered = 0;
    while s.result().is_none() {
        s.pass_or_decline();
        answered += 1;
    }
    assert_eq!(answered, 10);
    assert!(matches!(s.result(), Some(GameResult::Aborted(_))));
}

/// Choices with a single legal answer can be made automatically, and are logged.
#[test]
fn forced_choices_can_be_automatic() {
    let decisions = |auto| {
        let mut s = Scenario::with(|c| c.auto_forced = auto)
            .battlefield(A, "Forest")
            .library(A, "9 Forest")
            .start(A, Upkeep);
        // Only A, who has an untapped land, ever has a real choice.
        let mut asked = 0;
        while s.game.turn().number == 5 {
            asked += 1;
            s.pass_or_decline();
        }
        let auto = |e: &&LogEntry| matches!(e, LogEntry::Decision { auto: true, .. });
        let all = |e: &&LogEntry| matches!(e, LogEntry::Decision { .. });
        let log = s.game.log();
        (asked, log.iter().filter(auto).count(), log.iter().filter(all).count())
    };
    let (asked, auto, all) = decisions(false);
    assert_eq!((auto, asked), (0, all));
    let (asked_less, auto, all_again) = decisions(true);
    assert!(asked_less < asked && auto > 0);
    // Exactly the same choices are made either way, up to B's first real one.
    assert!(all_again >= all);
}

/// Two Oblivion Rings, the second of which has exiled the first, and a third in
/// hand. `more` is on Bob's side.
fn rings(more: &str) -> Play {
    let ground = r#"[(name: "Cleansing Ground", types: [Land], abilities: [
      Activated(cost: [Sacrifice(what: [This])], body: (
        targets: [(what: [OneOf([Type(Artifact), Type(Enchantment)])])], effects: [Destroy(Target(0))]))])]"#;
    let mut s = Scenario::with(|c| c.auto_forced = true)
        .define(ground)
        .hand(A, "3 Oblivion Ring")
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .battlefield(A, "9 Plains")
        .battlefield(B, more)
        .start(A, PrecombatMain);
    for _ in 0..2 {
        s.cast(A, "Oblivion Ring");
        while !s.game.stack().is_empty() {
            s.resolve();
            if s.decision().reason == Reason::Targets {
                let last = s.candidates().pop().unwrap();
                s.target(&[&last]);
            }
        }
    }
    s
}

// Each ring exiles another, which brings back the one that will exile it. Nobody
// has any other choice, so the game is a draw. [CR 104.4b, 733.4, 733.5]
#[test]
fn a_loop_of_mandatory_actions_is_a_draw() {
    let mut s = rings("");
    assert_eq!(s.names(A, Zone::Exile), ["Oblivion Ring"]);
    s.cast(A, "Oblivion Ring");
    assert_eq!(s.result(), Some(&GameResult::Draw));
    assert!(s.game.players().iter().all(|p| p.lost.is_none()));
}

// With something else to exile, Alice has a choice each time, so it isn't a draw
// even if she always goes on. [CR 104.4b, 733.4]
#[test]
fn a_loop_with_a_choice_goes_on() {
    let mut s = rings("Hill Giant");
    s.cast(A, "Oblivion Ring");
    for _ in 0..500 {
        while s.decision().reason != Reason::Targets {
            s.pass();
        }
        s.target(&["Oblivion Ring"]);
    }
    assert_eq!(s.result(), None);
}

// Being able to do something doesn't end the loop, only doing it. [CR 104.4b, 733.5]
#[test]
fn a_loop_goes_on_if_everyone_passes() {
    let mut s = rings("Forest; Forest");
    s.cast(A, "Oblivion Ring");
    let mut passes = 0;
    while s.result().is_none() {
        s.pass();
        passes += 1;
    }
    assert_eq!(s.result(), Some(&GameResult::Draw));
    assert!(passes < 200, "{passes}");
}

// Bob could end it by sacrificing a land (which no ring can exile), and nobody makes them.
// [CR 733.5, 733.5#1]
#[test]
fn nobody_has_to_end_a_loop() {
    let mut s = rings("Cleansing Ground");
    s.cast(A, "Oblivion Ring");
    let (mut passes, mut could) = (0, false);
    while s.result().is_none() {
        could |= s.decision().player == B && s.can_activate("Cleansing Ground");
        s.pass();
        passes += 1;
    }
    assert!(could);
    assert_eq!((s.result(), passes < 200), (Some(&GameResult::Draw), true));
    assert!(s.names(B, Zone::Battlefield).contains(&"Cleansing Ground".to_string()));
}

// Alice's creature gains flying, Bob makes it lose that, and nothing has changed. Sooner or later
// Alice has to do something else, and then the creature doesn't have flying.
// [CR 733.3, 733.3#1]
#[test]
fn undoing_what_the_other_does() {
    let s = Scenario::new().define(
        r#"[
  (name: "Bird", types: [Creature], power: 1, toughness: 1, abilities: [
    Activated(cost: [], body: (effects: [
      Lasting(what: This, does: [Gain([Keyword(Flying)])], until: Forever)]))]),
  (name: "Net", types: [Artifact], abilities: [
    Activated(cost: [], body: (targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Lose([Flying])], until: Forever)]))]),
]"#,
    );
    let s = s.battlefield(A, "Bird").battlefield(B, "Net").library(A, "9 Forest");
    let mut s = s.library(B, "9 Forest").start(A, PrecombatMain);
    let flies = |s: &Play| s.game.chars(s.permanent("Bird")).has(Keyword::Flying);
    let mut rounds = 0;
    while s.can_activate("Bird") {
        s.activate("Bird").resolve();
        assert!(flies(&s));
        s.pass().activate("Net").target(&["Bird"]).resolve();
        rounds += 1;
        assert!(rounds < 100);
        assert!(!flies(&s));
    }
    s.priority(A);
    assert_eq!(s.options(), [Choice::Pass]);
    s.pass();
    // It was only in that state.
    s.to_turn(B, PrecombatMain).pass().priority(A);
    assert!(s.can_activate("Bird"));
}
// One player alone may go on as long as they like. [CR 733.3]
#[test]
fn doing_the_same_again_alone() {
    let s = Scenario::new().define(
        r#"[(name: "Idler", types: [Artifact], abilities: [Activated(cost: [], body: (effects: []))])]"#,
    );
    let mut s = s.battlefield(A, "Idler").start(A, PrecombatMain);
    for _ in 0..200 {
        s.activate("Idler").resolve();
    }
}

// "Unless" in a loop: nobody has to pay to end it, and if nobody does, it is a draw. [CR 733.6]
#[test]
fn a_loop_that_a_payment_would_end() {
    let start = || {
        let s = Scenario::new().define(
            r#"[
  (name: "Ebb", types: [Artifact], abilities: [
    Triggered(when: GainsLife(who: You), body: (effects: [
      MayPay(who: You, cost: [Mana("{1}")], or_else: [LoseLife(who: You, amount: N(1))])]))]),
  (name: "Flow", types: [Artifact], abilities: [
    Triggered(when: LosesLife(who: You), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Start", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
]"#,
        );
        let s = s.battlefield(A, "Ebb; Flow; Forest").hand(A, "Start");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Start");
        s
    };
    let mut s = start();
    let mut refused = 0;
    while s.result().is_none() {
        if s.decision().reason == Reason::MayPay {
            s.answer(Answer::YesNo(false));
            refused += 1;
            assert!(refused < 100);
        } else {
            s.pass();
        }
    }
    assert_eq!(s.result(), Some(&GameResult::Draw));
    // They may do it, though, and then it is over. Without the mana nobody is even asked.
    let s = Scenario::new().define(
        r#"[(name: "Tide", types: [Artifact], abilities: [
    Triggered(when: GainsLife(who: You), body: (effects: [LoseLife(who: You, amount: N(1))])),
    Triggered(when: LosesLife(who: You), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Start", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])])]"#,
    );
    let mut s = s.battlefield(A, "Tide").hand(A, "Start").start(A, PrecombatMain);
    s.cast(A, "Start");
    for _ in 0..1000 {
        if s.result().is_none() {
            s.pass();
        }
    }
    assert_eq!(s.result(), Some(&GameResult::Draw));
    let mut s = start();
    while s.decision().reason != Reason::MayPay {
        s.pass();
    }
    s.answer(Answer::YesNo(true)).pay().priority(A);
    assert!(s.stack().is_empty() && s.result().is_none());
}
