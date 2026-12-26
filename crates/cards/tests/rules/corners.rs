//! Corner cases found in review, most of them where two rules meet.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::types::ManaType::{Black, Blue, Green, Red};

// ---- Information about illegal targets ----

// What needs to know about an illegal target doesn't happen, rather than use 0.
// (There is no such spell with simple text.) [CR 608.2b]
#[test]
fn a_number_from_an_illegal_target() {
    let start = || {
        let mut s = Scenario::new()
            .define(
                r#"[(name: "Measure", mana_cost: "{B}", types: [Sorcery], abilities: [
                    Spell(
                        targets: [(what: [Type(Creature)]), (what: [Player])],
                        effects: [
                            SetLife(who: Target(1), to: Power(Target(0))),
                            Draw(who: You),
                        ],
                    ),
                ])]"#,
            )
            .hand(A, "Measure")
            .library(A, "Island")
            .battlefield(A, "Swamp")
            .hand(B, "Shock")
            .battlefield(B, "Mountain; Glory Seeker")
            .start(A, PrecombatMain);
        s.begin_cast(A, "Measure").target(&["Glory Seeker"]).target(&["B"]).pay();
        s
    };
    let mut s = start();
    s.resolve();
    assert_eq!(s.life(B), 2);
    let mut s = start();
    s.cast_at(B, "Shock", "Glory Seeker").resolve().resolve();
    assert_eq!(s.life(B), 20, "its power can't be determined");
    assert_eq!(s.names(A, Zone::Hand), ["Island"], "the rest still happens");
}

// ---- Tapping for mana ----

// A delayed triggered ability can be a mana ability as well: it doesn't use the stack.
// [CR 605.1b, 605.4a, 603.7b]
#[test]
fn a_delayed_mana_ability() {
    let mut s = Scenario::new()
        .hand(A, "High Tide; Shock")
        .hand(B, "Shock")
        .library(A, "2 Forest")
        .library(B, "2 Forest")
        .battlefield(A, "2 Island; Mountain")
        .battlefield(B, "Island")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "High Tide").activate("Island#2");
    assert_eq!((s.mana(A), s.stack().len()), (vec![Blue, Blue], 0));
    s.activate("Mountain");
    assert_eq!(s.mana(A), [Blue, Blue, Red], "only Islands");
    s.pass().activate("Island#3");
    assert_eq!(s.mana(B), [Blue, Blue], "any player");
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain).activate("Island");
    assert_eq!(s.mana(A), [Blue], "it was until end of turn");
}

// It triggers once for the whole ability, whose mana may come in several parts, and
// resolves after all of it. (No simple land does this.) [CR 106.12a, 605.4a]
#[test]
fn an_ability_that_makes_mana_twice() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Delta", types: [Land], abilities: [
                Activated(cost: [Tap], body: (effects: [
                    AddMana([Green]), LoseLife(who: You, amount: N(1)), AddMana([Red]),
                ])),
            ])]"#,
        )
        .battlefield(A, "Delta; Mana Flare")
        .start(A, PrecombatMain);
    s.activate("Delta");
    s.expects(A, Reason::ManaColor);
    assert_eq!((s.mana(A), s.life(A)), (vec![Green, Red], 19), "all of it has resolved");
    assert_eq!(s.options(), [Choice::Mana(Red), Choice::Mana(Green)], "types it produced");
    s.choose(Choice::Mana(Green)).expects(A, Reason::Priority);
    assert_eq!(s.mana(A).len(), 3);
}

// The player who tapped the land chooses, whoever controls the enchantment. [CR 106.12a]
#[test]
fn mana_flare() {
    let mut s = Scenario::new()
        .battlefield(A, "Mana Flare; Llanowar Elves")
        .battlefield(B, "Swamp")
        .start(A, PrecombatMain);
    s.activate("Llanowar Elves");
    assert_eq!(s.mana(A), [Green], "not a land");
    s.pass().activate("Swamp");
    assert_eq!((s.mana(B), s.mana(A)), (vec![Black, Black], vec![Green]));
}

// "Tapped for mana of a specified type". (Real cards like this do more.) [CR 106.12a]
#[test]
fn tapped_for_one_type() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Embers", types: [Enchantment], abilities: [
                Triggered(
                    when: TappedForMana(what: [], kind: Some(Red)),
                    body: (effects: [AddMana([Red])]),
                ),
            ])]"#,
        )
        .battlefield(A, "Embers; Mountain; Forest")
        .start(A, PrecombatMain);
    s.activate("Forest").activate("Mountain");
    assert_eq!(s.mana(A).iter().filter(|m| **m == Red).count(), 2);
    assert_eq!(s.mana(A).len(), 3);
}

// Moving a card out of a library keeps it from being a mana ability, too.
// [CR 605.1a, 605.3b]
#[test]
fn mana_and_the_top_card() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Sieve", types: [Artifact], abilities: [
                Activated(cost: [Tap], body: (effects: [
                    AddMana([Green]), Move(what: Top(count: N(1)), to: Exile),
                ])),
            ])]"#,
        )
        .library(A, "Island")
        .battlefield(A, "Sieve")
        .start(A, PrecombatMain);
    s.activate("Sieve");
    assert_eq!((s.stack(), s.mana(A)), (vec!["Sieve ability".into()], vec![]));
    s.resolve();
    assert_eq!((s.names(A, Zone::Exile), s.mana(A)), (vec!["Island".into()], vec![Green]));
}

// ---- Payments that can't be completed ----

// Each part could be paid, but not both. So they can't choose to, and nothing is paid.
// [CR 118.3, 118.12, 601.2h]
#[test]
fn parts_that_can_be_paid_only_separately() {
    let start = |cost: &str, life: i32| {
        let card = r#"[(name: "Toll", mana_cost: "{B}", types: [Sorcery], abilities: [
            Spell(effects: [MayPay(
                cost: [COST],
                then: [Draw(who: You)],
                or_else: [Damage(to: You, amount: N(1))],
            )]),
        ])]"#;
        let mut s = Scenario::new()
            .define(&card.replace("COST", cost))
            .hand(A, "Toll")
            .library(A, "Island")
            .life(A, life)
            .battlefield(A, "Swamp; Memnite")
            .start(A, PrecombatMain);
        s.cast(A, "Toll").pass().pass();
        s
    };
    let sacrifices = r#"Sacrifice(what: [Type(Creature)]), Sacrifice(what: [Type(Artifact)])"#;
    for cost in [r#"Mana("{W/P}{W/P}")"#, "Life(N(2)), Life(N(2))", sacrifices] {
        let mut s = start(cost, 3);
        s.expects(A, Reason::Priority);
        assert_eq!(s.life(A), 2, "{cost}");
        assert_eq!(s.names(A, Zone::Battlefield).len(), 2, "{cost}");
    }
    let mut s = start(r#"Mana("{W/P}{W/P}")"#, 5);
    s.yes_no(A, Reason::MayPay, true).pay().expects(A, Reason::Priority);
    assert_eq!((s.life(A), s.names(A, Zone::Hand)), (1, vec!["Island".into()]));
}

// Two creatures, two costs, and one of them will do for only one of the costs.
// [CR 118.3]
#[test]
fn parts_that_need_different_objects() {
    let s = Scenario::new()
        .define(
            r#"[(name: "Pyre", mana_cost: "{B}", types: [Sorcery], abilities: [
                AdditionalCost([
                    Sacrifice(what: [Type(Creature)]), Sacrifice(what: [Type(Artifact)]),
                ]),
                Spell(effects: [Draw(who: You)]),
            ])]"#,
        )
        .hand(A, "Pyre")
        .battlefield(A, "Swamp; Memnite; Hill Giant")
        .start(A, PrecombatMain);
    assert!(s.offers("Pyre"));
}

// Saying yes and then not producing the mana is the same as saying no.
// [CR 118.12, 118.3]
#[test]
fn a_payment_that_is_not_completed() {
    let mut s = Scenario::new()
        .hand(A, "Memnite")
        .battlefield(A, "Strict Proctor")
        .battlefield(B, "Soul Warden; 2 Plains")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Memnite").pass().pass();
    s.yes_no(B, Reason::MayPay, true).expects(B, Reason::ManaAbilities);
    s.choose(Choice::Pay).expects(A, Reason::Priority);
    assert_eq!((s.stack().len(), s.life(B)), (0, 20), "countered");
}

// ---- "If they do", "if they don't" ----

// "You may [do something]. If you don't" includes being unable to. [CR 118.12]
#[test]
fn not_being_able_to_do_it() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Demand", mana_cost: "{B}", types: [Sorcery], abilities: [
                Spell(effects: [May(
                    then: [Sacrifice(who: You, what: [Type(Creature)])],
                    or_else: [LoseLife(who: You, amount: N(4))],
                )]),
            ])]"#,
        )
        .hand(A, "Demand")
        .battlefield(A, "Swamp")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Demand");
    assert_eq!(s.life(A), 16);
}

// The cost is mandatory, but it can't be paid once Standstill is gone.
// [CR 118.12, 118.12#1]
#[test]
fn standstill() {
    let start = || {
        let mut s = Scenario::new()
            .hand(A, "Memnite")
            .hand(B, "Disenchant")
            .library(B, "Island; Forest; Swamp; Mountain")
            .battlefield(A, "Standstill")
            .battlefield(B, "2 Plains")
            .start(A, PrecombatMain);
        s.cast(A, "Memnite");
        assert_eq!(s.stack(), ["Memnite", "Standstill ability"]);
        s
    };
    let mut s = start();
    s.resolve();
    assert_eq!(s.names(A, Zone::Graveyard), ["Standstill"], "without asking");
    assert_eq!(s.game.player(B).hand.len(), 4);
    let mut s = start();
    s.cast_at(B, "Disenchant", "Standstill");
    assert_eq!(s.stack().len(), 4, "it triggered again");
    s.resolve(); // Alice's opponent is Bob; Bob's is Alice, who has no cards to draw.
    assert_eq!(s.names(A, Zone::Graveyard), ["Standstill"]);
    s.resolve().resolve();
    assert_eq!(s.game.player(B).hand.len(), 0, "the first ability found nothing to sacrifice");
}

// [CR 119.7, 118.9]
#[test]
fn a_cost_of_gaining_life() {
    let start = |field: &str, other: &str| {
        Scenario::new()
            .hand(A, "Reverent Silence")
            .battlefield(A, field)
            .battlefield(B, other)
            .start(A, PrecombatMain)
    };
    let mut s = start("Forest", "Standstill");
    s.cast(A, "Reverent Silence");
    assert_eq!((s.life(A), s.life(B)), (20, 26), "paid while casting");
    assert!(!start("Island", "").offers("Reverent Silence"), "without a Forest");
    let ban = r#"[(name: "Ban", types: [Enchantment], abilities: [Cant(what: GainLife(You))])]"#;
    let s = Scenario::new()
        .define(ban)
        .hand(A, "Reverent Silence")
        .battlefield(A, "Forest")
        .battlefield(B, "Ban")
        .start(A, PrecombatMain);
    assert!(!s.offers("Reverent Silence"), "the opponent can't gain life");
}

// ---- Others ----

// One object chosen twice becomes a target once. [CR 601.2c, 603.2c]
#[test]
fn the_same_target_twice() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Pinch", mana_cost: "{R}", types: [Instant], abilities: [
                Spell(
                    targets: [(what: [Type(Creature)]), (what: [Type(Creature)])],
                    effects: [Damage(to: Target(0), amount: N(1))],
                ),
            ])]"#,
        )
        .hand(A, "Pinch")
        .battlefield(A, "Mountain")
        .battlefield(B, "Phantasmal Bear")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Pinch").target(&["Phantasmal Bear"]).target(&["Phantasmal Bear"]).pay();
    s.expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Pinch", "Phantasmal Bear ability"]);
}

// [CR 602.2a, 701.20a]
#[test]
fn activating_from_the_hand_reveals_the_card() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Whisper", mana_cost: "{B}", types: [Sorcery], abilities: [
                Activated(zone: Hand, cost: [Mana("{B}")], body: (
                    effects: [LoseLife(who: Opponents, amount: N(1))],
                )),
            ])]"#,
        )
        .hand(A, "Whisper; Memnite")
        .battlefield(A, "Swamp")
        .start(A, PrecombatMain);
    let known =
        |s: &Play, name| s.game.object(s.find(Zone::Hand, A, name)).unwrap().known_by.contains(B);
    assert!(!known(&s, "Whisper"));
    s.activate("Whisper").pay();
    assert_eq!((known(&s, "Whisper"), known(&s, "Memnite")), (true, false));
}

// What exiles itself until it leaves the battlefield returns immediately.
// (No real card does only this.) [CR 610.3, 610.3a]
#[test]
fn exiling_itself_until_it_leaves() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Loop Moth", types: [Creature], power: 1, toughness: 1, abilities: [
                Activated(cost: [], body: (effects: [ExileUntilLeaves(what: This)])),
            ])]"#,
        )
        .battlefield(A, "Loop Moth")
        .start(A, PrecombatMain);
    let before = s.permanent("Loop Moth");
    s.activate("Loop Moth").resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Loop Moth"]);
    assert_ne!(s.permanent("Loop Moth"), before, "it is a new object");
}

// Having to choose something that makes no difference is no way out of a loop, but
// having a choice that ends it is, even if nobody takes it. [CR 104.4b, 733.4]
#[test]
fn a_loop_with_forced_choices() {
    let start = |target: &str, effects: &str| {
        let card = r#"[(name: "Spinner", types: [Artifact], abilities: [
            Activated(cost: [Tap], body: (effects: [])),
            Triggered(when: Tapped(what: [This]), body: (
                targets: [(what: [TARGET])],
                effects: [EFFECTS, Tap(This)],
            )),
        ])]"#;
        let card = card.replace("TARGET", target).replace("EFFECTS", effects);
        let mut s = Scenario::new()
            .define(&card)
            .battlefield(A, "Spinner; Sol Ring")
            .start(A, PrecombatMain);
        s.activate("Spinner");
        s
    };
    let mut s = start("Player", "Untap(This)");
    for _ in 0..1000 {
        match s.game.decision().map(|d| d.reason) {
            Some(Reason::Targets) => s.target(&["B"]),
            Some(_) => s.pass(),
            None => break,
        };
    }
    assert_eq!(s.result(), Some(&GameResult::Draw));
    let mut s = start("Type(Artifact)", "Untap(Target(0))");
    for _ in 0..1000 {
        match s.decision().reason {
            Reason::Targets => s.target(&["Spinner"]),
            _ => s.pass(),
        };
    }
    assert_eq!(s.result(), None, "the ring could be chosen");
}

// ---- Triggers ----

// Entering tapped isn't becoming tapped, nor is being tapped again.
// [CR 603.2e, 603.2e#1]
#[test]
fn already_tapped() {
    let mut s = Scenario::new()
        .define(
            r#"[
                (name: "Arrive", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                    Move(what: All([In(Hand), Type(Land)]), to: Battlefield, tapped: true),
                ])]),
                (name: "Press", mana_cost: "{0}", types: [Sorcery], abilities: [
                    Spell(effects: [Tap(All([Type(Land)]))]),
                ]),
            ]"#,
        )
        .hand(A, "Arrive; Press; City of Brass")
        .battlefield(A, "Wasteland")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Arrive");
    assert!(s.tapped("City of Brass") && s.stack().is_empty());
    s.cast_and_resolve(A, "Press");
    assert!(s.tapped("Wasteland") && s.stack().is_empty());
}

// The hand is empty only for a moment while the spell resolves. (These are the texts of
// the example.) [CR 603.8, 603.8#1]
#[test]
fn a_momentary_state() {
    let mut s = Scenario::new()
        .define(
            r#"[
                (name: "Empty Hand", types: [Enchantment], abilities: [Triggered(
                    when: State(Compare(HandSize(You), Eq, N(0))),
                    body: (effects: [Draw(who: You)]),
                )]),
                (name: "Exchange", mana_cost: "{0}", types: [Sorcery], abilities: [
                    Spell(effects: [
                        Remember(slot: "n", value: HandSize(You)),
                        Discard(who: You, count: Stored("n")),
                        Draw(who: You, count: Stored("n")),
                    ]),
                ]),
            ]"#,
        )
        .hand(A, "Exchange; Forest")
        .library(A, "3 Island")
        .battlefield(A, "Empty Hand")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Exchange");
    assert_eq!(s.names(A, Zone::Hand), ["Island"]);
    assert_eq!(s.stack(), ["Empty Hand ability"], "once");
    s.resolve();
    assert_eq!((s.names(A, Zone::Hand).len(), s.stack().len()), (2, 0));
}

// Two that enter at the same time count for each other. A delayed trigger is an ability
// the permanent doesn't have, so it isn't doubled. [CR 603.2d, 603.6a]
#[test]
fn what_triggers_an_additional_time() {
    let mut s = Scenario::new()
        .define(
            r#"[
                (name: "Return All", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                    Move(what: All([In(Graveyard), OwnedBy(You)]), to: Battlefield),
                ])]),
                (name: "Watcher", types: [Artifact], abilities: [
                    Activated(cost: [Tap], body: (effects: [Delayed(ability: (
                        when: Moves(what: [Type(Creature)], to: Battlefield),
                        body: (effects: [LoseLife(who: Opponents, amount: N(1))]),
                    ))])),
                ]),
            ]"#,
        )
        .hand(A, "Return All; Memnite")
        .graveyard(A, "Panharmonicon; Elvish Visionary")
        .library(A, "9 Forest")
        .battlefield(A, "Watcher")
        .start(A, PrecombatMain);
    s.cast(A, "Return All").pass().pass().trigger("Elvish Visionary").priority(A);
    assert_eq!(s.stack(), ["Elvish Visionary ability", "Elvish Visionary ability"]);
    s.resolve().resolve().activate("Watcher").resolve().cast_and_resolve(A, "Memnite");
    assert_eq!(s.stack(), ["Watcher ability"]);
}

// ---- Abilities that make mana but use the stack ----

// With a target, with a loyalty cost, or triggering from something else.
// [CR 605.1a, 605.1b, 605.5a]
#[test]
fn mana_from_the_stack() {
    let mut s = Scenario::new()
        .define(
            r#"[
                (name: "Gift", types: [Artifact], abilities: [Activated(cost: [Tap], body: (
                    targets: [(what: [Player])],
                    effects: [AddManaTo(who: Target(0), mana: [Red])],
                ))]),
                (name: "Koth", types: [Planeswalker], loyalty: 3, abilities: [
                    Activated(cost: [Loyalty(N(1))], body: (effects: [AddMana([Red])])),
                ]),
                (name: "Spark", mana_cost: "{0}", types: [Artifact], abilities: [Triggered(
                    when: Moves(what: [This], to: Battlefield),
                    body: (effects: [AddMana([Red])]),
                )]),
            ]"#,
        )
        .hand(A, "Spark")
        .battlefield(A, "Gift; Koth")
        .start(A, PrecombatMain);
    s.activate("Gift").target(&["A"]);
    assert_eq!((s.stack().len(), s.mana(A)), (1, vec![]));
    s.resolve().activate("Koth");
    assert_eq!((s.stack().len(), s.mana(A)), (1, vec![Red]));
    s.resolve().cast_and_resolve(A, "Spark");
    assert_eq!((s.stack().len(), s.mana(A)), (1, vec![Red, Red]));
    s.resolve();
    assert_eq!(s.mana(A), [Red, Red, Red]);
}

// Summoning sickness is about creatures without haste. [CR 602.5a, 302.6, 702.10c]
#[test]
fn tapping_right_away() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Quick Elf", mana_cost: "{0}", types: [Creature], power: 1, toughness: 1,
                abilities: [
                    Keyword(Haste),
                    Activated(cost: [Tap], body: (effects: [AddMana([Green])])),
                ],
            )]"#,
        )
        .hand(A, "Quick Elf; Sol Ring")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Quick Elf").activate("Quick Elf").cast_and_resolve(A, "Sol Ring");
    assert!(s.can_activate("Sol Ring"));
}

// ---- Resolving ----

// The same permanent is an illegal creature, being tapped, but still a legal land.
// (The example changes a color instead.) [CR 608.2b, 608.2b#2]
#[test]
fn one_permanent_as_two_targets() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Blight", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(
                targets: [(what: [Type(Creature), Untapped]), (what: [Type(Land)])],
                effects: [
                    PutCounters(kind: "charge", count: N(5), on: Target(0)),
                    PutCounters(kind: "charge", count: N(2), on: Target(1)),
                ],
            )])]"#,
        )
        .hand(A, "Blight")
        .battlefield(B, "Dryad Arbor")
        .start(A, PrecombatMain);
    s.cast(A, "Blight").target(&["Dryad Arbor"]).target(&["Dryad Arbor"]);
    s.priority(B).activate("Dryad Arbor").resolve();
    let arbor = s.game.object(s.permanent("Dryad Arbor")).unwrap();
    assert_eq!(arbor.counters.values().copied().collect::<Vec<_>>(), [2]);
}

// The second action begins once the first is complete. [CR 608.2e, 101.4]
#[test]
fn two_actions_of_each_player() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Ruin", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                Discard(who: Players), Sacrifice(who: Players, what: [Type(Creature)]),
            ])])]"#,
        )
        .hand(A, "Ruin; Forest; Island")
        .hand(B, "Swamp; Mountain")
        .battlefield(A, "Memnite; Hill Giant")
        .battlefield(B, "Glory Seeker; Craw Wurm")
        .start(A, PrecombatMain);
    s.cast(A, "Ruin").pass().pass();
    s.expects(A, Reason::Discard).select(&["Forest"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 2, "not yet");
    s.expects(B, Reason::Discard).select(&["Swamp"]);
    s.expects(A, Reason::Sacrifice);
    assert_eq!((s.names(A, Zone::Hand).len(), s.names(B, Zone::Hand).len()), (1, 1));
    s.select(&["Memnite"]);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 2, "not yet");
    s.expects(B, Reason::Sacrifice).select(&["Craw Wurm"]).expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Battlefield), ["Hill Giant"]);
    assert_eq!(s.names(B, Zone::Battlefield), ["Glory Seeker"]);
}

// The cards are exiled in response. The library is shuffled all the same.
// [CR 701.24c, 701.24c#1]
#[test]
fn shuffled_although_the_cards_are_gone() {
    let mut s = Scenario::new()
        .hand(A, "Loaming Shaman")
        .battlefield(A, "3 Forest; Cosi's Trickster")
        .graveyard(B, "Memnite; Shock")
        .battlefield(B, "Mountain; Grim Lavamancer")
        .start(A, PrecombatMain);
    s.cast(A, "Loaming Shaman").pass().pass().target(&["B"]).target(&["Memnite", "Shock"]);
    s.priority(B).activate("Grim Lavamancer").target(&["A"]).pay().resolve();
    s.resolve();
    assert_eq!(s.stack(), ["Cosi's Trickster ability"]);
    assert!(s.names(B, Zone::Library).is_empty());
}

// The sum over all the exiled cards. [CR 607.3, 607.2a]
#[test]
fn asking_about_several_linked_cards() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Cage", mana_cost: "{0}", types: [Artifact], abilities: [
                Triggered(when: Moves(what: [This], to: Battlefield), body: (
                    targets: [(what: [Type(Creature)])],
                    effects: [
                        Move(what: Target(0), to: Exile, slot: Some("it")), Link("it"),
                    ],
                )),
                Activated(cost: [Tap], body: (
                    effects: [GainLife(who: You, amount: ManaValue(Linked("it")))],
                )),
            ])]"#,
        )
        .hand(A, "Cage")
        .battlefield(A, "2 Plains; Strionic Resonator")
        .battlefield(B, "Hill Giant; Craw Wurm")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Cage").target(&["Hill Giant"]);
    s.activate("Strionic Resonator").target(&["Cage ability"]).pay();
    s.pass().pass().target(&["Craw Wurm"]).resolve().resolve();
    s.activate("Cage").resolve();
    assert_eq!(s.life(A), 30, "4 and 6");
}

// ---- Numbers below zero ----

// A negative power counts as such in a sum, but nothing negative is gained, lost or dealt.
// A life total can be set to it. [CR 107.1b, 107.1b#1, 107.1b#2]
#[test]
fn a_negative_power() {
    let start = |hand: &str| {
        Scenario::new()
            .define(
                r#"[
                    (name: "Count", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                        GainLife(who: You, amount: Power(All([Type(Creature)]))),
                    ])]),
                    (name: "Become", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                        SetLife(who: Opponents, to: Power(All([Named("Devoted Druid")]))),
                    ])]),
                ]"#,
            )
            .hand(A, hand)
            .battlefield(A, "Devoted Druid (1 -1/-1); 2 Mountain; Plains; Hill Giant")
            .start(A, PrecombatMain)
    };
    let mut s = start("Count");
    s.cast_and_resolve(A, "Count");
    assert_eq!(s.life(A), 22, "3 - 1");
    let mut s = start("Fling");
    s.begin_cast(A, "Fling").target(&["B"]).pay().select(&["Devoted Druid"]).resolve();
    assert_eq!(s.life(B), 20);
    let mut s = start("Swords to Plowshares");
    s.cast_at(A, "Swords to Plowshares", "Devoted Druid").resolve();
    assert_eq!(s.life(A), 20);
    let mut s = start("Become");
    s.cast(A, "Become").pass().pass();
    assert_eq!((s.life(B), s.result().is_some()), (-1, true));
}

// Life can't be paid, except 0. [CR 119.4b, 119.8]
#[test]
fn paying_no_life() {
    let s = Scenario::new()
        .define(
            r#"[
                (name: "Nothing", types: [Artifact], abilities: [
                    Activated(cost: [Life(HandSize(You))], body: (effects: [])),
                ]),
                (name: "Something", types: [Artifact], abilities: [
                    Activated(cost: [Life(N(1))], body: (effects: [])),
                ]),
            ]"#,
        )
        .battlefield(A, "Platinum Emperion; Nothing; Something")
        .start(A, PrecombatMain);
    assert!(s.can_activate("Nothing") && !s.can_activate("Something"));
}

// [CR 119.7]
#[test]
fn gaining_no_life() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Ban", types: [Enchantment], abilities: [Cant(what: GainLife(Players))])]"#,
        )
        .hand(A, "Angel's Mercy")
        .battlefield(A, "4 Plains; Ban; Ajani's Pridemate")
        .start(A, PrecombatMain);
    s.cast_and_resolve(A, "Angel's Mercy");
    assert_eq!((s.life(A), s.stack().len()), (20, 0));
}

// ---- What is offered ----

// Mana abilities that need priority are offered only if they can be used.
// [CR 602.5e, 602.5b, 118.3]
#[test]
fn instant_mana_that_cannot_be_used() {
    let start = |mine: &str, theirs: &str| {
        Scenario::new()
            .define(
                r#"[(name: "Vial", types: [Artifact], abilities: [Activated(
                    as_instant: true, per_turn: Some(1), cost: [Mana("{G}")],
                    body: (effects: [AddMana([Red])]),
                )])]"#,
            )
            .battlefield(A, mine)
            .battlefield(B, theirs)
            .start(A, PrecombatMain)
    };
    assert!(!start("Vial", "").can_activate("Vial"), "no mana");
    assert!(!start("Vial; Forest", "Null Rod").can_activate("Vial"));
    let mut s = start("Vial; 2 Forest", "");
    s.activate("Vial").pay().expects(A, Reason::Priority);
    assert_eq!((s.mana(A), s.stack().len()), (vec![Red], 0));
    assert!(!s.can_activate("Vial"), "once each turn");
}

// The first target has to leave one for the second. [CR 601.2c, 601.5, 115.3]
#[test]
fn a_target_that_depends_on_another() {
    let start = |hand: &str, field: &str| {
        let mut s = Scenario::new()
            .define(
                r#"[
                    (name: "Pair", mana_cost: "{0}", types: [Instant], abilities: [Spell(
                        targets: [
                            (what: [Type(Creature)]),
                            (what: [Type(Artifact), Not(Among(Target(0)))]),
                        ],
                        effects: [Destroy(Target(1))],
                    )]),
                    (name: "Maybe", mana_cost: "{0}", types: [Instant], abilities: [Spell(
                        targets: [(what: [Type(Creature)], min: N(0)), (what: [Player])],
                        effects: [LoseLife(who: Target(1), amount: N(1))],
                    )]),
                ]"#,
            )
            .hand(A, hand)
            .battlefield(A, field)
            .start(A, PrecombatMain);
        s.priority(A);
        s
    };
    let mut s = start("Pair", "Memnite; Hill Giant");
    s.begin_cast(A, "Pair").expects(A, Reason::Targets);
    assert_eq!(s.candidates(), ["Hill Giant"], "Memnite is the only artifact");
    s.target(&["Hill Giant"]).target(&["Memnite"]).resolve();
    assert_eq!(s.names(A, Zone::Battlefield), ["Hill Giant"]);
    assert!(!start("Pair", "Memnite").offers("Pair"));
    let mut s = start("Maybe", "");
    s.cast(A, "Maybe").target(&["B"]).resolve();
    assert_eq!(s.life(B), 19, "the second target, though there is no first");
}

// A triggered ability with a target isn't a mana ability even if it triggers on tapping
// for mana. [CR 605.1b, 605.5a]
#[test]
fn tapped_for_mana_with_a_target() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Generous Grove", types: [Enchantment], abilities: [Triggered(
                when: TappedForMana(what: [Type(Land)]),
                body: (
                    targets: [(what: [Player])],
                    effects: [AddManaTo(who: Target(0), mana: [Green])],
                ),
            )])]"#,
        )
        .battlefield(A, "Generous Grove; Forest")
        .start(A, PrecombatMain);
    s.activate("Forest").expects(A, Reason::Targets).target(&["A"]);
    assert_eq!((s.mana(A).len(), s.stack().len()), (1, 1));
}

// Mana that depends on a condition counts when deciding what could be cast.
// [CR 601.2g, 605.3a]
#[test]
fn mana_on_a_condition() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Grove", types: [Land], abilities: [Activated(cost: [Tap], body: (
                effects: [If(
                    cond: Exists([Type(Creature)]),
                    then: [AddMana([Green, Green, Green])],
                    or_else: [AddMana([Green])],
                )],
            ))])]"#,
        )
        .hand(A, "Centaur Courser")
        .battlefield(A, "Grove; Memnite")
        .start(A, PrecombatMain);
    assert!(s.offers("Centaur Courser"));
    s.cast_and_resolve(A, "Centaur Courser");
    assert_eq!(s.names(A, Zone::Battlefield).len(), 3);
}

// The opponent's untapped creature can't be tapped, nor one's own that is.
// [CR 118.3, 602.5a]
#[test]
fn nothing_to_tap() {
    for (mine, theirs, able) in
        [("Memnite", "", true), ("Memnite (tapped)", "", false), ("", "Memnite", false)]
    {
        let s = Scenario::new()
            .battlefield(A, &format!("Springleaf Drum; {mine}"))
            .battlefield(B, theirs)
            .start(A, PrecombatMain);
        assert_eq!(s.can_activate("Springleaf Drum"), able, "{mine} {theirs}");
    }
}

// Enough counters, of the right kind, on one permanent. [CR 118.3, 122.1]
#[test]
fn counters_to_remove() {
    for (counters, able) in [
        ("(2 charge)", true),
        ("(1 charge)", false),
        ("(2 time)", false),
        ("(1 charge, 1 time)", false),
    ] {
        let s = Scenario::new()
            .define(
                r#"[(name: "Cell", types: [Artifact], abilities: [Activated(
                    cost: [RemoveCounters(kinds: ["charge"], count: N(2), from: [This])],
                    body: (effects: []),
                )])]"#,
            )
            .battlefield(A, &format!("Cell {counters}"))
            .start(A, PrecombatMain);
        assert_eq!(s.can_activate("Cell"), able, "{counters}");
    }
}

// ---- Paying ----

// {C/W} and {G/W/P}. [CR 107.4, 107.4e, 107.4f, 118.13]
#[test]
fn rarer_hybrid_symbols() {
    let start = |cost: &str, lands: &str| {
        let card = r#"[(name: "Odd", mana_cost: "COST", types: [Artifact])]"#;
        let mut s = Scenario::new()
            .define(&card.replace("COST", cost))
            .hand(A, "Odd")
            .battlefield(A, lands)
            .start(A, PrecombatMain);
        s.priority(A);
        s
    };
    assert!(start("{C/W}", "Plains").offers("Odd"));
    assert!(start("{C/W}", "Wastes").offers("Odd"));
    assert!(!start("{C/W}", "Forest").offers("Odd"));
    let mut s = start("{G/W/P}", "Plains; Forest");
    s.begin_cast(A, "Odd").expects(A, Reason::HowToPay);
    let ways = [
        Choice::PayMana(Green),
        Choice::PayMana(mtg_engine::types::ManaType::White),
        Choice::PayLife,
    ];
    assert_eq!(s.options(), ways);
    s.choose(Choice::PayLife).resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Battlefield).len()), (18, 3));
}

// Costs that move cards out of a library are paid last. [CR 601.2h]
#[test]
fn the_library_comes_last() {
    let mut s = Scenario::with(|c| c.ask_payment_order = true)
        .define(
            r#"[(name: "Grinder", types: [Artifact], abilities: [Activated(
                cost: [Mill(N(1)), Life(N(1)), Tap],
                body: (effects: []),
            )])]"#,
        )
        .library(A, "2 Island")
        .battlefield(A, "Grinder")
        .start(A, PrecombatMain);
    s.activate("Grinder").expects(A, Reason::PaymentOrder);
    assert_eq!(s.options().len(), 2, "not the milling yet");
    s.answer(Answer::Choose(1)).expects(A, Reason::Priority);
    assert!(s.tapped("Grinder"));
    assert_eq!((s.life(A), s.names(A, Zone::Graveyard).len()), (19, 1));
}

// What was seen of a library can't be undone. The other mana ability can.
// [CR 734.1]
#[test]
fn mana_that_revealed_a_card() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Oracle Stone", types: [Artifact], abilities: [Activated(
                cost: [Tap],
                body: (effects: [Reveal(what: Top(count: N(1))), AddMana([Green])]),
            )])]"#,
        )
        .hand(A, "Centaur Courser")
        .library(A, "Island")
        .battlefield(A, "Oracle Stone; 2 Forest")
        .start(A, PrecombatMain);
    s.begin_cast(A, "Centaur Courser").activate("Oracle Stone").activate("Forest");
    s.choose(Choice::Pay).expects(A, Reason::UndoMana);
    let forest = s.permanent("Forest");
    assert_eq!(s.options(), [Choice::Undo(forest), Choice::Keep(forest)]);
    s.choose(Choice::Undo(forest)).expects(A, Reason::Priority);
    assert!(s.tapped("Oracle Stone") && !s.tapped("Forest"));
    assert_eq!((s.mana(A), s.names(A, Zone::Hand).len()), (vec![Green], 1));
}

// ---- What players know ----

// Somebody who has seen a hand can follow cards that are played, but not those that go
// from it to the library unseen. [CR 400.2, 701.20a]
#[test]
fn following_the_cards_of_a_hand() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Expose", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [
                Reveal(what: All([In(Hand), OwnedBy(You)])),
            ])])]"#,
        )
        .hand(A, "Expose; Brainstorm; Forest; Shock")
        .library(A, "4 Swamp")
        .battlefield(A, "Island")
        .start(A, PrecombatMain);
    let known = |s: &Play| s.game.observe(B).players[0].hand.len();
    s.cast_and_resolve(A, "Expose");
    assert_eq!(known(&s), 3);
    s.play_land(A, "Forest");
    assert_eq!(known(&s), 2);
    s.cast(A, "Brainstorm").pass().pass();
    assert_eq!(known(&s), 1, "Shock, but not what was drawn");
    s.select(&["Swamp", "Swamp#2"]).expects(A, Reason::Priority);
    assert_eq!(known(&s), 0);
}

// Abilities that trigger during cleanup give players priority, and then there is
// another cleanup step. [CR 514.3a]
#[test]
fn a_trigger_during_cleanup() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Regret", types: [Enchantment], abilities: [Triggered(
                when: Moves(what: [OwnedBy(You)], from: Hand, to: Graveyard),
                body: (effects: [LoseLife(who: Opponents, amount: N(1))]),
            )])]"#,
        )
        .hand(A, "8 Forest")
        .battlefield(A, "Regret")
        .library(B, "Island")
        .start(A, End);
    s.pass().pass().expects(A, Reason::HandSize).select(&["Forest"]);
    s.expects(A, Reason::Priority);
    assert_eq!(s.stack(), ["Regret ability"]);
    s.resolve();
    assert_eq!((s.life(B), s.game.turn().step), (19, Cleanup));
    s.pass().pass().expects(B, Reason::Priority);
    assert_eq!(s.steps().iter().filter(|x| **x == Cleanup).count(), 2);
}

// [CR 601.2c, 115.3]
#[test]
fn answers_that_are_not_options() {
    let mut s = Scenario::new().battlefield(A, "Forest").start(A, PrecombatMain);
    let n = s.options().len();
    s.refuses(Answer::Choose(n)).answer(Answer::Choose(n - 1));
}

// ---- What choices still to be made could change ----

// Whether X makes it legal is up to the choice of X, however the effect says it. (Real
// cards that do this also stop blocking.) [CR 601.3a, 601.2e]
#[test]
fn forbidden_for_small_x() {
    for what in [
        "ManaValue(Le, N(2))",
        "Not(ManaValue(Ge, N(3)))",
        "OneOf([Type(Artifact), ManaValue(Le, N(2))])",
    ] {
        let start = || {
            Scenario::new()
                .define(&format!(
                    r#"[(name: "Snob", types: [Enchantment], abilities: [
                        Cant(what: Use(Spells(cast_by: Opponents, what: [{what}]))),
                    ])]"#
                ))
                .hand(A, "Blaze; Shock")
                .battlefield(A, "6 Mountain")
                .battlefield(B, "Snob")
                .start(A, PrecombatMain)
        };
        let mut s = start();
        assert!(s.offers("Blaze") && !s.offers("Shock"), "{what}");
        s.begin_cast(A, "Blaze").x(2).target(&["B"]).pay().resolve();
        assert_eq!(s.life(B), 18);
        let mut s = start();
        s.begin_cast(A, "Blaze").x(1).target(&["B"]).expects(A, Reason::Priority);
        assert_eq!(s.names(A, Zone::Hand).len(), 2, "{what}");
    }
}

// The same for a permission. [CR 601.3b]
#[test]
fn flash_if_x_is_large() {
    let mut s = Scenario::new()
        .define(
            r#"[(name: "Late", mana_cost: "{X}{U}", types: [Sorcery], abilities: [
                AsThoughFlash(of: This, only_if: Not(Compare(X, Le, N(1)))),
                Spell(effects: [Draw(who: You, count: X)]),
            ])]"#,
        )
        .hand(A, "Late")
        .battlefield(A, "3 Island")
        .library(A, "9 Forest")
        .start(A, Upkeep);
    let mut small = s.clone();
    small.begin_cast(A, "Late").x(1).expects(A, Reason::Priority);
    assert_eq!(small.names(A, Zone::Hand), ["Late"]);
    s.begin_cast(A, "Late").x(2).pay().resolve();
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
}

// ---- Permissions reach only as far as they say ----

// Only the top card, even if the next one is known. [CR 601.3, 305.1]
#[test]
fn a_known_card_below_the_top() {
    let mut s = Scenario::new()
        .hand(A, "Brainstorm; Forest; Swamp")
        .battlefield(A, "Courser of Kruphix; Island")
        .library(A, "3 Memnite; Mountain")
        .start(A, PrecombatMain);
    s.cast(A, "Brainstorm").pass().pass().select(&["Forest", "Swamp"]).priority(A);
    let top: Vec<_> = s.names(A, Zone::Library).into_iter().rev().take(2).collect();
    let (first, second) = (top[0].clone(), top[1].clone());
    assert!(["Forest", "Swamp"].contains(&&*second));
    assert!(s.offers(&first) && !s.offers(&second));
}

// Both the zone and the condition have to be right.
// [CR 113.6f, 604.6]
#[test]
fn castable_from_one_zone_on_a_condition() {
    let start = |zone: &str, field: &str| {
        Scenario::new()
            .define(&format!(
                r#"[(name: "Revenant", mana_cost: "{{B}}", types: [Instant], abilities: [
                    MayCastFrom(
                        zones: [{zone}],
                        only_if: Exists([Type(Artifact), ControlledBy(You)]),
                    ),
                    Spell(effects: [GainLife(who: You, amount: N(1))]),
                ])]"#
            ))
            .graveyard(A, "Revenant")
            .battlefield(A, "Swamp")
            .battlefield(A, field)
            .start(A, PrecombatMain)
    };
    assert!(start("Graveyard", "Memnite").offers("Revenant"));
    assert!(!start("Graveyard", "Forest").offers("Revenant"));
    assert!(!start("Exile", "Memnite").offers("Revenant"));
}

// Another player's permission is theirs. [CR 305.2]
#[test]
fn more_lands_for_someone_else() {
    let mut s =
        Scenario::new().hand(A, "2 Forest").battlefield(B, "Exploration").start(A, PrecombatMain);
    s.play_land(A, "Forest");
    assert!(!s.offers("Forest"));
}

// ---- Losing and conceding ----

// An effect that says a player loses doesn't work either. [CR 101.2, 104.3e]
#[test]
fn a_player_who_cant_lose_to_an_effect() {
    let mut s = Scenario::new()
        .battlefield(A, "Platinum Angel; Triskaidekaphobia")
        .life(A, 13)
        .life(B, 20)
        .library(A, "9 Forest")
        .start(A, Upkeep);
    s.mode(1).resolve();
    assert_eq!((s.result(), s.life(A)), (None, 12), "life is lost afterwards");
}

/// Nothing changes any more once the game is over.
#[test]
fn conceding_too_late() {
    let mut s = Scenario::new().start(A, PrecombatMain);
    s.game.concede(B);
    let hash = s.game.state_hash();
    s.game.concede(A);
    s.game.concede(B);
    assert_eq!(s.game.state_hash(), hash);
}

// ---- Choosing to do what can't be done ----

// Someone with too few cards can't choose to discard or mill them. [CR 608.2d, 701.17b]
#[test]
fn choosing_to_discard_or_mill() {
    for (does, hand, library, asked) in [
        ("Discard(who: You, count: N(2))", "2 Forest", "", true),
        ("Discard(who: You, count: N(2))", "3 Forest", "", true),
        ("Discard(who: You, count: N(2))", "Forest", "9 Forest", false),
        ("Mill(who: You, count: N(2))", "", "2 Forest", true),
        ("Mill(who: You, count: N(2))", "", "3 Forest", true),
        ("Mill(who: You, count: N(2))", "9 Forest", "Forest", false),
    ] {
        let mut s = Scenario::new()
            .define(&format!(
                r#"[(name: "Offer", mana_cost: "{{B}}", types: [Sorcery], abilities: [
                    Spell(effects: [May(then: [{does}, GainLife(who: You, amount: N(3))])]),
                ])]"#
            ))
            .hand(A, "Offer")
            .hand(A, hand)
            .library(A, library)
            .battlefield(A, "Swamp")
            .start(A, PrecombatMain);
        s.cast(A, "Offer").pass().pass();
        let reason = if asked { Reason::May } else { Reason::Priority };
        s.expects(A, reason);
    }
}

/// A sample keeps the question of the player it is for, and no one else's.
#[test]
fn the_question_in_a_sample() {
    let s = Scenario::new().start(A, PrecombatMain);
    assert_eq!(s.game.sample(A, 1).decision(), s.game.decision());
    assert_eq!(s.game.sample(B, 1).decision(), None);
}

// Nor what is worked out from it, such as its controller's life total. [CR 608.2b]
#[test]
fn the_controller_of_an_illegal_target() {
    let start = || {
        let s = Scenario::new().define(
            r#"[(name: "Mirror", mana_cost: "{0}", types: [Sorcery], abilities: [
                Spell(targets: [(what: [Type(Creature)]), (what: [Player])], effects: [
                    SetLife(who: Target(1), to: Life(Controller(Target(0)))),
                    Draw(who: You)])])]"#,
        );
        let s = s.hand(A, "Mirror").library(A, "Island").life(B, 7).hand(B, "Shock");
        let mut s = s.battlefield(B, "Mountain; Glory Seeker").start(A, PrecombatMain);
        s.begin_cast(A, "Mirror").target(&["Glory Seeker"]).target(&["A"]);
        s
    };
    let mut s = start();
    assert_eq!(s.resolve().life(A), 7);
    let mut s = start();
    s.cast_at(B, "Shock", "Glory Seeker").resolve().resolve();
    assert_eq!((s.life(A), s.names(A, Zone::Hand).len()), (20, 1));
}

// What isn't a land is a permanent, not a player. [CR 109.2]
#[test]
fn each_nonland_permanent() {
    let s = Scenario::new().define(
        r#"[(name: "Pelt", mana_cost: "{0}", types: [Sorcery], abilities: [
            Spell(effects: [Damage(to: All([Not(Type(Land))]), amount: N(1))])])]"#,
    );
    let s = s.hand(A, "Pelt").battlefield(B, "Memnite; Glory Seeker").battlefield(A, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Pelt").resolve();
    assert_eq!((s.life(A), s.life(B)), (20, 20));
    assert_eq!(s.names(B, Zone::Battlefield), ["Glory Seeker"]);
}

// Only what the opponent cast during the turn before counts. [CR 109.5]
#[test]
fn spells_an_opponent_cast_last_turn() {
    for (caster, next, life) in [(A, B, 20), (B, A, 21)] {
        let s = Scenario::new().define(
            r#"[(name: "Ear", types: [Enchantment], abilities: [
                Triggered(when: Step(step: Upkeep, whose: Players), body: (effects: [
                    If(cond: Exists([Opponent, SpellsCastLastTurn(Ge, 1)]),
                       then: [GainLife(who: You, amount: N(1))])]))])]"#,
        );
        let s = s.battlefield(A, "Ear").hand(caster, "Memnite").library(A, "9 Forest");
        let s = s.library(B, "9 Forest");
        let mut s = s.start(caster, PrecombatMain);
        s.cast(caster, "Memnite").resolve();
        s.to_turn(next, Upkeep).resolve();
        assert_eq!(s.life(A), life, "{caster:?}");
    }
}

// Only creatures blocking it or blocked by it. [CR 509.1g]
#[test]
fn what_a_creature_blocks() {
    let s = Scenario::new().battlefield(A, "Glory Seeker; Hill Giant; Runeclaw Bear");
    let s = s.battlefield(B, "Sisters of Stone Death; Swamp; Forest");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Glory Seeker", "Hill Giant"]).to(DeclareBlockers);
    s.block(&[("Sisters of Stone Death", "Hill Giant")]).priority(B);
    s.activate_nth("Sisters of Stone Death", 1);
    assert_eq!(s.candidates(), ["Hill Giant"]);
}

// An ability that adds mana for each of several things is a mana ability too. [CR 605.1a]
#[test]
fn mana_for_each_of_them() {
    let s = Scenario::new().define(
        r#"[(name: "Grove", types: [Land], abilities: [
            Activated(cost: [Tap], body: (effects: [
                ForEach(what: All([Type(Creature), ControlledBy(You)]), slot: "c",
                        do: [AddMana([Green])])]))])]"#,
    );
    let s = s.battlefield(A, "Grove; 2 Memnite").hand(A, "Runeclaw Bear");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Runeclaw Bear").pay();
    assert_eq!(s.stack(), ["Runeclaw Bear"]);
}
