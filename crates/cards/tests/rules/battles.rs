//! Battles, excess damage, combined loyalty costs, and Circling Vultures.
//! CR 116.2e, 120.3h, 120.4a, 120.10, 310, 606.5, 704.5v-704.5y.

use Step::*;
use mtg_cards::scenario::*;

const CHANDRA: &str = "Chandra Nalaar (6 loyalty)";
/// The real battles are double-faced, so these stand in for their front faces.
const BATTLES: &str = r#"[
    (name: "Invasion", mana_cost: "{1}{R}", types: [Battle], subtypes: ["Siege"], defense: 4),
    (name: "Standoff", mana_cost: "{1}{R}", types: [Battle], defense: 3),
    (name: "Alarmed Siege", types: [Battle], subtypes: ["Siege"], defense: 2, abilities: [
        Triggered(when: Damage(source: [], to: [Type(Battle)]),
                  body: (effects: [GainLife(who: You, amount: N(1))])),
    ]),
    (name: "Hush", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(effects: [Counter(All([In(Stack), TriggeredAbility]))]),
    ]),
    (name: "Blank", types: [Enchantment], abilities: [
        Static(what: [Type(Battle)], does: [LoseAbilities]),
    ]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(BATTLES)
}
fn defense(s: &Play, name: &str) -> Option<i32> {
    s.game.chars(s.permanent(name)).defense
}

// It enters with its defense, and is protected by an opponent of its controller, who
// can attack it. [CR 310.1, 310.2, 310.4a, 310.4b, 310.4c, 310.5, 310.9, 310.9a, 310.9b, 310.12a, 210.1]
#[test]
fn casting_a_siege() {
    let mut s = scene()
        .hand(A, "Invasion")
        .battlefield(A, "2 Mountain; Hill Giant; Memnite")
        .battlefield(B, "Goblin Piker")
        .start(A, PrecombatMain);
    s.cast(A, "Invasion").resolve();
    let battle = s.permanent("Invasion");
    assert_eq!(s.game.object(battle).unwrap().protector, Some(B));
    assert_eq!(s.game.object(battle).unwrap().controller, Some(A));
    assert_eq!(defense(&s, "Invasion"), Some(4));
    s.attack_at(&[("Hill Giant", "Invasion"), ("Memnite", "B")]);
    // Its protector may block. [CR 310.9c, 509.1a]
    s.block(&[("Goblin Piker", "Memnite")]).to(EndCombat);
    // [CR 120.3h, 310.6, 510.1b]
    assert_eq!((defense(&s, "Invasion"), s.life(B)), (Some(1), 20));
}

// Elsewhere it is the printed number, whatever happened to it before. [CR 310.4a]
#[test]
fn defense_off_the_battlefield() {
    let mut s = scene()
        .hand(A, "Invasion; Shock; Shock")
        .battlefield(A, "Invasion; 2 Mountain")
        .start(A, PrecombatMain);
    let of = |s: &Play, zone| s.game.chars(s.find(zone, A, "Invasion")).defense;
    assert_eq!(of(&s, Zone::Hand), Some(4));
    s.cast_at(A, "Shock", "Invasion").resolve().cast_at(A, "Shock", "Invasion").resolve();
    s.resolve(); // It is defeated. [CR 310.12b]
    assert_eq!(of(&s, Zone::Exile), Some(4));
}

// Only during a main phase with an empty stack. [CR 310.1]
#[test]
fn when_a_battle_can_be_cast() {
    let mut s = scene()
        .hand(A, "Invasion")
        .battlefield(A, "2 Mountain")
        .library(A, "Island")
        .start(A, Upkeep);
    assert!(!s.offers("Invasion"));
    s.to(PrecombatMain);
    assert!(s.offers("Invasion"));
    s.to(BeginCombat);
    assert!(!s.offers("Invasion"));
}

// The defending player for creatures that attack it is its protector, who is the only one
// whose creatures can block them. [CR 310.9c, 310.9d, 508.5]
#[test]
fn blocking_for_a_battle() {
    let mut s = scene()
        .battlefield(A, "Invasion; Hill Giant")
        .battlefield(B, "Goblin Piker")
        .start(A, BeginCombat);
    s.attack_at(&[("Hill Giant", "Invasion")]);
    assert_eq!(s.game.turn().attackers[0].defender, B);
    s.block(&[("Goblin Piker", "Hill Giant")]).to(EndCombat);
    assert_eq!(defense(&s, "Invasion"), Some(4));
}

// Its protector can't attack it. A battle without a battle type is protected by its
// controller. With no defense left it is put into the graveyard.
// [CR 122.1g, 310.8, 310.9a, 310.9b, 508.1b, 704.5w]
#[test]
fn who_can_attack_a_battle() {
    let mut s = scene()
        .battlefield(A, "Invasion; Standoff")
        .battlefield(B, "Hill Giant")
        .start(B, BeginCombat);
    // B protects the Siege, but A protects the other one.
    let legal: Vec<_> = s.legal();
    assert_eq!(legal, ["", "Hill Giant", "Hill Giant > Standoff"]);
    s.attack_at(&[("Hill Giant", "Standoff")]).to(EndCombat);

    assert_eq!(s.names(A, Zone::Graveyard), ["Standoff"]);
}

// It can't attack or block. [CR 508.1a, 509.1a, 310.6]
#[test]
fn a_battle_that_is_a_creature() {
    let card = r#"[(name: "Living Siege", types: [Creature, Battle], subtypes: ["Siege"],
        power: 2, toughness: 5, defense: 3)]"#;
    let start = |p| {
        Scenario::new()
            .define(card)
            .battlefield(A, "Living Siege; Memnite")
            .battlefield(B, "Hill Giant")
            .hand(B, "Shock")
            .battlefield(B, "Mountain")
            .start(p, BeginCombat)
    };
    let s = start(A);
    assert_eq!(s.legal(), ["", "Memnite", "Memnite > Living Siege"]);
    let mut s = start(B);
    s.attack(&["Hill Giant"]);
    assert_eq!(s.legal(), ["", "Memnite > Hill Giant"]);
    // Damage has both results. [CR 120.3h]
    s.priority(B).cast_at(B, "Shock", "Living Siege").resolve();
    assert_eq!((defense(&s, "Living Siege"), s.damage("Living Siege")), (Some(1), 2));
}

// "Any target" can be a battle, and damage from a spell removes defense counters too.
// [CR 115.4, 120.3h, 310.6]
#[test]
fn burning_a_battle() {
    let mut s =
        scene().hand(A, "3 Shock").battlefield(A, "Invasion; 3 Mountain").start(A, PrecombatMain);
    s.cast_at(A, "Shock", "Invasion").resolve();
    assert_eq!(defense(&s, "Invasion"), Some(2));
    s.cast_at(A, "Shock", "Invasion").resolve().resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 2);
    assert_eq!(s.names(A, Zone::Exile), ["Invasion"]);
}
// Without the ability that would exile it, it is put into the graveyard. [CR 310.7, 704.5v]
#[test]
fn a_siege_without_its_ability() {
    let s = scene().hand(A, "2 Shock").battlefield(A, "Invasion; Blank; 2 Mountain");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Shock", "Invasion").resolve().cast_at(A, "Shock", "Invasion").resolve();
    assert_eq!(s.names(A, Zone::Graveyard).len(), 3);
}

// A Siege waits until a triggered ability of it has left the stack. [CR 122.1g, 310.7, 704.5v]
#[test]
fn a_siege_waits_for_its_trigger() {
    let mut s = scene()
        .hand(A, "Shock; Hush")
        .battlefield(A, "Alarmed Siege; Mountain")
        .start(A, PrecombatMain);
    s.cast_at(A, "Shock", "Alarmed Siege").resolve().trigger("Alarmed Siege");
    assert_eq!((defense(&s, "Alarmed Siege"), s.stack().len()), (Some(0), 2));
    s.cast_and_resolve(A, "Hush");
    assert!(s.names(A, Zone::Graveyard).contains(&"Alarmed Siege".to_string()));
}

// One that has no protector gets one as a state-based action. [CR 310.11, 704.5x]
#[test]
fn a_battle_without_a_protector() {
    let s = scene().battlefield(A, "Invasion; Standoff").start(A, PrecombatMain);
    let protector = |name: &str| s.game.object(s.permanent(name)).unwrap().protector;
    assert_eq!((protector("Invasion"), protector("Standoff")), (Some(B), Some(A)));
}

// Trample goes on to the battle. [CR 702.19b, 310.6]
#[test]
fn trampling_over_a_blocker_to_a_battle() {
    let mut s = scene()
        .battlefield(A, "Invasion; Stomper Cub")
        .battlefield(B, "Memnite")
        .start(A, BeginCombat);
    s.attack_at(&[("Stomper Cub", "Invasion")]).block(&[("Memnite", "Stomper Cub")]);
    s.pass().pass().divide(&[("Memnite", 2), ("Invasion", 3)]).to(EndCombat);
    assert_eq!((defense(&s, "Invasion"), s.life(B)), (Some(1), 20));
}

// ---- Excess damage ----

fn excess(when: &str) -> String {
    format!(
        r#"[(name: "Watcher", types: [Enchantment], abilities: [
            Triggered(when: {when}, body: (effects: [GainLife(who: You, amount: TriggeringAmount)])),
        ]), (name: "Bolts", mana_cost: "{{0}}", types: [Instant], abilities: [
            Spell(targets: [(what: [Not(Player), AnyTarget]), (what: [Type(Creature)], max: N(2))],
                  effects: [Damage(source: Target(1), to: Target(0), amount: N(3))]),
        ])]"#
    )
}

// The damage from all sources together, beyond what is lethal. [CR 120.10, 702.2c]
#[test]
fn excess_damage() {
    let run = |target: &str, sources: &[&str]| {
        let mine = "Watcher; Hill Giant; Typhoid Rats; Memnite";
        let theirs = format!("Craw Wurm; Wind Drake (damage 1); {CHANDRA}");
        let mut s = Scenario::new()
            .define(&excess("Excess(what: [OneOf([Type(Creature), Type(Planeswalker)])])"))
            .hand(A, "Bolts")
            .battlefield(A, mine)
            .battlefield(B, &theirs)
            .start(A, PrecombatMain);
        s.begin_cast(A, "Bolts").target(&[target]).target(sources).resolve();
        if !s.stack().is_empty() {
            s.resolve();
            assert!(s.stack().is_empty());
        }
        s.life(A) - 20
    };
    // Craw Wurm has toughness 4.
    assert_eq!(run("Craw Wurm", &["Hill Giant"]), 0);
    assert_eq!(run("Craw Wurm", &["Hill Giant", "Memnite"]), 2);
    // 1 damage by a source with deathtouch is lethal.
    assert_eq!(run("Craw Wurm", &["Typhoid Rats"]), 2);
    // A 2/2 that has been dealt 1 already.
    assert_eq!(run("Wind Drake", &["Hill Giant"]), 2);
    // Loyalty 6, and deathtouch doesn't matter.
    assert_eq!(run("Chandra Nalaar", &["Typhoid Rats", "Hill Giant"]), 0);
}

// Combat damage can be excess damage as well, and to a battle or planeswalker what is
// beyond its defense or loyalty. [CR 120.10]
#[test]
fn excess_combat_damage() {
    for (combat, gained) in [("Some(true)", 3), ("Some(false)", 0), ("None", 3)] {
        let when = format!("Excess(what: [Type(Planeswalker)], combat: {combat})");
        let mut s = Scenario::new()
            .define(&excess(&when))
            .battlefield(A, "Watcher; Hill Giant; Memnite")
            .battlefield(B, "Chandra Nalaar (1 loyalty)")
            .start(A, BeginCombat);
        s.attack_at(&[("Hill Giant", "Chandra Nalaar"), ("Memnite", "Chandra Nalaar")]);
        s.to(EndCombat);
        assert_eq!(s.life(A), 20 + gained, "{combat}");
    }
    let mut s = Scenario::new()
        .define(BATTLES)
        .define(&excess("Excess(what: [Type(Battle)])"))
        .hand(A, "Bolts")
        .battlefield(A, "Watcher; Standoff; Hill Giant; Memnite")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Bolts").target(&["Standoff"]).target(&["Hill Giant", "Memnite"]);
    s.resolve().resolve();
    assert_eq!(s.life(A), 23);
}

// If something is both, the greater excess counts. [CR 120.10]
#[test]
fn excess_damage_to_a_creature_planeswalker() {
    let card = r#"[(name: "Awakened", types: [Creature, Planeswalker], power: 5, toughness: 5,
        loyalty: 3)]"#;
    let mut s = Scenario::new()
        .define(card)
        .define(&excess("Excess(what: [])"))
        .hand(A, "Flame Spill")
        .battlefield(A, "Watcher; 3 Mountain")
        .battlefield(B, "Awakened (3 loyalty)")
        .start(A, PrecombatMain);
    // Loyalty 3 is less than toughness 5: 1 excess damage goes to its controller.
    s.cast_at(A, "Flame Spill", "Awakened").resolve();
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard).len()), (19, 1));
    assert_eq!(s.life(A), 20, "the creature itself wasn't dealt any");
}

// [CR 120.4a]
#[test]
fn excess_damage_dealt_to_someone_else() {
    let spill = |creature: &str| {
        let mut s = Scenario::new()
            .hand(A, "Flame Spill")
            .battlefield(A, "3 Mountain")
            .battlefield(B, creature)
            .start(A, PrecombatMain);
        let name = creature.split(" (").next().unwrap().to_string();
        s.cast_at(A, "Flame Spill", &name).resolve();
        (s.life(B), s.names(B, Zone::Graveyard).len())
    };
    assert_eq!(spill("Wind Drake"), (18, 1));
    assert_eq!(spill("Wind Drake (damage 1)"), (17, 1));
    assert_eq!(spill("Craw Wurm"), (20, 1));
    // Only a creature with trample does it, and deathtouch leaves more.
    let through = |creature: &str| {
        let mut s = Scenario::new()
            .hand(A, "Ram Through")
            .battlefield(A, &format!("2 Forest; {creature}"))
            .battlefield(B, "Memnite")
            .start(A, PrecombatMain);
        let name = creature.split(" (").next().unwrap().to_string();
        s.begin_cast(A, "Ram Through").target(&[&name]).target(&["Memnite"]).pay().resolve();
        s.life(B)
    };
    assert_eq!(through("Hill Giant"), 20);
    assert_eq!(through("Stomper Cub"), 16);
    assert_eq!(through("Stomper Cub (1 deathtouch)"), 16);
    let mut s = Scenario::new()
        .hand(A, "Ram Through")
        .battlefield(A, "2 Forest; Stomper Cub (1 deathtouch)")
        .battlefield(B, "Craw Wurm")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Ram Through").target(&["Stomper Cub"]).target(&["Craw Wurm"]).pay();
    s.resolve();
    assert_eq!((s.life(B), s.names(B, Zone::Graveyard).len()), (16, 1));
}

// "The excess damage dealt this way". [CR 120.10]
#[test]
fn razor_rings() {
    for (attacker, life) in [("Craw Wurm", 20), ("Memnite", 23)] {
        let mut s = Scenario::new()
            .hand(B, "Razor Rings")
            .battlefield(A, attacker)
            .battlefield(B, "2 Plains")
            .start(A, BeginCombat);
        s.attack(&[attacker]).cast_at(B, "Razor Rings", attacker).resolve();
        assert_eq!((s.life(B), s.names(A, Zone::Graveyard).len()), (life, 1));
    }
}

// ---- Loyalty costs ----

// The costs become a single one. The example: +1 puts two counters, and -4 removes three
// from a planeswalker with three. [CR 606.5, 606.5#1]
#[test]
fn carth_the_lion() {
    let card = r#"[(name: "Walker", types: [Planeswalker], loyalty: 3, abilities: [
        Activated(cost: [Loyalty(N(1))], body: (effects: [GainLife(who: You, amount: N(1))])),
        Activated(cost: [Loyalty(N(0))], body: (effects: [GainLife(who: You, amount: N(2))])),
        Activated(cost: [Loyalty(N(-4))], body: (effects: [GainLife(who: You, amount: N(3))])),
        Activated(cost: [Loyalty(N(-5))], body: (effects: [GainLife(who: You, amount: N(4))])),
        Activated(cost: [Tap], body: (effects: [GainLife(who: You, amount: N(5))])),
    ])]"#;
    let start = || {
        Scenario::new()
            .define(card)
            .battlefield(A, "Carth the Lion; Walker (3 loyalty)")
            .library(A, "9 Island")
            .start(A, PrecombatMain)
    };
    let loyalty = |s: &Play| s.game.chars(s.permanent("Walker")).loyalty;
    for (nth, left, gained) in [(0, 5, 1), (1, 4, 2)] {
        let mut s = start();
        s.activate_nth("Walker", nth);
        assert_eq!(loyalty(&s), Some(left));
        assert_eq!(s.resolve().life(A), 20 + gained);
    }
    let mut s = start();
    // -5 would need four counters, so what follows is the ability that isn't a loyalty one.
    let abilities = s.options().into_iter().filter(|c| matches!(c, Choice::Activate { .. }));
    assert_eq!(abilities.count(), 4);
    s.activate_nth("Walker", 2);
    // It is a state-based action that puts it into the graveyard, with loyalty 0.
    assert_eq!(s.names(A, Zone::Graveyard), ["Walker"]);
    // Carth triggers when a planeswalker dies as well. [CR 603.2]
    assert_eq!(s.stack().len(), 2);
    let mut s = start();
    s.activate_nth("Walker", 3);
    assert_eq!(loyalty(&s), Some(3), "it costs nothing more");
}

// -X and +1 are one cost, so X can be one more than the loyalty. [CR 606.4, 606.5]
#[test]
fn carth_and_a_cost_with_x() {
    for (x, left) in [(0, Some(7)), (2, Some(5)), (7, None)] {
        let mut s = Scenario::new()
            .battlefield(A, &format!("Carth the Lion; {CHANDRA}"))
            .battlefield(B, "Craw Wurm")
            .library(A, "9 Island")
            .start(A, PrecombatMain);
        s.activate_nth("Chandra Nalaar", 1).x(x).target(&["Craw Wurm"]);
        let there = s.names(A, Zone::Battlefield).contains(&"Chandra Nalaar".to_string());
        let loyalty = there.then(|| s.game.chars(s.permanent("Chandra Nalaar")).loyalty.unwrap());
        assert_eq!(loyalty, left, "X = {x}");
    }
    let mut s = Scenario::new()
        .battlefield(A, &format!("Carth the Lion; {CHANDRA}"))
        .battlefield(B, "Craw Wurm")
        .start(A, PrecombatMain);
    s.activate_nth("Chandra Nalaar", 1).refuses(Answer::Number(8));
}

// The rest go to the bottom in a random order, so nobody knows which is which.
// [CR 401.4, 701.20e]
#[test]
fn a_random_order_on_the_bottom() {
    let library = "Memnite; Chandra Nalaar; Forest; Island; Swamp; Plains; Mountain; Hill Giant";
    let play = |seed| {
        let mut s = Scenario::with(|c| c.seed = seed)
            .hand(A, "Carth the Lion")
            .battlefield(A, "2 Swamp; 2 Forest")
            .library(A, library)
            .start(A, PrecombatMain);
        s.cast(A, "Carth the Lion").resolve().pass().pass();
        s.expects(A, Reason::ChooseObjects).select(&["Chandra Nalaar"]);
        s
    };
    let s = play(1);
    assert_eq!(s.names(A, Zone::Hand), ["Chandra Nalaar"]);
    let mut left = s.names(A, Zone::Library);
    assert_eq!(left.pop().unwrap(), "Hill Giant", "the eighth card is on top now");
    assert!(s.game.observe(A).players[0].library.is_empty());
    left.sort();
    assert_eq!(left, ["Forest", "Island", "Memnite", "Mountain", "Plains", "Swamp"]);
    let orders: std::collections::BTreeSet<_> =
        (0..20).map(|seed| play(seed).names(A, Zone::Library)).collect();
    assert!(orders.len() > 10);
}

// ---- Circling Vultures ----

// Discarding it is a special action: it doesn't use the stack, and the player keeps
// priority. [CR 116.1, 116.2e, 116.3]
#[test]
fn circling_vultures() {
    let mut s = Scenario::new()
        .hand(A, "Circling Vultures")
        .hand(B, "Shock")
        .battlefield(B, "Mountain")
        .start(B, PrecombatMain);
    s.cast_at(B, "Shock", "A").priority(A).special("Circling Vultures").pay();
    assert_eq!(s.names(A, Zone::Graveyard), ["Circling Vultures"]);
    assert_eq!(s.stack().len(), 1);
    s.expects(A, Reason::Priority);
}

// The top creature card, and only that one. [CR 404.2, 118.12]
#[test]
fn the_top_creature_card_of_a_graveyard() {
    let start = |graveyard: &str| {
        let mut s = Scenario::new()
            .battlefield(A, "Circling Vultures")
            .graveyard(A, graveyard)
            .library(A, "9 Island")
            .start(B, End);
        s.to_turn(A, Upkeep).pass().pass();
        s
    };
    let mut s = start("Memnite; Hill Giant; Forest");
    s.yes_no(A, Reason::MayPay, true);
    if s.decision().reason != Reason::Priority {
        assert_eq!(s.candidates(), ["Hill Giant"]);
        s.select(&["Hill Giant"]);
    }
    assert_eq!(s.names(A, Zone::Exile), ["Hill Giant"]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Circling Vultures"]);
    let s = start("Forest");
    assert_eq!(s.names(A, Zone::Graveyard), ["Forest", "Circling Vultures"]);
}

// ---- A battle that is a creature and would enter combat ----

/// "Gate" puts the creature card in A's hand onto the battlefield, or changes what a
/// permanent does in combat.
fn gate(p: PlayerId, combat: &str) -> Scenario {
    let cards = format!(
        r#"[(name: "Living Siege", types: [Creature, Battle], subtypes: ["Siege"],
            power: 2, toughness: 5, defense: 3),
        (name: "Gate", types: [Artifact], abilities: [
            Activated(cost: [Mana("{{0}}")], body: (effects: [
                Move(what: All([In(Hand), OwnedBy(You)]), to: Battlefield, combat: Some({combat})),
            ])),
            Activated(cost: [Mana("{{0}}")], body: (
                targets: [(what: [Type(Creature)])],
                effects: [Join(what: Target(0), combat: {combat})],
            )),
        ])]"#
    );
    Scenario::new().define(&cards).battlefield(p, "Gate")
}

// It enters the battlefield, but never attacks. [CR 506.3f]
#[test]
fn a_battle_put_onto_the_battlefield_attacking() {
    for (card, attackers) in [("Living Siege", 1), ("Hill Giant", 2)] {
        let mut s =
            gate(A, "Attacking()").hand(A, card).battlefield(A, "Memnite").start(A, BeginCombat);
        s.attack(&["Memnite"]).activate_nth("Gate", 0).resolve();
        assert_eq!(s.game.turn().attackers.len(), attackers, "{card}");
        assert!(s.names(A, Zone::Battlefield).contains(&card.to_string()));
    }
}

// [CR 506.3f]
#[test]
fn a_battle_put_onto_the_battlefield_blocking() {
    for (card, blockers) in [("Living Siege", 0), ("Hill Giant", 1)] {
        let mut s =
            gate(B, "Blocking()").hand(B, card).battlefield(A, "Memnite").start(A, BeginCombat);
        s.attack(&["Memnite"]).priority(B).activate_nth("Gate", 0).resolve();
        assert_eq!(s.game.turn().attackers[0].blockers.len(), blockers, "{card}");
        assert!(s.names(B, Zone::Battlefield).contains(&card.to_string()));
    }
}

// The effect does nothing to one that is there already. [CR 506.3g]
#[test]
fn a_battle_cant_become_an_attacker_or_blocker() {
    for (card, n) in [("Living Siege", 0), ("Hill Giant", 1)] {
        let mut s = gate(A, "Attacking()")
            .battlefield(A, &format!("Memnite; {card}"))
            .start(A, BeginCombat);
        s.attack(&["Memnite"]).activate_nth("Gate", 1).target(&[card]).resolve();
        assert_eq!(s.game.turn().attackers.len(), 1 + n, "{card}");
        let mut s = gate(B, "Blocking()")
            .battlefield(A, "Memnite")
            .battlefield(B, card)
            .start(A, BeginCombat);
        s.attack(&["Memnite"]).priority(B).activate_nth("Gate", 1).target(&[card]).resolve();
        assert_eq!(s.game.turn().attackers[0].blockers.len(), n, "{card}");
    }
}

// "A battle you protect" is about its protector, not its controller. [CR 310.9e]
#[test]
fn a_battle_that_you_protect() {
    let card = r#"[(name: "Rescue", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(targets: [(what: [Type(Battle), ProtectedBy(You)])],
              effects: [Destroy(Target(0))]),
    ])]"#;
    let mut s = scene()
        .define(card)
        .hand(A, "Rescue")
        .battlefield(A, "Invasion; Standoff")
        .battlefield(B, "Invasion; Standoff")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Rescue");
    assert_eq!(s.candidates(), ["Standoff", "Invasion"]);
    s.target(&["B's Invasion"]).resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Invasion"]);
}
