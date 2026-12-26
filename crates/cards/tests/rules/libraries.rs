//! Searching, shuffling, revealing, milling, and playing cards from elsewhere.
//! CR 401, 701.17, 701.20, 701.23, 701.24.

use Step::*;
use mtg_cards::scenario::*;

fn sees(s: &Play, viewer: PlayerId, whose: PlayerId) -> Vec<(u32, String)> {
    let view = s.game.observe(viewer);
    let known = &view.players[whose.index()].library;
    known.iter().map(|(i, c)| (*i as u32, c.chars.name.to_string())).collect()
}
fn hand_seen(s: &Play, viewer: PlayerId, whose: PlayerId) -> Vec<String> {
    let view = s.game.observe(viewer);
    view.players[whose.index()].hand.iter().map(|c| c.chars.name.to_string()).collect()
}
fn shuffled(s: &Play) -> Vec<PlayerId> {
    let all = s.batches().flatten().filter_map(|e| match e {
        Event::Shuffle { player, .. } => Some(*player),
        _ => None,
    });
    all.collect()
}

// ---- Searching ----

// They see the whole library, find what fits, and don't have to.
// [CR 701.23a, 701.23b, 701.24a, 701.23]
#[test]
fn searching_for_a_basic_land() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Rampant Growth")
            .battlefield(A, "2 Forest")
            .library(A, "Swamp; Memnite; Evolving Wilds; Island")
            .start(A, PrecombatMain);
        s.cast(A, "Rampant Growth").pass().pass().expects(A, Reason::Search);
        assert_eq!(sees(&s, A, A).len(), 4);
        assert_eq!(sees(&s, B, A).len(), 0);
        s
    };
    let mut s = start();
    let mut c = s.candidates();
    c.sort();
    assert_eq!(c, ["Island", "Swamp"]);
    s.select(&["Swamp"]);
    assert!(s.tapped("Swamp"));
    assert_eq!(s.names(A, Zone::Library).len(), 3);
    assert_eq!(sees(&s, A, A), [], "it has been shuffled");
    let mut s = start();
    s.select(&[]);
    assert_eq!(s.names(A, Zone::Library).len(), 4);
    assert_eq!(shuffled(&s), [A]);
}

// Simply "a card" has to be found, if there is one. [CR 701.23d, 701.23e]
#[test]
fn searching_for_any_card() {
    let start = |library| {
        let mut s = Scenario::new()
            .hand(A, "Diabolic Tutor")
            .battlefield(A, "4 Swamp")
            .library(A, library)
            .start(A, PrecombatMain);
        s.cast(A, "Diabolic Tutor").pass().pass();
        s
    };
    let mut s = start("Memnite; Island");
    s.expects(A, Reason::Search).refuses(Answer::Select(vec![]));
    s.select(&["Memnite"]);
    assert_eq!(s.names(A, Zone::Hand), ["Memnite"]);
    assert_eq!(hand_seen(&s, B, A), [""; 0], "not revealed");
    let mut s = start("");
    s.expects(A, Reason::Priority);
    assert_eq!(shuffled(&s), [A], "empty or not");
}

// The opponent can follow a card that was revealed. [CR 701.20a, 701.23e]
#[test]
fn a_found_card_revealed() {
    let mut s = Scenario::new()
        .hand(A, "Lay of the Land; Memnite")
        .battlefield(A, "Forest")
        .library(A, "Swamp; Island")
        .start(A, PrecombatMain);
    s.cast(A, "Lay of the Land").pass().pass().select(&["Swamp"]);
    assert_eq!(hand_seen(&s, B, A), ["Swamp"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
}

// The library is shuffled except for the card found. Only a revealed card is known
// to everybody. [CR 701.24b, 701.20d]
#[test]
fn shuffled_except_for_one() {
    let start = |spell: &str, land| {
        let mut s = Scenario::new()
            .hand(A, spell)
            .battlefield(A, land)
            .library(A, "Memnite; 8 Forest; Island")
            .start(A, PrecombatMain);
        s.cast(A, spell).pass().pass().select(&["Memnite"]);
        assert_eq!(s.names(A, Zone::Library).len(), 10);
        s
    };
    let s = start("Worldly Tutor", "Forest");
    assert_eq!(sees(&s, A, A), [(0, "Memnite".into())]);
    assert_eq!(sees(&s, B, A), [(0, "Memnite".into())]);
    let s = start("Vampiric Tutor", "Swamp");
    assert_eq!(s.life(A), 18);
    assert_eq!(sees(&s, A, A), [(0, "Memnite".into())]);
    assert_eq!(sees(&s, B, A), []);
}

// Another player's library. [CR 701.23a, 110.2a]
#[test]
fn searching_an_opponents_library() {
    let mut s = Scenario::new()
        .hand(A, "Bribery; Extract")
        .battlefield(A, "6 Island; Cosi's Trickster")
        .battlefield(B, "Cosi's Trickster")
        .library(B, "Memnite; Forest; Shock")
        .start(A, PrecombatMain);
    s.cast_at(A, "Bribery", "B").pass().pass().expects(A, Reason::Search);
    assert_eq!(s.candidates(), ["Memnite"]);
    s.select(&["Memnite"]);
    let memnite = s.permanent("Memnite");
    assert_eq!(s.game.object(memnite).unwrap().controller, Some(A));
    assert_eq!(s.game.object(memnite).unwrap().owner, B);
    // B shuffled, so only the ability of A's creature triggers.
    assert_eq!(s.stack(), ["Cosi's Trickster ability"]);
    s.pass().pass().yes_no(A, Reason::May, true);
    s.cast_at(A, "Extract", "B").pass().pass().select(&["Forest"]);
    assert_eq!(s.names(B, Zone::Exile), ["Forest"]);
}

// What is in a public zone has to be found. [CR 701.23b, 701.23b#1]
#[test]
fn splinter() {
    let mut s = Scenario::new()
        .hand(A, "Splinter")
        .battlefield(A, "4 Forest")
        .battlefield(B, "Howling Mine; Sol Ring")
        .graveyard(B, "Howling Mine; Forest")
        .library(B, "2 Howling Mine; Forest")
        .start(A, PrecombatMain);
    s.cast_at(A, "Splinter", "Howling Mine").pass().pass().expects(A, Reason::Search);
    assert_eq!(s.candidates(), ["Howling Mine", "Howling Mine"]);
    let mut other = s.clone();
    other.select(&[]);
    assert_eq!(other.names(B, Zone::Exile).len(), 2);
    assert_eq!(other.names(B, Zone::Graveyard), ["Forest"]);
    s.select(&["Howling Mine", "Howling Mine#2"]);
    assert_eq!(s.names(B, Zone::Exile).len(), 4);
    assert_eq!(s.names(B, Zone::Library), ["Forest"]);
}

// Each player decides, in turn, then they look at the same time and find in turn.
// Those who didn't search don't shuffle. [CR 701.23i, 101.4, 603.5]
#[test]
fn everybody_searches() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Shock")
            .battlefield(A, "Mountain; Veteran Explorer")
            .library(A, "3 Forest")
            .library(B, "Island; Swamp; Memnite")
            .start(A, PrecombatMain);
        s.cast_at(A, "Shock", "Veteran Explorer").resolve().pass().pass();
        s
    };
    let mut s = start();
    s.yes_no(A, Reason::May, true).yes_no(B, Reason::May, true);
    s.expects(A, Reason::Search);
    assert_eq!(sees(&s, B, B).len(), 3, "both are looking");
    s.select(&["Forest", "Forest#2"]);
    s.expects(B, Reason::Search).select(&["Swamp"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Swamp"]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Mountain", "Forest", "Forest"]);
    assert!(!s.tapped("Swamp"));
    assert_eq!(shuffled(&s), [A, B]);
    let mut s = start();
    s.yes_no(A, Reason::May, false).yes_no(B, Reason::May, true);
    s.expects(B, Reason::Search).select(&[]);
    assert_eq!(shuffled(&s), [B]);
}

// ---- Shuffling ----

// The library is shuffled even if nothing is put into it, or if it is empty.
// [CR 701.24c, 701.24d, 701.24d#1, 701.24e]
#[test]
fn shuffled_with_nothing() {
    let start = |targets: &[&str]| {
        let mut s = Scenario::new()
            .hand(A, "Loaming Shaman")
            .battlefield(A, "3 Forest; Cosi's Trickster")
            .graveyard(B, "Memnite; Shock; Island")
            .start(A, PrecombatMain);
        s.cast(A, "Loaming Shaman").pass().pass();
        s.target(&["B"]).target(targets).pass().pass();
        assert_eq!(s.stack(), ["Cosi's Trickster ability"]);
        assert_eq!(s.names(B, Zone::Library).len(), targets.len());
        assert_eq!(sees(&s, B, B).len(), 0);
    };
    start(&[]);
    start(&["Memnite", "Island"]);
}

// Timetwister itself is still on the stack. [CR 608.2n, 701.24a, 400.12]
#[test]
fn timetwister() {
    let mut s = Scenario::new()
        .hand(A, "Timetwister; Memnite")
        .hand(B, "Shock")
        .graveyard(A, "2 Island")
        .graveyard(B, "3 Mountain")
        .battlefield(A, "3 Island")
        .library(A, "6 Forest")
        .library(B, "6 Forest")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Timetwister");
    assert_eq!(s.names(A, Zone::Graveyard), ["Timetwister"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    assert_eq!(s.names(A, Zone::Library).len(), 2);
    assert_eq!(s.names(B, Zone::Hand).len(), 7);
    assert_eq!(s.names(B, Zone::Library).len(), 3);
}

// ---- Milling ----

// As many as there are; it isn't drawing. [CR 701.17a, 701.17b, 404.3]
#[test]
fn milling() {
    let mut s = Scenario::new()
        .battlefield(A, "Millstone; 2 Island")
        .library(B, "Forest")
        .start(A, PrecombatMain);
    s.activate("Millstone").target(&["B"]).pay().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Forest"]);
    assert!(s.result().is_none());
    let mut s = Scenario::new()
        .battlefield(A, "Millstone; 2 Island")
        .library(B, "Shock; Forest; Memnite")
        .start(A, PrecombatMain);
    s.activate("Millstone").target(&["B"]).pay().pass().pass();
    s.expects(B, Reason::GraveyardOrder);
    assert_eq!(s.names(B, Zone::Library), ["Memnite", "Forest", "Shock"], "not yet");
    let v = s.candidates();
    assert_eq!(v.len(), 2);
    assert!(!v.contains(&"Memnite".to_string()));
}

// Its cost moves a card from a library, so this isn't a mana ability. It can't be
// activated with an empty library. [CR 605.1a, 701.17b, 118.3]
#[test]
fn deranged_assistant() {
    let start = |library| {
        Scenario::new()
            .hand(A, "Memnite; Sol Ring")
            .battlefield(A, "Deranged Assistant")
            .library(A, library)
            .start(A, PrecombatMain)
    };
    assert!(!start("").can_activate("Deranged Assistant"));
    let mut s = start("2 Forest");
    assert!(!s.offers("Sol Ring"), "no mana ability could pay for it");
    s.activate("Deranged Assistant");
    assert_eq!(s.names(A, Zone::Graveyard), ["Forest"]);
    assert_eq!(s.stack(), ["Deranged Assistant ability"]);
    assert_eq!(s.mana(A), []);
    s.resolve();
    assert_eq!(s.mana(A), [ManaType::Colorless]);
    assert!(s.offers("Sol Ring"));
}

// ---- Seeing cards ----

// Only the player looking sees them, and they stay where they are. What is drawn
// later isn't known. [CR 701.20b, 701.20e, 701.20]
#[test]
fn looking_at_a_hand() {
    let mut s = Scenario::new()
        .hand(A, "Peek")
        .battlefield(A, "Island")
        .hand(B, "Memnite; Shock")
        .library(A, "Forest")
        .library(B, "Plains")
        .start(A, PrecombatMain);
    s.cast_at(A, "Peek", "B").resolve();
    assert_eq!(hand_seen(&s, A, B), ["Memnite", "Shock"]);
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
    assert_eq!(hand_seen(&s, B, A), [""; 0]);
    s.to_turn(B, PrecombatMain);
    assert_eq!(s.names(B, Zone::Hand).len(), 3);
    assert_eq!(hand_seen(&s, A, B), ["Memnite", "Shock"]);
}

// Everybody sees these. The lands go to the hand face up, so to speak.
// [CR 113.3a, 701.20a, 608.2c]
#[test]
fn revealing_cards_from_a_library() {
    let mut s = Scenario::new()
        .hand(A, "Mulch")
        .battlefield(A, "2 Forest")
        .library(A, "Forest; Swamp; Memnite; Island; Plains")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Mulch");
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite", "Mulch"]);
    assert_eq!(s.names(A, Zone::Library), ["Plains"]);
    let mut seen = hand_seen(&s, B, A);
    seen.sort();
    assert_eq!(seen, ["Forest", "Island", "Swamp"]);
}

// [CR 400.2, 701.20c]
#[test]
fn hands_played_revealed() {
    let mut s = Scenario::new()
        .hand(A, "Telepathy; Memnite")
        .battlefield(A, "Island")
        .hand(B, "Shock")
        .library(B, "Plains")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Telepathy");
    assert_eq!(hand_seen(&s, A, B), ["Shock"]);
    assert_eq!(hand_seen(&s, B, A), [""; 0]);
    s.to_turn(B, PrecombatMain);
    assert_eq!(hand_seen(&s, A, B), ["Shock", "Plains"]);
}

// ---- Playing cards from elsewhere ----

// Playing a land that way is an ordinary land play. [CR 305.1, 116.2a, 601.3]
#[test]
fn lands_from_the_graveyard() {
    let mut s = Scenario::new()
        .battlefield(A, "Crucible of Worlds")
        .graveyard(A, "Forest; Island; Memnite")
        .graveyard(B, "Swamp")
        .library(A, "Plains")
        .start(A, Upkeep);
    assert!(!s.offers("Forest"));
    s.to(PrecombatMain);
    assert!(s.offers("Island") && s.offers("Forest"));
    assert!(!s.offers("Memnite") && !s.offers("Swamp"));
    s.play_land(A, "Forest");
    assert_eq!(s.names(A, Zone::Graveyard), ["Island", "Memnite"]);
    assert!(!s.offers("Island"));
}

// [CR 401.5, 701.20]
#[test]
fn the_top_card_revealed() {
    let mut s = Scenario::new()
        .battlefield(A, "Courser of Kruphix")
        .library(A, "Forest; Island; Memnite")
        .start(A, PrecombatMain);
    assert_eq!(sees(&s, B, A), [(0, "Forest".into())]);
    s.play_land(A, "Forest");
    assert_eq!(sees(&s, B, A), [(0, "Island".into())]);
    s.resolve();
    assert_eq!(s.life(A), 21);
    assert!(!s.offers("Island"), "one land each turn");
}

// The next card isn't revealed until the spell has been cast.
// [CR 701.5b, 701.18b, 401.5, 601.2a, 601.2i]
#[test]
fn casting_the_top_card() {
    let mut s = Scenario::new()
        .hand(A, "Forest")
        .battlefield(A, "Future Sight; Mountain")
        .library(A, "Shock; Island; Memnite")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Shock");
    assert_eq!(s.names(A, Zone::Library), ["Memnite", "Island"]);
    assert_eq!(sees(&s, A, A), []);
    s.target(&["B"]);
    assert_eq!(sees(&s, A, A), []);
    s.pay();
    assert_eq!(sees(&s, A, A), [(0, "Island".into())]);
    s.resolve().play_land(A, "Island");
    s.cast_and_resolve(A, "Memnite");
    assert_eq!(s.names(A, Zone::Library).len(), 0);
}

// ---- Casting a card while searching ----

// Like Panglacial Wurm. It is cast with the usual steps and goes on the stack above the
// spell that is still resolving, which then goes on. [CR 608.2g, 113.6e, 701.23a]
#[test]
fn casting_a_card_while_searching() {
    let start = |lands: &str| {
        let mut s = Scenario::new()
            .define(
                r#"[(name: "Wurm", mana_cost: "{2}{G}", types: [Creature], power: 5, toughness: 5,
                    abilities: [CastWhileSearching])]"#,
            )
            .hand(A, "Rampant Growth")
            .library(A, "Forest; Wurm; Swamp")
            .battlefield(A, lands)
            .start(A, PrecombatMain);
        assert!(!s.offers("Wurm"), "it isn't being searched yet");
        s.cast(A, "Rampant Growth").pass().pass();
        s
    };
    let mut s = start("5 Forest");
    s.expects(A, Reason::CastNow);
    assert_eq!(s.candidates(), ["Wurm"]);
    s.select(&["Wurm"]).pay().expects(A, Reason::Search);
    assert_eq!(s.stack(), ["Rampant Growth", "Wurm"]);
    assert_eq!(s.candidates().len(), 2);
    s.select(&["Swamp"]).expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Wurm"]);
    s.resolve();
    assert!(s.names(A, Zone::Battlefield).contains(&"Wurm".into()));
    assert_eq!(s.names(A, Zone::Library), ["Forest"]);
    // They needn't cast it, and can't without the mana.
    let mut s = start("5 Forest");
    s.select(&[]).expects(A, Reason::Search);
    let mut s = start("3 Forest");
    s.expects(A, Reason::Search);
}
