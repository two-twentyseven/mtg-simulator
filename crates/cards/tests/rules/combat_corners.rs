//! Less common situations in combat, each worked out from the text of the rules.
//! CR 506.4, 508-510, 702.2, 702.19.

use Step::*;
use mtg_cards::scenario::*;

const CHANDRA: &str = "Chandra Nalaar (3 loyalty)";
/// A Siege, a creature that tramples over planeswalkers, and a way to destroy anything.
const CARDS: &str = r#"[
    (name: "Siege", types: [Battle], subtypes: ["Siege"], defense: 2),
    (name: "Rusher", types: [Creature], power: 7, toughness: 7, abilities: [
        Keyword(TrampleOverPlaneswalkers),
    ]),
    (name: "Farewell", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Not(Player), OneOf([
            Type(Creature), Type(Planeswalker), Type(Battle), Type(Enchantment),
        ])])], effects: [Destroy(Target(0))]),
    ]),
]"#;

fn scene(mine: &str, theirs: &str) -> Scenario {
    scene_with("[]", mine, theirs)
}
/// With more cards for this test only.
fn scene_with(cards: &str, mine: &str, theirs: &str) -> Scenario {
    Scenario::new().define(CARDS).define(cards).battlefield(A, mine).battlefield(B, theirs)
}
/// "Gate" does this for {0}, as often as one likes.
fn gate(targets: &str, effects: &str) -> String {
    format!(
        r#"[(name: "Gate", types: [Artifact], abilities: [
            Activated(cost: [Mana("{{0}}")], body: (targets: [{targets}], effects: [{effects}])),
        ])]"#
    )
}
const FROM_HAND: &str = "All([In(Hand), OwnedBy(You)])";

// ---- Declaring ----

// An attacker sacrificed for mana isn't one afterward, but the rest is.
// [CR 508.1i, 508.1k]
#[test]
fn an_attacker_sacrificed_to_pay() {
    let mut s = scene("Blood Pet; Memnite; 3 Swamp", "Propaganda").start(A, BeginCombat);
    s.attack(&["Blood Pet", "Memnite"]).expects(A, Reason::ManaAbilities);
    for source in ["Swamp", "Swamp#2", "Swamp#3", "Blood Pet"] {
        s.activate(source);
    }
    s.pay().expects(A, Reason::Priority);
    assert_eq!(s.game.turn().attackers.len(), 1);
    s.to(EndCombat);
    assert_eq!(s.life(B), 19);
}

// Attackers are tapped before anything is paid, so they can't pay by tapping.
// [CR 508.1f, 508.1i]
#[test]
fn an_attacker_cant_tap_to_pay() {
    let mut s = scene("Llanowar Elves; Forest", "Propaganda").start(A, BeginCombat);
    if s.legal() != [""] {
        s.attack(&["Llanowar Elves"]).choose(Choice::Pay).expects(A, Reason::Attackers);
        assert!(!s.tapped("Llanowar Elves") && !s.tapped("Forest"));
    }
    let mut s = scene("Llanowar Elves; 2 Forest", "Propaganda").start(A, BeginCombat);
    s.attack(&["Llanowar Elves"]).pay().expects(A, Reason::Priority);
}

// Blockers aren't tapped, so a blocker can. It still blocks and deals damage.
// [CR 509.1a, 509.1e, 506.4b, 510.1d]
#[test]
fn a_blocker_that_taps_to_pay() {
    let mut s = scene("Archangel of Tithes; Memnite", "Llanowar Elves").start(A, BeginCombat);
    s.attack(&["Archangel of Tithes", "Memnite"]);
    s.block(&[("Llanowar Elves", "Memnite")]).expects(B, Reason::ManaAbilities);
    s.activate("Llanowar Elves").pay().expects(A, Reason::Priority);
    assert!(s.tapped("Llanowar Elves"));
    s.to(EndCombat);
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    assert_eq!((s.names(B, Zone::Graveyard).len(), s.life(B)), (1, 17));
}

// "For each of those creatures": blocking two attackers costs as much as one. [CR 509.1d]
#[test]
fn the_cost_is_for_each_blocker() {
    let mut s = scene("Archangel of Tithes; Memnite; Hill Giant", "Palace Guard; 2 Forest")
        .start(A, BeginCombat);
    s.attack(&["Archangel of Tithes", "Memnite", "Hill Giant"]);
    s.block(&[("Palace Guard", "Memnite"), ("Palace Guard", "Hill Giant")]);
    s.pay().expects(A, Reason::Priority);
    let tapped = [s.tapped("Forest"), s.tapped("Forest#2")];
    assert_eq!(tapped.iter().filter(|t| **t).count(), 1);
}

// The total cost doesn't change while it is paid. [CR 508.1h]
#[test]
fn the_cost_to_attack_is_locked_in() {
    let cards = r#"[
        (name: "Toll", types: [Enchantment], abilities: [
            AttackCost(whom: You, cost: [Mana("{1}")],
                       only_if: Compare(Count(All([Type(Artifact)])), Ge, N(1))),
        ]),
        (name: "Bauble", types: [Artifact], abilities: [
            Activated(cost: [Sacrifice(what: [This])], body: (effects: [AddMana([Black])])),
        ]),
    ]"#;
    let mut s = scene_with(cards, "Hill Giant; Bauble", "Toll").start(A, BeginCombat);
    s.attack(&["Hill Giant"]).activate("Bauble").expects(A, Reason::ManaAbilities);
    assert_eq!(s.mana(A).len(), 1);
    s.pay().expects(A, Reason::Priority);
    assert_eq!((s.mana(A).len(), s.game.turn().attackers.len()), (0, 1));
}

// It is the number of requirements that counts, not of creatures. [CR 508.1d]
#[test]
fn the_most_requirements_for_attackers() {
    let theirs = "Silent Arbiter; Curse of the Nightly Hunt (on A)";
    let s = scene("Juggernaut; Memnite", theirs).start(A, BeginCombat);
    assert_eq!(s.legal(), ["Juggernaut"], "it has two");
}

// [CR 509.1b, 509.1c]
#[test]
fn the_most_requirements_for_blockers() {
    let blocks = |mine: &str, attack: &[&str], theirs: &str| {
        let mut s = scene(mine, theirs).start(A, BeginCombat);
        s.attack(attack);
        s.legal()
    };
    let two = ["Prized Unicorn", "Prized Unicorn#2"];
    let both = "Palace Guard > Prized Unicorn, Palace Guard > Prized Unicorn";
    assert_eq!(blocks("2 Prized Unicorn", &two, "Palace Guard"), [both]);
    // Everybody has to block it, but only one can.
    let mine = "Stalking Tiger; Lure (on Stalking Tiger)";
    assert_eq!(
        blocks(mine, &["Stalking Tiger"], "Hill Giant; Memnite"),
        ["Hill Giant > Stalking Tiger", "Memnite > Stalking Tiger"]
    );
}

// Requirements and restrictions count anew in each combat phase. [CR 508.1c, 508.1d]
#[test]
fn attacking_again_if_able() {
    let mut s = scene("Juggernaut; Memnite; 4 Mountain", "Silent Arbiter")
        .hand(A, "Relentless Assault")
        .start(A, BeginCombat);
    s.attack(&["Juggernaut"]).to(PostcombatMain);
    s.cast_and_resolve(A, "Relentless Assault").to(BeginCombat);
    assert_eq!(s.legal(), ["Juggernaut"]);
}

// An evasion ability that comes too late changes nothing. [CR 506.4a, 509.1b, 509.1h]
#[test]
fn flying_after_blocks() {
    let card = gate(
        "(what: [Type(Creature)])",
        r#"PutCounters(on: Target(0), kind: "flying", count: N(1))"#,
    );
    let mut s = scene_with(&card, "Hill Giant; Gate", "Craw Wurm").start(A, BeginCombat);
    s.attack(&["Hill Giant"]).block(&[("Craw Wurm", "Hill Giant")]);
    s.activate("Gate").target(&["Hill Giant"]).resolve().to(EndCombat);
    assert_eq!((s.life(B), s.names(A, Zone::Graveyard)), (20, vec!["Hill Giant".into()]));
}

// ---- Damage ----

// Each blocker has to be assigned lethal damage, not just one of them. [CR 702.19b]
#[test]
fn trample_with_two_blockers() {
    let mut s = scene("Stomper Cub", "Runeclaw Bear; Memnite").start(A, BeginCombat);
    s.attack(&["Stomper Cub"]);
    s.block(&[("Runeclaw Bear", "Stomper Cub"), ("Memnite", "Stomper Cub")]).to(CombatDamage);
    s.refuses(Answer::Divide(vec![2, 0, 3]));
    s.refuses(Answer::Divide(vec![1, 1, 3]));
    s.divide(&[("Runeclaw Bear", 2), ("Memnite", 1), ("B", 2)]);
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard).len()), (18, 2));
}

// What another attacker with deathtouch assigns is lethal for this one as well.
// [CR 702.2c, 702.19b]
#[test]
fn trample_beside_deathtouch() {
    let mut s = scene("Typhoid Rats; Stomper Cub", "Craw Wurm; High Ground").start(A, BeginCombat);
    s.attack(&["Typhoid Rats", "Stomper Cub"]);
    s.block(&[("Craw Wurm", "Typhoid Rats"), ("Craw Wurm", "Stomper Cub")]).to(CombatDamage);
    s.expects(A, Reason::CombatDamage).divide(&[("Craw Wurm", 0), ("B", 5)]);
    if s.decision().reason == Reason::CombatDamage {
        s.divide(&[("Typhoid Rats", 1), ("Stomper Cub", 5)]);
    }
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard)), (15, vec!["Craw Wurm".into()]));
}

// For the planeswalker it is the loyalty that counts, deathtouch or not. [CR 702.19c]
#[test]
fn deathtouch_and_a_planeswalker() {
    let mut s = scene("Rusher (1 deathtouch); Memnite", &format!("{CHANDRA}; Runeclaw Bear"))
        .start(A, BeginCombat);
    s.attack_at(&[("Rusher", "Chandra Nalaar"), ("Memnite", "Chandra Nalaar")]);
    s.block(&[("Runeclaw Bear", "Rusher")]).to(CombatDamage);
    s.refuses(Answer::Divide(vec![1, 1, 5]));
    s.divide(&[("Runeclaw Bear", 1), ("Chandra Nalaar", 2), ("B", 4)]);
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard).len()), (16, 2));
}

// The planeswalker is gone, and the attacker is blocked. [CR 506.4c, 702.19e, 702.19f]
#[test]
fn blocked_without_its_planeswalker() {
    let start = |attacker: &str| {
        let mut s = scene(attacker, &format!("{CHANDRA}; Runeclaw Bear"))
            .hand(A, "Farewell")
            .start(A, BeginCombat);
        s.attack_at(&[(attacker, "Chandra Nalaar")]);
        s.cast_at(A, "Farewell", "Chandra Nalaar").resolve();
        s.block(&[("Runeclaw Bear", attacker)]).to(CombatDamage);
        s
    };
    let mut s = start("Rusher");
    s.expects(A, Reason::CombatDamage).divide(&[("Runeclaw Bear", 2), ("B", 5)]);
    assert_eq!(s.life(B), 15);
    // It isn't attacking anything, so there is nothing to trample over to.
    let s = start("Stomper Cub");
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard).len()), (20, 2));
}

// What it attacks is gone after the first damage step. [CR 506.4c, 510.1b, 510.4]
#[test]
fn gone_between_the_damage_steps() {
    for (mine, theirs, target) in [
        ("Siege; Elvish Archers; Hill Giant", "", "Siege"),
        ("Elvish Archers; Hill Giant", "Chandra Nalaar (2 loyalty)", "Chandra Nalaar"),
    ] {
        let mut s = scene(mine, theirs).start(A, BeginCombat);
        s.attack_at(&[("Elvish Archers", target), ("Hill Giant", target)]).to(CombatDamage);
        if target == "Siege" {
            s.resolve(); // It is defeated. [CR 310.12b]
        }
        let there = [A, B].map(|p| s.names(p, Zone::Battlefield)).concat();
        assert!(!there.iter().any(|n| n == target), "{there:?}");
        s.to(EndCombat);
        assert_eq!(s.life(B), 20, "{target}");
    }
}

// Without its blocker, all of it goes through in the second step. [CR 510.4, 702.19d]
#[test]
fn double_strike_and_trample() {
    let mut s = scene("Stomper Cub (1 double strike)", "Runeclaw Bear").start(A, BeginCombat);
    s.attack(&["Stomper Cub"]).block(&[("Runeclaw Bear", "Stomper Cub")]).to(CombatDamage);
    s.divide(&[("Runeclaw Bear", 2), ("B", 3)]).to(EndCombat);
    assert_eq!(s.life(B), 12);
}

// It didn't deal damage in the first step, so it does in the second. [CR 510.4]
#[test]
fn entering_between_the_damage_steps() {
    let card =
        gate("", &format!("Move(what: {FROM_HAND}, to: Battlefield, combat: Some(Attacking()))"));
    let mut s =
        scene_with(&card, "Elvish Archers; Gate", "").hand(A, "Hill Giant").start(A, BeginCombat);
    s.attack(&["Elvish Archers"]).to(CombatDamage);
    assert_eq!(s.life(B), 18);
    s.activate("Gate").resolve().to(EndCombat);
    assert_eq!(s.life(B), 15);
}

// Who it was attacking, even if it is gone. [CR 508.5]
#[test]
fn the_defending_player_of_a_dead_attacker() {
    let mut s = scene("Guiltfeeder", "Memnite")
        .hand(A, "Farewell")
        .graveyard(B, "3 Forest")
        .start(A, BeginCombat);
    s.attack(&["Guiltfeeder"]).block(&[]);
    assert_eq!(s.stack().len(), 1);
    s.cast_at(A, "Farewell", "Guiltfeeder").resolve().resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Battlefield).len()), (17, 0));
}

// ---- Effects that make something attack or block ----

// The effect says what it attacks, but that is gone by then. [CR 508.4b]
#[test]
fn attacking_what_is_gone() {
    for (first, n) in [("", 2), ("Destroy(Target(1)),", 1)] {
        let card = gate(
            "(what: [Type(Creature)]), (what: [Type(Planeswalker)])",
            &format!("{first} Join(what: Target(0), combat: Attacking(whom: Some(Target(1))))"),
        );
        let mut s = scene_with(&card, "Gate; Memnite; Hill Giant", CHANDRA).start(A, BeginCombat);
        s.attack(&["Memnite"]).activate("Gate");
        s.target(&["Hill Giant"]).target(&["Chandra Nalaar"]).resolve();
        assert_eq!(s.game.turn().attackers.len(), n, "{first}");
    }
}

// Battles that an opponent protects can be chosen, also one's own. [CR 508.4, 508.7c]
#[test]
fn battles_to_attack() {
    let mut s = scene("Siege; Skyknight Vanguard", "").start(A, BeginCombat);
    s.attack(&["Skyknight Vanguard"]).pass().pass().expects(A, Reason::AttackWhat);
    assert_eq!(s.candidates(), ["B", "Siege"]);
    s.select(&["Siege"]).block(&[]).to(EndCombat);
    assert_eq!(s.life(B), 19);
    assert_eq!(s.game.chars(s.permanent("Siege")).defense, Some(1));
    let mut s = scene("Siege; Hill Giant", "3 Island").hand(B, "Portal Mage").start(A, BeginCombat);
    s.attack(&["Hill Giant"]).cast(B, "Portal Mage").resolve();
    s.target(&["Hill Giant"]).pass().pass().yes_no(B, Reason::May, true);
    s.expects(B, Reason::AttackWhat);
    assert_eq!(s.candidates(), ["B", "Siege"]);
}

// [CR 506.3e, 509.4a]
#[test]
fn entering_blocking_the_attacker_of_a_battle() {
    let card =
        gate("", &format!("Move(what: {FROM_HAND}, to: Battlefield, combat: Some(Blocking()))"));
    let mut s =
        scene_with(&card, "Siege; Hill Giant", "Gate").hand(B, "Craw Wurm").start(A, BeginCombat);
    s.attack_at(&[("Hill Giant", "Siege")]).priority(B).activate("Gate").resolve();
    assert_eq!(s.game.turn().attackers[0].blockers.len(), 1);
}

// Restrictions on declaring attackers don't matter for it. [CR 508.7b]
#[test]
fn reselecting_beyond_the_limit() {
    let theirs = format!("{CHANDRA}; Crawlspace; 3 Island");
    let mut s = scene("Hill Giant; Memnite; Runeclaw Bear", &theirs)
        .hand(B, "Portal Mage")
        .start(A, BeginCombat);
    s.attack_at(&[("Hill Giant", "Chandra Nalaar"), ("Memnite", "B"), ("Runeclaw Bear", "B")]);
    s.cast(B, "Portal Mage").resolve().target(&["Hill Giant"]).pass().pass();
    s.yes_no(B, Reason::May, true).select(&["B"]).to(EndCombat);
    assert_eq!(s.life(B), 14);
}

/// How many abilities like this trigger when the Gate makes B's Craw Wurm block Hill
/// Giant.
fn made_to_block(when: &str, before: &[(&str, &str)]) -> usize {
    let watcher = format!(
        r#"(name: "Watcher", types: [Enchantment], abilities: [
            Triggered(when: {when}, body: (effects: [GainLife(who: You, amount: N(1))])),
        ])]"#
    );
    let gate = gate(
        "(what: [Type(Creature), ControlledBy(You)]), (what: [Attacking])",
        "Join(what: Target(0), combat: Blocking(what: Some(Target(1))))",
    );
    let card = gate.replace("),\n        ])]", &format!("),\n        ]), {watcher}"));
    let mut s =
        scene_with(&card, "Memnite; Hill Giant", "Watcher; Gate; Craw Wurm").start(A, BeginCombat);
    s.attack(&["Memnite", "Hill Giant"]).block(before);
    while !s.stack().is_empty() {
        s.resolve();
    }
    s.priority(B).activate("Gate").target(&["Craw Wurm"]).target(&["Hill Giant"]).resolve();
    s.stack().len()
}

// "Blocks" triggers if it wasn't a blocking creature, "blocks a creature" if it wasn't
// blocking that one. [CR 509.3a, 509.3b]
#[test]
fn triggers_when_an_effect_makes_it_block() {
    let blocks = "Blocks(what: [Type(Creature)])";
    let blocks_a = "Blocks(what: [Type(Creature)], each: true)";
    assert_eq!((made_to_block(blocks, &[]), made_to_block(blocks_a, &[])), (1, 1));
    let memnite = [("Craw Wurm", "Memnite")];
    assert_eq!((made_to_block(blocks, &memnite), made_to_block(blocks_a, &memnite)), (0, 1));
    let giant = [("Craw Wurm", "Hill Giant")];
    assert_eq!((made_to_block(blocks, &giant), made_to_block(blocks_a, &giant)), (0, 0));
}

// "Blocks a creature" doesn't trigger for one that enters blocking. [CR 509.3b]
#[test]
fn a_sentry_that_enters_blocking() {
    let mut s = Scenario::new()
        .hand(B, "Loyal Sentry")
        .battlefield(A, "Hill Giant")
        .battlefield(B, "Aetherplasm")
        .start(A, BeginCombat);
    s.attack(&["Hill Giant"]).block(&[("Aetherplasm", "Hill Giant")]);
    s.pass().pass().yes_no(B, Reason::May, true).select(&["Loyal Sentry"]);
    s.expects(A, Reason::Priority);
    assert_eq!(s.game.turn().attackers[0].blockers.len(), 1);
    assert!(s.stack().is_empty());
}

// A creature that enters attacking never attacked, and the player isn't attacked by it.
// [CR 508.3b, 508.4, 508.6]
#[test]
fn it_never_attacked() {
    let cards = r#"[(name: "Tally", types: [Artifact], abilities: [
        Activated(cost: [Mana("{0}")], body: (effects: [
            GainLife(who: You, amount: AttackedWith(You)),
        ])),
    ])]"#;
    let mut s = scene_with(cards, "Skyknight Vanguard; Tally", "").start(A, BeginCombat);
    s.attack(&["Skyknight Vanguard"]).resolve();
    assert_eq!(s.game.turn().attackers.len(), 2);
    s.activate("Tally").resolve();
    assert_eq!(s.life(A), 21);
}

// The token that enters attacking doesn't trigger "is attacked" again. [CR 508.3b, 508.3e]
#[test]
fn attacking_tokens_and_curses() {
    let mut s = scene("Skyknight Vanguard", "Curse of Shallow Graves (on B)").start(A, BeginCombat);
    s.attack(&["Skyknight Vanguard"]);
    while s.decision().reason == Reason::TriggerOrder {
        s.trigger("Skyknight Vanguard");
    }
    assert_eq!(s.stack().len(), 2, "one each");
    let mut resolved = 0;
    while !s.stack().is_empty() {
        s.pass().pass();
        if s.decision().reason == Reason::May {
            s.yes_no(A, Reason::May, false);
        }
        resolved += 1;
    }
    assert_eq!((resolved, s.game.turn().attackers.len()), (2, 2));
}
