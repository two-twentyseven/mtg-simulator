//! Vanguard. CR 313, 902.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{Deck, GameBuilder, card::Keyword};

const CARDS: &str = r#"[
  (name: "Grab", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Command)]), to: Hand)])]),
  (name: "Sculptor", types: [Vanguard], abilities: [
    Static(what: [Type(Creature)], does: [Base(power: N(5), toughness: N(5))])]),
  (name: "Flatten", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Base(power: N(1), toughness: N(1))])])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
]"#;
fn scene_of(n: usize) -> Scenario {
    let mut s = Scenario::of(n).define(CARDS);
    for p in [A, B, C].into_iter().take(n) {
        s = s.library(p, "20 Wastes");
    }
    s
}
fn hand(s: &Play, p: PlayerId) -> usize {
    s.names(p, Zone::Hand).len()
}
fn stats(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}

// Each player has a vanguard card that is face up from the start. It says how much life and how many
// cards they start with. A mulligan is for as many cards as that.
// [CR 103.4b, 103.5a, 109.4e, 119.1b, 211.1, 212.1, 313.1, 313.5, 313.6, 313.7, 408.3]
// [CR 902.1, 902.2, 902.3, 902.4, 902.5, 902.5a, 902.6]
#[test]
fn starting_a_game() {
    for n in [2, 3] {
        let mut s = scene_of(n).vanguard(A, "Gerrard").vanguard(B, "Ertai").new_game();
        assert_eq!((s.life(A), s.life(B)), (20, 24));
        assert_eq!((hand(&s, A), hand(&s, B)), (3, 6));
        if n == 3 {
            assert_eq!((s.life(C), hand(&s, C)), (20, 7)); // Without a card, for comparison.
        }
        // Everybody sees them.
        let view = s.game.observe(B);
        let there: Vec<_> = view.command.iter().map(|o| (&*o.chars.name, o.controller)).collect();
        assert_eq!(there, [("Gerrard", Some(A)), ("Ertai", Some(B))]);
        assert_eq!(
            (view.command[0].chars.hand_modifier, view.command[1].chars.life_modifier),
            (-4, 4)
        );
        // In a game of three, the first one is free.
        s.yes_no(A, Reason::Mulligan, true);
        for p in [B, C].into_iter().take(n - 1) {
            s.yes_no(p, Reason::Mulligan, false);
        }
        assert_eq!(hand(&s, A), 3);
        if n == 2 {
            s.expects(A, Reason::MulliganBottom).select(&["Wastes"]);
        }
        s.yes_no(A, Reason::Mulligan, false);
        assert_eq!(hand(&s, A), if n == 2 { 2 } else { 3 });
    }
}
// [CR 902.4#1, 902.5a#1]
#[test]
fn less_life_and_more_cards() {
    let frail = r#"[(name: "Frail", types: [Vanguard], hand_modifier: 2, life_modifier: -3)]"#;
    let mut s = scene_of(2).define(frail).vanguard(A, "Frail").new_game();
    assert_eq!((s.life(A), hand(&s, A)), (17, 9));
    s.yes_no(A, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
    for bottom in 1..=3 {
        assert_eq!(hand(&s, A), 9);
        let all = ["Wastes", "Wastes#2", "Wastes#3"];
        s.expects(A, Reason::MulliganBottom).select(&all[..bottom]);
        assert_eq!(hand(&s, A), 9 - bottom);
        s.yes_no(A, Reason::Mulligan, bottom < 3);
    }
    s.expects(A, Reason::Priority);
}
// Nobody can go on until they would have no cards. [CR 103.5, 902.5a]
#[test]
fn as_many_mulligans_as_cards() {
    let mut s = scene_of(2).vanguard(A, "Gerrard").new_game();
    s.yes_no(A, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
    for left in [2, 1, 0] {
        assert_eq!(hand(&s, A), 3);
        s.expects(A, Reason::MulliganBottom).select(&["Wastes", "Wastes#2", "Wastes#3"][left..]);
        assert_eq!(hand(&s, A), left);
        if left > 0 {
            s.yes_no(A, Reason::Mulligan, true);
        }
    }
    s.expects(A, Reason::Priority);
}
// The maximum hand size is changed as well, unless there is none.
// [CR 211.1, 313.6, 902.5b, 902.5b#1]
#[test]
fn maximum_hand_size() {
    for (who, most) in
        [("Gerrard", 3), ("Ertai", 6), ("Crovax", 9), ("Barrin", 7), ("Chronatog Avatar", 12)]
    {
        let mut s = scene_of(2).vanguard(A, who).hand(A, "12 Wastes").start(A, End);
        s.pass().pass();
        if most < 12 {
            let d = s.expects(A, Reason::HandSize).decision();
            assert!(matches!(d.kind, Kind::Select { min, .. } if min == 12 - most), "{who}");
        } else {
            s.expects(B, Reason::Priority);
        }
    }
}

// Their abilities work in the command zone: static, triggered, and activated ones.
// [CR 113.6p, 313.4, 902.7]
#[test]
fn abilities_in_the_command_zone() {
    let mut s = scene_of(2).vanguard(A, "Ertai").battlefield(A, "Memnite").start(A, Upkeep);
    let has = |s: &Play| s.game.chars(s.permanent("Memnite")).has(Keyword::Hexproof);
    assert!(has(&s));
    // Not those of the other player.
    let s2 = scene_of(2).vanguard(B, "Ertai").battlefield(A, "Memnite").start(A, Upkeep);
    assert!(!has(&s2));
    s.to(PrecombatMain);

    let mut s = scene_of(2).vanguard(A, "Gerrard").start(A, Upkeep);
    s.to(Draw);
    assert_eq!((hand(&s, A), s.stack()), (1, vec!["Gerrard ability".to_string()]));
    s.resolve();
    assert_eq!(hand(&s, A), 2);
    s.to_turn(B, Draw);
    assert_eq!((hand(&s, B), s.stack().len()), (1, 0));

    let s = scene_of(2).vanguard(A, "Crovax").battlefield(A, "Memnite");
    let mut s = s.start(A, BeginCombat);
    s.to(DeclareAttackers).attack(&["Memnite"]).to(CombatDamage).resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 19));
}
// Only its controller can activate them, and it can't be sacrificed itself: it is no permanent.
// [CR 109.4e, 313.2, 313.4, 902.6, 902.7]
#[test]
fn activating_a_vanguard() {
    let s = scene_of(2)
        .vanguard(A, "Barrin")
        .battlefield(A, "Forest")
        .battlefield(B, "Memnite; Island");
    let mut s = s.start(B, Upkeep);
    let barrin = s.game.command()[0];
    let offers = |s: &Play| s.options().contains(&Choice::Activate { obj: barrin, ability: 0 });
    s.priority(B);
    assert!(!offers(&s));
    s.priority(A);
    assert!(offers(&s));
    s.choose(Choice::Activate { obj: barrin, ability: 0 }).target(&["Memnite"]);
    while s.decision().reason != Reason::Priority {
        assert_eq!(s.candidates(), ["Forest"]);
        s.select(&["Forest"]);
    }
    assert_eq!(
        (s.stack(), s.names(A, Zone::Graveyard)),
        (vec!["Barrin ability".into()], vec!["Forest".to_string()])
    );
    s.resolve();
    assert_eq!(s.names(B, Zone::Hand), ["Memnite"]);
}
// Skipping a turn and once each turn, of an ability in the command zone. [CR 313.4, 602.5b]
#[test]
fn chronatog_avatar() {
    let mut s = scene_of(2).vanguard(A, "Chronatog Avatar").start(A, PrecombatMain);
    let ability = Choice::Activate { obj: s.game.command()[0], ability: 1 };
    s.choose(ability);
    while s.decision().reason != Reason::Priority {
        s.pay();
    }
    s.resolve();
    assert_eq!(hand(&s, A), 3);
    assert!(!s.options().contains(&ability));
    let n = s.game.turn().number;
    s.to_turn(B, Upkeep).to(End);
    // The next turn is B's again.
    while s.game.turn().number == n + 1 {
        s.pass_or_decline();
    }
    assert_eq!((s.game.turn().active, s.game.turn().number), (B, n + 2));
}

// It stays where it is, whatever happens. [CR 313.2, 400.4b, 902.3]
#[test]
fn never_leaving() {
    let mut s = scene_of(2).vanguard(A, "Ertai").hand(A, "Grab").start(A, PrecombatMain);
    let before = s.game.command().to_vec();
    s.cast_and_resolve(A, "Grab");
    assert_eq!((s.game.command(), hand(&s, A)), (&before[..], 0));
}
// It has been there since the game began, so what comes later is applied later. [CR 613.7i]
#[test]
fn timestamps() {
    let s = scene_of(2).vanguard(A, "Sculptor").battlefield(A, "Memnite").hand(A, "Flatten");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(stats(&s, "Memnite"), (5, 5));
    s.cast_and_resolve(A, "Flatten");
    assert_eq!(stats(&s, "Memnite"), (1, 1));
}

// Vanguards go along into a subgame, where they count like in any game, and come back.
// [CR 730.2b, 730.5b, 313.2]
#[test]
fn subgames() {
    let s = scene_of(2).vanguard(A, "Gerrard").vanguard(B, "Ertai").life(A, 9).life(B, 8);
    let mut s = s.hand(A, "Smaller Game").start(A, PrecombatMain);
    s.cast(A, "Smaller Game").pass().pass();
    assert_eq!(s.decision().reason, Reason::Mulligan);
    assert_eq!((s.life(A), s.life(B)), (20, 24));
    assert_eq!((hand(&s, A), hand(&s, B)), (3, 6));
    assert_eq!(
        (s.names(A, Zone::Command), s.names(B, Zone::Command)),
        (vec!["Gerrard".into()], vec!["Ertai".to_string()])
    );
    s.game.concede(B);
    s.game.run();
    assert_eq!((s.life(A), s.life(B)), (9, 8));
    assert_eq!(
        (s.names(A, Zone::Command), s.names(B, Zone::Command)),
        (vec!["Gerrard".into()], vec!["Ertai".to_string()])
    );
    assert_eq!(s.names(A, Zone::Library).len(), 20);
}
// In a game that is restarted as well. [CR 728.2, 902.3]
#[test]
fn restarting() {
    let s = scene_of(2).vanguard(A, "Gerrard").life(A, 9).hand(A, "Start Over");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Start Over").pass().pass().expects(A, Reason::Mulligan);
    assert_eq!((s.life(A), hand(&s, A), s.names(A, Zone::Command).len()), (20, 3, 1));
}

// It is in no deck, and nothing else can take its place. [CR 108.5, 313.1, 902.3]
#[test]
fn where_vanguards_belong() {
    let card = |name: &str| CardDb::fixtures().get(name).unwrap().clone();
    let with = |change: fn(Deck, std::sync::Arc<mtg_engine::card::CardDef>) -> Deck, name: &str| {
        let deck = change(Deck::default(), card(name));
        mtg_engine::Game::new(Config::default(), vec![deck, Deck::default()]).map(|_| ())
    };
    assert_eq!(with(|d, c| Deck { vanguard: Some(c), ..d }, "Ertai"), Ok(()));
    assert!(with(|d, c| Deck { vanguard: Some(c), ..d }, "Memnite").is_err());
    assert!(with(|d, c| Deck { main: vec![c], ..d }, "Ertai").is_err());
    assert!(with(|d, c| Deck { sideboard: vec![c], ..d }, "Ertai").is_err());
    for zone in [Zone::Battlefield, Zone::Hand, Zone::Exile, Zone::Graveyard, Zone::Outside] {
        let g = GameBuilder::new(Config::default(), 2).start_at(A, Upkeep, 1);
        let g = g.place(mtg_engine::Placement::new(A, zone, card("Ertai")));
        assert!(g.build().is_err(), "{zone:?}");
    }
}
