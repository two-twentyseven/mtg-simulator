//! Grand Melee: several players take their turns at the same time. CR 807.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Game,
    decision::Reason,
    state::{Config, First},
};

const CARDS: &str = r#"[
  (name: "Again", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [ExtraTurn()])]),
  (name: "Later", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [ExtraTurn()])]),
  (name: "Rise", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Hit", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseLife(who: Target(0), amount: N(1))])]),
  (name: "No", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))])]),
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player], min: N(0), max: N(3))], effects: [LoseGame(Target(0))])]),
  (name: "Bell", types: [Artifact], abilities: [
    Triggered(when: Casts(who: Players), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Grow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature), ControlledBy(You)]),
      does: [Boost(power: N(2), toughness: N(2))], until: EndOfTurn)])]),
  (name: "Daily", types: [Artifact], abilities: [
    Activated(cost: [], per_turn: 1, body: (effects: [GainLife(who: You, amount: N(1))]))]),
]"#;
const E: PlayerId = PlayerId(4);
const F: PlayerId = PlayerId(5);
const G: PlayerId = PlayerId(6);
const H: PlayerId = PlayerId(7);

fn scene(players: usize) -> Scenario {
    let mut s = Scenario::of_with(players, |c| {
        let rules = Config::grand_melee();
        (c.turn_markers, c.ranges, c.attacks) = (true, rules.ranges, rules.attacks);
    });
    s = s.define(CARDS);
    for i in 0..players {
        s = s.library(PlayerId(i as u8), "20 Island");
    }
    s
}
/// Who has the turn markers, in the order of their numbers, and whether their turns have begun.
fn markers(s: &Play) -> Vec<(u8, PlayerId, bool)> {
    let o = s.game.observe(A);
    let waits = |n: u8| o.other_turns.iter().any(|t| t.marker == n && t.waits);
    s.game.markers().iter().map(|m| (m.number, m.holder, !waits(m.number))).collect()
}
/// The one whose turn the game goes on with, and the step.
fn now(s: &Play) -> (PlayerId, Step) {
    (s.game.turn().active, s.game.turn().step)
}
/// Pass, or decline, until this is so.
fn until(s: &mut Play, f: impl Fn(&Play) -> bool) {
    for _ in 0..2000 {
        if f(s) {
            return;
        }
        assert!(s.result().is_none(), "the game ended");
        s.pass_or_decline();
    }
    panic!("it never came to that: {:?} {:?}", now(s), markers(s));
}
fn leave(s: &mut Play, p: PlayerId) {
    s.game.concede(p);
    s.game.run();
}
/// Who has the next turns.
fn turns(s: &mut Play, n: usize) -> Vec<PlayerId> {
    let mut out = vec![];
    let mut last = s.game.turn().number;
    while out.len() < n {
        until(s, |s| s.game.turn().number > last);
        last = s.game.turn().number;
        out.push(s.game.turn().active);
    }
    out
}

// [CR 807.1, 807.2, 807.2a, 807.2b, 807.4, 807.4a, 807.4a#1, 807.4b]
#[test]
fn handing_out_markers() {
    let forest = CardDb::fixtures().deck(&[(60, "Forest")]).unwrap();
    for (players, first, holders) in [
        (7, 2, vec![2]),
        (8, 2, vec![2, 6]),
        (11, 9, vec![9, 2]),
        (12, 0, vec![0, 4, 8]),
        (3, 1, vec![1]),
        (15, 0, vec![0, 4, 8]),
        (16, 0, vec![0, 4, 8, 12]),
    ] {
        let first = First::Player(PlayerId(first));
        let config = Config { first, auto_forced: false, ..Config::grand_melee() };
        let decks: Vec<Deck> = vec![forest.clone().into(); players];
        let mut game = Game::new(config, decks).unwrap();
        while game.run().unwrap().reason != Reason::Priority {
            game.submit(Answer::YesNo(false)).unwrap();
        }
        let of: Vec<_> = game.markers().iter().map(|m| (m.number, m.holder.0)).collect();
        assert_eq!(of, (1..).zip(holders).collect::<Vec<_>>());
        // They have all begun.
        assert!(game.observe(A).other_turns.iter().all(|t| !t.waits && t.step == Upkeep));
        assert_eq!(game.turn().step, Upkeep);
        // Everybody else is out of reach.
        assert_eq!(game.observe(A).players[1].reach, [A, B, C]);
    }
}

// [CR 807.2c]
#[test]
fn no_teams_in_a_grand_melee() {
    let forest = CardDb::fixtures().deck(&[(60, "Forest")]).unwrap();
    let decks: Vec<Deck> = vec![forest.into(); 8];
    let teams = vec![0, 0, 1, 1, 2, 2, 3, 3];
    let build = |config| Game::new(config, decks.clone()).is_ok();
    assert!(build(Config::grand_melee()));
    assert!(!build(Config { teams, ..Config::grand_melee() }));
    assert!(!build(Config { deploy_creatures: true, ..Config::grand_melee() }));
}

// Both go on in turn, and only those near a marker get priority for its stack.
// [CR 807.4, 807.5, 807.5a]
#[test]
fn turns_at_the_same_time() {
    let mut s = scene(8).start(A, PrecombatMain);
    let mut seen = vec![];
    while seen.len() < 12 {
        if s.decision().reason != Reason::Priority {
            s.pass_or_decline();
            continue;
        }
        seen.push((s.game.turn().active, s.game.turn().step, s.decision().player));
        s.pass();
    }
    let round = |p, step, who: [PlayerId; 3]| who.map(|q| (p, step, q));
    let all = [
        round(A, PrecombatMain, [A, B, H]),
        round(E, Upkeep, [E, F, D]),
        round(A, BeginCombat, [A, B, H]),
        round(E, Draw, [E, F, D]),
    ];
    assert_eq!(seen, all.concat());
}

// Whoever is within range of the controller of a spell gets priority for its stack too.
// [CR 807.5a]
#[test]
fn priority_because_of_a_spell() {
    let mut s = scene(8).hand(B, "Rise").start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == B);
    s.cast(B, "Rise");
    let mut asked = vec![];
    while !s.stack().is_empty() {
        asked.push(s.decision().player);
        s.pass();
    }
    assert_eq!(asked, [B, C, H, A]);
    until(&mut s, |s| now(s).0 == A);
    assert!(![C, D].contains(&s.decision().player));
}

// What is on one stack isn't in the way of the other one, and can only be targeted from the same
// stack. What triggers because of it goes there too. [CR 807.5, 807.5b]
#[test]
fn several_stacks() {
    let s = scene(8).hand(B, "Rise").hand(D, "Rise").hand(C, "No").battlefield(C, "Bell");
    let mut s = s.start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == E && s.decision().player == D);
    s.cast(D, "Rise");
    assert_eq!(s.stack(), ["Rise", "Bell ability"]);
    // The ability resolves, and then the other turn goes on.
    until(&mut s, |s| now(s).0 == A);
    assert!(s.stack().is_empty());
    assert_eq!(s.game.observe(A).other_turns[0].stack.len(), 1);
    until(&mut s, |s| s.decision().player == B);
    s.cast(B, "Rise");
    assert_eq!(s.stack(), ["Rise", "Bell ability"]);
    until(&mut s, |s| now(s).0 == A && s.decision().player == C);
    s.begin_cast(C, "No");
    assert_eq!(s.candidates(), ["Rise"]);
    s.target(&["Rise"]);
    until(&mut s, |s| now(s).0 == A && s.stack().is_empty());
    until(&mut s, |s| now(s).0 == E && s.stack().is_empty());
    assert_eq!([B, D].map(|p| s.life(p)), [20, 21], "only that one was countered");
}

// Whoever gets a marker has to wait until the next one is far enough away.
// [CR 807.4c, 807.4d]
#[test]
fn passing_markers() {
    let mut s = scene(8).start(A, End);
    until(&mut s, |s| markers(s)[0].1 != A);
    assert_eq!(markers(&s), [(1, B, false), (2, E, true)]);
    until(&mut s, |s| markers(s)[0].2);
    assert_eq!(markers(&s), [(1, B, true), (2, F, true)]);
    // With more seats there is no need to wait.
    let mut s = scene(9).start(E, End);
    assert_eq!(turns(&mut s, 1), [PlayerId(8)]);
    until(&mut s, |s| markers(s)[0].1 == F);
    assert_eq!(markers(&s), [(1, F, false), (2, PlayerId(8), true)]);
}

// [CR 807.4i]
#[test]
fn an_extra_turn() {
    // The other marker hasn't been passed yet, so nobody is too close.
    let mut s = scene(8).hand(A, "Again").start(A, PostcombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.cast(A, "Again");
    let n = s.game.turn().number;
    until(&mut s, |s| now(s).0 == A && s.game.turn().number > n);
    assert_eq!(markers(&s), [(1, A, true), (2, E, true)]);
    until(&mut s, |s| markers(s)[0].1 == B);
}

// The marker to their right is too close, so the turn comes just before their next one.
// [CR 807.4i]
#[test]
fn an_extra_turn_that_comes_later() {
    let mut s = scene(8).hand(E, "Later").start(A, End);
    // E's turn ends after B has got the first marker, three seats to the right.
    until(&mut s, |s| now(s) == (E, End) && s.decision().player == E);
    s.cast(E, "Later");
    until(&mut s, |s| markers(s)[1].1 != E);
    assert_eq!(markers(&s)[1].1, F);
    until(&mut s, |s| s.game.markers()[0].holder == E && markers(s)[0].2);
    let first = s.game.markers()[0].number;
    until(&mut s, |s| now(s) == (E, Upkeep));
    let n = s.game.turn().number;
    until(&mut s, |s| now(s) == (E, Upkeep) && s.game.turn().number > n);
    assert_eq!(markers(&s)[0].0, first, "still the same marker");
    until(&mut s, |s| s.game.markers()[0].holder == F);
}

// Too close to the left: it waits until the other marker is passed. [CR 807.4i]
#[test]
fn an_extra_turn_that_waits() {
    let mut s = scene(9).hand(A, "Later").start(A, PostcombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.cast(A, "Later");
    until(&mut s, |s| now(s).0 == A && s.stack().is_empty());
    leave(&mut s, B);
    until(&mut s, |s| !markers(s)[0].2);
    assert_eq!(markers(&s), [(1, A, false), (2, E, true)]);
    until(&mut s, |s| markers(s)[0].2);
    assert_eq!(markers(&s), [(1, A, true), (2, F, true)]);
}

// Whoever has no marker then takes it just before their next turn. [CR 807.4j]
#[test]
fn an_extra_turn_of_somebody_else() {
    let mut s = scene(8).hand(B, "Later").start(A, Upkeep);
    until(&mut s, |s| s.decision().player == B);
    s.cast(B, "Later");
    let first = |s: &mut Play, n: usize| {
        let mut out = vec![];
        let mut last = 5;
        while out.len() < n {
            until(s, |s| s.game.turn().number > last && s.game.markers()[0].holder == now(s).0);
            last = s.game.turn().number;
            out.push(now(s).0);
        }
        out
    };
    assert_eq!(first(&mut s, 4), [B, B, C, D]);
}

// Their marker is removed after the turn, so the extra turn has to wait until they have one again.
// [CR 807.4j#1]
#[test]
fn an_extra_turn_without_a_marker() {
    let mut s = scene(8).hand(A, "Again").start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A);
    s.cast_and_resolve(A, "Again");
    leave(&mut s, B);
    let got = turns(&mut s, 9);
    let turn_of_a: Vec<_> = got.iter().enumerate().filter(|(_, p)| **p == A).map(|x| x.0).collect();
    // E's turn was going on as well. Everybody from F to H has one before A has two.
    assert_eq!(turn_of_a.len(), 2, "{got:?}");
    assert_eq!(turn_of_a[1], turn_of_a[0] + 1, "{got:?}");
    assert_eq!(got[..turn_of_a[0]], [F, G, H], "{got:?}");
    assert_eq!(s.game.markers().len(), 1);
}

// [CR 807.4c]
#[test]
fn holders_who_leave() {
    // During their turn, which goes on.
    let mut s = scene(9).start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A);
    leave(&mut s, A);
    assert_eq!(markers(&s)[0], (1, A, true));
    until(&mut s, |s| markers(s)[0].1 != A);
    assert_eq!(markers(&s)[0].1, B);
    // Before it begins.
    let mut s = scene(9).start(A, End);
    until(&mut s, |s| markers(s)[0].1 == B);
    assert!(!markers(&s)[0].2);
    leave(&mut s, B);
    s.pass();
    assert_eq!(markers(&s)[0], (1, C, false));
}

// The marker to the right of whoever left is removed after the turn, or at once if there is none.
// [CR 807.4e, 807.4f, 807.4g]
#[test]
fn removing_a_marker() {
    let mut s = scene(8).start(A, PrecombatMain);
    leave(&mut s, C);
    s.pass();
    assert_eq!(s.game.markers().len(), 2, "its turn goes on");
    // One is on its way out already, so nothing else changes.
    leave(&mut s, G);
    s.pass();
    until(&mut s, |s| s.game.markers().len() == 1);
    assert_eq!(markers(&s), [(2, E, true)]);
    assert_eq!(turns(&mut s, 3), [F, H, A]);

    let mut s = scene(8).start(A, End);
    until(&mut s, |s| markers(s)[0].1 == B);
    leave(&mut s, D);
    s.pass();
    assert_eq!(markers(&s), [(2, E, true)]);
}

// The one with the lowest number goes first. If it has been designated twice, so is the next one
// to its right. [CR 807.4e, 807.4g]
#[test]
fn several_players_leave() {
    let mut s = scene(8).hand(A, "Doom").start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.begin_cast(A, "Doom").target(&["B", "A"]).pay();
    until(&mut s, |s| s.game.markers().len() == 1);
    assert_eq!(markers(&s)[0].0, 2);

    let mut s = scene(12).start(A, PrecombatMain);
    for p in [B, C, D, F, G] {
        leave(&mut s, p);
    }
    // The marker to the right of B is A's, and that to the right of G is E's.
    assert_eq!(s.game.markers().len(), 3);
    until(&mut s, |s| s.game.markers().len() == 1);
    assert_eq!(markers(&s)[0].0, 3);
}

// That of A was designated twice, so that of I, which is to its right, goes as well, and no other.
// [CR 807.4g]
#[test]
fn one_of_two_removals_is_passed_on() {
    let mut s = scene(12).start(A, PrecombatMain);
    for p in [B, F, G, H, C] {
        leave(&mut s, p);
    }
    until(&mut s, |s| s.game.markers().len() == 1);
    turns(&mut s, 4);
    assert_eq!(markers(&s).iter().map(|m| m.0).collect::<Vec<_>>(), [2]);
}

// Who is next to whom is settled again as the next turn begins. [CR 807.4h]
#[test]
fn ranges_after_somebody_left() {
    let mut s = scene(10).start(A, PrecombatMain);
    s.pass();
    leave(&mut s, C);
    s.pass();
    let near = |s: &Play| s.game.observe(A).players[1].reach.clone();
    assert!(!near(&s).contains(&D));
    until(&mut s, |s| markers(s).contains(&(2, F, true)));
    assert_eq!(near(&s), [A, B, D]);
}

// What is counted each turn, and what lasts for one, belongs to one of the turns. [CR 807.4]
#[test]
fn this_turn() {
    let s = scene(8).hand(A, "2 Forest; Grow").battlefield(A, "Memnite; Daily");
    let mut s = s.start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.play_land(A, "Forest").cast(A, "Grow");
    until(&mut s, |s| now(s).0 == A && s.stack().is_empty() && s.decision().player == A);
    s.activate("Daily");
    until(&mut s, |s| now(s).0 == E && s.decision().player == E);
    until(&mut s, |s| now(s).0 == A && s.stack().is_empty() && s.decision().player == A);
    assert!(!s.offers("Forest") && !s.can_activate("Daily"));
    assert_eq!(s.game.chars(s.permanent("Memnite")).power, Some(3));
    until(&mut s, |s| markers(s)[0].1 == B);
    assert_eq!(s.game.chars(s.permanent("Memnite")).power, Some(1));
}

// The next turn of another marker begins during this one, and nothing is forgotten because of
// that. [CR 807.4]
#[test]
fn a_new_turn_elsewhere() {
    let mut s = scene(9).hand(A, "2 Forest; 60 Rise").start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.play_land(A, "Forest");
    while markers(&s)[1] != (2, F, true) {
        until(&mut s, |s| now(s).0 == A && s.stack().is_empty() && s.decision().player == A);
        s.cast(A, "Rise").pass();
    }
    until(&mut s, |s| now(s).0 == A && s.stack().is_empty() && s.decision().player == A);
    assert_eq!((now(&s).1, markers(&s)[1].1), (PrecombatMain, F));
    assert!(!s.offers("Forest"));
}
// Who controls one of the players whose turns these are has no say in the turn of the other.
// [CR 724.1, 724.5, 807.4]
#[test]
fn controlling_one_of_two_turns() {
    let control = r#"[(name: "Enslave", mana_cost: "{0}", types: [Instant], abilities: [
      Spell(targets: [(what: [Player])], effects: [ControlNextTurn(who: Target(0))])])]"#;
    let mut s = scene(8).define(control).hand(A, "Enslave").start(A, PrecombatMain);
    until(&mut s, |s| now(s).0 == A && s.decision().player == A);
    s.begin_cast(A, "Enslave").target(&["B"]).pay();
    let mut seen = [0, 0];
    until(&mut s, |s| markers(s)[0] == (1, B, true));
    while markers(&s)[0].1 == B {
        let d = s.decision();
        let decides = if d.player == B { A } else { d.player };
        assert_eq!(d.decider, decides, "in the turn of {:?}", now(&s).0);
        seen[usize::from(d.player == B)] += 1;
        s.pass_or_decline();
    }
    assert!(seen[0] > 0 && seen[1] > 0);
}

// Two combats at once, each to the left. [CR 807.2b, 807.4]
#[test]
fn combats_at_the_same_time() {
    let s = scene(8).battlefield(A, "Memnite").battlefield(E, "Hill Giant");
    let mut s = s.start(A, Upkeep);
    let attack = |s: &mut Play, p: PlayerId| {
        until(s, |s| s.decision().player == p && s.decision().reason == Reason::Attackers);
    };
    attack(&mut s, A);
    let it = s.permanent("Memnite");
    s.refuses(Answer::Attack(vec![(it, H.into())]));
    s.answer(Answer::Attack(vec![(it, B.into())]));
    attack(&mut s, E);
    let it = s.permanent("Hill Giant");
    s.answer(Answer::Attack(vec![(it, F.into())]));
    assert_eq!(s.game.observe(A).other_turns[0].combat.len(), 1);
    until(&mut s, |s| markers(s).iter().all(|m| m.1 != A && m.1 != E));
    assert_eq!([B, F].map(|p| s.life(p)), [19, 17]);
}
