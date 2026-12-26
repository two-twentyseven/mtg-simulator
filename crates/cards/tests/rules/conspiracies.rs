//! Conspiracies. CR 315, 702.106, 905.3 to 905.6.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck,
    card::{CardDef, Keyword},
    state::Attacks,
    types::CardType,
};
use std::{collections::BTreeSet, sync::Arc};

const CARDS: &str = r#"[
  (name: "Grab", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Command)]), to: Hand)])]),
  (name: "Wish", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Move(what: All([In(Outside), OwnedBy(You)]), to: Hand)])]),
  (name: "Peek", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [ChooseWord(from: CardNames([]), slot: "name")])]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Runner", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1),
  (name: "Walker", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1),
  (name: "Think", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [GainLife(who: You, amount: N(1))])]),
  (name: "Large Agenda", types: [Conspiracy], abilities: [HiddenAgenda(),
    Static(what: [Type(Creature), Chosen("name")], does: [Base(power: N(5), toughness: N(5))])]),
  (name: "Flatten", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Base(power: N(2), toughness: N(2))], until: Forever)])]),
]"#;
fn scene_of(n: usize, deck: &str) -> Scenario {
    let mut s = Scenario::of(n).define(CARDS);
    for p in [A, B, C, D].into_iter().take(n) {
        s = s.library(p, deck);
    }
    s
}
/// Everybody keeps their hand.
fn keep(s: &mut Play) {
    while s.decision().reason == Reason::Mulligan {
        s.answer(Answer::YesNo(false));
    }
}
fn name(s: &mut Play, p: PlayerId, name: &str) {
    let Kind::Name { names } = &s.expects(p, Reason::ChooseWord).decision().kind else {
        panic!("no names to choose from")
    };
    let i = names.iter().position(|n| **n == *name).expect("it can be chosen");
    s.answer(Answer::Choose(i));
}
/// A has put this conspiracy into the command zone and named these cards. The first turn is A's.
fn begun(deck: &str, conspiracy: &str, names: &[&str]) -> Play {
    let mut s = scene_of(2, deck).sideboard(A, conspiracy).new_game();
    s.expects(A, Reason::Conspiracies).select(&[conspiracy]);
    for n in names {
        name(&mut s, A, n);
    }
    keep(&mut s);
    s
}
fn has(s: &Play, card: &str, k: Keyword) -> bool {
    s.game.chars(s.permanent(card)).has(k)
}

// ---- Before the game ----

// Each player, in turn order, puts any number of them into the command zone.
// [CR 103.2, 103.2e, 109.4g, 315.2, 315.6, 408.3, 905.4, 905.5]
#[test]
fn putting_conspiracies_into_the_command_zone() {
    let s = scene_of(3, "20 Wastes").sideboard(A, "Weight Advantage; Power Play; Memnite");
    let mut s = s.sideboard(C, "Weight Advantage").new_game();
    s.expects(A, Reason::Conspiracies);
    assert_eq!(s.candidates(), ["Weight Advantage", "Power Play"]);
    s.select(&["Weight Advantage"]).expects(C, Reason::Conspiracies).select(&[]);
    s.expects(A, Reason::Mulligan);
    let view = s.game.observe(B);
    assert_eq!(view.command.len(), 1);
    let one = &view.command[0];
    assert_eq!((&*one.chars.name, one.owner, one.controller), ("Weight Advantage", A, Some(A)));
    // Nobody else knows what has stayed in the sideboard.
    assert!(view.players.iter().all(|p| p.sideboard.is_empty()));
    assert_eq!(s.game.observe(A).players[0].sideboard.len(), 2);
}
// A Conspiracy Draft game is usually one for several players without a limited range of influence, with
// 20 life and seven cards each. [CR 905.3, 905.6]
#[test]
fn the_usual_game() {
    let s = scene_of(4, "20 Wastes").new_game();
    for p in [A, B, C, D] {
        assert_eq!((s.life(p), s.names(p, Zone::Hand).len()), (20, 7));
    }
    let Config { attacks, ranges, teams, .. } = Config::default();
    assert_eq!((attacks, ranges.len(), teams.len()), (Attacks::Several, 0, 0));
}
// Its controller is the starting player after all, or one of them at random.
// [CR 103.1c, 315.5a]
#[test]
fn power_play() {
    let mut s = scene_of(3, "20 Wastes").sideboard(B, "Power Play").new_game();
    s.expects(B, Reason::Conspiracies).select(&["Power Play"]).expects(B, Reason::Mulligan);
    let mut s = scene_of(3, "20 Wastes").sideboard(B, "Power Play").new_game();
    s.select(&[]).expects(A, Reason::Mulligan);

    let first = |seed| {
        let s = Scenario::of_with(3, |c| c.seed = seed).sideboard(B, "Power Play");
        let mut s = s.sideboard(C, "Power Play").new_game();
        s.select(&["Power Play"]).select(&["Power Play"]);
        s.game.turn().active
    };
    assert_eq!((0..20).map(first).collect::<BTreeSet<_>>(), BTreeSet::from([B, C]));
}
// They aren't in decks, and nothing brings one into the game later.
// [CR 108.5, 315.1, 315.3]
#[test]
fn where_conspiracies_belong() {
    let card = CardDb::fixtures().get("Power Play").unwrap().clone();
    let deck = Deck { main: vec![card], ..Deck::default() };
    assert!(mtg_engine::Game::new(Config::default(), vec![deck, Deck::default()]).is_err());

    let s = scene_of(2, "20 Wastes").sideboard(A, "Power Play; Memnite").hand(A, "Wish");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Wish");
    assert_eq!(
        (s.names(A, Zone::Hand), s.names(A, Zone::Outside)),
        (vec!["Memnite".into()], vec!["Power Play".to_string()])
    );
}
// They stay there, and static abilities work there. [CR 113.6p, 315.3, 315.5, 400.4b]
#[test]
fn never_leaving() {
    let s = scene_of(2, "20 Wastes").command(A, "Weight Advantage").hand(A, "Grab");
    let mut s = s
        .battlefield(A, "Memnite; Wall of Omens")
        .battlefield(B, "Wall of Omens")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Grab");
    assert_eq!((s.names(A, Zone::Command).len(), s.names(A, Zone::Hand).len()), (1, 0));
    let s = scene_of(2, "20 Wastes").command(A, "Weight Advantage");
    let mut s = s.battlefield(A, "Craw Wurm").start(A, BeginCombat);
    s.to(DeclareAttackers).attack(&["Craw Wurm"]).to(PostcombatMain);
    assert_eq!(s.life(B), 16); // It is 6/4.
}

// Neither they nor vanguards nor schemes have subtypes, and nothing gives them any.
// [CR 313.3, 314.3, 315.4]
#[test]
fn no_subtypes() {
    let types = [CardType::Vanguard, CardType::Scheme, CardType::Conspiracy];
    let one = |c: &&Arc<CardDef>| types.iter().any(|t| c.types.contains(*t));
    let all: Vec<_> = CardDb::fixtures().iter().filter(one).collect();
    assert!(all.len() > 20 && all.iter().all(|c| c.subtypes.is_empty()));
    let disguise = r#"[
      (name: "Disguise", types: [Enchantment], abilities: [
        Static(what: [In(Command)], does: [Colors(colors: [Red]), Subtypes(types: ["Goblin"], keep: true)]),
        Static(what: [In(Command)], does: [Subtypes(types: ["Siege"])]),
        Static(what: [Type(Creature)], does: [Subtypes(types: ["Goblin"], keep: true)])]),
      (name: "Threat", supertypes: [Ongoing], types: [Scheme])]"#;
    let s = Scenario::new().define(disguise);
    let s = s.command(A, "Weight Advantage; Threat").vanguard(A, "Ertai");
    let s = s.battlefield(A, "Disguise; Hill Giant").start(A, PrecombatMain);
    assert_eq!(s.game.command().len(), 3);
    for o in s.game.command() {
        let c = s.game.chars(*o);
        assert!(c.colors.contains(mtg_engine::types::Color::Red) && c.subtypes.is_empty());
    }
    let giant = &s.game.chars(s.permanent("Hill Giant")).subtypes;
    assert_eq!(giant.iter().map(|t| t.to_string()).collect::<Vec<_>>(), ["Giant", "Goblin"]);
}

// ---- Hidden agenda ----

// It is put there face down, and its owner secretly chooses a name. Whenever they have priority, they
// may turn it face up, which shows the name.
// [CR 116.2j, 315.2, 315.5b, 315.7, 607.2d, 702.106, 702.106a, 702.106b, 702.106c, 702.106d, 905.4a]
#[test]
fn hidden_agenda() {
    let mut s = begun("20 Runner", "Immediate Action", &["Runner"]);
    s.to(PrecombatMain).cast_and_resolve(A, "Runner");
    assert!(!has(&s, "Runner", Keyword::Haste));
    let (own, other) = (s.game.observe(A).command.remove(0), s.game.observe(B).command.remove(0));
    assert!(other.face_down && other.face.is_none() && other.names.is_empty());
    assert_eq!(
        (&*other.chars.name, other.chars.types.is_empty(), other.controller),
        ("", true, Some(A))
    );
    assert_eq!((&*own.face.unwrap().name, &*own.names[0]), ("Immediate Action", "Runner"));
    // Only its controller can, even while something is on the stack. It uses no stack itself.
    let up = Choice::TurnFaceUp { obj: own.id, way: 0 };
    s.to(Upkeep).priority(B);
    assert!(!s.options().contains(&up));
    s.priority(A).choose(up).expects(A, Reason::Priority);
    assert!(s.stack().is_empty() && !s.options().contains(&up));
    let other = s.game.observe(B).command.remove(0);
    assert_eq!(
        (&*other.chars.name, &*other.names[0], other.face_down),
        ("Immediate Action", "Runner", false)
    );
    assert!(has(&s, "Runner", Keyword::Haste));
}
// Only creatures with that name. Each conspiracy has its own. [CR 702.106d]
#[test]
fn each_has_its_own_name() {
    // All but two cards are in A's hand.
    let s = Scenario::of_with(2, |c| c.hand_size = 28).define(CARDS);
    let s = s.library(A, "10 Runner; 10 Walker; 10 Think").library(B, "30 Think");
    let mut s = s.sideboard(A, "Immediate Action; Iterative Analysis").new_game();
    s.select(&["Immediate Action", "Iterative Analysis"]);
    name(&mut s, A, "Walker");
    name(&mut s, A, "Think");
    keep(&mut s);
    let named: Vec<_> = s.game.observe(A).command.iter().map(|o| o.names[0].to_string()).collect();
    assert_eq!(named, ["Walker", "Think"]);
    // Face up, each works for its own name.
    for obj in s.game.command().to_vec() {
        s.choose(Choice::TurnFaceUp { obj, way: 0 });
    }
    s.to(PrecombatMain);
    let mut on_stack = |card: &str| {
        s.cast(A, card);
        let n = s.stack().len();
        while !s.stack().is_empty() {
            if s.decision().reason == Reason::May {
                s.answer(Answer::YesNo(false));
            } else {
                s.pass();
            }
        }
        n
    };
    assert_eq!(["Walker", "Runner", "Think"].map(&mut on_stack), [1, 1, 2]);
    assert!(has(&s, "Walker", Keyword::Haste) && !has(&s, "Runner", Keyword::Haste));
}
// A triggered ability works once it is face up. [CR 315.5, 702.106c]
#[test]
fn iterative_analysis() {
    let mut s = begun("20 Think", "Iterative Analysis", &["Think"]);
    s.to(PrecombatMain).cast(A, "Think");
    assert_eq!(s.stack(), ["Think"]);
    s.resolve();
    let obj = s.game.command()[0];
    s.choose(Choice::TurnFaceUp { obj, way: 0 }).cast(A, "Think");
    assert_eq!(s.stack(), ["Think", "Iterative Analysis ability"]);
    let hand = s.names(A, Zone::Hand).len();
    s.pass().pass().answer(Answer::YesNo(true));
    assert_eq!(s.names(A, Zone::Hand).len(), hand + 1);
}
// It costs less because of a name. [CR 702.106d]
#[test]
fn bragos_favor() {
    let s = Scenario::of_with(2, |c| c.hand_size = 5).library(B, "30 Wastes");
    let s = s.library(A, "5 Hill Giant; 5 Gray Ogre; 20 Mountain").sideboard(A, "Brago's Favor");
    let mut s = s.new_game();
    s.select(&["Brago's Favor"]);
    name(&mut s, A, "Hill Giant");
    keep(&mut s);
    let obj = s.game.command()[0];
    for lands in 1..=3 {
        s.to(PrecombatMain).play_land(A, "Mountain");
        let offers = (s.offers("Hill Giant"), s.offers("Gray Ogre"));
        assert_eq!(offers, (false, lands == 3));
        if lands < 3 {
            s.to_turn(B, Upkeep).to_turn(A, Upkeep);
        }
    }
    s.choose(Choice::TurnFaceUp { obj, way: 0 });
    assert!(s.offers("Hill Giant"));
    s.pass_or_decline();
}
// With double agenda, two different names. Nobody is told that there are two.
// [CR 702.106f]
#[test]
fn double_agenda() {
    let mut s = scene_of(2, "10 Runner; 10 Walker").sideboard(A, "Summoner's Bond").new_game();
    s.select(&["Summoner's Bond"]);
    name(&mut s, A, "Runner");
    let Kind::Name { names } = &s.expects(A, Reason::ChooseWord).decision().kind else { panic!() };
    assert!(!names.iter().any(|n| **n == *"Runner"));
    name(&mut s, A, "Walker");
    keep(&mut s);
    let single = begun("20 Runner", "Immediate Action", &["Runner"]);
    let view = |s: &Play| {
        let mut o = s.game.observe(B).command.remove(0);
        o.id = ObjId(1);
        o
    };
    assert_eq!(view(&s), view(&single));

    let obj = s.game.command()[0];
    s.to(PrecombatMain).choose(Choice::TurnFaceUp { obj, way: 0 });
    let names: Vec<_> = s.game.observe(B).command[0].names.iter().map(|n| n.to_string()).collect();
    assert_eq!(names, ["Runner", "Walker"]);
    // Each finds the other.
    let hand = s.names(A, Zone::Hand);
    let (cast, found) =
        if hand.contains(&"Runner".into()) { ("Runner", "Walker") } else { ("Walker", "Runner") };
    s.cast(A, cast).pass().pass().answer(Answer::YesNo(true));
    assert!(s.candidates().iter().all(|n| n == found));
    s.select(&[found]);
    let of = |v: &[String]| v.iter().filter(|n| *n == found).count();
    assert_eq!(of(&s.names(A, Zone::Hand)), of(&hand) + 1);
}
// The timestamp is from when it was turned face up. [CR 613.7j]
#[test]
fn timestamps() {
    let mut s = begun("10 Runner; 10 Flatten", "Large Agenda", &["Runner"]);
    s.to(PrecombatMain).cast_and_resolve(A, "Runner").cast_and_resolve(A, "Flatten");
    let power = |s: &Play| s.game.chars(s.permanent("Runner")).power;
    assert_eq!(power(&s), Some(2));
    let obj = s.game.command()[0];
    s.choose(Choice::TurnFaceUp { obj, way: 0 });
    assert_eq!(power(&s), Some(5));
    s.cast_and_resolve(A, "Flatten");
    assert_eq!(power(&s), Some(2));
}
// All are shown at the end of the game, and those of a player who leaves. [CR 702.106e]
#[test]
fn revealing_agendas() {
    let mut s = begun("20 Runner", "Immediate Action", &["Runner"]);
    s.game.concede(B);
    s.game.run();
    let view = s.game.observe(B).command.remove(0);
    assert_eq!((&*view.face.unwrap().name, &*view.names[0]), ("Immediate Action", "Runner"));

    let mut s = scene_of(3, "20 Runner").sideboard(B, "Immediate Action").new_game();
    s.select(&["Immediate Action"]);
    name(&mut s, B, "Runner");
    keep(&mut s);
    s.game.concede(B);
    s.game.run();
    let shown: Vec<_> = s.game.observe(C).players[1].shown.iter().map(|n| n.to_string()).collect();
    assert_eq!((shown, s.game.command().len()), (vec!["Immediate Action".to_string()], 0));
}
// What others can't know, they guess: which one it is, and which name it has. [CR 315.7, 702.106b]
#[test]
fn guessing_agendas() {
    let s = scene_of(2, "10 Runner; 10 Walker");
    let s = s.sideboard(A, "Immediate Action; Brago's Favor; Summoner's Bond; Weight Advantage");
    let mut s = s.new_game();
    s.select(&["Immediate Action"]);
    name(&mut s, A, "Runner");
    keep(&mut s);
    let guess = |p, seed| {
        let g = s.game.sample(p, seed);
        g.check_invariants().unwrap();
        assert_eq!(g.observe(p), s.game.observe(p));
        let mine = g.observe(A).command.remove(0);
        (
            mine.face.unwrap().name.to_string(),
            mine.names.iter().map(|n| n.to_string()).collect::<Vec<_>>(),
        )
    };
    let all: BTreeSet<_> = (0..60).map(|i| guess(B, i)).collect();
    let cards: BTreeSet<_> = all.iter().map(|(card, _)| card.as_str()).collect();
    assert_eq!(cards, BTreeSet::from(["Brago's Favor", "Immediate Action", "Summoner's Bond"]));
    for (card, names) in &all {
        assert_eq!(names.len(), if card == "Summoner's Bond" { 2 } else { 1 });
    }
    assert!(all.iter().any(|(_, names)| names[0] == "Walker"));
    // Its controller knows.
    let own: BTreeSet<_> = (0..10).map(|i| guess(A, i)).collect();
    assert_eq!(own.len(), 1);
    // While the name is being chosen as well.
    let mut s = scene_of(2, "10 Runner; 10 Walker").sideboard(A, "Immediate Action").new_game();
    s.select(&["Immediate Action"]).expects(A, Reason::ChooseWord);
    let mut g = s.game.sample(B, 1);
    assert_eq!(g.run().unwrap().reason, Reason::ChooseWord);
}

// ---- Other games ----

// They are there again when a game is restarted, and names are chosen anew. [CR 728.2]
#[test]
fn restarting() {
    let mut s = begun("20 Start Over", "Immediate Action", &["Start Over"]);
    let obj = s.game.command()[0];
    s.to(PrecombatMain)
        .choose(Choice::TurnFaceUp { obj, way: 0 })
        .cast(A, "Start Over")
        .pass()
        .pass();
    s.expects(A, Reason::ChooseWord);
    let view = s.game.observe(B).command.remove(0);
    assert!(view.face_down && view.names.is_empty());
    name(&mut s, A, "Start Over");
    s.expects(A, Reason::Mulligan);
}
// Those of the main game stay there, and one of a subgame goes back to the sideboard.
// [CR 730.2a, 730.5, 315.3]
#[test]
fn subgames() {
    let s = scene_of(2, "20 Smaller Game").sideboard(A, "Weight Advantage; Power Play");
    let mut s = s.new_game();
    s.select(&["Weight Advantage"]);
    keep(&mut s);
    s.to(PrecombatMain).cast(A, "Smaller Game").pass().pass();
    s.expects(A, Reason::Conspiracies);
    assert_eq!((s.candidates(), s.game.command().len()), (vec!["Power Play".to_string()], 0));
    s.select(&["Power Play"]).expects(A, Reason::Mulligan);
    s.game.concede(B);
    s.game.run();
    assert_eq!(s.names(A, Zone::Command), ["Weight Advantage"]);
    assert_eq!(s.names(A, Zone::Outside), ["Power Play"]);
}
