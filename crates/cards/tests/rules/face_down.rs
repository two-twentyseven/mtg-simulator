//! Face-down spells and permanents. CR 708, 702.37, 701.40.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{card::Keyword, types::CardType};

/// Free spells to try things with.
const CARDS: &str = r#"[
    (name: "Turn Up", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])], effects: [TurnFaceUp(Target(0))],
    )]),
    (name: "Turn Down", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])], effects: [TurnFaceDown(Target(0))],
    )]),
    (name: "Take", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [Control(You)], until: Forever)],
    )]),
    (name: "Muzzle", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])],
        effects: [Lasting(what: Target(0), does: [LoseAbilities], until: Forever)],
    )]),
    (name: "Stop", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))],
    )]),
    (name: "Bounce", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])], effects: [Move(what: Target(0), to: Hand)],
    )]),
    (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))],
    )]),
    (name: "Become", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)]), (what: [Type(Creature)])],
        effects: [BecomeCopy(what: Target(0), of: Target(1), until: Forever)],
    )]),
    (name: "Twin", mana_cost: "{0}", types: [Instant], abilities: [Spell(
        targets: [(what: [Type(Creature)])], effects: [Create(token: CopyOf(of: Target(0)))],
    )]),
    (name: "Greeter", mana_cost: "{1}", types: [Creature], power: 1, toughness: 1, abilities: [
        Triggered(when: Moves(what: [This], to: Battlefield), body: (effects: [
            GainLife(who: You, amount: N(5)),
        ])),
        Morph(cost: [Mana("{0}")]),
    ]),
    (name: "No Creatures", types: [Enchantment], abilities: [
        Cant(what: Use(Spells(what: [Type(Creature)]))),
    ]),
    (name: "No Green", types: [Enchantment], abilities: [
        Cant(what: Use(Spells(what: [Color(Green)]))),
    ]),
]"#;

fn scene(mine: &str, theirs: &str) -> Scenario {
    Scenario::new().define(CARDS).battlefield(A, mine).battlefield(B, theirs)
}
fn pt(s: &Play, name: &str) -> (i32, i32) {
    let c = s.game.chars(s.permanent(name));
    (c.power.unwrap(), c.toughness.unwrap())
}
/// Whether it is a 2/2 creature and nothing else.
fn is_blank(s: &Play, id: ObjId) -> bool {
    let c = s.game.chars(id);
    c.name.is_empty()
        && c.mana_cost.is_none()
        && c.colors.is_empty()
        && c.subtypes.is_empty()
        && c.supertypes.is_empty()
        && c.abilities.is_empty()
        && c.types.iter().collect::<Vec<_>>() == [CardType::Creature]
        && (c.power, c.toughness) == (Some(2), Some(2))
}
/// What this player is told about what it really is.
fn face(s: &Play, viewer: PlayerId, id: ObjId) -> Option<String> {
    let seen = s.game.observe(viewer);
    let all = seen.battlefield.iter().chain(&seen.stack).chain(&seen.exile);
    let it = all.into_iter().find(|o| o.id == id).unwrap();
    assert!(it.face_down);
    it.face.as_ref().map(|c| c.name.to_string())
}

// Cast for {3} as a 2/2 without anything else, on the stack and on the battlefield, and
// turned face up for its morph cost without using the stack.
// [CR 702.37a, 702.37c, 702.37e, 708.1, 708.2, 708.2a, 708.4, 708.7, 708.8, 116.2b, 110.5a]
#[test]
fn morph() {
    let mut s = scene("7 Plains", "").hand(A, "Exalted Angel").start(A, PrecombatMain);
    s.cast_face_down(A, "Exalted Angel").pay();
    let spell = s.game.zone(Zone::Stack, A)[0];
    assert!(is_blank(&s, spell));
    s.resolve();
    let angel = s.permanent("Exalted Angel");
    assert!(is_blank(&s, angel));
    s.turn_up("Exalted Angel").pay();
    assert!(s.stack().is_empty());
    s.priority(A);
    let c = s.game.chars(angel);
    assert_eq!((&*c.name, c.power, c.toughness), ("Exalted Angel", Some(4), Some(5)));
    assert!(c.has(Keyword::Flying));
    // It is the same permanent as before.
    assert_eq!(s.permanent("Exalted Angel"), angel);
    assert!(s.game.object(angel).unwrap().departed.is_none());
}

// It takes {3} to cast it, whatever the card costs, and priority to turn it face up; only
// its controller can, and only for the full cost. [CR 702.37a, 702.37d, 702.37e, 118.9a]
#[test]
fn when_and_for_how_much() {
    let s = scene("2 Plains", "").hand(A, "Exalted Angel; Serra Angel").start(A, PrecombatMain);
    let can = |s: &Play, n| {
        let card = s.find(Zone::Hand, A, n);
        s.options().contains(&Choice::CastAs { card, form: Form::FaceDown })
    };
    assert!(!can(&s, "Exalted Angel"));
    let mut s = scene("5 Plains", "")
        .hand(A, "Exalted Angel; Serra Angel")
        .library(A, "Plains")
        .start(A, Upkeep);
    assert!(!can(&s, "Exalted Angel")); // It has no flash.
    s.to(PrecombatMain).priority(A);
    assert!(can(&s, "Exalted Angel") && !can(&s, "Serra Angel"));
    let s = scene("3 Plains; Exalted Angel (face down)", "").start(A, PrecombatMain);
    assert!(!s.can_turn_up("Exalted Angel"));
    let mut s = scene("4 Plains; Exalted Angel (face down)", "4 Plains").start(A, PrecombatMain);
    assert!(s.can_turn_up("Exalted Angel"));
    s.pass();
    assert!(!s.can_turn_up("Exalted Angel"));
}

// Prohibitions and cost reductions see the spell as it would be face down.
// [CR 702.37c, 708.4]
#[test]
fn what_applies_to_a_face_down_spell() {
    let start = |more: &str| {
        scene(&format!("2 Forest; {more}"), "")
            .hand(A, "Branchsnap Lorian; Zoetic Cavern")
            .start(A, PrecombatMain)
    };
    let can = |s: &Play, n| s.offers_as(n, Form::FaceDown);
    assert!(!can(&start(""), "Branchsnap Lorian"));
    assert!(can(&start("Forest; No Green"), "Branchsnap Lorian"));
    assert!(!can(&start("Forest; No Creatures"), "Branchsnap Lorian"));
    // A land can't be cast, but this is a creature spell.
    assert!(!can(&start("Forest; No Creatures"), "Zoetic Cavern"));
    assert!(can(&start("Forest"), "Zoetic Cavern"));
    let mut s = start("Dream Chisel");
    s.cast_face_down(A, "Branchsnap Lorian").pay().resolve();
    let it = s.permanent("Branchsnap Lorian");
    assert!(is_blank(&s, it));
}

// "From any zone from which you could normally cast it": the top card of the library, as
// a creature spell. [CR 702.37c, 601.3e, 601.3e#1]
#[test]
fn from_the_library() {
    let s = scene("Vizier of the Menagerie; 3 Forest", "")
        .library(A, "Zoetic Cavern; Forest")
        .start(A, PrecombatMain);
    let casts = s.options().iter().filter(|c| matches!(c, Choice::CastAs { .. })).count();
    assert_eq!(casts, 1);
    let s = scene("3 Forest", "").library(A, "Zoetic Cavern; Forest").start(A, PrecombatMain);
    assert!(!s.options().iter().any(|c| matches!(c, Choice::CastAs { .. })));
}

// Neither entering face down nor being turned face up makes it enter. [CR 708.3, 708.8]
#[test]
fn no_enters_abilities() {
    let mut s = scene("3 Plains", "").hand(A, "Greeter").start(A, PrecombatMain);
    s.cast_face_down(A, "Greeter").pay().resolve();
    assert!(s.stack().is_empty());
    s.turn_up("Greeter").pay();
    s.priority(A);
    assert!(s.stack().is_empty());
    assert_eq!(s.life(A), 20);
}

// Counters, damage, tapping, Auras, and effects stay when it is turned over. Its new
// characteristics may be fatal. [CR 708.8, 110.5c, 704.5g]
#[test]
fn what_stays() {
    let mut s = scene(
        "Grinning Demon (face down, tapped, 1 +1/+1); Flight (on Grinning Demon); 4 Swamp; Forest;
         Secret Plans",
        "",
    )
    .hand(A, "Giant Growth")
    .library(A, "Swamp")
    .start(A, PrecombatMain);
    // Face-down creatures you control get +0/+1.
    assert_eq!(pt(&s, "Grinning Demon"), (3, 4));
    s.cast_at(A, "Giant Growth", "Grinning Demon").resolve();
    s.turn_up("Grinning Demon").pay();
    s.priority(A);
    assert_eq!(pt(&s, "Grinning Demon"), (10, 10));
    assert!(s.tapped("Grinning Demon"));
    assert!(s.game.chars(s.permanent("Grinning Demon")).has(Keyword::Flying));
    s.resolve();
    assert_eq!(s.names(A, Zone::Hand), ["Swamp"]);
    let mut s =
        scene("Branchsnap Lorian (face down, damage 1); Forest", "").start(A, PrecombatMain);
    s.turn_up("Branchsnap Lorian").pay();
    s.priority(A);
    assert_eq!(s.names(A, Zone::Graveyard), ["Branchsnap Lorian"]);
}

// It becomes a land, so the Aura can't stay on it. [CR 708.8, 704.5m]
#[test]
fn zoetic_cavern() {
    let mut s = scene("Zoetic Cavern (face down); Flight (on Zoetic Cavern); 2 Island", "")
        .start(A, PrecombatMain);
    s.turn_up("Zoetic Cavern").pay();
    s.priority(A);
    assert_eq!(s.names(A, Zone::Graveyard), ["Flight"]);
    let c = s.game.chars(s.permanent("Zoetic Cavern"));
    assert!(c.is(CardType::Land) && c.power.is_none());
}

// It has to have a morph cost if it were face up, with everything that would apply to it
// then. [CR 702.37e]
#[test]
fn without_a_morph_cost() {
    let mut s = scene("Exalted Angel (face down); Zoetic Cavern (face down); 4 Plains", "")
        .hand(A, "Muzzle")
        .start(A, PrecombatMain);
    assert!(s.can_turn_up("Exalted Angel") && s.can_turn_up("Zoetic Cavern"));
    s.cast_at(A, "Muzzle", "Exalted Angel").resolve();
    assert!(!s.can_turn_up("Exalted Angel"));
    let s = scene("Zoetic Cavern (face down); 4 Plains; Blood Moon", "").start(A, PrecombatMain);
    assert!(!s.can_turn_up("Zoetic Cavern"));
}

// The X paid for turning it face up is the X of its other abilities.
// [CR 107.3d, 702.37f, 107.3a]
#[test]
fn warbreak_trumpeter() {
    let mut s = scene("Warbreak Trumpeter (face down); 6 Mountain", "").start(A, PrecombatMain);
    s.turn_up("Warbreak Trumpeter");
    s.expects(A, Reason::X);
    assert_eq!(s.decision().kind, Kind::Number { min: 0, max: 2 });
    s.answer(Answer::Number(2)).pay();
    s.priority(A).resolve();
    let goblins = s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Goblin Token").count();
    assert_eq!(goblins, 2);
    // Without a cost, X is 0. [CR 107.3g]
    let mut s =
        scene("Warbreak Trumpeter (face down)", "").hand(A, "Turn Up").start(A, PrecombatMain);
    s.cast_at(A, "Turn Up", "Warbreak Trumpeter").resolve().resolve();
    assert!(!s.names(A, Zone::Battlefield).contains(&"Goblin Token".into()));
}

// The counter is there as soon as it is face up, but only for its megamorph cost.
// [CR 702.37b, 708.11]
#[test]
fn megamorph() {
    let mut s =
        scene("Ainok Survivalist (face down); 2 Forest", "Sol Ring").start(A, PrecombatMain);
    s.turn_up("Ainok Survivalist").pay();
    s.target(&["B's Sol Ring"]);
    assert_eq!(pt(&s, "Ainok Survivalist"), (3, 2));
    s.resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Sol Ring"]);
    let mut s = scene("Ainok Survivalist (face down); 2 Forest", "")
        .hand(A, "Turn Up")
        .start(A, PrecombatMain);
    s.cast_at(A, "Turn Up", "Ainok Survivalist").resolve();
    assert_eq!(pt(&s, "Ainok Survivalist"), (2, 1));
}

// "Whenever another permanent you control is turned face up, if it's a creature".
// [CR 708.8, 603.4]
#[test]
fn salt_road_ambushers() {
    let mut s = scene(
        "Salt Road Ambushers; Wandering Ones (manifested); Lumithread Field (face down);
         Island; 2 Plains",
        "",
    )
    .start(A, PrecombatMain);
    s.turn_up("Wandering Ones").pay();
    s.priority(A).resolve();
    assert_eq!(pt(&s, "Wandering Ones"), (3, 3));
    s.turn_up("Lumithread Field").pay();
    s.priority(A);
    assert!(s.stack().is_empty());
    assert_eq!(pt(&s, "Wandering Ones"), (3, 4));
}

// Everything about a face-up creature is gone when it is turned face down, and comes back;
// nothing happens to one that is face down already. [CR 708.2a, 708.2b, 708.8]
#[test]
fn turning_down() {
    let mut s = scene("Master of the Veil (face down); Serra Angel; Exalted Angel; 7 Island", "")
        .hand(A, "2 Turn Down; Turn Up; Muzzle")
        .start(A, PrecombatMain);
    s.turn_up("Master of the Veil").pay();
    let targets = s.candidates().len(); // Itself and the angel with morph.
    assert_eq!(targets, 2);
    s.target(&["Exalted Angel"]).pass().pass();
    s.yes_no(A, Reason::May, true);
    let angel = s.permanent("Exalted Angel");
    assert!(is_blank(&s, angel));
    // It doesn't need morph.
    s.cast_at(A, "Turn Down", "Serra Angel").resolve();
    let serra = s.permanent("Serra Angel");
    assert!(is_blank(&s, serra) && !s.can_turn_up("Serra Angel"));
    let stamp = s.game.object(serra).unwrap().timestamp;
    s.cast_at(A, "Turn Down", "Serra Angel").resolve();
    assert_eq!(s.game.object(serra).unwrap().timestamp, stamp);
    s.cast_at(A, "Turn Up", "Serra Angel").resolve();
    assert_eq!(pt(&s, "Serra Angel"), (4, 4));
}

// A manifested permanent with this ability of its own would lose flying if its timestamp
// were older. [CR 613.7f]
#[test]
fn a_new_timestamp() {
    let lord = r#"[
        (name: "Grounder", types: [Creature], power: 1, toughness: 1, abilities: [
            Morph(cost: [Mana("{0}")]),
            Static(what: [Type(Creature)], does: [Lose([Flying])]),
        ]),
        (name: "Lifter", types: [Enchantment], abilities: [
            Static(what: [Type(Creature)], does: [Gain([Keyword(Flying)])]),
        ]),
    ]"#;
    let mut s = Scenario::new()
        .define(lord)
        .battlefield(A, "Grounder (face down); Runeclaw Bear")
        .battlefield(A, "Lifter")
        .start(A, PrecombatMain);
    let flies = |s: &Play| s.game.chars(s.permanent("Runeclaw Bear")).has(Keyword::Flying);
    assert!(flies(&s));
    s.turn_up("Grounder").pay();
    s.priority(A);
    assert!(!flies(&s));
}

// The controller may look at it at any time, and whoever gets control of it; nobody else,
// until it is turned face up or leaves. [CR 708.5, 708.9]
#[test]
fn who_may_look() {
    let mut s = scene("3 Plains", "")
        .hand(A, "Exalted Angel")
        .hand(B, "Take; Stop")
        .start(A, PrecombatMain);
    s.cast_face_down(A, "Exalted Angel").pay();
    let spell = s.game.zone(Zone::Stack, A)[0];
    assert_eq!((face(&s, A, spell), face(&s, B, spell)), (Some("Exalted Angel".into()), None));
    s.resolve();
    let it = s.permanent("Exalted Angel");
    assert_eq!((face(&s, A, it), face(&s, B, it)), (Some("Exalted Angel".into()), None));
    // To the other player, it could be any card with morph.
    assert!(s.game.observe(B).battlefield.iter().any(|o| o.id == it && o.chars.name.is_empty()));
    s.cast_at(B, "Take", "Exalted Angel").resolve();
    assert_eq!(face(&s, B, it), Some("Exalted Angel".into()));
    assert_eq!(face(&s, A, it), Some("Exalted Angel".into()));
}

// It is revealed when it leaves, wherever it goes, unless it goes from the stack to the
// battlefield. [CR 708.9]
#[test]
fn revealed_when_it_leaves() {
    let known = |s: &Play, viewer: PlayerId| {
        let seen = s.game.observe(viewer);
        let hand = seen.players[0].hand.iter().map(|o| o.chars.name.to_string());
        hand.collect::<Vec<_>>()
    };
    let mut s = scene("Exalted Angel (face down)", "").hand(B, "Bounce").start(A, PrecombatMain);
    s.cast_at(B, "Bounce", "Exalted Angel").resolve();
    assert_eq!(known(&s, B), ["Exalted Angel"]);
    let mut s =
        scene("3 Plains", "").hand(A, "Exalted Angel").hand(B, "Stop").start(A, PrecombatMain);
    s.cast_face_down(A, "Exalted Angel").pay();
    let spell = s.game.zone(Zone::Stack, A)[0];
    s.priority(B).cast(B, "Stop").answer(Answer::Select(vec![spell.into()])).resolve();
    let grave = s.game.observe(B).players[0].graveyard.clone();
    assert_eq!(&*grave[0].chars.name, "Exalted Angel");
    assert!(!grave[0].face_down); // [CR 110.5d]
    // At the end of the game, all are.
    let mut s = scene("Exalted Angel (face down)", "").start(A, PrecombatMain);
    let it = s.permanent("Exalted Angel");
    assert_eq!(face(&s, B, it), None);
    s.game.concede(B);
    assert_eq!(face(&s, B, it), Some("Exalted Angel".into()));
}

// "Look at target face-down creature". [CR 708.5, 701.20e]
#[test]
fn aven_soulgazer() {
    let mut s =
        scene("Aven Soulgazer; 3 Plains", "Exalted Angel (face down)").start(A, PrecombatMain);
    let it = s.permanent("B's Exalted Angel");
    assert_eq!(face(&s, A, it), None);
    s.activate("Aven Soulgazer").target(&["B's Exalted Angel"]).pay().resolve();
    assert_eq!(face(&s, A, it), Some("Exalted Angel".into()));
}

// A copy of it is a face-up 2/2 without anything. [CR 707.2#2, 708.2, 613.2b]
#[test]
fn a_copy_of_a_face_down_creature() {
    let mut s =
        scene("Grinning Demon (face down); 4 Swamp", "").hand(A, "Twin").start(A, PrecombatMain);
    s.cast_at(A, "Twin", "Grinning Demon").resolve();
    let battlefield = &s.game.observe(A).battlefield;
    let token = battlefield.iter().find(|o| o.token).unwrap();
    assert!(is_blank(&s, token.id) && !token.face_down);
    let up = |c: &Choice| matches!(c, Choice::TurnFaceUp { obj, .. } if *obj == token.id);
    assert!(!s.options().iter().any(up));
}

// It stays a 2/2, but with the other's morph cost and characteristics underneath.
// [CR 707.3#3, 708.10, 707.3]
#[test]
fn a_face_down_demon_becomes_a_lorian() {
    let mut s = scene("Grinning Demon (face down); Branchsnap Lorian; Forest", "")
        .hand(A, "Become")
        .start(A, PrecombatMain);
    let demon = s.permanent("Grinning Demon");
    s.cast(A, "Become").target(&["Grinning Demon"]).target(&["Branchsnap Lorian"]).resolve();
    assert!(is_blank(&s, demon));
    s.turn_up("Grinning Demon").pay();
    s.priority(A);
    let c = s.game.chars(demon);
    assert_eq!((&*c.name, c.power, c.toughness), ("Branchsnap Lorian", Some(4), Some(1)));
    assert!(c.has(Keyword::Trample));
}

// [CR 707.3#4, 708.10, 702.37e]
#[test]
fn a_face_down_demon_becomes_wandering_ones() {
    let mut s = scene("Grinning Demon (face down); Wandering Ones; 4 Swamp", "")
        .hand(A, "Become; Turn Up")
        .start(A, PrecombatMain);
    let demon = s.permanent("Grinning Demon");
    s.cast(A, "Become").target(&["Grinning Demon"]).target(&["Wandering Ones"]).resolve();
    assert!(is_blank(&s, demon) && !s.can_turn_up("Grinning Demon"));
    s.cast_at(A, "Turn Up", "Grinning Demon").resolve();
    let c = s.game.chars(demon);
    assert_eq!((&*c.name, c.power, c.toughness), ("Wandering Ones", Some(1), Some(1)));
}

// A creature card can be turned face up for its mana cost, even after it has lost its
// abilities; one with morph for either. [CR 701.40a, 701.40b, 701.40c]
#[test]
fn soul_summons() {
    let mut s = scene("6 Plains; Island", "")
        .hand(A, "Soul Summons; Muzzle")
        .library(A, "Wandering Ones; 3 Plains")
        .start(A, PrecombatMain);
    s.cast(A, "Soul Summons").pay().resolve();
    let it = s.permanent("Wandering Ones");
    assert!(is_blank(&s, it));
    assert_eq!((face(&s, A, it), face(&s, B, it)), (Some("Wandering Ones".into()), None));
    s.cast_at(A, "Muzzle", "Wandering Ones").resolve();
    s.turn_up("Wandering Ones").pay();
    s.priority(A);
    assert_eq!(pt(&s, "Wandering Ones"), (1, 1));
    let ways = |lands: &str, card: &str| {
        let s = scene(&format!("{card} (manifested); {lands}"), "").start(A, PrecombatMain);
        s.options().iter().filter(|c| matches!(c, Choice::TurnFaceUp { .. })).count()
    };
    assert_eq!(ways("6 Plains", "Exalted Angel"), 2);
    assert_eq!(ways("4 Plains", "Exalted Angel"), 1);
    // Not a creature card, so only for its morph cost.
    assert_eq!(ways("4 Plains", "Lumithread Field"), 1);
    assert_eq!(ways("4 Plains", "Plains"), 0);
}

// It can be an instant or a land, which nothing can turn face up for its mana cost. An
// effect that tries only shows an instant or sorcery card. [CR 701.40a, 701.40b, 701.40g]
#[test]
fn manifesting_an_instant() {
    let mut s = scene("6 Mountain; Secret Plans", "")
        .hand(A, "Turn Up")
        .battlefield(A, "Shock (manifested)")
        .start(A, PrecombatMain);
    let it = s.permanent("Shock");
    assert_eq!(pt(&s, "Shock"), (2, 3));
    assert!(!s.can_turn_up("Shock"));
    assert_eq!(face(&s, B, it), None);
    s.cast_at(A, "Turn Up", "Shock").resolve();
    assert_eq!(face(&s, B, it), Some("Shock".into()));
    assert!(s.stack().is_empty() && pt(&s, "Shock") == (2, 3));
}

// "Its controller manifests the top card of their library". [CR 701.40a, 110.2a]
#[test]
fn reality_shift() {
    let mut s = scene("2 Island", "Serra Angel")
        .hand(A, "Reality Shift")
        .library(B, "Forest; Island")
        .start(A, PrecombatMain);
    s.cast_at(A, "Reality Shift", "B's Serra Angel").resolve();
    let it = s.permanent("B's Forest");
    assert!(is_blank(&s, it));
    assert_eq!((face(&s, A, it), face(&s, B, it)), (None, Some("Forest".into())));
}

// It goes by the card, without any effects. [CR 708.12]
#[test]
fn hauntwoods_shrieker() {
    let mut s = scene("Hauntwoods Shrieker; 4 Forest", "")
        .battlefield(A, "Serra Angel (manifested); Sol Ring (manifested)")
        .start(A, PrecombatMain);
    s.activate("Hauntwoods Shrieker").target(&["Serra Angel"]).pay().pass().pass();
    s.yes_no(A, Reason::May, true);
    assert_eq!(pt(&s, "Serra Angel"), (4, 4));
    let ring = s.permanent("Sol Ring");
    s.activate("Hauntwoods Shrieker").target(&["Sol Ring"]).pay().resolve();
    assert_eq!(face(&s, B, ring), Some("Sol Ring".into()));
}

// Manifest dread: one of the top two, the other into the graveyard. [CR 701.40a]
#[test]
fn hauntwoods_shrieker_attacks() {
    let mut s = scene("Hauntwoods Shrieker", "")
        .library(A, "Serra Angel; Forest; Island")
        .start(A, PrecombatMain);
    s.attack(&["Hauntwoods Shrieker"]).pass().pass().select(&["Forest"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Serra Angel"]);
    let it = s.permanent("Forest");
    assert!(is_blank(&s, it));
    assert_eq!(face(&s, B, it), None);
}

// What the effect lists is all it has, and that ends when it is turned face up.
// [CR 708.2, 708.7, 305.6]
#[test]
fn yedora() {
    let mut s = scene("Yedora, Grave Gardener; Exalted Angel; 4 Plains", "")
        .hand(A, "Kill")
        .start(A, PrecombatMain);
    s.cast_at(A, "Kill", "Exalted Angel").resolve().pass().pass();
    s.yes_no(A, Reason::May, true);
    let it = s.permanent("Exalted Angel");
    let c = s.game.chars(it);
    assert_eq!(c.types.iter().collect::<Vec<_>>(), [CardType::Land]);
    assert_eq!(c.subtypes.iter().map(ToString::to_string).collect::<Vec<_>>(), ["Forest"]);
    assert_eq!((&*c.name, c.abilities.len(), c.power), ("", 1, None));
    s.turn_up("Exalted Angel").pay();
    s.priority(A);
    assert_eq!(pt(&s, "Exalted Angel"), (4, 5));
}

// Only its controller may look at the exiled cards, even later. They have no
// characteristics there. [CR 406.3, 406.3a, 110.5d]
#[test]
fn bane_alley_broker() {
    let mut s = scene("Bane Alley Broker; Island; Swamp", "")
        .hand(A, "Serra Angel")
        .library(A, "5 Forest")
        .library(B, "5 Forest")
        .start(A, PrecombatMain);
    s.activate("Bane Alley Broker").pass().pass().select(&["Serra Angel"]);
    let it = s.game.zone(Zone::Exile, A)[0];
    assert_eq!((face(&s, A, it), face(&s, B, it)), (Some("Serra Angel".into()), None));
    let c = s.game.chars(it);
    assert!(c.name.is_empty() && c.types.is_empty() && c.power.is_none());
    s.to_turn(A, PrecombatMain);
    s.activate_nth("Bane Alley Broker", 1)
        .pay()
        .pass()
        .pass()
        .answer(Answer::Select(vec![it.into()]));
    assert!(s.names(A, Zone::Hand).contains(&"Serra Angel".into()));
    // The other player hasn't seen what it was.
    let seen = s.game.observe(B);
    assert!(seen.players[0].hand.is_empty());
}

// Another card with morph takes its place in a possible state of the game, never one
// without. [CR 702.37d, 708.6]
#[test]
fn sampling() {
    let mut s = scene("3 Plains", "")
        .hand(A, "Exalted Angel; Grinning Demon")
        .library(A, "Branchsnap Lorian; 20 Plains")
        .start(A, PrecombatMain);
    s.cast_face_down(A, "Exalted Angel").pay().resolve();
    let it = s.permanent("Exalted Angel");
    let names: std::collections::BTreeSet<_> =
        (0..60).map(|i| s.game.sample(B, i).printed(it).name.to_string()).collect();
    let all = ["Branchsnap Lorian", "Exalted Angel", "Grinning Demon"];
    assert_eq!(names.into_iter().collect::<Vec<_>>(), all);
    assert!((0..20).all(|i| &*s.game.sample(A, i).printed(it).name == "Exalted Angel"));
}

// [CR 708.8]
#[test]
fn dermoplasm_and_break_open() {
    let mut s = scene("Dermoplasm (face down); 4 Island", "")
        .hand(A, "Grinning Demon; Serra Angel")
        .start(A, PrecombatMain);
    s.turn_up("Dermoplasm").pay();
    s.priority(A).pass().pass();
    s.yes_no(A, Reason::May, true).select(&["Grinning Demon"]);
    assert_eq!(s.names(A, Zone::Hand).len(), 2);
    assert_eq!(pt(&s, "Grinning Demon"), (6, 6));
    let mut s = scene("2 Mountain", "Grinning Demon (face down); Runeclaw Bear")
        .hand(A, "Break Open")
        .start(A, PrecombatMain);
    s.cast_at(A, "Break Open", "B's Grinning Demon").resolve();
    assert_eq!(pt(&s, "B's Grinning Demon"), (6, 6));
}

// ---- Disguise ----

/// Whether it is a 2/2 creature with ward and nothing else.
fn is_warded(s: &Play, id: ObjId) -> bool {
    let c = s.game.chars(id);
    c.name.is_empty()
        && c.mana_cost.is_none()
        && c.subtypes.is_empty()
        && c.with(Keyword::Ward)
        && c.abilities.iter().filter_map(|a| a.word()).count() == 1
        && c.types.iter().collect::<Vec<_>>() == [CardType::Creature]
        && (c.power, c.toughness) == (Some(2), Some(2))
}

// Like morph, but with ward {2}, on the stack as well. Turned face up, it doesn't enter.
// [CR 702.168a, 702.168b, 702.168c, 702.168d]
#[test]
fn disguise() {
    let s = scene("5 Swamp", "Mountain").hand(A, "Nightdrinker Moroii").hand(B, "Shock");
    let mut s = s.start(A, PrecombatMain);
    s.cast_face_down(A, "Nightdrinker Moroii").pay();
    assert!(is_warded(&s, s.game.zone(Zone::Stack, A)[0]));
    s.resolve();
    let it = s.permanent("Nightdrinker Moroii");
    assert!(is_warded(&s, it));
    assert_eq!(face(&s, B, it), None);
    s.turn_up("Nightdrinker Moroii").pay();
    assert!(s.stack().is_empty());
    s.priority(A);
    assert_eq!((pt(&s, "Nightdrinker Moroii"), s.life(A)), ((4, 2), 20));
    assert!(!s.game.chars(it).with(Keyword::Ward));
}
// Ward works while it is face down. [CR 702.168a, 702.21a]
#[test]
fn ward_of_a_disguised_creature() {
    for (lands, dies) in [("2 Mountain", false), ("3 Mountain", true)] {
        let s = scene("Nightdrinker Moroii (face down)", lands).hand(B, "Shock");
        let mut s = s.start(A, PrecombatMain);
        s.priority(B).cast_at(B, "Shock", "Nightdrinker Moroii");
        assert_eq!(s.stack().len(), 2);
        s.pass().pass();
        if dies {
            s.yes_no(B, Reason::MayPay, true).pay().resolve();
        } else if s.decision().reason == Reason::MayPay {
            s.yes_no(B, Reason::MayPay, false);
        }
        assert_eq!(s.names(A, Zone::Graveyard).len(), usize::from(dies));
    }
}
// [CR 702.168d, 708.8, 708.11]
#[test]
fn as_and_when_it_is_turned_up() {
    let s = scene("Bubble Smuggler (face down); Dog Walker (face down); 6 Island; 2 Plains", "");
    let mut s = s.start(A, PrecombatMain);
    s.turn_up("Bubble Smuggler").pay().priority(A);
    assert_eq!(pt(&s, "Bubble Smuggler"), (6, 5));
    s.turn_up("Dog Walker").pay().priority(A).resolve();
    assert_eq!(s.names(A, Zone::Battlefield).iter().filter(|n| *n == "Dog Token").count(), 2);
}
// X in the disguise cost is X for its other abilities. [CR 107.3d, 702.168e, 107.3a]
#[test]
fn x_in_a_disguise_cost() {
    let define = r#"[(name: "Swell", mana_cost: "{G}", types: [Creature], power: 1, toughness: 1,
        abilities: [Morph(cost: [Mana("{X}{G}")], disguise: true),
        Triggered(when: TurnedFaceUp(what: [This]),
            body: (effects: [GainLife(who: You, amount: X)]))])]"#;
    let s = Scenario::new().define(define).battlefield(A, "Swell (face down); 4 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.turn_up("Swell").x(3).pay().priority(A).resolve();
    assert_eq!(s.life(A), 23);
}
// Everybody can see which of the two abilities it was cast with. [CR 702.168c, 708.6]
#[test]
fn sampling_with_disguise() {
    let s = scene("6 Swamp", "").hand(A, "Bubble Smuggler; Exalted Angel; Grinning Demon");
    let mut s = s.library(A, "Dog Walker; 20 Plains").start(A, PrecombatMain);
    s.cast_face_down(A, "Bubble Smuggler").pay().resolve();
    s.cast_face_down(A, "Exalted Angel").pay().resolve();
    let mut seen = [std::collections::BTreeSet::new(), Default::default()];
    let both = ["Bubble Smuggler", "Exalted Angel"].map(|n| s.permanent(n));
    for i in 0..60 {
        let g = s.game.sample(B, i);
        for (seen, it) in seen.iter_mut().zip(both) {
            seen.insert(g.printed(it).name.to_string());
        }
    }
    let seen = seen.map(|v| v.into_iter().collect::<Vec<_>>());
    assert_eq!(seen[0], ["Bubble Smuggler", "Dog Walker"]);
    assert_eq!(seen[1], ["Exalted Angel", "Grinning Demon"]);
}

// ---- Cloak ----

// A 2/2 with ward {2}. A creature card can be turned face up for its mana cost, or for what its
// morph or disguise ability says. [CR 701.58a, 701.58b, 701.58c, 701.58d, 701.40d]
#[test]
fn cloak() {
    let s = scene("Ransom Note; 6 Forest", "").library(A, "Runeclaw Bear; 9 Forest");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Ransom Note").mode(0).pay().resolve();
    let bear = s.permanent("Runeclaw Bear");
    assert!(is_warded(&s, bear));
    assert_eq!((face(&s, A, bear).as_deref(), face(&s, B, bear)), (Some("Runeclaw Bear"), None));
    s.turn_up("Runeclaw Bear").pay().priority(A);
    assert!(!s.game.chars(bear).with(Keyword::Ward));

    let ways = |s: &Play, name: &str| {
        let it = s.permanent(name);
        let is = |c: &&Choice| matches!(c, Choice::TurnFaceUp { obj, .. } if *obj == it);
        s.options().iter().filter(is).count()
    };
    let all = "Nightdrinker Moroii (cloaked); Grinning Demon (cloaked); Bubble Smuggler \
        (manifested); Forest (cloaked)";
    let s = scene(all, "").battlefield(A, "10 Swamp; 10 Island").start(A, PrecombatMain);
    for name in ["Nightdrinker Moroii", "Grinning Demon", "Bubble Smuggler"] {
        assert_eq!(ways(&s, name), 2, "{name}");
    }
    assert_eq!(ways(&s, "Forest"), 0);
}
// The Equipment is attached to what was cloaked. [CR 701.58a]
#[test]
fn cryptic_coat() {
    let s = scene("5 Island", "Hill Giant").hand(A, "Cryptic Coat").library(A, "9 Runeclaw Bear");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Cryptic Coat").resolve().resolve();
    let bear = s.permanent("Runeclaw Bear");
    let coat = s.permanent("Cryptic Coat");
    assert_eq!(s.game.object(coat).unwrap().attached, Some(bear.into()));
    assert_eq!(pt(&s, "Runeclaw Bear"), (3, 2));
}
// One at a time: the first is there before the second enters, so each is an event of its own.
// [CR 701.58e, 701.40e]
#[test]
fn one_at_a_time() {
    let enters = |s: &Play| {
        let to = |e: &&Event| matches!(e, Event::Move(m) if m.to == Zone::Battlefield);
        s.batches().map(|b| b.iter().filter(to).count()).filter(|n| *n > 0).collect::<Vec<_>>()
    };
    let s = scene("4 Forest", "").hand(A, "Hide in Plain Sight");
    let mut s = s.library(A, "2 Hill Giant; 3 Runeclaw Bear; 9 Forest").start(A, PrecombatMain);
    s.cast(A, "Hide in Plain Sight").pass().pass();
    s.select(&["Hill Giant#1", "Runeclaw Bear#1"]);
    assert_eq!(enters(&s), [1, 1]);
    assert!(["Hill Giant", "Runeclaw Bear"].iter().all(|n| is_warded(&s, s.permanent(n))));
    assert_eq!(s.game.zone(Zone::Library, A).len(), 12);

    let s = scene("5 Forest; Island", "").hand(A, "Ethereal Ambush").library(A, "9 Runeclaw Bear");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Ethereal Ambush").resolve();
    assert_eq!(enters(&s), [1, 1]);
    assert_eq!(s.names(A, Zone::Battlefield).len(), 8);
}
// What can't enter stays where it is. [CR 701.58f, 701.40f]
#[test]
fn a_cloaked_card_that_cannot_enter() {
    let define = r#"[(name: "Ward Off", types: [Enchantment], abilities: [
        Cant(what: Enter(what: [Type(Creature)]))])]"#;
    let s = Scenario::new().define(define).battlefield(A, "Ransom Note; 2 Forest; Ward Off");
    let mut s = s.library(A, "Runeclaw Bear; 3 Forest").start(A, PrecombatMain);
    s.activate("Ransom Note").mode(0).pay().resolve();
    assert_eq!(s.game.zone(Zone::Library, A).len(), 4);
    assert_eq!(s.game.exile().len(), 0);
}
// An instant card is only shown. [CR 701.58g]
#[test]
fn turning_up_a_cloaked_instant() {
    let define = r#"[(name: "Peel", mana_cost: "{0}", types: [Instant], abilities: [
        Spell(effects: [TurnFaceUp(All([Type(Creature)]))])])]"#;
    let s = Scenario::new().define(define).battlefield(A, "Shock (cloaked)").hand(A, "Peel");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Peel").resolve();
    let it = s.permanent("Shock");
    assert!(is_warded(&s, it));
    assert_eq!(face(&s, B, it).as_deref(), Some("Shock"));
}

// ---- While something resolves ----

const NOW: &str = r#"[
  (name: "Invite", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [CastPaying(what: All([In(Hand), OwnedBy(You)]))])]),
  (name: "Gift", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [CastFree(what: All([In(Hand), OwnedBy(You)]))])]),
  (name: "Bargain", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [CastFor(what: All([In(Hand), OwnedBy(You)]), cost: [Mana("{1}")])])]),
  (name: "Look", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Search(what: [Type(Land)], slot: "it"), Move(what: Slot("it"), to: Hand), Shuffle(who: You)])]),
  (name: "Lurker", mana_cost: "{4}{G}", types: [Creature], power: 5, toughness: 5, abilities: [
    CastWhileSearching, Morph(cost: [Mana("{G}")])]),
  (name: "Hide", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Move(what: Target(0), to: Exile, face_down: (), slot: "it"),
      Reveal(what: Slot("it"), to: You),
      Rules(rules: [MayPlay(what: Slot("it"))], until: Forever)])]),
]"#;
fn ways(s: &Play) -> Vec<Option<Form>> {
    let one = |c: Choice| match c {
        Choice::Cast(_) => None,
        Choice::CastAs { form, .. } => Some(form),
        c => panic!("{c:?}"),
    };
    s.options().into_iter().map(one).collect()
}

// "You may cast a card": a morph ability works from wherever the card could be cast.
// [CR 608.2g, 702.37a, 702.37c]
#[test]
fn cast_face_down_while_something_resolves() {
    // With six lands either way, with three only face down.
    for lands in [6, 3, 2] {
        let s = scene(&format!("{lands} Plains"), "").define(NOW).hand(A, "Invite; Exalted Angel");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Invite").pass().pass();
        if lands == 2 {
            s.expects(A, Reason::Priority);
            continue;
        }
        s.expects(A, Reason::CastNow).select(&["Exalted Angel"]);
        if lands == 6 {
            assert_eq!(s.decision().reason, Reason::CastAs);
            assert_eq!(ways(&s), [None, Some(Form::FaceDown)]);
            s.answer(Answer::Choose(1));
        }
        s.pay();
        assert_eq!(s.stack().len(), 1);
        s.resolve();
        assert_eq!(s.names(A, Zone::Battlefield).len(), lands + 1);
        let it = *s.game.zone(Zone::Battlefield, A).last().unwrap();
        assert!(s.game.object(it).unwrap().is_face_down());
        s.game.check_invariants().unwrap();
    }
}
// {3} is an alternative cost, so not if it is free or cast for another one. [CR 118.9a]
#[test]
fn not_face_down_for_another_cost() {
    for by in ["Gift", "Bargain"] {
        let s = scene("6 Plains", "").define(NOW).hand(A, &format!("{by}; Exalted Angel"));
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, by).pass().pass().select(&["Exalted Angel"]);
        if by == "Bargain" {
            s.pay();
        }
        assert_eq!(s.stack(), ["Exalted Angel"]);
    }
}
// Bestow is for an alternative cost as well. [CR 608.2g, 702.103a]
#[test]
fn cast_bestowed_while_something_resolves() {
    let s = scene("5 Forest; Runeclaw Bear", "").define(NOW).hand(A, "Invite; Boon Satyr");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Invite").pass().pass().select(&["Boon Satyr"]);
    assert_eq!(ways(&s), [None, Some(Form::Bestowed)]);
    s.answer(Answer::Choose(1)).target(&["Runeclaw Bear"]).pay().resolve();
    assert_eq!(pt(&s, "Runeclaw Bear"), (6, 4));
}
// Also while searching. [CR 608.2g, 113.6e, 702.37a]
#[test]
fn cast_face_down_while_searching() {
    for (lands, options) in [(5, 2), (3, 1)] {
        let s = scene(&format!("{lands} Forest"), "").define(NOW);
        let s = s.hand(A, "Look").library(A, "Swamp; Lurker");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, "Look").pass().pass().expects(A, Reason::CastNow).select(&["Lurker"]);
        if options == 2 {
            assert_eq!(ways(&s), [None, Some(Form::FaceDown)]);
            s.answer(Answer::Choose(1));
        }
        s.pay().expects(A, Reason::Search).select(&["Swamp"]);
        assert_eq!(s.names(A, Zone::Hand), ["Swamp"]);
        s.resolve();
        let it = *s.game.zone(Zone::Battlefield, A).last().unwrap();
        assert!(s.game.object(it).unwrap().is_face_down());
        assert_eq!(s.game.chars(it).power, Some(2));
    }
}
// One that is exiled face down is turned face up just before it is played, and so its morph ability
// can be used. [CR 406.3a, 702.37c]
#[test]
fn cast_face_down_from_exile() {
    let s = scene("3 Forest", "Exalted Angel").define(NOW).hand(A, "Hide");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Hide", "Exalted Angel").resolve();
    let card = s.game.zone(Zone::Exile, B)[0];
    s.choose(Choice::CastAs { card, form: Form::FaceDown }).pay().resolve();
    let it = *s.game.zone(Zone::Battlefield, A).last().unwrap();
    assert!(s.game.object(it).unwrap().is_face_down());
}
