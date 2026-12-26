//! Activated and mana abilities. CR 113, 602, 605.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::ManaType::{self, Black, Blue, Colorless, Green, White};

// The ability is an object on the stack with no characteristics of its own.
// [CR 701.2a, 602.1, 602.2, 602.2a, 602.2b, 113.7, 113.3b, 405.1, 115.1c, 117.1, 117.1b]
#[test]
fn activating_an_ability() {
    let mut s = Scenario::new()
        .battlefield(A, "Prodigal Pyromancer")
        .battlefield(B, "Memnite")
        .start(A, PrecombatMain);
    s.activate("Prodigal Pyromancer").target(&["Memnite"]);
    assert_eq!(s.stack(), ["Prodigal Pyromancer ability"]);
    let o = s.game.object(s.game.stack()[0]).unwrap();
    assert_eq!(o.controller, Some(A));
    let c = s.game.chars(o.id);
    assert!(c.types.is_empty() && c.colors.is_empty() && c.name.is_empty());
    assert!(s.tapped("Prodigal Pyromancer") && !s.can_activate("Prodigal Pyromancer"));
    s.expects(A, Reason::Priority).resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
    assert!(s.stack().is_empty() && s.names(A, Zone::Graveyard).is_empty());
}

// {T} abilities of a creature that came under control this turn can't be used;
// others can, and artifacts that aren't creatures don't care.
// [CR 602.5a, 302.6]
#[test]
fn summoning_sickness() {
    let mut s = Scenario::new()
        .hand(A, "Prodigal Pyromancer; Llanowar Elves; Mogg Fanatic; Sol Ring; Forest")
        .battlefield(A, "3 Mountain; Forest; Sol Ring; Mountain; Mountain")
        .start(A, PrecombatMain);
    for card in ["Prodigal Pyromancer", "Llanowar Elves", "Mogg Fanatic"] {
        s.cast_and_resolve(A, card);
    }
    assert!(!s.can_activate("Prodigal Pyromancer") && !s.can_activate("Llanowar Elves"));
    assert!(s.can_activate("Mogg Fanatic"), "sacrificing isn't {{T}}");
}

// The ability is independent of its source.
// [CR 113.7a, 608.2h]
#[test]
fn an_ability_whose_source_is_gone() {
    let mut s = Scenario::new()
        .hand(B, "Shock")
        .battlefield(A, "Prodigal Pyromancer")
        .battlefield(B, "Mountain")
        .start(A, PrecombatMain);
    s.activate("Prodigal Pyromancer").target(&["B"]);
    s.cast_at(B, "Shock", "Prodigal Pyromancer").resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Prodigal Pyromancer"]);
    s.resolve();
    assert_eq!(s.life(B), 19);
    // The damage is dealt by the permanent it was. [CR 609.7]
    let mut damage = s.batches().flatten().filter_map(|e| match e {
        Event::Damage { source, target: Entity::Player(B), .. } => Some(s.name(*source)),
        _ => None,
    });
    assert_eq!(damage.next().unwrap(), "Prodigal Pyromancer");
}

// Stifle hits abilities on the stack, but not spells, and not mana abilities.
// [CR 701.6a, 605.3b, 113.9]
#[test]
fn countering_an_ability() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .hand(B, "Stifle")
        .battlefield(A, "Mogg Fanatic; Llanowar Elves")
        .battlefield(B, "Island")
        .start(A, PrecombatMain);
    s.cast(A, "Memnite").activate("Llanowar Elves").priority(B);
    assert!(!s.offers("Stifle"));
    s.resolve().priority(A).activate("Mogg Fanatic").target(&["B"]);
    s.priority(B).begin_cast(B, "Stifle");
    assert_eq!(s.candidates(), ["Mogg Fanatic ability"]);
    s.target(&["Mogg Fanatic ability"]).pay().resolve();
    assert!(s.stack().is_empty());
    assert_eq!(s.life(B), 20);
    assert_eq!(s.names(A, Zone::Graveyard), ["Mogg Fanatic"], "costs are not refunded");
}

// Several costs at once, one of them exiling cards from a graveyard.
// [CR 602.1a, 118.3, 601.2h]
#[test]
fn exiling_cards_from_the_graveyard() {
    let start = |cards| {
        Scenario::new()
            .graveyard(A, cards)
            .graveyard(B, "5 Forest")
            .battlefield(A, "Mountain; Grim Lavamancer")
            .start(A, PrecombatMain)
    };
    assert!(!start("Forest").can_activate("Grim Lavamancer"));
    let mut s = start("Forest; Shock; Memnite");
    s.activate("Grim Lavamancer").target(&["B"]).pay();
    s.select(&["Memnite", "Forest"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Shock"]);
    s.resolve();
    assert_eq!(s.life(B), 18);
}

// [CR 118.3b, 119.4, 602.2b]
#[test]
fn paying_life() {
    let start = |life| {
        Scenario::new()
            .library(A, "Forest; Island; Plains")
            .battlefield(A, "3 Swamp; Greed")
            .life(A, life)
            .start(A, PrecombatMain)
    };
    let mut s = start(5);
    s.activate("Greed").pay();
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (3, 0));
    // Again in response to itself. [CR 117.7]
    s.activate("Greed").pay();
    assert_eq!((s.life(A), s.stack().len()), (1, 2));
    assert!(!s.can_activate("Greed"));
    s.resolve().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest", "Island"]);
}

// [CR 107.3a, 602.2b]
#[test]
fn an_ability_with_x() {
    let mut s =
        Scenario::new().battlefield(A, "4 Mountain; Cinder Elemental").start(A, PrecombatMain);
    s.activate("Cinder Elemental").expects(A, Reason::X).x(3).target(&["B"]).pay().resolve();
    assert_eq!(s.life(B), 17);
}

// [CR 602.1b, 602.5d, 307.5]
#[test]
fn only_as_a_sorcery() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .battlefield(A, "Westfold Rider")
        .battlefield(B, "Westfold Rider; Sol Ring")
        .start(A, PrecombatMain);
    assert!(s.can_activate("Westfold Rider"));
    s.cast(A, "Memnite");
    assert!(!s.can_activate("Westfold Rider"), "the stack isn't empty");
    s.resolve().priority(B);
    let theirs = s.game.battlefield()[1];
    let uses = |c: &Choice| matches!(c, Choice::Activate { obj, .. } if *obj == theirs);
    assert!(!s.options().iter().any(uses), "not their turn");
    s.to(BeginCombat).priority(A);
    assert!(!s.can_activate("Westfold Rider"));
}

// [CR 602.5b]
#[test]
fn only_once_each_turn() {
    let mut s = Scenario::new()
        .battlefield(A, "4 Forest; Salvaged Manaworker")
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .start(A, PrecombatMain);
    s.activate("Forest").activate("Salvaged Manaworker").spend().choose(Choice::Mana(Blue));
    assert_eq!(s.mana(A), [Blue]);
    assert!(!s.can_activate("Salvaged Manaworker"));
    s.to_turn(B, PrecombatMain).priority(A);
    assert!(s.can_activate("Salvaged Manaworker"), "a new turn");
}

// An ability that works in the graveyard, and only there.
// [CR 113.6m, 113.6m#1, 602.2, 110.5b]
#[test]
fn an_ability_in_the_graveyard() {
    let mut s = Scenario::new()
        .graveyard(A, "Reassembling Skeleton")
        .graveyard(B, "Reassembling Skeleton")
        .battlefield(A, "4 Swamp")
        .start(A, PrecombatMain);
    let offered = s.options().into_iter().filter(
        |c| matches!(c, Choice::Activate { obj, .. } if s.name(*obj) == "Reassembling Skeleton"),
    );
    assert_eq!(offered.count(), 1, "only its owner's");
    s.activate("Reassembling Skeleton").pay().resolve();
    assert!(s.tapped("Reassembling Skeleton"));
    assert!(!s.can_activate("Reassembling Skeleton"));
    assert!(
        !s.batches()
            .flatten()
            .any(|e| matches!(e, Event::Tap { obj } if s.name(*obj) == "Reassembling Skeleton")),
        "it entered tapped"
    );
}

// The card left the graveyard and came back: a new object. [CR 400.7, 113.7a]
#[test]
fn the_card_is_no_longer_there() {
    let mut s = Scenario::new()
        .hand(A, "Raise Dead")
        .graveyard(A, "Reassembling Skeleton")
        .battlefield(A, "6 Swamp")
        .start(A, PrecombatMain);
    s.cast_at(A, "Raise Dead", "Reassembling Skeleton");
    s.activate("Reassembling Skeleton").pay();
    s.activate("Reassembling Skeleton").pay().resolve();
    assert_eq!(s.names(A, Zone::Battlefield).last().unwrap(), "Reassembling Skeleton");
    s.resolve().resolve();
    let there =
        s.names(A, Zone::Battlefield).iter().filter(|n| **n == "Reassembling Skeleton").count();
    assert_eq!((there, s.names(A, Zone::Hand).len()), (1, 0));
}

// ---- Mana abilities ----

// [CR 113.4, 605.1a, 605.3a, 605.3b, 106.4, 106.1b, 109.4a]
#[test]
fn mana_abilities_resolve_at_once() {
    let mut s = Scenario::new()
        .battlefield(A, "Sol Ring; City of Brass")
        .battlefield(B, "Manalith")
        .start(A, PrecombatMain);
    s.activate("Sol Ring");
    assert_eq!((s.mana(A), s.stack().len()), (vec![Colorless, Colorless], 0));
    s.expects(A, Reason::Priority).pass();
    s.activate("Manalith").expects(B, Reason::ManaColor);
    let colors = s.options();
    assert_eq!(colors.len(), 5, "colorless isn't a color");
    s.choose(Choice::Mana(Green));
    assert_eq!(s.mana(B), [Green]);
}

// It could add mana, but it has a target or might move a card from a library, so
// it uses the stack. [CR 605.1a, 605.5a]
#[test]
fn not_mana_abilities() {
    let mut s = Scenario::new()
        .hand(A, "Shock")
        .library(A, "Island")
        .battlefield(A, "Chromatic Sphere; Forest; Mountain")
        .start(A, PrecombatMain);
    // While casting a spell only mana abilities can be activated.
    s.begin_cast(A, "Shock").target(&["B"]).expects(A, Reason::ManaAbilities);
    let sphere = s.permanent("Chromatic Sphere");
    assert!(
        !s.options().iter().any(|c| matches!(c, Choice::Activate { obj, .. } if *obj == sphere))
    );
    s.activate("Mountain").spend();
    s.activate("Chromatic Sphere").activate("Forest").spend();
    assert_eq!(s.stack(), ["Shock", "Chromatic Sphere ability"]);
    s.pass().pass().choose(Choice::Mana(White));
    assert_eq!((s.mana(A), s.names(A, Zone::Hand)), (vec![White], vec!["Island".into()]));
}

// The mana from one mana ability can pay for another, but an ability can't be
// activated again while it is being activated.
// [CR 605.3a, 605.3c, 602.2b]
#[test]
fn a_mana_ability_inside_another() {
    let mut s = Scenario::new()
        .hand(A, "Unsummon")
        .battlefield(A, "Forest; Salvaged Manaworker")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Unsummon").target(&["Salvaged Manaworker"]);
    s.activate("Salvaged Manaworker").expects(A, Reason::ManaAbilities);
    assert!(!s.can_activate("Salvaged Manaworker"));
    s.activate("Forest").spend().choose(Choice::Mana(Blue)).spend();
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Salvaged Manaworker"]);
}

// A creature that is summoning sick can be tapped for a cost without {T}.
// [CR 302.6, 107.5, 602.5a]
#[test]
fn tapping_another_creature() {
    let mut s = Scenario::new()
        .hand(A, "2 Memnite")
        .battlefield(A, "Springleaf Drum")
        .start(A, PrecombatMain);
    assert!(!s.can_activate("Springleaf Drum"));
    s.cast_and_resolve(A, "Memnite").cast_and_resolve(A, "Memnite");
    s.activate("Springleaf Drum").select(&["Memnite#2"]).choose(Choice::Mana(Black));
    assert_eq!(s.mana(A), [ManaType::Black]);
    assert!(s.tapped("Memnite#2") && !s.tapped("Memnite"));
}

// The triggered mana ability resolves right after the one that triggered it, and
// its mana helps pay for the spell being cast.
// [CR 605.1b, 605.4, 605.4a, 605.4a#1, 106.12, 106.12a]
#[test]
fn a_triggered_mana_ability() {
    let mut s = Scenario::new()
        .hand(A, "Runeclaw Bear")
        .battlefield(A, "Forest; Swamp")
        .battlefield(B, "Vernal Bloom; Forest")
        .start(A, PrecombatMain);
    s.activate("Swamp");
    assert_eq!(s.mana(A), [Black]);
    s.to(PostcombatMain).begin_cast(A, "Runeclaw Bear").activate("Forest");
    assert_eq!(s.mana(A), [Green, Green]);
    s.pay();
    assert_eq!(s.stack(), ["Runeclaw Bear"]);
    // The mana goes to whoever tapped the Forest, not the enchantment's controller.
    assert!(s.mana(B).is_empty());
}
// "Whenever this land becomes tapped" isn't a mana ability, as it makes no mana.
// [CR 605.5a, 603.3, 603.2e]
#[test]
fn a_trigger_that_makes_no_mana() {
    let mut s = Scenario::new()
        .hand(A, "Memnite; Shock")
        .battlefield(A, "City of Brass")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Shock").target(&["B"]).activate("City of Brass");
    s.choose(Choice::Mana(ManaType::Red)).pay();
    // It waited until the spell was cast, and goes on the stack above it.
    s.expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Shock", "City of Brass ability"]);
    s.resolve();
    assert_eq!((s.life(A), s.life(B)), (19, 20));
}

// If casting the spell fails, the mana ability is undone and nothing triggers.
// [CR 734.1, 734.2, 601.2, 118.3c]
#[test]
fn a_mana_ability_reversed() {
    let mut s = Scenario::new()
        .hand(A, "Runeclaw Bear")
        .battlefield(A, "City of Brass; Forest")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Runeclaw Bear").activate("City of Brass").choose(Choice::Mana(Green));
    s.choose(Choice::Pay).expects(A, Reason::UndoMana);
    s.choose(Choice::Undo(s.permanent("City of Brass"))).expects(A, Reason::Priority);
    assert!(s.stack().is_empty() && s.mana(A).is_empty() && !s.tapped("City of Brass"));
    // They have priority as before, and can do anything they could. [CR 734.2]
    assert!(s.options().contains(&Choice::Pass) && s.can_activate("City of Brass"));
    s.begin_cast(A, "Runeclaw Bear");
}

// "Each player may also reverse" them: if she doesn't, the mana stays and the
// ability that triggered from tapping the land does too. [CR 734.1]
#[test]
fn a_mana_ability_kept() {
    let mut s = Scenario::new()
        .hand(A, "Runeclaw Bear")
        .battlefield(A, "City of Brass; Forest")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Runeclaw Bear").activate("City of Brass").choose(Choice::Mana(Green));
    s.choose(Choice::Pay);
    s.choose(Choice::Keep(s.permanent("City of Brass")));
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand), ["Runeclaw Bear"]);
    assert_eq!(s.stack(), ["City of Brass ability"]);
    assert_eq!((s.mana(A), s.tapped("City of Brass")), (vec![Green], true));
    s.resolve().cast(A, "Runeclaw Bear");
    assert!(s.tapped("Forest"));
}

// The mana a triggered mana ability added stays with the rest, once.
// [CR 734.1, 605.4a]
#[test]
fn keeping_what_a_triggered_mana_ability_added() {
    let mut s = Scenario::new()
        .hand(A, "Craw Wurm")
        .battlefield(A, "3 Forest; Vernal Bloom")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Craw Wurm").activate("Forest").choose(Choice::Pay);
    s.choose(Choice::Keep(s.permanent("Forest"))).expects(A, Reason::Priority);
    assert_eq!(s.mana(A), [Green, Green]);
}

// A mana ability can't be undone if its mana was spent on another that stays.
// [CR 734.1]
#[test]
fn mana_spent_on_a_mana_ability_that_stays() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Craw Wurm")
            .battlefield(A, "5 Forest; Blood Pet; Salvaged Manaworker")
            .start(A, PrecombatMain);
        s.begin_cast(A, "Craw Wurm").activate("Salvaged Manaworker");
        s.activate("Blood Pet").choose(Choice::Pay).answer(Answer::Choose(0));
        s.choose(Choice::Mana(ManaType::Red)).choose(Choice::Pay).expects(A, Reason::UndoMana);
        s
    };
    let mut s = start();
    s.choose(Choice::Keep(s.permanent("Salvaged Manaworker"))).expects(A, Reason::Priority);
    assert_eq!(
        (s.mana(A), s.names(A, Zone::Graveyard)),
        (vec![ManaType::Red], vec!["Blood Pet".into()])
    );

    let mut s = start();
    s.choose(Choice::Undo(s.permanent("Salvaged Manaworker"))).expects(A, Reason::UndoMana);
    let [_, Choice::Keep(pet)] = s.options()[..] else { panic!() };
    s.choose(Choice::Keep(pet)).expects(A, Reason::Priority);
    assert_eq!(
        (s.mana(A), s.names(A, Zone::Graveyard)),
        (vec![ManaType::Black], vec!["Blood Pet".into()])
    );
    assert!(s.can_activate("Salvaged Manaworker"), "its use was undone");
}

// The same if the mana was made beforehand. [CR 734.1]
#[test]
fn mana_from_an_earlier_ability_spent_on_one_that_stays() {
    let mut s = Scenario::new()
        .hand(A, "Craw Wurm")
        .battlefield(A, "6 Forest; Salvaged Manaworker")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Craw Wurm").activate("Forest").activate("Salvaged Manaworker");
    s.choose(Choice::Pay).answer(Answer::Choose(0)).choose(Choice::Mana(ManaType::Red));
    s.choose(Choice::Pay);
    s.choose(Choice::Keep(s.permanent("Salvaged Manaworker")));
    s.expects(A, Reason::Priority);
    assert_eq!((s.mana(A), s.tapped("Forest")), (vec![ManaType::Red], true));
}

// Strionic Resonator copies a triggered ability, not an activated one.
// [CR 707.10, 707.10b, 113.3c, 602.1]
#[test]
fn copying_an_ability() {
    let mut s = Scenario::new()
        .hand(A, "Elvish Visionary")
        .library(A, "Forest; Island; Plains")
        .battlefield(A, "4 Forest; Strionic Resonator; Mogg Fanatic")
        .start(A, PrecombatMain);
    s.activate("Mogg Fanatic").target(&["B"]);
    assert!(!s.can_activate("Strionic Resonator"));
    s.resolve().cast_and_resolve(A, "Elvish Visionary");
    s.activate("Strionic Resonator").target(&["Elvish Visionary ability"]).pay().resolve();
    assert_eq!(s.stack(), ["Elvish Visionary ability", "Elvish Visionary ability"]);
    s.resolve().resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Forest", "Island"]);
}

// ---- Choices of an opponent ----

// The controller chooses first. The ability is still theirs. [CR 602.3, 602.3b]
#[test]
fn an_opponent_chooses_a_target() {
    let mut s = Scenario::new()
        .battlefield(A, "Cuombajj Witches; Memnite")
        .battlefield(B, "Eager Cadet")
        .start(A, PrecombatMain);
    s.activate("Cuombajj Witches").expects(A, Reason::Targets).target(&["Eager Cadet"]);
    s.expects(B, Reason::Targets).target(&["Memnite"]);
    let ability = s.game.object(s.game.stack()[0]).unwrap();
    assert_eq!(ability.controller, Some(A));
    s.pay().resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Eager Cadet"]);
}

// [CR 601.7, 601.7b, 115.3]
#[test]
fn an_opponent_chooses_targets_of_a_spell() {
    let mut s = Scenario::new()
        .hand(A, "Volcanic Offering")
        .battlefield(A, "5 Mountain; Wasteland")
        .battlefield(B, "Wasteland; Wastes; City of Brass; Craw Wurm; Memnite")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Volcanic Offering").expects(A, Reason::Targets);
    assert_eq!(s.candidates(), ["Wasteland", "City of Brass"]);
    s.target(&["City of Brass"]).expects(B, Reason::Targets).target(&["Wasteland"]);
    s.expects(A, Reason::Targets).target(&["Craw Wurm"]);
    s.expects(B, Reason::Targets).target(&["Craw Wurm"]);
    s.pay().resolve();
    assert_eq!(s.names(B, Zone::Battlefield), ["Wastes", "Memnite"]);
}

// ---- When mana abilities can be activated ----

// It needs priority, so it can't pay for a spell being cast. [CR 602.5e, 605.3a]
#[test]
fn only_as_an_instant() {
    let mut s = Scenario::new()
        .hand(A, "Shock; Memnite")
        .graveyard(A, "Reassembling Skeleton")
        .battlefield(A, "Lion's Eye Diamond; Mountain")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Shock").target(&["B"]);
    assert!(!s.can_activate("Lion's Eye Diamond"));
    s.pay();
    let obj = s.find(Zone::Graveyard, A, "Reassembling Skeleton");
    let skeleton = Choice::Activate { obj, ability: 0 };
    assert!(!s.options().contains(&skeleton), "the mana has to be there first");
    s.activate("Lion's Eye Diamond").choose(Choice::Mana(Black));
    assert_eq!(s.mana(A), [Black; 3]);
    assert!(s.names(A, Zone::Hand).is_empty());
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3, "Shock is on the stack");
    assert!(s.options().contains(&skeleton));
}

// Without creatures it adds nothing, but it is still a mana ability.
// [CR 605.1, 605.2, 605.2#1, 605.3]
#[test]
fn a_mana_ability_that_adds_nothing() {
    for (creatures, mana) in [("Sol Ring", 0), ("Memnite; Hill Giant", 2)] {
        let mut s = Scenario::new()
            .battlefield(A, &format!("Gaea's Cradle; {creatures}"))
            .battlefield(B, "Memnite")
            .start(A, PrecombatMain);
        s.activate("Gaea's Cradle").expects(A, Reason::Priority);
        assert_eq!((s.stack().len(), s.mana(A).len()), (0, mana));
    }
}

// A spell that adds mana uses the stack and can't be cast to pay for another one.
// [CR 605.5, 605.5b]
#[test]
fn a_spell_that_adds_mana() {
    let mut s = Scenario::new()
        .hand(A, "Dark Ritual; Murder")
        .battlefield(A, "Swamp")
        .battlefield(B, "Memnite")
        .start(A, PrecombatMain);
    assert!(!s.offers("Murder"));
    s.cast(A, "Dark Ritual");
    assert_eq!((s.stack().len(), s.mana(A).len()), (1, 0));
    s.resolve();
    assert_eq!(s.mana(A), [Black; 3]);
    s.begin_cast(A, "Murder").target(&["Memnite"]).spend().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
}
