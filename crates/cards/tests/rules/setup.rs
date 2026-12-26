use mtg_cards::scenario::*;

const DECK: &str = "20 Forest; 20 Runeclaw Bear";

fn new_game(change: impl FnOnce(&mut Config)) -> Play {
    Scenario::with(change).library(A, DECK).library(B, DECK).new_game()
}
fn sizes(s: &Play, p: PlayerId) -> (usize, usize) {
    (s.names(p, Zone::Library).len(), s.names(p, Zone::Hand).len())
}

// [CR 103.1, 103.8, 102.1]
#[test]
fn chosen_player_takes_the_first_turn() {
    let mut s = new_game(|c| c.first = First::Chooser(B));
    s.expects(B, Reason::StartingPlayer);
    assert_eq!(s.options(), [Choice::Player(B), Choice::Player(A)]);
    s.choose(Choice::Player(A));
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, false);
    s.expects(A, Reason::Priority);
    assert_eq!(s.game.turn().active, A);
    assert_eq!(s.game.turn().number, 1);
    s.to_turn(B, Step::Upkeep);
    assert_eq!(s.game.turn().number, 2);
}

// [CR 103.1]
#[test]
fn either_player_may_be_picked_to_choose() {
    let who = |seed| {
        let s = new_game(|c| (c.first, c.seed) = (First::RandomChooser, seed));
        s.decision().player
    };
    let seen: Vec<_> = (0..20).map(who).collect();
    assert!(seen.contains(&A) && seen.contains(&B));
}

// [CR 103.3, 103.4, 103.5, 119.1, 402.1, 401.1, 400.1, 403.1]
#[test]
fn opening_hands_and_life() {
    let s = new_game(|_| {});
    for p in [A, B] {
        assert_eq!(s.life(p), 20);
        assert_eq!(sizes(&s, p), (33, 7));
        assert!(s.names(p, Zone::Graveyard).is_empty());
    }
    assert!(s.game.battlefield().is_empty() && s.game.stack().is_empty());
    // Shuffled: not in the order given, and each player's differently.
    let order = |p| [s.names(p, Zone::Library), s.names(p, Zone::Hand)].concat();
    let sorted = |p| {
        let mut v = order(p);
        v.sort();
        v
    };
    let mut as_given = vec!["Forest"; 20];
    as_given.extend(["Runeclaw Bear"; 20]);
    let top_first: Vec<_> = order(A).into_iter().rev().collect();
    assert_ne!(top_first, as_given);
    assert_ne!(order(A), order(B));
    assert_eq!(sorted(A).iter().filter(|n| *n == "Forest").count(), 20);
}

// Declarations go in turn order, then the mulligans are taken together, and only
// those who took one declare again.
// [CR 103.5]
#[test]
fn mulligans_go_in_rounds() {
    let mut s = new_game(|c| c.first = First::Player(B));
    let first_hand = s.names(B, Zone::Hand);
    s.yes_no(B, Reason::Mulligan, true);
    // B's hand is untouched while A decides.
    assert_eq!(s.names(B, Zone::Hand), first_hand);
    s.yes_no(A, Reason::Mulligan, true);

    // Both have seven new cards; each puts one on the bottom.
    s.expects(B, Reason::MulliganBottom);
    assert_eq!((sizes(&s, B), sizes(&s, A)), ((33, 7), (33, 7)));
    let bottom = |s: &mut Play, n: usize| {
        let Kind::Select { from, min, max, ordered } = s.decision().kind.clone() else { panic!() };
        assert_eq!((min, max, ordered), (n, n, true));
        s.refuses(Answer::Select(from[..n - 1].to_vec()));
        let mut twice = from[..n].to_vec();
        twice[n - 1] = twice[0];
        if n > 1 {
            s.refuses(Answer::Select(twice));
        }
        let names: Vec<_> = from[..n].iter().map(|o| s.name(o.object().unwrap())).collect();
        s.answer(Answer::Select(from[..n].to_vec()));
        names
    };
    let put = bottom(&mut s, 1);
    assert_eq!(s.names(B, Zone::Library)[..1], put);
    s.expects(A, Reason::MulliganBottom);
    bottom(&mut s, 1);
    assert_eq!((sizes(&s, B), sizes(&s, A)), ((34, 6), (34, 6)));

    // Second round: A keeps, B goes on alone.
    s.yes_no(B, Reason::Mulligan, true).yes_no(A, Reason::Mulligan, false);
    s.expects(B, Reason::MulliganBottom);
    assert_eq!(sizes(&s, B), (33, 7));
    let put = bottom(&mut s, 2);
    // Listed highest first, so the last one listed is at the very bottom.
    assert_eq!(s.names(B, Zone::Library)[..2], [put[1].clone(), put[0].clone()]);
    assert_eq!(sizes(&s, B), (35, 5));
    assert_eq!(sizes(&s, A), (34, 6), "A kept and is not involved");
    s.yes_no(B, Reason::Mulligan, false);
    s.expects(B, Reason::Priority);
}

// The old hand is shuffled in before the new one is drawn. Were it put on top, or
// drawn from an unshuffled library, the new hand would be predictable.
// [CR 103.5]
#[test]
fn a_mulligan_gives_a_random_new_hand() {
    let each = "Plains; Island; Swamp; Mountain; Forest; Memnite; Alpha Myr; Hill Giant; \
        Gray Ogre; Coral Eel; Watchwolf; Craw Wurm; Goblin Piker; Glory Seeker";
    // 14 different cards, 7 in hand. A card is drawn again half of the time.
    let mut again = 0;
    for seed in 0..200 {
        let mut s = Scenario::with(|c| c.seed = seed).library(A, each).library(B, each).new_game();
        let old = s.names(A, Zone::Hand);
        s.yes_no(A, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
        let new = s.names(A, Zone::Hand);
        again += new.iter().filter(|c| old.contains(c)).count();
    }
    // Expected 700; the standard deviation is about 19.
    assert!((600..=800).contains(&again), "{again}");
}

// "A player can take mulligans until their opening hand would be zero cards."
// [CR 103.5]
#[test]
fn no_mulligan_below_zero_cards() {
    let mut s = new_game(|c| c.hand_size = 2);
    for n in 1..=2 {
        s.yes_no(A, Reason::Mulligan, true);
        if n == 1 {
            s.yes_no(B, Reason::Mulligan, false);
        }
        s.expects(A, Reason::MulliganBottom);
        let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
        s.answer(Answer::Select(from[..n].to_vec()));
        assert_eq!(sizes(&s, A).1, 2 - n);
    }
    // Not asked again.
    s.expects(A, Reason::Priority);
}

// [CR 103.8a, 500.11]
#[test]
fn first_player_skips_their_first_draw_step() {
    let mut s = new_game(|_| {});
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, false);
    s.to(Step::PrecombatMain);
    assert_eq!(sizes(&s, A).1, 7);
    assert!(!s.steps().contains(&Step::Draw));
    s.to_turn(B, Step::Draw);
    assert_eq!(sizes(&s, B).1, 8);
    s.to(Step::Cleanup);
    s.expects(B, Reason::HandSize);
}

// [CR 400.2, 401.2, 401.3, 402.3]
#[test]
fn hidden_zones_are_hidden() {
    let s = new_game(|_| {});
    let o = s.game.observe(A);
    let hand: Vec<_> = o.players[0].hand.iter().map(|c| c.chars.name.to_string()).collect();
    assert_eq!(hand, s.names(A, Zone::Hand));
    assert_eq!((o.players[1].hand_size, o.players[1].library_size), (7, 33));
    let b = s.game.observe(B);
    let hand: Vec<_> = b.players[1].hand.iter().map(|c| c.chars.name.to_string()).collect();
    assert_eq!(hand, s.names(B, Zone::Hand));
    assert!(b.players[0].hand.is_empty());
    assert!(o.players[1].hand.is_empty());
    assert!(o.players.iter().all(|p| p.library.is_empty()));
}

// [CR 400.2, 404.2, 405.1]
#[test]
fn public_zones_are_public() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .graveyard(A, "Craw Wurm; Island")
        .battlefield(A, "Hill Giant (tapped)")
        .start(A, Step::PrecombatMain);
    s.cast(A, "Memnite");
    let o = s.game.observe(B);
    let names = |v: &[mtg_engine::observe::ObjectView]| {
        v.iter().map(|c| c.chars.name.to_string()).collect::<Vec<_>>()
    };
    assert_eq!(names(&o.players[0].graveyard), ["Craw Wurm", "Island"]);
    assert_eq!(names(&o.stack), ["Memnite"]);
    assert_eq!(names(&o.battlefield), ["Hill Giant"]);
    assert!(o.battlefield[0].tapped);
}

// Cards put on the bottom are known to the player who put them there, and only
// until the library is shuffled.
// [CR 103.5, 401.2]
#[test]
fn bottomed_cards_are_remembered() {
    let mut s = new_game(|_| {});
    s.yes_no(A, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
    let Kind::Select { from, .. } = s.decision().kind.clone() else { panic!() };
    let name = s.name(from[3].object().unwrap());
    s.answer(Answer::Select(vec![from[3]]));
    let seen = |s: &Play, p| {
        let known = s.game.observe(p).players[0].library.clone();
        known.iter().map(|(i, c)| (*i, c.chars.name.to_string())).collect::<Vec<_>>()
    };
    assert_eq!(seen(&s, A), [(33, name)]);
    assert_eq!(seen(&s, B), []);
    s.yes_no(A, Reason::Mulligan, true);
    assert_eq!(seen(&s, A), []);
}

// ---- Opening hands ----

// The starting player takes any such actions first, in any order, each once.
// [CR 103.6, 103.6a, 103.6b, 101.4e]
#[test]
fn actions_with_cards_from_the_opening_hand() {
    let hand = "Leyline of Anticipation; Chancellor of the Tangle; 5 Forest";
    let mut s =
        Scenario::with(|c| c.first = First::Player(B)).library(A, hand).library(B, hand).new_game();
    s.yes_no(B, Reason::Mulligan, false).yes_no(A, Reason::Mulligan, false);
    s.expects(B, Reason::OpeningHand);
    let pick = |s: &Play, name: &str| {
        let named = |c: &&Choice| match c {
            Choice::OpeningHand { obj, .. } => s.name(*obj) == name,
            _ => false,
        };
        s.options().iter().find(named).copied()
    };
    let c = pick(&s, "Chancellor of the Tangle").unwrap();
    s.choose(c);
    assert_eq!(s.game.observe(A).players[1].hand.len(), 1, "revealed");
    assert_eq!(pick(&s, "Chancellor of the Tangle"), None);
    let c = pick(&s, "Leyline of Anticipation").unwrap();
    s.choose(c);
    assert_eq!(s.names(B, Zone::Battlefield), ["Leyline of Anticipation"]);
    s.expects(A, Reason::OpeningHand).choose(Choice::Done);
    s.expects(B, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    // "At the beginning of your first main phase, add {G}."
    s.to(Step::PrecombatMain);
    assert_eq!(s.stack(), ["Chancellor of the Tangle ability"]);
    s.resolve();
    assert_eq!(s.mana(B), [ManaType::Green]);
}

// Not by a player without any, and only once the game has begun can it be used.
// [CR 103.6, 601.3b]
#[test]
fn a_leyline() {
    let mut s = Scenario::new()
        .hand(A, "Chancellor of the Tangle; Memnite")
        .battlefield(A, "Leyline of Anticipation")
        .library(A, "Forest")
        .library(B, "Forest")
        .start(B, Step::Upkeep);
    s.priority(A);
    assert!(s.offers("Memnite"));
    s.to_turn(A, Step::PrecombatMain);
    assert!(s.stack().is_empty());
}
