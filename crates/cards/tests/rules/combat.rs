use Step::*;
use mtg_cards::scenario::*;

// [CR 119.2, 508.1a, 508.1f, 508.1k, 510.1b, 510.2, 120.3a, 302.4a, 506.2, 120.2a, 119.3]
#[test]
fn unblocked_attackers_damage_the_player() {
    let mut s =
        Scenario::new().battlefield(A, "Hill Giant; 2 Runeclaw Bear").start(A, PrecombatMain);
    s.attack(&["Hill Giant", "Runeclaw Bear#2"]);
    // Attackers tap; the active player then gets priority. [CR 508.2]
    s.expects(A, Reason::Priority);
    assert!(s.tapped("Hill Giant") && s.tapped("Runeclaw Bear#2") && !s.tapped("Runeclaw Bear"));
    assert_eq!(s.life(B), 20);
    s.to(CombatDamage);
    assert_eq!(s.life(B), 15);
    s.expects(A, Reason::Priority);
    // One batch: the damage is simultaneous.
    let damage = |b: &&Vec<Event>| b.iter().any(|e| matches!(e, Event::Damage { .. }));
    assert_eq!(s.batches().filter(damage).count(), 1);
}

// [CR 508.1a, 302.6, 302.5, 506.3]
#[test]
fn who_can_attack() {
    let s = Scenario::new()
        .battlefield(
            A,
            "Hill Giant; Gray Ogre (tapped); Goblin Piker (sick); Forest; Craw Wurm (damage 1)",
        )
        .battlefield(B, "Runeclaw Bear")
        .start(A, PrecombatMain);
    assert_eq!(s.can_attack(), ["Hill Giant", "Craw Wurm"]);
}

// A creature cast this turn must wait for its controller's next turn.
// [CR 302.6, 508.1a]
#[test]
fn summoning_sickness_ends_on_your_next_turn() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Memnite");
    assert!(s.can_attack().is_empty());
    s.to_turn(A, PrecombatMain);
    assert_eq!(s.can_attack(), ["Memnite"]);
}

// It may block straight away.
// [CR 302.6, 509.1a]
#[test]
fn a_new_creature_can_block() {
    let mut s = Scenario::new()
        .battlefield(A, "Runeclaw Bear")
        .battlefield(B, "Hill Giant (sick)")
        .start(A, PrecombatMain);
    s.attack(&["Runeclaw Bear"]).block(&[("Hill Giant", "Runeclaw Bear")]);
    s.to(CombatDamage);
    assert_eq!(s.names(A, Zone::Graveyard), ["Runeclaw Bear"]);
}

// [CR 508.1, 509.1, 509.1a, 703.4i, 703.4j]
#[test]
fn illegal_declarations_are_refused() {
    let mut s = Scenario::new()
        .battlefield(A, "Hill Giant; Gray Ogre; Goblin Piker (sick)")
        .battlefield(B, "Runeclaw Bear; Watchwolf (tapped); Forest")
        .start(A, DeclareAttackers);
    let [giant, ogre, piker, bear, wolf, forest] =
        ["Hill Giant", "Gray Ogre", "Goblin Piker", "Runeclaw Bear", "Watchwolf", "Forest"]
            .map(|n| s.permanent(n));
    s.refuses(Answer::Attack(vec![(piker, B.into())]));
    s.refuses(Answer::Attack(vec![(bear, B.into())]));
    s.refuses(Answer::Attack(vec![(giant, A.into())]));
    s.refuses(Answer::Attack(vec![(giant, B.into()), (giant, B.into())]));
    s.refuses(Answer::Choose(0));
    s.answer(Answer::Attack(vec![(giant, B.into())]));
    s.to(DeclareBlockers);
    s.expects(B, Reason::Blockers);
    s.refuses(Answer::Block(vec![(wolf, giant)]));
    s.refuses(Answer::Block(vec![(forest, giant)]));
    s.refuses(Answer::Block(vec![(bear, ogre)]));
    s.refuses(Answer::Block(vec![(bear, giant), (bear, giant)]));
    s.answer(Answer::Block(vec![(bear, giant)]));
    s.expects(A, Reason::Priority); // [CR 509.2]
}

// A 3/3 and a 2/2 trade blows; both deal damage at once, so a 2/2 facing a 2/2
// dies together with it.
// [CR 510.1c, 510.1d, 510.2, 120.3e, 302.4b, 302.7, 704.5g, 509.1g, 509.1h, 120.5, 703.4k, 703.4m]
#[test]
fn blocked_creatures_fight() {
    let mut s = Scenario::new()
        .battlefield(A, "Hill Giant; Runeclaw Bear")
        .battlefield(B, "Glory Seeker; Walking Corpse")
        .start(A, BeginCombat);
    s.attack(&["Hill Giant", "Runeclaw Bear"]);
    s.block(&[("Glory Seeker", "Hill Giant"), ("Walking Corpse", "Runeclaw Bear")]);
    s.to(CombatDamage);
    assert_eq!(s.life(B), 20, "blocked creatures don't damage the player");
    assert_eq!(s.names(A, Zone::Battlefield), ["Hill Giant"]);
    assert_eq!(s.damage("Hill Giant"), 2);
    assert_eq!(s.names(A, Zone::Graveyard), ["Runeclaw Bear"]);
    let mut dead = s.names(B, Zone::Graveyard);
    dead.sort();
    assert_eq!(dead, ["Glory Seeker", "Walking Corpse"]);
    // All three died in a single event. [CR 704.3]
    let deaths = |b: &Vec<Event>| b.iter().filter(|e| matches!(e, Event::Destroy { .. })).count();
    assert_eq!(s.batches().map(deaths).max(), Some(3));
}

// Under current rules damage may be split freely; it need not be lethal to the
// first creature before going to the next.
// [CR 510.1c, 510.1e, 510.1]
#[test]
fn dividing_damage_among_blockers() {
    let start = || {
        let mut s = Scenario::new()
            .battlefield(A, "Rumbling Baloth")
            .battlefield(B, "Hill Giant; Runeclaw Bear; Memnite")
            .start(A, BeginCombat);
        s.attack(&["Rumbling Baloth"]);
        let all = ["Hill Giant", "Runeclaw Bear", "Memnite"].map(|b| (b, "Rumbling Baloth"));
        s.block(&all);
        s.to(CombatDamage);
        s.expects(A, Reason::CombatDamage);
        s
    };
    let mut s = start();
    s.refuses(Answer::Divide(vec![4, 1, 0])); // Too much.
    s.refuses(Answer::Divide(vec![1, 1, 1])); // Too little.
    s.refuses(Answer::Divide(vec![4])); // Not one per creature.
    s.divide(&[("Hill Giant", 1), ("Runeclaw Bear", 1), ("Memnite", 2)]);
    // 3 + 2 + 1 damage kills the Baloth.
    assert_eq!(s.names(A, Zone::Graveyard), ["Rumbling Baloth"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
    assert_eq!((s.damage("Hill Giant"), s.damage("Runeclaw Bear")), (1, 1));

    let mut s = start();
    s.divide(&[("Hill Giant", 3), ("Memnite", 1)]);
    let mut dead = s.names(B, Zone::Graveyard);
    dead.sort();
    assert_eq!(dead, ["Hill Giant", "Memnite"]);
}

// [CR 510.1a, 120.8, 120.2a]
#[test]
fn zero_power_deals_no_damage() {
    let mut s = Scenario::new()
        .battlefield(A, "Runeclaw Bear")
        .battlefield(B, "Phyrexian Walker")
        .start(A, BeginCombat);
    s.attack(&["Runeclaw Bear"]).block(&[("Phyrexian Walker", "Runeclaw Bear")]);
    s.to(CombatDamage);
    assert_eq!((s.damage("Phyrexian Walker"), s.damage("Runeclaw Bear")), (2, 0));
    let hits = s.batches().flatten().filter(|e| matches!(e, Event::Damage { .. })).count();
    assert_eq!(hits, 1);
}

// [CR 510.1a, 510.1c]
#[test]
fn zero_power_attackers() {
    let start = || {
        let mut s = Scenario::new()
            .battlefield(A, "Phyrexian Walker")
            .battlefield(B, "2 Memnite")
            .start(A, BeginCombat);
        s.attack(&["Phyrexian Walker"]);
        s
    };
    let hits =
        |s: &Play| s.batches().flatten().filter(|e| matches!(e, Event::Damage { .. })).count();
    let mut s = start();
    s.block(&[]).to(EndCombat);
    assert_eq!((s.life(B), hits(&s)), (20, 0));
    // Blocked by two: there is nothing to divide, so nobody is asked.
    let mut s = start();
    s.block(&[("Memnite", "Phyrexian Walker"), ("Memnite#2", "Phyrexian Walker")]);
    s.to(EndCombat);
    assert_eq!((s.damage("Phyrexian Walker"), hits(&s)), (2, 2));
}

// [CR 302.6, 508.1a]
#[test]
fn a_creature_cast_this_turn_cannot_attack() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .battlefield(A, "Runeclaw Bear")
        .library(A, "9 Forest")
        .library(B, "9 Forest")
        .start(A, End);
    s.to_turn(A, PrecombatMain).cast_and_resolve(A, "Memnite");
    assert_eq!(s.can_attack(), ["Runeclaw Bear"]);
}

// [CR 511.3, 506.4, 508.1k]
#[test]
fn combat_ends() {
    let mut s = Scenario::new()
        .battlefield(A, "Hill Giant; Runeclaw Bear")
        .battlefield(B, "Glory Seeker; Craw Wurm")
        .start(A, BeginCombat);
    s.attack(&["Hill Giant", "Runeclaw Bear"]);
    s.block(&[("Glory Seeker", "Hill Giant"), ("Craw Wurm", "Runeclaw Bear")]);
    s.to(CombatDamage);
    // The dead have left combat, but the Giant stays blocked. [CR 509.1h]
    let giant = s.permanent("Hill Giant");
    let attackers = &s.game.turn().attackers;
    assert_eq!(attackers.len(), 1);
    assert_eq!((attackers[0].obj, attackers[0].blocked), (giant, Some(true)));
    assert!(attackers[0].blockers.is_empty());
    s.to(EndCombat);
    assert_eq!(s.game.turn().attackers.len(), 1, "until the end of the step");
    s.to(PostcombatMain);
    assert!(s.game.turn().attackers.is_empty());
}

// Damage earlier in the turn counts.
// [CR 120.6, 704.5g]
#[test]
fn earlier_damage_adds_up() {
    let mut s = Scenario::new()
        .battlefield(A, "Memnite")
        .battlefield(B, "Rumbling Baloth (damage 3)")
        .start(A, BeginCombat);
    s.attack(&["Memnite"]).block(&[("Rumbling Baloth", "Memnite")]);
    s.to(CombatDamage);
    assert_eq!(s.names(B, Zone::Graveyard), ["Rumbling Baloth"]);
}
