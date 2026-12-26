//! Games with more than two players, and players who leave them. CR 800, 802, 806

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::decision::Reason;

const CARDS: &str = r#"[
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Tax", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      LoseGame(Target(0)),
      MayPay(who: Target(0), cost: [Life(N(1))], then: [GainLife(who: You, amount: N(5))],
        or_else: [GainLife(who: You, amount: N(1))])])]),
  (name: "Verdict", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      LoseGame(Target(0)),
      Choose(who: Target(0), from: [Player], slot: "it"),
      LoseLife(who: Slot("it"), amount: N(3))])]),
  (name: "Until Then", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]), does: [Boost(power: N(1), toughness: N(1))],
      until: NextTurn(You))])]),
  (name: "Crown", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [Take(who: Target(0), title: Monarch)])]),
  (name: "Lucky", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [Take(who: Target(0), title: Initiative)])]),
  (name: "Rift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [LoseLife(who: Players, amount: N(2))])]),
  (name: "Gift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [Opponent], slot: "who"), Delayed(ability: (
      when: Step(step: End, whose: Players),
      body: (effects: [
        Create(who: Slot("who"), token: New(types: [Creature], power: N(1), toughness: N(1))),
        LoseLife(who: Slot("who"), amount: N(1)), Draw(who: Slot("who")),
        Lasting(what: All([Named("Memnite")]), does: [Control(Slot("who"))], until: Forever)])))])]),
  (name: "Host", types: [Artifact], abilities: [
    Triggered(when: Moves(what: [Type(Creature)], from: Battlefield), body: (effects: [
      GainLife(who: You, amount: N(1))]))]),
  (name: "Fort", types: [Creature], power: 0, toughness: 9, abilities: [Keyword(Vigilance)]),
  (name: "Alone", types: [Creature], power: 1, toughness: 1, abilities: [
    Triggered(when: Blocks(what: [This], alone: true), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Free", types: [Creature], power: 1, toughness: 1, abilities: [
    Triggered(when: Unblocked(what: [This]), body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Goat", types: [Creature], power: 1, toughness: 1, abilities: [
    Landwalk([Subtype("Mountain")])]),
  (name: "Wheel", types: [Artifact], abilities: [Named(word: Cycling, cost: [Mana("{0}")])]),
  (name: "Siege", mana_cost: "{0}", types: [Battle], subtypes: ["Siege"], defense: 3),
  (name: "Hand Count", types: [Creature], abilities: [
    Defines([Base(power: Count(Opponents), toughness: N(9))])]),
]"#;

fn scene(n: usize) -> Scenario {
    let mut s = Scenario::of(n).define(CARDS);
    for p in [A, B, C, D].into_iter().take(n) {
        s = s.library(p, "9 Island");
    }
    s
}
/// Everybody passes until what is on top of the stack resolves, up to the first question.
fn begin(s: &mut Play) -> &mut Play {
    let top = *s.game.stack().last().unwrap();
    while s.game.stack().contains(&top) && s.decision().reason == Reason::Priority {
        s.pass();
    }
    s
}
/// This player loses the game to a spell of A's.
fn doom(s: &mut Play, who: &str) {
    s.cast_at(A, "Doom", who).resolve();
}
fn there(s: &Play, name: &str) -> bool {
    s.game.battlefield().iter().any(|o| s.name(*o) == name)
}
fn controller(s: &Play, name: &str) -> PlayerId {
    s.game.object(s.permanent(name)).unwrap().controller.unwrap()
}

// ---- A game that goes on ----

// [CR 800.4, 104.5, 104.2a, 102.1, 806.1]
#[test]
fn the_last_one_in_the_game_wins() {
    let mut s = scene(3).hand(A, "2 Doom").start(A, PrecombatMain);
    doom(&mut s, "B");
    assert_eq!(s.game.result(), None);
    assert_eq!(s.game.player(B).lost, Some(LossReason::Effect));
    // The turn passes over B. [CR 800.4k]
    s.to_turn(C, Upkeep).to_turn(A, Upkeep);
    doom(&mut s, "C");
    assert_eq!(s.result(), Some(&GameResult::Win(A)));
}

// All of them at once is a draw. [CR 104.4a]
#[test]
fn everybody_at_once() {
    let s = scene(3).life(B, 2).life(C, 1).life(A, 2).hand(A, "Rift");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Rift").resolve();
    assert_eq!(s.result(), Some(&GameResult::Draw));
}

// ---- What they own and what they control ----

// Mind Control. [CR 800.4a#1]
#[test]
fn mind_control() {
    for (who, stays) in [("A", true), ("B", false)] {
        let s = scene(3).battlefield(B, "Assault Griffin");
        let s = s.battlefield(A, "Mind Control (on Assault Griffin)").hand(A, "Doom");
        let mut s = s.start(A, PrecombatMain);
        assert_eq!(controller(&s, "Assault Griffin"), A);
        doom(&mut s, who);
        assert_eq!(there(&s, "Assault Griffin"), stays);
        assert!(!there(&s, "Mind Control"));
        if stays {
            assert_eq!(controller(&s, "Assault Griffin"), B);
        } else {
            assert_eq!(s.names(A, Zone::Graveyard), ["Doom", "Mind Control"]);
        }
    }
}

// Act of Treason. [CR 800.4a#2]
#[test]
fn act_of_treason() {
    let s = scene(3).battlefield(B, "Runeclaw Bear").battlefield(A, "3 Mountain");
    let mut s = s.hand(A, "Doom; Act of Treason").start(A, PrecombatMain);
    s.cast_at(A, "Act of Treason", "Runeclaw Bear").resolve();
    assert_eq!(controller(&s, "Runeclaw Bear"), A);
    doom(&mut s, "A");
    assert_eq!(controller(&s, "Runeclaw Bear"), B);
}

// Bribery. [CR 800.4a#3, 800.4c]
#[test]
fn bribery() {
    for (who, exiled) in [("A", true), ("B", false)] {
        let s = Scenario::of(3).define(CARDS).library(B, "Serra Angel; 9 Island");
        let s = s.library(A, "9 Island").library(C, "9 Island").battlefield(A, "5 Island");
        let mut s = s.hand(A, "Bribery; Doom").start(A, PrecombatMain);
        begin(s.cast_at(A, "Bribery", "B")).select(&["Serra Angel"]);
        assert_eq!(controller(&s, "Serra Angel"), A);
        doom(&mut s, who);
        assert!(!there(&s, "Serra Angel"));
        assert_eq!(s.game.zone(Zone::Exile, A).len(), usize::from(exiled));
    }
}

// Genesis Chamber: whoever created a token owns it. [CR 800.4a#4, 111.2]
#[test]
fn genesis_chamber() {
    let s = scene(3).battlefield(A, "Genesis Chamber").hand(A, "Memnite; Doom").hand(B, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Memnite").resolve().resolve();
    s.to_turn(B, PrecombatMain).cast(B, "Memnite").resolve().resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Genesis Chamber", "Memnite", "Myr Token"]);
    s.priority(A);
    doom(&mut s, "A");
    let left: Vec<_> = s.game.battlefield().iter().map(|o| s.name(*o)).collect();
    assert_eq!(left, ["Memnite", "Myr Token"]);
    assert_eq!(controller(&s, "Myr Token"), B);
}

// Their spells go with them, and so do abilities on the stack. [CR 800.4a, 405.6h]
#[test]
fn what_is_on_the_stack() {
    let s = scene(3).battlefield(B, "Prodigal Sorcerer; Mountain").hand(B, "Lightning Bolt");
    let mut s = s.hand(A, "Doom").start(A, PrecombatMain);
    s.pass().activate("Prodigal Sorcerer").target(&["C"]);
    s.cast_at(B, "Lightning Bolt", "C").resolve();
    assert_eq!(s.stack(), ["Prodigal Sorcerer ability"]);
    assert_eq!(s.life(C), 17);
    doom(&mut s, "B");
    assert!(s.stack().is_empty());
    assert_eq!(s.life(C), 17);
}

// The permanents they own leave the battlefield, and abilities see that. [CR 603.6c, 800.4a]
#[test]
fn leaving_the_battlefield() {
    let s = scene(3).battlefield(B, "2 Memnite; Host").battlefield(A, "Host").hand(A, "Doom");
    let mut s = s.start(A, PrecombatMain);
    doom(&mut s, "B");
    s.trigger("Host");
    assert_eq!(s.stack(), ["Host ability"; 2]);
    s.resolve().resolve();
    assert_eq!(s.life(A), 22);
}

// Blood Tyrant. [CR 603.9, 603.10f]
#[test]
fn blood_tyrant() {
    let s = scene(4).battlefield(A, "Blood Tyrant").life(B, 1).hand(A, "Doom");
    let mut s = s.start(A, Upkeep);
    s.resolve();
    // Four life was lost, B's included.
    assert_eq!(s.stack(), ["Blood Tyrant ability"]);
    s.resolve();
    assert_eq!(s.game.chars(s.permanent("Blood Tyrant")).power, Some(14));
    // Whatever the reason. [CR 104.3a]
    s.game.concede(C);
    s.game.run();
    s.resolve();
    assert_eq!(s.game.chars(s.permanent("Blood Tyrant")).power, Some(19));
}

// ---- Who goes on ----

// Priority passes to the next player. [CR 800.4a]
#[test]
fn conceding_with_priority() {
    let mut s = scene(4).hand(A, "Memnite").battlefield(A, "Forest").start(A, PrecombatMain);
    s.cast(A, "Memnite").pass();
    s.expects(B, Reason::Priority);
    s.game.concede(B);
    s.game.run();
    s.expects(C, Reason::Priority);
    // A has passed, and still has.
    s.pass().expects(D, Reason::Priority);
    s.pass();
    assert!(there(&s, "Memnite"));
    s.expects(A, Reason::Priority);
}
// Somebody else's leaving changes nothing about who has priority.
#[test]
fn conceding_without_priority() {
    for (who, last) in [(A, D), (C, D), (D, C)] {
        let mut s = scene(4).hand(A, "Memnite").start(A, PrecombatMain);
        s.cast(A, "Memnite").pass();
        s.game.concede(who);
        s.game.run();
        s.expects(B, Reason::Priority).pass();
        if who == A {
            // The spell is gone, and so the others have passed on nothing.
            assert!(s.stack().is_empty());
            continue;
        }
        s.expects(last, Reason::Priority).pass();
        assert!(there(&s, "Memnite"));
    }
}

// The turn goes on without them. [CR 800.4j]
#[test]
fn a_turn_without_an_active_player() {
    let mut s = scene(3).hand(A, "Doom").battlefield(A, "Memnite").start(A, Upkeep);
    doom(&mut s, "A");
    s.expects(B, Reason::Priority);
    assert_eq!((s.game.turn().active, s.game.turn().step), (A, Upkeep));
    s.to(PrecombatMain).expects(B, Reason::Priority);
    s.to(End).expects(B, Reason::Priority);
    s.pass().expects(C, Reason::Priority);
    s.pass().expects(B, Reason::Priority);
    assert_eq!((s.game.turn().active, s.game.turn().step), (B, Upkeep));
}

// "Until your next turn" lasts until it would have begun. [CR 800.4k, 800.4m]
#[test]
fn until_a_turn_that_never_begins() {
    let s = scene(3).battlefield(C, "Memnite").hand(A, "Until Then; Doom");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Until Then").resolve();
    doom(&mut s, "A");
    let power = |s: &Play| s.game.chars(s.permanent("Memnite")).power;
    s.to_turn(B, End);
    assert_eq!(power(&s), Some(2));
    s.to_turn(C, End);
    assert_eq!(power(&s), Some(2));
    s.to_turn(B, Upkeep);
    assert_eq!(power(&s), Some(1));
}

// ---- What can't happen to somebody who has left ----

// [CR 800.4b, 800.4d]
#[test]
fn nothing_for_the_departed() {
    for gone in [false, true] {
        let s = scene(3).battlefield(A, "Memnite").hand(A, "Gift; Doom");
        let mut s = s.start(A, PrecombatMain);
        begin(s.cast(A, "Gift")).select(&["B"]);
        if gone {
            doom(&mut s, "B");
        }
        s.to(End).resolve();
        assert_eq!(controller(&s, "Memnite"), if gone { A } else { B });
        assert_eq!(s.game.battlefield().len(), if gone { 1 } else { 2 });
        assert_eq!(s.life(B), if gone { 20 } else { 19 });
    }
}

// Astral Slide. [CR 800.4d#1]
#[test]
fn astral_slide() {
    for gone in [false, true] {
        let s = scene(3).battlefield(B, "Astral Slide").hand(B, "Wheel");
        let mut s = s.battlefield(A, "Serra Angel").hand(A, "Doom").start(A, PrecombatMain);
        s.pass().activate("Wheel").pay();
        begin(s.target(&["Serra Angel"])).yes_no(B, Reason::May, true);
        assert!(!there(&s, "Serra Angel"));
        s.priority(A);
        if gone {
            doom(&mut s, "B");
        }
        s.to(End);
        assert_eq!(s.stack().len(), usize::from(!gone));
        s.to_turn(if gone { C } else { B }, Upkeep);
        assert_eq!(there(&s, "Serra Angel"), !gone);
    }
}

// Combat damage isn't assigned to them, and what attacked them goes on attacking.
// [CR 800.4e, 506.4]
#[test]
fn attacking_somebody_who_leaves() {
    let s = scene(3).battlefield(A, "Hill Giant; Memnite").hand(A, "Doom");
    let mut s = s.battlefield(B, "Fort").start(A, PrecombatMain);
    s.attack_at(&[("Hill Giant", "B"), ("Memnite", "C")]);
    doom(&mut s, "B");
    assert_eq!(s.game.turn().attackers.len(), 2);
    s.to(EndCombat);
    assert_eq!((s.life(B), s.life(C)), (20, 19));
}

// ---- Costs and choices ----

// [CR 800.4f]
#[test]
fn costs_arent_paid() {
    let mut s = scene(3).hand(A, "Tax").start(A, PrecombatMain);
    s.cast_at(A, "Tax", "B").resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 20));
}

// Another opponent chooses, and the controller says who; if none is left, the controller does.
// [CR 800.4g]
#[test]
fn choices_are_made_by_somebody_else() {
    let mut s = scene(4).hand(A, "Verdict").start(A, PrecombatMain);
    begin(s.cast_at(A, "Verdict", "B"));
    s.expects(A, Reason::StandIn);
    assert_eq!(s.options(), [Choice::Player(C), Choice::Player(D)]);
    s.choose(Choice::Player(D)).expects(D, Reason::ChooseObjects);
    assert_eq!(s.candidates(), ["A", "C", "D"]);
    s.select(&["A"]);
    assert_eq!(s.life(A), 17);
}
#[test]
fn choices_when_one_opponent_is_left() {
    let mut s = scene(3).hand(A, "Verdict").start(A, PrecombatMain);
    begin(s.cast_at(A, "Verdict", "B"));
    s.expects(C, Reason::ChooseObjects).select(&["C"]);
    assert_eq!(s.life(C), 17);
}

// Entropic Specter goes on counting the cards that were in the player's hand. [CR 800.4i]
#[test]
fn entropic_specter() {
    let s = scene(3).battlefield(A, "5 Swamp").hand(A, "Entropic Specter; Doom");
    let mut s = s.hand(B, "3 Island").start(A, PrecombatMain);
    begin(s.cast(A, "Entropic Specter")).select(&["B"]);
    let power = |s: &Play| s.game.chars(s.permanent("Entropic Specter")).power;
    assert_eq!(power(&s), Some(3));
    doom(&mut s, "B");
    assert_eq!(power(&s), Some(3));
}

// The same for the creatures they controlled, their own and somebody else's, each counted once,
// and for the cards in their graveyard. [CR 800.4i]
#[test]
fn what_the_departed_had() {
    let s = scene(3).define(
        r#"[(name: "Mourner", mana_cost: "{0}", types: [Creature], abilities: [
          Replace(would: Enter(), does: [First([
            Choose(from: [Opponent], slot: "player"), Link("player")])]),
          Defines([Base(
            power: Count(All([Type(Creature), ControlledBy(Linked("player"))])),
            toughness: Sum([N(1), Count(All([In(Graveyard), OwnedBy(Linked("player"))]))]),
          )])])]"#,
    );
    let s = s.battlefield(B, "Memnite; Hill Giant; Island").battlefield(C, "Memnite");
    let mut s = s.graveyard(B, "2 Island").hand(A, "Mourner; Doom").start(A, PrecombatMain);
    begin(s.cast(A, "Mourner")).select(&["B"]);
    let size = |s: &Play| {
        let c = s.game.chars(s.permanent("Mourner"));
        (c.power, c.toughness)
    };
    assert_eq!(size(&s), (Some(2), Some(3)));
    doom(&mut s, "B");
    assert_eq!(size(&s), (Some(2), Some(3)));
    // Those of the players who are still there are what they are now.
    assert_eq!(s.names(B, Zone::Battlefield), [""; 0]);
    // Turns later that is still known.
    s.to_turn(C, Upkeep).to_turn(A, Upkeep);
    assert_eq!(size(&s), (Some(2), Some(3)));
}

// Players who have left aren't opponents any more. [CR 702.125b]
#[test]
fn counting_opponents() {
    let mut s = scene(4).battlefield(A, "Hand Count").hand(A, "Doom").start(A, PrecombatMain);
    let power = |s: &Play| s.game.chars(s.permanent("Hand Count")).power;
    assert_eq!(power(&s), Some(3));
    doom(&mut s, "C");
    assert_eq!(power(&s), Some(2));
}

// ---- Designations ----

// [CR 726.4]
#[test]
fn the_monarch_leaves() {
    let monarch = |s: &Play| s.game.observe(A).monarch;
    for (gone, next) in [("B", A), ("A", B)] {
        let mut s = scene(3).hand(A, "Crown; Doom").start(A, PrecombatMain);
        s.cast_at(A, "Crown", gone).resolve();
        doom(&mut s, gone);
        assert_eq!(monarch(&s), Some(next));
    }
}

// [CR 727.4]
#[test]
fn the_initiative_goes_to_somebody_else() {
    let initiative = |s: &Play| s.game.observe(A).initiative;
    for (gone, next) in [("C", A), ("A", B)] {
        let mut s = scene(3).hand(A, "Lucky; Doom").start(A, PrecombatMain);
        s.cast_at(A, "Lucky", gone).resolve();
        assert_eq!(initiative(&s), Some(if gone == "C" { C } else { A }));
        doom(&mut s, gone);
        assert_eq!(initiative(&s), Some(next));
        // They venture into Undercity. [CR 727.2]
        assert_eq!(s.stack().len(), 1);
    }
}

// ---- What was hidden ----

// Everybody sees what somebody who leaves had face down, but not their hand.
// [CR 702.143f, 708.9]
#[test]
fn face_down_cards_of_somebody_who_leaves() {
    let s = scene(3).battlefield(B, "Exalted Angel (face down); 2 Island").hand(A, "Doom");
    let mut s = s.hand(B, "Augury Raven; Memnite").start(B, PrecombatMain);
    s.special("Augury Raven").pay();
    s.priority(A);
    let shown = |s: &Play| {
        let mut names: Vec<_> =
            s.game.observe(C).players[1].shown.iter().map(|n| n.to_string()).collect();
        names.sort();
        names
    };
    assert!(shown(&s).is_empty());
    doom(&mut s, "B");
    assert_eq!(shown(&s), ["Augury Raven", "Exalted Angel"]);
}

// ---- Attacking several players ----

// Each creature attacks a player, planeswalker, or battle of its own, and "defending player" is
// about that one. [CR 802.1, 802.2, 802.3, 806.2b, 508.1b, 506.2]
#[test]
fn attacking_two_players() {
    let s =
        scene(3).battlefield(A, "Hill Giant; Memnite").battlefield(C, "Chandra Nalaar (6 loyalty)");
    let mut s = s.start(A, PrecombatMain);
    s.attack_at(&[("Hill Giant", "B"), ("Memnite", "Chandra Nalaar")]);
    let of: Vec<_> = s.game.turn().attackers.iter().map(|a| a.defender).collect();
    assert_eq!(of, [B, C]);
    s.to(EndCombat);
    assert_eq!((s.life(B), s.life(C)), (17, 20));
}

// Whether a creature with mountainwalk can be blocked depends on whom it attacks.
// [CR 802.2a, 802.2a#1, 508.5a, 802.4b]
#[test]
fn mountainwalk_among_several() {
    for (whom, blocked) in [("B", false), ("C", true)] {
        let s = scene(3).battlefield(A, "Runeclaw Bear; Goat");
        let s = s.battlefield(B, "Mountain; Memnite").battlefield(C, "Memnite");
        let mut s = s.start(A, PrecombatMain);
        s.attack_at(&[("Goat", whom)]).to(DeclareBlockers);
        assert_eq!(s.can_block(&format!("{whom}'s Memnite")).is_empty(), !blocked);
    }
}

// Defending players declare blocks in turn order, each only for what attacks them; the first
// has done so before the next decides. [CR 802.4, 802.4a, 802.4b, 101.4]
#[test]
fn blocks_of_several_players() {
    let s = scene(4).battlefield(A, "Hill Giant; Runeclaw Bear; Free");
    let s = s.battlefield(B, "Memnite").battlefield(C, "Fort").battlefield(D, "Alone");
    let mut s = s.start(A, PrecombatMain);
    s.attack_at(&[("Hill Giant", "D"), ("Runeclaw Bear", "C"), ("Free", "C")]);
    s.pass().pass().pass().pass();
    s.expects(C, Reason::Blockers);
    assert_eq!(s.can_block("Fort"), ["Runeclaw Bear", "Free"]);
    s.block(&[("Fort", "Runeclaw Bear")]);
    let blocked =
        |s: &Play| -> Vec<_> { s.game.turn().attackers.iter().map(|a| a.blocked).collect() };
    assert_eq!(blocked(&s), [None, Some(true), Some(false)]);
    s.expects(D, Reason::Blockers).block(&[("Alone", "Hill Giant")]);
    assert_eq!(blocked(&s), [Some(true), Some(true), Some(false)]);
    // Two creatures block, so none blocks alone. "Free" isn't blocked. [CR 506.5, 509.3g]
    assert_eq!(s.stack(), ["Free ability"]);
}
#[test]
fn blocking_alone_among_several() {
    let s =
        scene(3).battlefield(A, "2 Hill Giant").battlefield(B, "Alone").battlefield(C, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.attack_at(&[("Hill Giant", "B"), ("Hill Giant#2", "C")]);
    s.block(&[("Alone", "Hill Giant")]).expects(C, Reason::Blockers).answer(Answer::Block(vec![]));
    assert_eq!(s.stack(), ["Alone ability"]);
}

// Restrictions about attacking one player concern only what attacks that player; the others
// are about all attackers. [CR 802.3a]
#[test]
fn restrictions_for_one_player() {
    let s = scene(3).define(
        r#"[
      (name: "Lone Moat", types: [Enchantment], abilities: [
        Cant(what: Attack(what: [Type(Creature)], whom: You))]),
    ]"#,
    );
    let s = s.battlefield(A, "Memnite; Hill Giant").battlefield(B, "Lone Moat");
    let mut s = s.start(A, PrecombatMain);
    s.to(DeclareAttackers);
    let (memnite, giant) = (s.permanent("Memnite"), s.permanent("Hill Giant"));
    s.refuses(Answer::Attack(vec![(memnite, B.into()), (giant, C.into())]));
    s.attack_at(&[("Memnite", "C"), ("Hill Giant", "C")]);
}

// ---- Several opponents to choose from ----

// Somebody goaded attacks another opponent if they can. [CR 701.15b]
#[test]
fn goaded_among_several() {
    let s = scene(3).define(
        r#"[(name: "Goad", mana_cost: "{0}", types: [Instant], abilities: [
      Spell(targets: [(what: [Type(Creature)])], effects: [
        Lasting(what: Target(0), does: [Goaded], until: NextTurn(You))])])]"#,
    );
    let mut s = s.battlefield(B, "Hill Giant").hand(A, "Goad").start(A, PrecombatMain);
    s.cast_at(A, "Goad", "Hill Giant").resolve().to_turn(B, DeclareAttackers);
    let giant = s.permanent("Hill Giant");
    s.refuses(Answer::Attack(vec![])).refuses(Answer::Attack(vec![(giant, A.into())]));
    s.attack_at(&[("Hill Giant", "C")]);
}

// Myriad: tokens for the other opponents. [CR 702.116a, 508.4]
#[test]
fn broodbirth_viper() {
    let s =
        scene(4).battlefield(A, "Broodbirth Viper").battlefield(D, "Chandra Nalaar (6 loyalty)");
    let mut s = s.start(A, PrecombatMain);
    begin(s.attack_at(&[("Broodbirth Viper", "B")]));
    assert_eq!(s.candidates(), ["C", "D"]);
    s.select(&["C", "D"]);
    // D or the planeswalker D controls.
    s.expects(A, Reason::AttackWhat);
    assert_eq!(s.candidates(), ["D", "Chandra Nalaar"]);
    s.select(&["Chandra Nalaar"]);
    let of: Vec<_> = s.game.turn().attackers.iter().map(|a| a.defender).collect();
    assert_eq!(of, [B, C, D]);
    assert!(
        s.game
            .battlefield()
            .iter()
            .all(|o| s.name(*o) != "Broodbirth Viper" || s.game.object(*o).unwrap().tapped)
    );
    s.to(CombatDamage);
    assert_eq!((s.life(B), s.life(C), s.life(D)), (17, 17, 20));
    s.trigger("Broodbirth Viper");
    for _ in 0..2 {
        begin(&mut s).yes_no(A, Reason::May, false);
    }
    s.to(EndCombat);
    let count = |s: &Play| s.names(A, Zone::Battlefield).len();
    assert_eq!(count(&s), 3);
    s.resolve();
    assert_eq!(count(&s), 1);
}

// Something else changes how the tokens enter, before it is known what they attack.
// [CR 702.116a, 616.1]
#[test]
fn myriad_with_counters() {
    let s = scene(3).define(
        r#"[(name: "Trainer", types: [Artifact], abilities: [
          Replace(would: Enter(what: [Type(Creature)]), does: [Counters(kind: "+1/+1", count: N(1))])])]"#,
    );
    let s =
        s.battlefield(A, "Broodbirth Viper; Trainer").battlefield(C, "Chandra Nalaar (6 loyalty)");
    let mut s = s.start(A, PrecombatMain);
    begin(s.attack_at(&[("Broodbirth Viper", "B")]));
    s.select(&["C"]).expects(A, Reason::AttackWhat).select(&["C"]);
    s.to(CombatDamage);
    assert_eq!((s.life(B), s.life(C)), (17, 16));
}

// Each instance triggers. [CR 702.116b]
#[test]
fn myriad_twice() {
    let s = scene(3).define(
        r#"[(name: "Two Myriads", types: [Creature], power: 1, toughness: 1,
      abilities: [Keyword(Myriad), Keyword(Myriad)])]"#,
    );
    let mut s = s.battlefield(A, "Two Myriads").start(A, PrecombatMain);
    s.attack_at(&[("Two Myriads", "B")]);
    s.trigger("Two Myriads");
    assert_eq!(s.stack().len(), 2);
}

// The controller decides which opponent chooses a target. [CR 601.7a, 602.3a]
#[test]
fn cuombajj_witches() {
    let mut s = scene(3).battlefield(A, "Cuombajj Witches").start(A, PrecombatMain);
    s.activate("Cuombajj Witches").target(&["B"]).expects(A, Reason::WhoChooses);
    assert_eq!(s.options(), [Choice::Player(B), Choice::Player(C)]);
    s.choose(Choice::Player(C)).expects(C, Reason::Targets).select(&["A"]).resolve();
    assert_eq!((s.life(A), s.life(B)), (19, 19));
}
#[test]
fn volcanic_offering() {
    let s = scene(3)
        .battlefield(A, "5 Mountain")
        .battlefield(B, "Mutavault")
        .hand(A, "Volcanic Offering");
    let mut s = s.battlefield(C, "Mutavault; Hill Giant").start(A, PrecombatMain);
    s.begin_cast(A, "Volcanic Offering").select(&["B's Mutavault"]);
    s.choose(Choice::Player(B)).expects(B, Reason::Targets).select(&["C's Mutavault"]);
    s.expects(A, Reason::Targets).select(&["Hill Giant"]);
    s.choose(Choice::Player(C)).expects(C, Reason::Targets);
}

// "An opponent separates those cards into two piles." [CR 700.3, 608.2d]
#[test]
fn fact_or_fiction() {
    let s = scene(3).battlefield(A, "4 Island").hand(A, "Fact or Fiction");
    let mut s = s.start(A, PrecombatMain);
    begin(s.cast(A, "Fact or Fiction"));
    assert_eq!(s.candidates(), ["B", "C"]);
    s.expects(A, Reason::ChooseObjects).select(&["C"]).expects(C, Reason::Separate);
}

// One permanent of each opponent, all at once. [CR 608.2f#1]
#[test]
fn blatant_thievery() {
    let s =
        scene(3).battlefield(A, "7 Island").battlefield(B, "Hill Giant").battlefield(C, "Memnite");
    let mut s = s.hand(A, "Blatant Thievery").start(A, PrecombatMain);
    s.begin_cast(A, "Blatant Thievery")
        .select(&["Hill Giant"])
        .select(&["Memnite"])
        .pay()
        .resolve();
    assert_eq!((controller(&s, "Hill Giant"), controller(&s, "Memnite")), (A, A));
}

// A Siege's controller chooses which opponent protects it, and another if that one leaves.
// [CR 310.9a, 310.11, 310.12a, 704.5x]
#[test]
fn a_siege_among_several() {
    let mut s = scene(3).hand(A, "Siege; Doom").start(A, PrecombatMain);
    begin(s.cast(A, "Siege")).expects(A, Reason::Protector);
    assert_eq!(s.candidates(), ["B", "C"]);
    s.select(&["C"]);
    let protector = |s: &Play| s.game.object(s.permanent("Siege")).unwrap().protector;
    assert_eq!(protector(&s), Some(C));
    doom(&mut s, "C");
    assert_eq!(protector(&s), Some(B));
}

// ---- Starting ----

// The next player in turn order decides instead who begins. [CR 800.4h, 103.1]
#[test]
fn whoever_chooses_the_first_player_leaves() {
    let s = Scenario::of_with(3, |c| c.first = mtg_engine::state::First::Chooser(B));
    let s = s.library(A, "40 Island").library(B, "40 Island").library(C, "40 Island");
    let mut s = s.new_game();
    s.expects(B, Reason::StartingPlayer);
    s.game.concede(B);
    s.game.run();
    s.expects(C, Reason::StartingPlayer);
    assert_eq!(s.options(), [Choice::Player(C), Choice::Player(A)]);
    s.choose(Choice::Player(A)).yes_no(A, Reason::Mulligan, false);
    s.yes_no(C, Reason::Mulligan, false).expects(A, Reason::Priority);
}

// The first mulligan is free. [CR 103.5c, 800.6]
#[test]
fn a_free_mulligan() {
    let s = ["A", "B", "C"].iter().zip([A, B, C]);
    let s = s.fold(Scenario::of(3), |s, (_, p)| s.library(p, "40 Island"));
    let mut s = s.new_game();
    s.yes_no(A, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
    s.yes_no(C, Reason::Mulligan, false);
    s.expects(A, Reason::Mulligan);
    assert_eq!(s.names(A, Zone::Hand).len(), 7);
    s.yes_no(A, Reason::Mulligan, true).expects(A, Reason::MulliganBottom);
    let Kind::Select { min, max, .. } = s.decision().kind else { panic!() };
    assert_eq!((min, max), (1, 1));
}

// Nobody skips the first draw. [CR 103.8c, 800.7]
#[test]
fn the_first_draw() {
    let s = Scenario::of(3).library(A, "40 Island").library(B, "40 Island").library(C, "40 Island");
    let mut s = s.new_game();
    for p in [A, B, C] {
        s.yes_no(p, Reason::Mulligan, false);
    }
    s.to(PrecombatMain);
    assert_eq!(s.names(A, Zone::Hand).len(), 8);
}

// A subgame has everybody in it who is still there. [CR 730.1]
#[test]
fn a_subgame_after_somebody_left() {
    let s = ["A", "B", "C"].iter().zip([A, B, C]);
    let s = s.fold(Scenario::of(3).define(CARDS), |s, (_, p)| s.library(p, "20 Island"));
    let s = s.battlefield(A, "2 Plains").hand(A, "Shahrazad; Doom");
    let mut s = s.start(A, PrecombatMain);
    doom(&mut s, "B");
    s.cast(A, "Shahrazad").resolve();
    assert!(s.game.is_playing(C) && !s.game.is_playing(B));
    assert_eq!(s.result(), None);
    s.game.concede(C);
    s.game.run();
    // C lost the subgame, not the game.
    assert!(s.game.is_playing(C));
    assert_eq!((s.life(A), s.life(C)), (20, 10));
}

// ---- Each of several players ----

// One target after the other: those of the next player in turn order are next, and whoever controls
// the spell chooses among those. The top card is another one each time. [CR 608.2f, 608.2f#2]
#[test]
fn soulfire_eruption() {
    let s = Scenario::of(3).library(A, "Memnite; Craw Wurm; Runeclaw Bear; 5 Island");
    let s = s.library(B, "5 Island").library(C, "5 Island").battlefield(B, "Hill Giant");
    let s = s.battlefield(A, "9 Mountain").hand(A, "Soulfire Eruption");
    let mut s = s.start(A, PrecombatMain);
    s.begin_cast(A, "Soulfire Eruption").target(&["C", "Hill Giant", "B"]).pay();
    begin(&mut s).expects(A, Reason::ChooseObjects);
    assert_eq!(s.candidates(), ["Hill Giant", "B"]);
    s.select(&["B"]);
    // Nothing for B, 6 damage to the Giant, and 2 to C.
    assert_eq!((s.life(B), s.life(C)), (20, 18));
    assert_eq!(s.names(B, Zone::Graveyard), ["Hill Giant"]);
    assert_eq!(s.names(A, Zone::Exile).len(), 3);
    assert!(s.offers("Memnite"));
}

// Any player may get any of the life totals, but nobody one for which they would have to gain life
// if they can't. [CR 119.7, 119.8]
#[test]
fn reverse_the_sands() {
    let new = |more: &str| {
        let s = scene(3).define(
            r#"[(name: "No Gain", types: [Artifact], abilities: [Cant(what: GainLife(You))]),
              (name: "No Loss", types: [Artifact], abilities: [Cant(what: LoseLife(You))])]"#,
        );
        let s = s.life(A, 5).life(B, 10).life(C, 30).battlefield(B, more);
        let mut s =
            s.battlefield(A, "8 Plains").hand(A, "Reverse the Sands").start(A, PrecombatMain);
        s.begin_cast(A, "Reverse the Sands").pay();
        begin(&mut s).expects(A, Reason::LifeTotal);
        s
    };
    let life = |s: &Play| [A, B, C].map(|p| s.life(p));
    let gets = |player, of| Choice::LifeTotal { player, of };
    let mut s = new("Island");
    assert_eq!(s.options(), [gets(A, A), gets(A, B), gets(A, C)]);
    s.choose(gets(A, C));
    assert_eq!(s.options(), [gets(B, A), gets(B, B)]);
    s.choose(gets(B, A));
    assert_eq!(life(&s), [30, 5, 10]);
    // B can only get 10 or 5. If A gets 5, that leaves 10.
    let mut s = new("No Gain");
    s.choose(gets(A, A));
    assert_eq!(life(&s), [5, 10, 30]);
    let mut s = new("No Gain");
    s.choose(gets(A, B));
    assert_eq!(life(&s), [10, 5, 30]);
    // B can't get 5 either way, so A or C keeps it.
    let mut s = new("No Loss");
    s.choose(gets(A, C));
    assert_eq!(life(&s), [30, 10, 5]);
}

// The opponent who is promised the gift is chosen while casting. [CR 702.174a, 702.174b]
#[test]
fn a_gift_for_one_of_two_opponents() {
    for lucky in ["B", "C"] {
        let s = scene(3).hand(A, "Wear Down").battlefield(A, "2 Forest");
        let mut s = s.battlefield(B, "Host").battlefield(C, "Wheel").start(A, PrecombatMain);
        s.begin_cast(A, "Wear Down").expects(A, Reason::OptionalCosts);
        let promise = s.options()[0];
        s.choose(promise).target(&["Host", "Wheel"]).pay();
        s.expects(A, Reason::PayCost);
        assert_eq!(s.options(), [Choice::Player(B), Choice::Player(C)]);
        s.choose(Choice::Player(if lucky == "B" { B } else { C })).resolve();
        let hands = [B, C].map(|p| s.names(p, Zone::Hand).len());
        assert_eq!(hands, if lucky == "B" { [1, 0] } else { [0, 1] });
    }
}

// ---- Phased out ----

const AWAY: &str = r#"[
  (name: "Away", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [])], effects: [Phase(out: Target(0))])]),
  (name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
]"#;

// What a player who leaves owns goes with them, and nothing triggers on that. [CR 702.26k, 800.4a]
#[test]
fn phased_out_with_its_owner() {
    let s = scene(3).define(AWAY).battlefield(A, "Host").battlefield(B, "Memnite");
    let mut s = s.hand(A, "Away; Doom").start(A, PrecombatMain);
    s.cast_at(A, "Away", "Memnite").resolve();
    assert_eq!(s.game.phased_out().len(), 1);
    doom(&mut s, "B");
    assert!(s.game.phased_out().is_empty() && s.stack().is_empty());
    s.to_turn(C, End);
    assert!(!there(&s, "Memnite"));
}

// Without anybody whom it could go back to, it is exiled. [CR 702.26n, 800.4a#3, 800.4c]
#[test]
fn phased_out_and_exiled() {
    let s = scene(3).define(AWAY).battlefield(A, "5 Island; 2 Swamp").battlefield(C, "Host");
    let s = s.library(B, "Serra Angel; 3 Island").hand(A, "Bribery; Away; Doom");
    let mut s = s.start(A, PrecombatMain);
    begin(s.cast_at(A, "Bribery", "B")).select(&["Serra Angel"]);
    s.cast_at(A, "Away", "Serra Angel").resolve();
    doom(&mut s, "A");
    assert!(s.game.phased_out().is_empty() && s.stack().is_empty());
    assert_eq!(s.names(B, Zone::Exile), ["Serra Angel"]);
}

// What only was under their control phases in in the untap step after their turn would have begun.
// [CR 702.26n]
#[test]
fn phased_out_under_the_control_of_the_departed() {
    let s = scene(3).define(AWAY).battlefield(C, "Hill Giant").hand(B, "Seize; Away");
    let mut s = s.hand(A, "Doom").start(C, PrecombatMain);
    s.priority(B).cast_at(B, "Seize", "Hill Giant").resolve();
    s.priority(B).cast_at(B, "Away", "Hill Giant").resolve();
    s.priority(A);
    doom(&mut s, "B");
    s.to_turn(A, End);
    assert!(!there(&s, "Hill Giant"));
    s.to_turn(C, Upkeep);
    assert_eq!(controller(&s, "Hill Giant"), C);
}

// Spells that somebody who has left cast this turn still count. [CR 800.4i]
#[test]
fn storm_after_somebody_has_left() {
    let s = scene(3).define(
        r#"[(name: "Small Storm", mana_cost: "{0}", types: [Sorcery], abilities: [
          Spell(effects: [LoseLife(who: Opponents, amount: N(1))]), Keyword(Storm)])]"#,
    );
    let mut s = s.hand(C, "Until Then").hand(A, "Doom; Small Storm").start(A, PrecombatMain);
    s.priority(C).cast(C, "Until Then").resolve();
    s.priority(A);
    doom(&mut s, "C");
    s.cast(A, "Small Storm");
    while !s.stack().is_empty() {
        s.pass();
    }
    assert_eq!(s.life(B), 17);
}

// ---- Combat among several ----

// Whoever's turn it is assigns damage first, then the defending players in turn order. Each knows
// what the others before have assigned. [CR 802.5, 510.1, 101.4]
#[test]
fn combat_damage_in_turn_order() {
    let s = scene(3).define(
        r#"[(name: "Wall of Two", types: [Creature], power: 2, toughness: 9, abilities: [
          MoreBlocks(what: [This], n: 1)]),
          (name: "Another Wall", types: [Creature], power: 2, toughness: 9, abilities: [
          MoreBlocks(what: [This], n: 1)])]"#,
    );
    let s = s.battlefield(B, "Hill Giant; Runeclaw Bear; Gray Ogre; Memnite");
    let s = s.battlefield(C, "Wall of Two; Fort").battlefield(A, "Another Wall");
    let mut s = s.start(B, BeginCombat);
    s.attack_at(&[
        ("Hill Giant", "A"),
        ("Runeclaw Bear", "A"),
        ("Gray Ogre", "C"),
        ("Memnite", "C"),
    ]);
    s.expects(B, Reason::Priority).pass().pass().pass();
    s.expects(C, Reason::Blockers);
    s.block(&[("Wall of Two", "Gray Ogre"), ("Wall of Two", "Memnite"), ("Fort", "Gray Ogre")]);
    s.expects(A, Reason::Blockers);
    s.block(&[("Another Wall", "Hill Giant"), ("Another Wall", "Runeclaw Bear")]);
    s.to(CombatDamage).expects(B, Reason::CombatDamage);
    s.divide(&[("Wall of Two", 1), ("Fort", 1)]);
    s.expects(C, Reason::CombatDamage).divide(&[("Gray Ogre", 2), ("Memnite", 0)]);
    s.expects(A, Reason::CombatDamage).divide(&[("Hill Giant", 0), ("Runeclaw Bear", 2)]);
    assert_eq!(s.names(B, Zone::Graveyard).len(), 2);
}

// [CR 802.3b, 702.22d]
#[test]
fn a_band_attacks_one_player() {
    let s = scene(3).battlefield(A, "Benalish Hero; Gray Ogre; Hill Giant");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("Benalish Hero", "C"), ("Gray Ogre", "B"), ("Hill Giant", "C")]);
    assert_eq!(s.expects(A, Reason::Band).candidates(), ["Hill Giant"]);
}
