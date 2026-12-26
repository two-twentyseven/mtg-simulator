//! Playing for ante, and what a draft leaves behind for the game. CR 407, 607.2n, 905.2b.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Game,
    commanders::CommanderGame,
    decks::{Format, problems},
    drafts::{DraftNote, Noted},
};

const CARDS: &str = r#"[
  (name: "Bet", mana_cost: "{0}", types: [Instant], abilities: [
    DeckRule(OnlyForAnte),
    Spell(targets: [(what: [Not(Player)])], effects: [Act(act: Ante, what: Target(0))])]),
  (name: "Watcher", types: [Enchantment], abilities: [
    Triggered(when: Does(act: Ante, who: Players), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Smaller Game", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Subgame(winners: "won")])]),
  (name: "Start Over", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [Restart(leaving: This)])]),
  (name: "Cheat", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Move(what: All([In(Hand), Type(Creature), OwnedBy(You)]), to: Battlefield, slot: "it"),
    Lasting(what: Slot("it"), does: [Gain([Keyword(Haste)])]),
    AddMana([Red, Red])])]),
  (name: "Again", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Move(what: All([In(Command)]), to: Command)])]),
  (name: "Rogue", mana_cost: "{0}", types: [Creature], subtypes: ["Rogue"], power: 1, toughness: 1),
]"#;

fn scene_of(n: usize) -> Scenario {
    let mut s = Scenario::of_with(n, |c| c.ante = true).define(CARDS);
    for i in 0..n {
        s = s.library(PlayerId(i as u8), "20 Wastes");
    }
    s
}
fn scene() -> Scenario {
    scene_of(2)
}
/// The names of the cards in the ante zone, each with its owner.
fn ante(s: &Play) -> Vec<(String, PlayerId)> {
    let all = s.game.zone(Zone::Ante, A).iter();
    all.map(|o| (s.name(*o), s.game.object(*o).unwrap().owner)).collect()
}
fn owned(p: PlayerId, name: &str) -> (String, PlayerId) {
    (name.to_string(), p)
}

// ---- Ante ----

// A random card of each deck is there before anybody draws, and everybody may look at it.
// [CR 400.1, 400.2, 407.1, 407.2]
#[test]
fn starting_a_game_for_ante() {
    let names = ["Memnite", "Gray Ogre", "Hill Giant", "Craw Wurm"];
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let s = Scenario::of_with(3, |c| (c.ante, c.seed) = (true, seed));
        let list = "2 Memnite; 2 Gray Ogre; 2 Hill Giant; 2 Craw Wurm";
        let s = s.library(A, list).library(B, list).library(C, list).new_game();
        assert_eq!(s.decision().reason, Reason::Mulligan);
        let there = ante(&s);
        let mut owners: Vec<_> = there.iter().map(|(_, p)| *p).collect();
        owners.sort();
        assert_eq!(owners, [A, B, C]);
        for p in [A, B, C] {
            assert_eq!(s.names(p, Zone::Library).len(), 0);
            assert_eq!(s.names(p, Zone::Hand).len(), 7);
            assert_eq!(s.game.observe(p).ante.len(), 3);
        }
        seen.extend(there.into_iter().map(|(n, _)| n));
    }
    assert_eq!(seen.len(), names.len());
    // Nobody antes anything in other games.
    let mut s = Scenario::new().library(A, "8 Memnite").library(B, "8 Memnite").new_game();
    s.yes_no(A, Reason::Mulligan, false);
    assert!(ante(&s).is_empty() && s.names(A, Zone::Library).len() == 1);
}
// [CR 407.2]
#[test]
fn the_winner_owns_the_ante() {
    let s = scene().ante(A, "Memnite").ante(B, "Hill Giant").hand(B, "Doom");
    let mut s = s.start(A, PrecombatMain);
    assert_eq!(ante(&s), [owned(A, "Memnite"), owned(B, "Hill Giant")]);
    s.cast_at(B, "Doom", "A").pass().pass();
    assert_eq!(s.result(), Some(&GameResult::Win(B)));
    assert_eq!(ante(&s), [owned(B, "Memnite"), owned(B, "Hill Giant")]);
}
// What a player who leaves the game has there stays. [CR 800.4n]
#[test]
fn a_player_leaves_their_ante() {
    let s = scene_of(3).ante(A, "Memnite").ante(B, "Hill Giant").battlefield(B, "Craw Wurm");
    let mut s = s.hand(A, "Doom").start(A, PrecombatMain);
    s.cast_at(A, "Doom", "B").pass().pass();
    s.pass();
    assert_eq!(ante(&s), [owned(A, "Memnite"), owned(B, "Hill Giant")]);
    assert!(s.names(B, Zone::Battlefield).is_empty() && s.names(B, Zone::Library).is_empty());
    s.game.concede(A);
    s.game.run();
    assert_eq!(s.result(), Some(&GameResult::Win(C)));
    assert_eq!(ante(&s), [owned(C, "Memnite"), owned(C, "Hill Giant")]);
}
// Cards about ante can't be in a deck or a sideboard otherwise. [CR 407.1, 407.3]
#[test]
fn cards_only_for_ante() {
    let card = |name: &str| CardDb::fixtures().get(name).unwrap().clone();
    let bird = card("Jeweled Bird");
    let main = Deck { main: vec![bird.clone()], ..Deck::default() };
    let side = Deck { sideboard: vec![bird.clone()], ..Deck::default() };
    for deck in [&main, &side] {
        for ante in [true, false] {
            let config = Config { ante, ..Config::default() };
            let game = Game::new(config, vec![deck.clone(), Deck::default()]);
            assert_eq!(game.is_ok(), ante);
        }
    }
    let mut deck = Deck { main: vec![card("Wastes"); 60], ..Deck::default() };
    assert!(problems(&deck, &Format::Constructed).is_empty());
    deck.sideboard.push(bird);
    assert_eq!(problems(&deck, &Format::Constructed).len(), 1);
}
// Only the owner of something can ante it, from wherever it is. [CR 407.4]
#[test]
fn anteing_an_object() {
    let s = scene().hand(A, "3 Bet").battlefield(A, "Memnite").battlefield(B, "Hill Giant");
    let mut s = s.battlefield(A, "Watcher").start(A, PrecombatMain);
    s.cast_at(A, "Bet", "Hill Giant").resolve();
    assert_eq!((ante(&s), s.stack().len()), (vec![], 0));
    s.cast_at(A, "Bet", "Memnite").resolve();
    assert_eq!((ante(&s), s.stack().len()), (vec![owned(A, "Memnite")], 1));
    s.resolve();
    assert_eq!(s.life(A), 21);
    // It is a new object without a controller. [CR 109.4, 400.7]
    let o = s.game.object(s.game.zone(Zone::Ante, A)[0]).unwrap();
    assert_eq!((o.controller, o.tapped), (None, false));
}
#[test]
fn cards_that_ante() {
    let s = scene().hand(A, "Contract from Below; Demonic Attorney; 2 Memnite");
    let mut s = s.battlefield(A, "4 Swamp").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Contract from Below");
    assert_eq!((ante(&s), s.names(A, Zone::Hand).len()), (vec![owned(A, "Wastes")], 7));
    assert_eq!(s.names(A, Zone::Graveyard).len(), 4);
    let mut s =
        scene().hand(A, "Demonic Attorney").battlefield(A, "3 Swamp").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Demonic Attorney");
    assert_eq!(ante(&s), [owned(A, "Wastes"), owned(B, "Wastes")]);
    // Rebirth asks everybody.
    let s = scene().hand(A, "Rebirth").battlefield(A, "6 Forest").life(A, 3).life(B, 5);
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Rebirth").pass().pass();
    s.answer(Answer::YesNo(false)).answer(Answer::YesNo(true));
    assert_eq!((ante(&s), s.life(A), s.life(B)), (vec![owned(B, "Wastes")], 3, 20));
}
// [CR 407.4]
#[test]
fn jeweled_bird() {
    let s = scene().ante(A, "Memnite").ante(B, "Hill Giant").battlefield(A, "Jeweled Bird");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Jeweled Bird").resolve();
    assert_eq!(ante(&s), [owned(B, "Hill Giant"), owned(A, "Jeweled Bird")]);
    assert_eq!(
        (s.names(A, Zone::Graveyard), s.names(A, Zone::Hand).len()),
        (vec!["Memnite".into()], 1)
    );
    // Somebody else's can't be anted.
    let steal = r#"[(name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Artifact)])], effects: [Lasting(what: Target(0), does: [Control(You)], until: Forever)])])]"#;
    let s = scene().define(steal).ante(B, "Memnite").battlefield(A, "Jeweled Bird");
    let s = s.hand(B, "Steal");
    let mut s = s.start(B, PrecombatMain);
    s.cast_at(B, "Steal", "Jeweled Bird").resolve();
    s.to_turn(A, PrecombatMain).to_turn(B, PrecombatMain);
    s.activate("Jeweled Bird").resolve();
    assert_eq!(
        (ante(&s), s.names(B, Zone::Graveyard)),
        (vec![owned(B, "Memnite")], vec!["Steal".into()])
    );
}
// Cards change their owners, for good. [CR 108.3, 407.3]
#[test]
fn changing_owners() {
    let s = scene().ante(B, "Hill Giant").hand(A, "Darkpact").battlefield(A, "3 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Darkpact", "Hill Giant").resolve();
    assert_eq!(ante(&s), [owned(A, "Wastes")]);
    assert_eq!(s.names(A, Zone::Library).last().unwrap(), "Hill Giant");
    s.to_turn(B, Upkeep).to_turn(A, PrecombatMain);
    assert_eq!(s.names(A, Zone::Hand), ["Hill Giant"]);
    // Bronze Tablet: either nothing changes but where the Tablet is, or both cards do.
    for pays in [true, false] {
        let s = scene().battlefield(A, "Bronze Tablet; 4 Wastes").battlefield(B, "Hill Giant");
        let mut s = s.start(A, PrecombatMain);
        s.activate("Bronze Tablet");
        s.target(&["Hill Giant"]).pay().pass().pass();
        s.answer(Answer::YesNo(pays));
        if pays {
            assert_eq!(
                (s.life(B), s.names(A, Zone::Graveyard)),
                (10, vec!["Bronze Tablet".into()])
            );
            assert_eq!(s.names(B, Zone::Exile), ["Hill Giant"]);
        } else {
            assert_eq!((s.life(B), s.names(B, Zone::Exile)), (20, vec!["Bronze Tablet".into()]));
            assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
        }
    }
    for pays in [true, false] {
        let s = scene().battlefield(A, "Tempest Efreet").hand(B, "Memnite");
        let mut s = s.start(A, PrecombatMain);
        s.activate("Tempest Efreet").target(&["B"]).pass().pass();
        s.answer(Answer::YesNo(pays));
        let (hands, graves) =
            ([A, B].map(|p| s.names(p, Zone::Hand)), [A, B].map(|p| s.names(p, Zone::Graveyard)));
        let one = |name: &str| vec![name.to_string()];
        if pays {
            assert_eq!(
                (hands, graves),
                ([vec![], one("Memnite")], [one("Tempest Efreet"), vec![]])
            );
        } else {
            assert_eq!(
                (hands, graves),
                ([one("Memnite"), vec![]], [vec![], one("Tempest Efreet")])
            );
        }
    }
    // The Efreet is put there from anywhere.
    let take = r#"[(name: "Take", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [In(Graveyard)])], effects: [Move(what: Target(0), to: Exile)])])]"#;
    let s = scene().define(take).battlefield(A, "Tempest Efreet").hand(B, "Memnite; Take");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Tempest Efreet").target(&["B"]).pass();
    s.cast_at(B, "Take", "Tempest Efreet").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Tempest Efreet"]);
    s.pass().pass().answer(Answer::YesNo(false));
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Take", "Tempest Efreet"]);
}
// A subgame is played for ante as well, and its winner keeps what they have won. In a restarted game,
// everybody antes anew. [CR 407.2, 728.2, 730.2, 730.5]
#[test]
fn other_games_for_ante() {
    let s = scene().ante(A, "Memnite").ante(B, "Hill Giant").hand(A, "Smaller Game");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Smaller Game").pass().pass();
    assert_eq!(s.decision().reason, Reason::Mulligan);
    assert_eq!(ante(&s).len(), 2);
    assert!(ante(&s).iter().all(|(name, _)| name == "Wastes"));
    s.game.concede(B);
    s.game.run();
    assert_eq!(ante(&s), [owned(A, "Memnite"), owned(B, "Hill Giant")]);
    assert_eq!([A, B].map(|p| s.names(p, Zone::Library).len()), [21, 19]);

    let s = scene().ante(A, "Memnite").ante(B, "Hill Giant").hand(A, "Start Over");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Start Over").pass().pass().expects(A, Reason::Mulligan);
    assert_eq!(ante(&s).len(), 2);
    // Each has 21 other cards, or 22.
    assert_eq!([A, B].map(|p| s.names(p, Zone::Library).len()), [14, 13]);
}

// ---- Objects in the command zone ----

// What is put into the command zone from there is a new object. [CR 400.10]
#[test]
fn from_the_command_zone_to_the_command_zone() {
    let s = Scenario::of_with(2, |c| c.commander = Some(CommanderGame::Commander));
    let s = s.define(CARDS).commander(A, "Isamaru, Hound of Konda").hand(A, "Again");
    let mut s = s.start(A, PrecombatMain);
    let old = s.game.command().to_vec();
    s.cast_and_resolve(A, "Again");
    let new = s.game.command().to_vec();
    assert_eq!((old.len(), new.len()), (1, 1));
    assert_ne!(old, new);
    assert_eq!(s.names(A, Zone::Command), ["Isamaru, Hound of Konda"]);
}

// ---- Before the game ----

// The players may reveal such a card before they shuffle, and exile cards that aren't in their deck.
// The other ability finds those exiled for any card with this name. [CR 607.2n]
#[test]
fn cards_set_aside_before_the_game() {
    let s = Scenario::with(|c| c.auto_forced = false).library(A, "2 Arcane Savant; 5 Forest");
    let s = s.library(B, "7 Forest").sideboard(A, "Lightning Bolt; Divination; Memnite");
    let mut s = s.new_game();
    s.expects(A, Reason::RevealFromDeck);
    assert_eq!(s.name(s.decision().about.unwrap()), "Arcane Savant");
    s.answer(Answer::YesNo(true)).expects(A, Reason::SetAside);
    assert_eq!(s.candidates().len(), 2);
    s.select(&["Divination"]);
    // B has seen the card.
    let shown = |e: &&Event| matches!(e, Event::Reveal { .. });
    assert_eq!(s.batches().flatten().filter(shown).count(), 1);
    s.expects(A, Reason::RevealFromDeck).answer(Answer::YesNo(true));
    s.expects(A, Reason::SetAside).select(&["Lightning Bolt"]);
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, false);
    assert_eq!(s.names(A, Zone::Exile), ["Divination", "Lightning Bolt"]);
    assert_eq!(s.game.observe(B).exile.len(), 2);
    // Or not.
    let s = Scenario::with(|c| c.auto_forced = false).library(A, "Arcane Savant; 6 Forest");
    let mut s = s.library(B, "7 Forest").sideboard(A, "Lightning Bolt").new_game();
    s.yes_no(A, Reason::RevealFromDeck, false).expects(A, Reason::Mulligan);
    // There have to be enough of them.
    let s = Scenario::with(|c| c.auto_forced = false).library(A, "Volatile Chimera; 6 Forest");
    let s = s.library(B, "7 Forest").sideboard(A, "2 Memnite; Lightning Bolt");
    s.new_game().expects(A, Reason::Mulligan);
}
/// A game in which A begins, and has all of their deck in their hand, with this card among it. It is on
/// the battlefield now, and these cards have been set aside for it.
fn with_set_aside(card: &str, those: &str) -> Play {
    let s = Scenario::of_with(2, |c| c.first = First::Player(A)).define(CARDS);
    let deck = format!("{card}; Cheat; 5 Forest");
    let s = s.library(A, &deck).library(B, "20 Forest").sideboard(A, those);
    let mut s = s.new_game();
    s.answer(Answer::YesNo(true));
    if s.decision().reason == Reason::SetAside {
        let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
        s.answer(Answer::Select(from));
    }
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, false);
    s.to(PrecombatMain).cast(A, "Cheat").resolve();
    s
}
// [CR 607.2n]
#[test]
fn what_is_done_with_them() {
    // A copy is cast, and the card stays where it is.
    let mut s = with_set_aside("Arcane Savant", "Divination");
    s.pass().pass().select(&["Divination"]);
    s.expects(A, Reason::CastNow).select(&["Divination"]);
    assert_eq!(s.stack(), ["Divination"]);
    let before = s.names(A, Zone::Hand).len();
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), before); // There is no card left to draw.
    assert_eq!(s.names(A, Zone::Exile), ["Divination"]);
    let mut s = with_set_aside("Caller of the Untamed", "Memnite");
    s.activate("Caller of the Untamed").answer(Answer::Number(0)).pass().pass();
    s.select(&["Memnite"]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Caller of the Untamed", "Memnite"]);
    let mut s = with_set_aside("Volatile Chimera", "Hill Giant; Craw Wurm; Runeclaw Bear");
    let id = s.permanent("Volatile Chimera");
    s.activate("Volatile Chimera").pay().resolve();
    let c = s.game.chars(id).clone();
    assert!(["Hill Giant", "Craw Wurm", "Runeclaw Bear"].contains(&&*c.name));
    assert_eq!(c.abilities.len(), 2); // This one, and haste.
    // Exiled in another way, a card doesn't count.
    let s =
        Scenario::new().battlefield(A, "5 Island").hand(A, "Arcane Savant").exile(A, "Divination");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Arcane Savant").resolve();
    assert!(s.names(A, Zone::Hand).is_empty());
}

// ---- Notes ----

// [CR 905.2b]
#[test]
fn numbers_noted_in_a_draft() {
    let s = Scenario::new().notes(A, "Lurking Automaton", "2; 5").notes(A, "Garbage Fire", "3");
    let s = s.notes(B, "Lurking Automaton", "9").battlefield(A, "8 Mountain");
    let s = s.hand(A, "Lurking Automaton; Garbage Fire").battlefield(B, "Hill Giant");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Lurking Automaton");
    assert_eq!(s.game.chars(s.permanent("Lurking Automaton")).power, Some(5));
    s.cast_at(A, "Garbage Fire", "Hill Giant").resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant"]);
    // Everybody can look them up.
    let notes = &s.game.observe(B).players[0].notes;
    let first = DraftNote { card: "Lurking Automaton".into(), noted: Noted::Number(2) };
    assert_eq!((notes.len(), &notes[0]), (3, &first));
}
// [CR 905.2b]
#[test]
fn words_noted_in_a_draft() {
    // Colors.
    let s = Scenario::new().notes(A, "Regicide", "Red; Green; Black").hand(A, "Regicide");
    let s =
        s.battlefield(A, "Swamp").battlefield(B, "Hill Giant; Memnite; Wind Drake; Runeclaw Bear");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Regicide").expects(A, Reason::Targets);
    let mut names: Vec<_> = s.candidates();
    names.sort();
    assert_eq!(names, ["Hill Giant", "Runeclaw Bear"]);
    // Names. The Banneret itself doesn't need to have one of them, but is only as good as they are.
    let s = Scenario::new().notes(A, "Noble Banneret", "Memnite").define(CARDS);
    let s = s.battlefield(A, "Noble Banneret; Memnite; Rogue").battlefield(B, "Memnite");
    let s = s.start(A, PrecombatMain);
    let power = |s: &Play, name: &str| s.game.chars(s.permanent(name)).power.unwrap();
    assert_eq!(
        ["Noble Banneret", "A's Memnite", "Rogue", "B's Memnite"].map(|n| power(&s, n)),
        [4, 2, 1, 1]
    );
    let s = Scenario::new().notes(A, "Noble Banneret", "Craw Wurm");
    let s = s.battlefield(A, "Noble Banneret; Memnite").start(A, PrecombatMain);
    assert_eq!(["Noble Banneret", "Memnite"].map(|n| power(&s, n)), [3, 1]);
    // Creature types.
    let s = Scenario::new().notes(A, "Paliano Vanguard", "Construct; Human");
    let s = s.battlefield(A, "Paliano Vanguard; Memnite; Hill Giant").start(A, PrecombatMain);
    let now = ["Paliano Vanguard", "Memnite", "Hill Giant"].map(|n| power(&s, n));
    assert_eq!(now, [2, 2, 3]);
    // A name to look for.
    let s = Scenario::new().notes(A, "Smuggler Captain", "Memnite").library(A, "Forest; Memnite");
    let s = s.hand(A, "Smuggler Captain").battlefield(A, "4 Swamp");
    let mut s = s.start(A, PrecombatMain);
    s.cast_and_resolve(A, "Smuggler Captain").pass().pass();
    s.answer(Answer::YesNo(true)).select(&["Memnite"]);
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
}
