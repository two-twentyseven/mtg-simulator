//! Triggered abilities and linked abilities. CR 603, 607.

use Step::*;
use mtg_cards::scenario::*;

// The ability goes on the stack the next time a player would get priority, and is
// controlled by whoever controlled its source. [CR 113.3c, 603.1, 603.2, 603.3, 603.3a, 603.6a, 117.5]
#[test]
fn enters_the_battlefield() {
    let mut s = Scenario::new()
        .hand(A, "Elvish Visionary")
        .library(A, "Forest")
        .battlefield(A, "2 Forest")
        .start(A, PrecombatMain);
    s.cast(A, "Elvish Visionary");
    assert_eq!(s.stack(), ["Elvish Visionary"]);
    s.resolve().expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Elvish Visionary ability"]);
    let o = s.game.object(s.game.stack()[0]).unwrap();
    assert_eq!((o.controller, s.game.chars(o.id).types.is_empty()), (Some(A), true));
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
}

// It triggers on the newcomers in one event, including for each other, but not for
// itself. [CR 603.2c, 603.6a, 603.2]
#[test]
fn another_creature_enters() {
    let mut s = Scenario::new()
        .hand(A, "Soul Warden; Memnite")
        .hand(B, "Memnite")
        .battlefield(A, "Plains; Soul Warden")
        .battlefield(B, "Soul Warden")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Soul Warden");
    assert_eq!(s.stack().len(), 2, "the two that were there");
    s.resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 21));
    s.cast_and_resolve(A, "Memnite").expects(A, Reason::TriggerOrder);
}

// The active player's abilities go on the stack first, so they resolve last.
// Each player orders their own. [CR 603.3b, 101.4, 405.3]
#[test]
fn the_order_of_triggers() {
    let mut s = Scenario::new()
        .hand(B, "Memnite")
        .battlefield(A, "Soul Warden; Blood Artist; Soul Warden")
        .battlefield(B, "Soul Warden")
        .start(B, PrecombatMain);
    s.cast_and_resolve(B, "Memnite").expects(A, Reason::TriggerOrder);
    assert_eq!(s.options().len(), 2);
    let (first, second) = (s.game.battlefield()[0], s.game.battlefield()[2]);
    s.choose(Choice::Trigger { source: second, waiting: 1 }).expects(B, Reason::Priority);
    let stack: Vec<_> = s.game.stack().iter().map(|o| s.game.object(*o).unwrap()).collect();
    assert_eq!(stack.iter().map(|o| o.controller.unwrap()).collect::<Vec<_>>(), [B, A, A]);
    let source = |i: usize| match &stack[i].kind {
        ObjKind::Ability(a) => a.source,
        _ => panic!(),
    };
    assert_eq!((source(1), source(2)), (second, first));
}

// Creatures that die together see each other die.
// [CR 603.10, 603.10a, 603.10a#1, 603.6c, 603.2c, 603.2c#1]
#[test]
fn dying_together() {
    let mut s = Scenario::new()
        .hand(B, "Day of Judgment")
        .battlefield(A, "Blood Artist; Memnite")
        .battlefield(B, "4 Plains; Hill Giant")
        .start(B, PrecombatMain);
    s.cast_and_resolve(B, "Day of Judgment");
    // Three creatures died, including Blood Artist itself.
    for left in [2, 1] {
        s.expects(A, Reason::TriggerOrder);
        assert_eq!(s.options().len(), left + 1);
        s.trigger("Blood Artist").target(&["B"]);
    }
    s.target(&["B"]);
    assert_eq!(s.stack().len(), 3);
    s.resolve().resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (23, 17));
}

// A creature that is returned to a hand hasn't died. [CR 700.4, 603.2]
#[test]
fn leaving_is_not_dying() {
    let mut s = Scenario::new()
        .hand(A, "Unsummon")
        .battlefield(A, "Blood Artist; Memnite; Island")
        .start(A, PrecombatMain);
    s.cast_at(A, "Unsummon", "Memnite").resolve();
    assert!(s.stack().is_empty());
}

// A target is chosen when the ability goes on the stack; it may have to be the
// creature itself, and without any legal target the ability is removed.
// [CR 603.3d, 601.2c, 115.1c, 115.1d, 115.10b]
#[test]
fn a_trigger_with_a_target() {
    let mut s = Scenario::new()
        .hand(A, "Flametongue Kavu")
        .battlefield(A, "4 Mountain")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Flametongue Kavu").expects(A, Reason::Targets);
    assert_eq!(s.candidates(), ["Flametongue Kavu"]);
    s.target(&["Flametongue Kavu"]).resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Flametongue Kavu"]);

    let mut s = Scenario::new()
        .hand(A, "Faceless Butcher")
        .battlefield(A, "4 Swamp")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Faceless Butcher").expects(A, Reason::Priority);
    assert!(s.stack().is_empty(), "there is no other creature");
}

// [CR 603.2b, 503.1a, 603.3, 117.3a]
#[test]
fn at_the_beginning_of_upkeep() {
    let mut s = Scenario::new()
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .battlefield(A, "Phyrexian Arena")
        .start(B, PostcombatMain);
    s.to_turn(A, Upkeep);
    assert_eq!(s.stack(), ["Phyrexian Arena ability"]);
    s.resolve().to(Draw);
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (19, 2));
    s.to_turn(B, Upkeep);
    assert!(s.stack().is_empty(), "only its controller's upkeep");
}

// ---- Intervening "if" ----

// Checked when the event happens, and again on resolution.
// [CR 603.4, 603.4#1, 104.2b, 608.2, 608.2a]
#[test]
fn an_intervening_if() {
    let start = |life| {
        let mut s = Scenario::new()
            .library(A, "9 Forest")
            .library(B, "9 Forest")
            .hand(B, "Lightning Bolt")
            .battlefield(A, "Test of Endurance")
            .battlefield(B, "Mountain")
            .life(A, life)
            .start(B, PostcombatMain);
        s.to_turn(A, Upkeep);
        s
    };
    assert!(start(49).stack().is_empty(), "it doesn't trigger");
    let mut s = start(50);
    assert_eq!(s.stack(), ["Test of Endurance ability"]);
    s.resolve();
    assert_eq!(s.result(), Some(&GameResult::Win(A)));
    let mut s = start(52);
    s.cast_at(B, "Lightning Bolt", "A").resolve().resolve();
    assert_eq!((s.life(A), s.result(), s.stack().len()), (49, None, 0));
}

// Howling Mine is untapped as the step begins, but not when the ability resolves.
// [CR 603.4, 504.1, 504.2, 608.2a]
#[test]
fn howling_mine() {
    let start = || {
        let mut s = Scenario::new()
            .library(A, "9 Forest")
            .library(B, "9 Forest")
            .battlefield(A, "Howling Mine")
            .start(A, PostcombatMain);
        s.to_turn(B, Draw);
        s
    };
    let mut s = start();
    assert_eq!(s.names(B, Zone::Hand).len(), 1, "the normal draw has happened");
    s.resolve();
    assert_eq!((s.names(B, Zone::Hand).len(), s.names(A, Zone::Hand).len()), (2, 0));
}

// ---- What triggers ----

// It triggers on casting, so it resolves before the spell, and even if the spell
// is countered. [CR 601.2i, 603.2, 603.3]
#[test]
fn casting_a_spell() {
    let mut s = Scenario::new()
        .hand(A, "Shock; Memnite")
        .battlefield(A, "Guttersnipe; Mountain")
        .start(A, PrecombatMain);
    s.cast_at(A, "Shock", "Guttersnipe");
    assert_eq!(s.stack(), ["Shock", "Guttersnipe ability"]);
    s.resolve();
    assert_eq!((s.life(B), s.stack().len()), (18, 1));
    s.resolve().cast(A, "Memnite");
    assert_eq!(s.stack(), ["Memnite"]);
}

// Drawing two cards is two events. [CR 121.2, 603.2c, 603.2]
#[test]
fn drawing_cards() {
    let mut s = Scenario::new()
        .hand(A, "Vision Skeins")
        .library(A, "2 Forest")
        .library(B, "2 Forest")
        .battlefield(A, "2 Island; Underworld Dreams")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Vision Skeins").expects(A, Reason::TriggerOrder);
    s.trigger("Underworld Dreams").resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 18));
}

// [CR 119.9, 603.2, 608.2h]
#[test]
fn gaining_life() {
    let mut s = Scenario::new()
        .hand(A, "Angel's Mercy")
        .battlefield(A, "4 Plains; Sanguine Bond; Soul Warden")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Angel's Mercy").target(&["B"]).resolve();
    assert_eq!((s.life(A), s.life(B)), (27, 13));
}

// Each time it becomes the target; the ability resolves first.
// [CR 603.2, 601.2i, 602.2b]
#[test]
fn becoming_a_target() {
    let mut s = Scenario::new()
        .hand(B, "Unsummon")
        .battlefield(A, "Phantasmal Bear; Prodigal Pyromancer")
        .battlefield(B, "Island")
        .start(A, PrecombatMain);
    s.activate("Prodigal Pyromancer").target(&["B"]);
    assert_eq!(s.stack().len(), 1, "a player was the target");
    s.cast_at(B, "Unsummon", "Phantasmal Bear");
    assert_eq!(s.stack()[1..], ["Unsummon", "Phantasmal Bear ability"]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Phantasmal Bear"]);
    s.resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Unsummon"]);
}

// [CR 508.1m, 508.2, 508.3a, 508.5]
#[test]
fn attacking() {
    let mut s = Scenario::new()
        .battlefield(A, "Vicious Conquistador; Agate-Blade Assassin; Memnite")
        .start(A, PrecombatMain);
    s.attack(&["Vicious Conquistador", "Agate-Blade Assassin", "Memnite"]);
    s.trigger("Agate-Blade Assassin").resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (21, 18));
}

// Only a change from untapped to tapped counts. [CR 603.2e, 603.2e#1]
#[test]
fn becoming_tapped() {
    let mut s = Scenario::new()
        .hand(B, "Cryptic Command")
        .library(B, "Forest")
        .battlefield(A, "City of Brass; Reassembling Skeleton")
        .start(A, PrecombatMain);
    s.activate("City of Brass").choose(Choice::Mana(ManaType::Blue));
    assert_eq!(s.stack(), ["City of Brass ability"]);
    s.resolve();
    assert_eq!(s.life(A), 19);
}

// ---- State triggers ----

// It triggers as soon as the state is true, not again while the ability is on the
// stack, and again afterwards if it is still true. [CR 603.8, 603.8#1]
#[test]
fn a_state_trigger() {
    let mut s = Scenario::new()
        .hand(A, "Stifle; Memnite")
        .hand(B, "Shock")
        .battlefield(A, "Emperor Crocodile; Memnite; Island")
        .battlefield(B, "Mountain")
        .start(A, PrecombatMain);
    assert!(s.stack().is_empty());
    s.cast_at(B, "Shock", "Memnite").resolve();
    assert_eq!(s.stack(), ["Emperor Crocodile ability"]);
    let before = s.game.clone();
    s.expects(A, Reason::Priority).pass().expects(B, Reason::Priority);
    assert_eq!(s.stack(), ["Emperor Crocodile ability"], "only once");
    s.game = before;
    // Countered, it triggers right away again.
    s.cast_at(A, "Stifle", "Emperor Crocodile ability").resolve();
    assert_eq!(s.stack(), ["Emperor Crocodile ability"]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Island"]);
}

// ---- Delayed triggers ----

// [CR 603.7, 603.7a, 603.7b, 603.7d, 513.1a, 603.2b]
#[test]
fn a_delayed_trigger() {
    let mut s = Scenario::new()
        .hand(A, "Liberate; Liberate")
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .battlefield(A, "4 Plains; Hill Giant; Memnite")
        .start(A, PrecombatMain);
    s.cast_at(A, "Liberate", "Hill Giant").resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
    s.to(End);
    assert_eq!(s.stack(), ["Liberate ability"]);
    // One cast now has to wait for the next end step.
    s.cast_at(A, "Liberate", "Memnite").resolve().resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Memnite"]);
    assert_eq!(s.names(A, Zone::Battlefield).last().unwrap(), "Hill Giant");
    s.to_turn(B, End);
    assert_eq!(s.stack(), ["Liberate ability"]);
    s.resolve().to_turn(A, End);
    assert!(s.stack().is_empty(), "each triggers only once");
}

// A creature exiled by Liberate in response returns only once; the effect tracks
// one object. [CR 603.7c, 400.7]
#[test]
fn a_delayed_trigger_finds_only_its_object() {
    let mut s = Scenario::new()
        .hand(A, "2 Liberate")
        .library(A, "9 Forest")
        .battlefield(A, "4 Plains; Hill Giant")
        .start(A, PrecombatMain);
    s.cast_at(A, "Liberate", "Hill Giant").cast_at(A, "Liberate", "Hill Giant").resolve();
    s.resolve().to(End);
    assert_eq!(s.stack().len(), 1, "the second one did not resolve");
}

// ---- Reflexive triggers ----

// The target is chosen only after the sacrifice, and the players may respond.
// [CR 603.12, 603.12#1, 603.5, 118.12]
#[test]
fn a_reflexive_trigger() {
    let start = |other| {
        let mut s = Scenario::new()
            .hand(A, "Dahar Master")
            .battlefield(A, "4 Mountain")
            .battlefield(A, other)
            .start(A, PrecombatMain);
        s.cast_and_resolve(A, "Dahar Master");
        assert_eq!(s.stack(), ["Dahar Master ability"], "even if nothing can be sacrificed");
        s.pass().pass();
        s
    };
    let mut s = start("Memnite");
    s.yes_no(A, Reason::MayPay, true).expects(A, Reason::Targets);
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    s.target(&["B"]).expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Dahar Master ability"]);
    s.resolve();
    assert_eq!(s.life(B), 18);

    let mut s = start("Memnite");
    s.yes_no(A, Reason::MayPay, false).expects(A, Reason::Priority);
    assert!(s.stack().is_empty());

    let mut s = start("");
    s.expects(A, Reason::Priority);
    assert!(s.stack().is_empty());
}

// ---- Linked abilities ----

// [CR 607.1, 607.2a, 603.6c, 610.3]
#[test]
fn exiled_until_it_leaves() {
    let mut s = Scenario::new()
        .hand(A, "2 Journey to Nowhere; Disenchant")
        .battlefield(A, "6 Plains")
        .battlefield(B, "Hill Giant; Craw Wurm")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Journey to Nowhere").target(&["Hill Giant"]).resolve();
    s.cast_and_resolve(A, "Journey to Nowhere").target(&["Craw Wurm"]).resolve();
    assert_eq!(s.names(B, Zone::Exile), ["Hill Giant", "Craw Wurm"]);
    s.cast_at(A, "Disenchant", "Journey to Nowhere").resolve().resolve();
    // Only the card exiled with this one, and under its owner's control.
    assert_eq!(s.names(B, Zone::Battlefield), ["Hill Giant"]);
    assert_eq!(s.names(B, Zone::Exile), ["Craw Wurm"]);
    let giant = s.game.object(s.permanent("Hill Giant")).unwrap();
    assert_eq!(giant.controller, Some(B));
}

// It leaves before its first ability resolves: the second one resolves first and
// finds nothing, and the creature stays exiled. [CR 607.2a, 603.6c]
#[test]
fn leaving_before_the_first_ability_resolves() {
    let mut s = Scenario::new()
        .hand(A, "Journey to Nowhere")
        .hand(B, "Disenchant")
        .battlefield(A, "2 Plains")
        .battlefield(B, "Hill Giant; 2 Plains")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Journey to Nowhere").target(&["Hill Giant"]);
    s.cast_at(B, "Disenchant", "Journey to Nowhere").resolve();
    assert_eq!(s.stack().len(), 2);
    s.resolve();
    assert!(s.names(B, Zone::Battlefield).contains(&"Hill Giant".into()));
    s.resolve();
    assert_eq!(s.names(B, Zone::Exile), ["Hill Giant"]);
}

// If the ability that exiles was copied, both cards return.
// [CR 607.3, 707.10]
#[test]
fn a_copied_linked_ability() {
    let mut s = Scenario::new()
        .hand(A, "Journey to Nowhere; Disenchant")
        .battlefield(A, "6 Plains; Strionic Resonator")
        .battlefield(B, "Hill Giant; Craw Wurm")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Journey to Nowhere").target(&["Hill Giant"]);
    s.activate("Strionic Resonator").target(&["Journey to Nowhere ability"]).pay();
    s.pass().pass().target(&["Craw Wurm"]).resolve().resolve();
    assert!(s.names(B, Zone::Battlefield).is_empty());
    s.cast_at(A, "Disenchant", "Journey to Nowhere").resolve().resolve();
    assert_eq!(s.names(B, Zone::Battlefield).len(), 2);
}

// ---- Abilities triggering from abilities triggering ----

// Bob's ability goes on the stack in the first pass although he isn't the active
// player, because Alice's triggered from it. So hers resolves first.
// [CR 603.3b, 701.6a, 118.12a]
#[test]
fn an_ability_that_triggers_from_a_trigger() {
    for lands in ["Plains", "2 Plains"] {
        let mut s = Scenario::new()
            .hand(A, "Memnite")
            .battlefield(A, "Strict Proctor")
            .battlefield(B, &format!("Soul Warden; {lands}"))
            .start(A, PrecombatMain);
        s.cast_and_resolve(A, "Memnite").expects(A, Reason::Priority);
        assert_eq!(s.stack(), ["Soul Warden ability", "Strict Proctor ability"]);
        s.pass().pass();
        if lands == "2 Plains" {
            s.yes_no(B, Reason::MayPay, true).pay();
            assert_eq!(s.stack(), ["Soul Warden ability"]);
            s.resolve();
            assert_eq!(s.life(B), 21);
        } else {
            assert_eq!((s.stack().len(), s.life(B)), (0, 20), "it was countered");
        }
    }
}

// Attacking isn't a permanent entering. [CR 603.2, 603.3b]
#[test]
fn a_trigger_with_another_cause() {
    let mut s = Scenario::new()
        .battlefield(A, "Vicious Conquistador")
        .battlefield(B, "Strict Proctor")
        .start(A, PrecombatMain);
    s.attack(&["Vicious Conquistador"]);
    assert_eq!(s.stack(), ["Vicious Conquistador ability"]);
}

// Phantasmal Bear's ability triggers while the others are being put on the stack.
// It waits until they all are, so there is nothing to order. [CR 603.3b]
#[test]
fn triggering_while_triggers_go_on_the_stack() {
    let mut s = Scenario::new()
        .hand(A, "Flametongue Kavu")
        .battlefield(A, "4 Mountain; Soul Warden; Phantasmal Bear")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Flametongue Kavu").trigger("Flametongue Kavu");
    s.target(&["Phantasmal Bear"]).expects(A, Reason::Priority);
    assert_eq!(
        s.stack(),
        ["Flametongue Kavu ability", "Soul Warden ability", "Phantasmal Bear ability"]
    );
}

// ---- "One or more", "once each turn" ----

// Two creatures dying together are one event of "one or more", which the ability
// sees although its source dies with them. [CR 603.2c, 603.10a]
#[test]
fn one_or_more() {
    let mut s = Scenario::new()
        .hand(B, "Day of Judgment")
        .library(A, "2 Forest")
        .battlefield(A, "Morbid Opportunist; 2 Memnite")
        .battlefield(B, "4 Plains")
        .start(B, PrecombatMain);
    s.cast_and_resolve(B, "Day of Judgment");
    assert_eq!(s.stack(), ["Morbid Opportunist ability"]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest"]);
}

// "This ability triggers only once each turn." [CR 603.2]
#[test]
fn triggering_once_each_turn() {
    let mut s = Scenario::new()
        .hand(B, "3 Shock")
        .library(A, "4 Forest")
        .library(B, "4 Forest")
        .battlefield(A, "Morbid Opportunist; 3 Memnite")
        .battlefield(B, "3 Mountain")
        .start(B, PrecombatMain);
    s.cast_at(B, "Shock", "Memnite").resolve();
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    s.cast_at(B, "Shock", "Memnite").resolve();
    assert_eq!(s.stack().len(), 0, "not again this turn");
    s.to_turn(A, PrecombatMain).cast_at(B, "Shock", "Memnite").resolve();
    assert_eq!(s.stack().len(), 1, "a new turn");
}

// "Do this only once each turn": it triggers until it has been done, and others
// of it on the stack do nothing then. [CR 603.2h]
#[test]
fn doing_it_once_each_turn() {
    let mut s = Scenario::new()
        .hand(A, "Lightning Bolt; Shock; Gut Shot; Memnite")
        .battlefield(A, "Ancient Cornucopia; 3 Mountain")
        .start(A, PrecombatMain);
    s.cast_at(A, "Lightning Bolt", "B");
    s.pass().pass();
    s.yes_no(A, Reason::May, false);
    assert_eq!(s.life(A), 20);
    s.cast_at(A, "Shock", "B");
    assert_eq!(s.stack().len(), 3, "it wasn't done yet, so it triggers again");
    s.begin_cast(A, "Gut Shot").choose(Choice::PayMana(ManaType::Red)).target(&["B"]).pay();
    assert_eq!(s.stack().len(), 5);
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(s.life(A), 21);
    s.resolve(); // Gut Shot
    assert_eq!(s.stack(), ["Lightning Bolt", "Shock", "Ancient Cornucopia ability"]);
    s.pass().pass().expects(A, Reason::Priority);
    assert_eq!((s.life(A), s.stack().len()), (21, 2), "nothing happened");
}

// A colorless spell doesn't trigger it; one of two colors gives 2 life.
// [CR 105.2, 105.2b, 105.2c, 603.2]
#[test]
fn counting_colors() {
    let mut s = Scenario::new()
        .hand(A, "Watchwolf; Memnite")
        .battlefield(A, "Ancient Cornucopia; Forest; Plains")
        .start(A, PrecombatMain);
    s.cast(A, "Memnite");
    assert_eq!(s.stack().len(), 1);
    s.resolve().cast(A, "Watchwolf");
    s.pass().pass().yes_no(A, Reason::May, true);
    assert_eq!(s.life(A), 22);
}

// ---- Modes, and triggering more than once ----

// The mode is chosen as the ability goes on the stack. One without a legal target can't
// be chosen. [CR 603.3c, 700.2b, 603.3d]
#[test]
fn a_modal_trigger() {
    let start = |field: &str| {
        let mut s = Scenario::new()
            .hand(A, "Knight of Autumn")
            .battlefield(A, "2 Forest; Plains")
            .battlefield(B, field)
            .start(A, PrecombatMain);
        s.cast(A, "Knight of Autumn").pass().pass().expects(A, Reason::Mode);
        s
    };
    let mut s = start("Hill Giant");
    assert_eq!(s.options(), [Choice::Mode(0), Choice::Mode(2)]);
    s.mode(0).resolve();
    let knight = s.game.object(s.permanent("Knight of Autumn")).unwrap();
    assert_eq!(knight.counters.values().sum::<u32>(), 2);
    let mut s = start("Sol Ring");
    s.mode(1).target(&["Sol Ring"]).resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Sol Ring"]);
}

// It counts for its own controller's permanents, for anything that enters, and for
// what enters together with it. Two of them don't add to each other. [CR 603.2d]
#[test]
fn triggering_an_additional_time() {
    let start = |mine: &str| {
        Scenario::new()
            .hand(A, "Elvish Visionary; Panharmonicon")
            .library(A, "9 Forest")
            .battlefield(A, "8 Forest")
            .battlefield(A, mine)
            .battlefield(B, "Soul Warden")
            .start(A, PrecombatMain)
    };
    let mut s = start("Panharmonicon");
    s.cast(A, "Elvish Visionary").pass().pass().trigger("Elvish Visionary").priority(A);
    let of = |s: &Play, name: &str| s.stack().iter().filter(|n| n.starts_with(name)).count();
    assert_eq!((of(&s, "Elvish Visionary"), of(&s, "Soul Warden")), (2, 1));
    let mut s = start("2 Panharmonicon");
    s.cast(A, "Elvish Visionary").pass().pass();
    s.trigger("Elvish Visionary").trigger("Elvish Visionary").priority(A);
    assert_eq!(of(&s, "Elvish Visionary"), 3);
    // Something else entering isn't an artifact or creature.
    let mut s = Scenario::new()
        .battlefield(A, "Panharmonicon; Phyrexian Arena")
        .library(A, "9 Forest")
        .start(A, Upkeep);
    s.priority(A);
    assert_eq!(s.stack().len(), 1);
}

// The instances have their own targets and are about the same attack.
// [CR 603.2d, 508.3a]
#[test]
fn attacking_twice_as_hard() {
    let mut s = Scenario::new()
        .battlefield(A, "Isshin, Two Heavens as One; Agate-Blade Assassin")
        .start(A, DeclareAttackers);
    s.attack(&["Agate-Blade Assassin"]).trigger("Agate-Blade Assassin").priority(A);
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!((s.life(A), s.life(B)), (22, 18));
}

// It sees itself sacrificed, and what is sacrificed at the same time. Dying in another
// way isn't enough. [CR 603.10, 603.10a, 701.21a]
#[test]
fn sacrificing() {
    let start = || {
        Scenario::new()
            .hand(A, "Innocent Blood; Murder")
            .battlefield(A, "4 Swamp; Mayhem Devil")
            .battlefield(B, "Hill Giant; Memnite")
            .start(A, PrecombatMain)
    };
    let mut s = start();
    s.cast(A, "Innocent Blood").pass().pass().expects(B, Reason::Sacrifice).select(&["Memnite"]);
    s.trigger("Mayhem Devil");
    for _ in 0..2 {
        s.expects(A, Reason::Targets).target(&["B"]);
    }
    s.resolve().resolve();
    assert_eq!(s.life(B), 18);
    let mut s = start();
    s.cast_at(A, "Murder", "Memnite").resolve();
    assert!(s.stack().is_empty());
}

// [CR 603.10e, 701.6a]
#[test]
fn a_spell_is_countered() {
    let mut s = Scenario::new()
        .hand(A, "Shock; Shock")
        .hand(B, "Counterspell; Unsummon")
        .library(A, "2 Forest")
        .battlefield(A, "Multani's Presence; 2 Mountain; Memnite")
        .battlefield(B, "3 Island; Hill Giant; Multani's Presence")
        .start(A, PrecombatMain);
    s.cast_at(A, "Shock", "B").pass().cast_at(B, "Counterspell", "Shock").resolve();
    assert_eq!(s.stack(), ["Multani's Presence ability"], "only of its controller");
    s.resolve();
    // Without a legal target a spell doesn't resolve, but nothing counters it.
    s.cast_at(A, "Shock", "Hill Giant").pass().cast_at(B, "Unsummon", "Hill Giant");
    s.resolve().resolve();
    assert_eq!((s.names(A, Zone::Hand).len(), s.stack().len()), (1, 0));
}

// It triggers although abilities of artifacts can't be activated. [CR 603.2a]
#[test]
fn triggering_when_nothing_can_be_activated() {
    let mut s = Scenario::new()
        .battlefield(A, "Null Rod; Howling Mine; Sol Ring")
        .library(A, "3 Forest")
        .start(A, Draw);
    assert!(!s.can_activate("Sol Ring"));
    assert_eq!(s.stack(), ["Howling Mine ability"]);
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
}

// ---- "Until" ----

// They come back at the same moment, so each sees the other enter. Nothing uses the
// stack for it. [CR 610.3, 610.3c, 610.3d, 610.3d#1]
#[test]
fn two_banisher_priests() {
    let mut s = Scenario::new()
        .hand(A, "2 Banisher Priest; Day of Judgment")
        .battlefield(A, "10 Plains")
        .battlefield(B, "2 Soul Warden")
        .start(A, PrecombatMain);
    // The one still there sees the second Priest, and gains life for both.
    s.cast(A, "Banisher Priest").pass().pass();
    s.expects(A, Reason::Targets).target(&["Soul Warden"]).trigger("Soul Warden").priority(A);
    s.resolve().resolve().resolve();
    s.cast(A, "Banisher Priest").pass().pass();
    s.expects(A, Reason::Targets).target(&["Soul Warden"]).resolve().resolve();
    assert_eq!(s.names(B, Zone::Exile), ["Soul Warden", "Soul Warden"]);
    let life = s.life(B);
    s.cast(A, "Day of Judgment").pass().pass().expects(A, Reason::GraveyardOrder);
    s.select(&["Banisher Priest#1", "Banisher Priest#2"]).trigger("Soul Warden").priority(A);
    assert_eq!(s.names(B, Zone::Battlefield), ["Soul Warden", "Soul Warden"]);
    assert_eq!(s.stack().len(), 2);
    s.resolve().resolve();
    assert_eq!(s.life(B), life + 2);
}

// Unlike with Journey to Nowhere, nothing is exiled if the Priest is already gone.
// [CR 610.3b]
#[test]
fn the_priest_is_already_gone() {
    let mut s = Scenario::new()
        .hand(A, "Banisher Priest")
        .hand(B, "Murder")
        .battlefield(A, "3 Plains")
        .battlefield(B, "Hill Giant; 3 Swamp")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Banisher Priest").target(&["Hill Giant"]);
    s.cast_at(B, "Murder", "Banisher Priest").resolve();
    assert_eq!(s.stack(), ["Banisher Priest ability"]);
    s.resolve();
    assert!(s.names(B, Zone::Exile).is_empty());
    assert!(s.names(B, Zone::Battlefield).contains(&"Hill Giant".into()));
}

// It goes back to the zone it came from. [CR 610.3]
#[test]
fn back_to_the_hand() {
    let mut s = Scenario::new()
        .hand(A, "Brain Maggot; Murder")
        .hand(B, "Hill Giant; Forest")
        .battlefield(A, "5 Swamp")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Brain Maggot").target(&["B"]).pass().pass();
    assert_eq!(s.candidates(), ["Hill Giant"]);
    s.select(&["Hill Giant"]).priority(A);
    assert_eq!(s.names(B, Zone::Exile), ["Hill Giant"]);
    s.cast_at(A, "Murder", "Brain Maggot").resolve();
    assert_eq!(s.names(B, Zone::Hand).len(), 2);
    assert!(s.names(B, Zone::Exile).is_empty() && s.stack().is_empty());
}

// Each ability is about its own kicker cost only. [CR 607.2i, 607.4, 603.4]
#[test]
fn two_kicker_costs() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Thunderscape Battlemage")
            .hand(B, "3 Forest")
            .battlefield(A, "3 Mountain; 2 Swamp; Forest")
            .battlefield(B, "Phyrexian Arena")
            .start(A, PrecombatMain);
        s.begin_cast(A, "Thunderscape Battlemage").expects(A, Reason::OptionalCosts);
        s
    };
    let mut s = start();
    s.choose(Choice::OptionalCost(3)).choose(Choice::Done).pay().pass().pass();
    s.target(&["Phyrexian Arena"]).priority(A);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!((s.names(B, Zone::Hand).len(), s.names(B, Zone::Graveyard).len()), (3, 1));
    let mut s = start();
    s.choose(Choice::OptionalCost(1)).choose(Choice::Done).pay().pass().pass();
    s.target(&["B"]).priority(A);
    assert_eq!(s.stack().len(), 1);
    s.pass().pass().select(&["Forest#1", "Forest#2"]).select(&["Forest#1", "Forest#2"]);
    s.priority(A);
    assert_eq!((s.names(B, Zone::Hand).len(), s.names(B, Zone::Graveyard).len()), (1, 2));
}

// It triggers when it is itself returned, as everybody could see it. [CR 603.10a, 603.6c]
#[test]
fn returned_to_the_hand() {
    let mut s = Scenario::new()
        .hand(B, "2 Boomerang")
        .battlefield(A, "Warped Devotion; Memnite")
        .battlefield(B, "4 Island")
        .start(B, PrecombatMain);
    for _ in 0..2 {
        s.cast_at(
            B,
            "Boomerang",
            if s.names(A, Zone::Graveyard).is_empty() { "Memnite" } else { "Warped Devotion" },
        );
        s.resolve();
        assert_eq!(s.stack(), ["Warped Devotion ability"]);
        s.resolve();
        assert!(s.names(A, Zone::Hand).is_empty());
    }
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite", "Warped Devotion"]);
}

// Two creatures die at once, but it triggers only once, for the one its controller
// chooses. (No real card was found with such an ability.) [CR 603.7b]
#[test]
fn one_of_several_simultaneous_events() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Vigil", mana_cost: "{B}", types: [Sorcery], abilities: [
                Spell(effects: [Delayed(ability: (
                    when: Moves(what: [Type(Creature)], from: Battlefield, to: Graveyard),
                    body: (effects: [GainLife(who: You, amount: Power(Triggering))]),
                ))]),
            ])]"#,
        )
        .hand(A, "Vigil; 2 Day of Judgment")
        .battlefield(A, "Swamp; 8 Plains; Hill Giant")
        .battlefield(B, "Craw Wurm; Memnite")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Vigil").cast(A, "Day of Judgment").pass().pass();
    s.expects(B, Reason::GraveyardOrder).select(&["Craw Wurm", "Memnite"]);
    s.expects(A, Reason::WhichEvent);
    assert_eq!(s.candidates().len(), 3);
    s.select(&["Craw Wurm"]).priority(A);
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.life(A), 26);
}

// Abilities of cards that aren't on the battlefield usually do nothing. [CR 113.6]
#[test]
fn abilities_work_on_the_battlefield() {
    let mut s = Scenario::new()
        .hand(A, "Memnite; Soul Warden")
        .graveyard(A, "Soul Warden; Prodigal Sorcerer; Sol Ring")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Memnite");
    assert!(s.stack().is_empty());
    assert_eq!(s.options(), [Choice::Pass]);
}
