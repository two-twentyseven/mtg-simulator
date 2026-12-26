//! Cards set aside to be cast later, special actions, and companions. CR 702.62, 702.139,
//! 702.143, 702.170, 702.185, 701.56, 116.2.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    card::Keyword,
    types::{CardType, Designation},
};

const CARDS: &str = r#"[
  (name: "Counterspell Now", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack)])], effects: [Counter(Target(0))])]),
  (name: "Kill", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [Destroy(Target(0))])]),
  (name: "Steal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Ashes", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Copy(what: Target(0), new_targets: true)])]),
  (name: "No Creatures", types: [Enchantment], abilities: [
    Cant(what: Use(Spells(what: [Type(Creature)])))]),
  (name: "Quick Thoughts", types: [Enchantment], abilities: [
    AsThoughFlash(of: Spells(cast_by: You))]),
  (name: "Plot That", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Graveyard)])], effects: [
      Move(what: Target(0), to: Exile, slot: "it"), Act(act: BecomePlotted, what: Slot("it"))])]),
  (name: "Vault", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Move(what: Top(count: N(3)), to: Exile, face_down: (), slot: "it"),
      Rules(rules: [MayPlay(what: Those(Slot("it"), [Type(Creature)]))])])]),
  (name: "Glass Vault", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [
      Move(what: Top(count: N(3)), to: Exile, face_down: (), slot: "it"),
      Reveal(what: Slot("it"), to: You),
      Rules(rules: [MayPlay(what: Those(Slot("it"), [Type(Creature)]))])])]),
  (name: "Planner", types: [Enchantment], abilities: [
    Triggered(when: AnyOf([Does(act: Plot, who: You), Does(act: Foretell, who: You)]),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Sand Clock", types: [Artifact], abilities: [
    Replace(would: Enter(what: [This]), does: [Counters(kind: "time", count: N(2))])]),
]"#;

fn scene() -> Scenario {
    Scenario::new().define(CARDS).library(A, "9 Forest").library(B, "9 Forest")
}
fn time(s: &Play, name: &str) -> u32 {
    let all = s.game.zone(Zone::Exile, A).iter().chain(s.game.zone(Zone::Battlefield, A));
    let it = all.map(|o| s.game.object(*o).unwrap()).find(|o| s.name(o.id) == name);
    it.unwrap().counters.values().sum()
}
fn has(s: &Play, name: &str, k: Keyword) -> bool {
    s.game.chars(s.permanent(name)).has(k)
}

// ---- Suspend ----

// The special action, a time counter less in each upkeep of its owner, and playing it without
// paying its mana cost when the last is gone. [CR 702.62a, 702.62b, 702.62d, 116.2f]
#[test]
fn suspend() {
    let s = scene().hand(A, "Riftwing Cloudskate").battlefield(A, "2 Island");
    let mut s = s.battlefield(B, "Memnite; Hill Giant").start(A, PrecombatMain);
    s.special("Riftwing Cloudskate").pay();
    // It doesn't use the stack, and the player has priority again.
    assert!(s.stack().is_empty());
    s.expects(A, Reason::Priority);
    assert_eq!((time(&s, "Riftwing Cloudskate"), s.names(A, Zone::Exile).len()), (3, 1));
    s.to_turn(B, PrecombatMain);
    assert_eq!(time(&s, "Riftwing Cloudskate"), 3);
    for left in [2, 1] {
        s.to_turn(A, Upkeep).resolve();
        assert_eq!(time(&s, "Riftwing Cloudskate"), left);
        s.to_turn(B, PrecombatMain);
    }
    s.to_turn(A, Upkeep).resolve();
    assert_eq!((time(&s, "Riftwing Cloudskate"), s.stack().len()), (0, 1));
    s.pass().pass().expects(A, Reason::CastNow).select(&["Riftwing Cloudskate"]);
    assert_eq!(s.stack(), ["Riftwing Cloudskate"]);
    s.pass().pass().target(&["Memnite"]).resolve();
    assert!(s.names(B, Zone::Hand).contains(&"Memnite".into()));
    assert!(has(&s, "Riftwing Cloudskate", Keyword::Haste));
    s.attack(&["Riftwing Cloudskate"]);
}
// "It gains haste until you lose control of the spell or the permanent it becomes".
// [CR 702.62a]
#[test]
fn haste_until_another_player_controls_it() {
    let s = scene().hand(A, "Riftwing Cloudskate").battlefield(A, "2 Island");
    let s = s.battlefield(B, "Memnite").hand(A, "Steal").hand(B, "Steal");
    let mut s = s.start(A, PrecombatMain);
    s.special("Riftwing Cloudskate").pay();
    for _ in 0..3 {
        s.to_turn(B, PrecombatMain).to_turn(A, Upkeep).resolve();
    }
    s.pass().pass().select(&["Riftwing Cloudskate"]).pass().pass().target(&["Memnite"]).resolve();
    s.cast_at(B, "Steal", "Riftwing Cloudskate").resolve();
    assert!(!has(&s, "Riftwing Cloudskate", Keyword::Haste));
    s.cast_at(A, "Steal", "Riftwing Cloudskate").resolve();
    assert!(!has(&s, "Riftwing Cloudskate", Keyword::Haste), "it doesn't come back");
}
// If they don't cast it, it stays exiled and is no longer suspended. The same if there is no legal
// target. [CR 702.62a, 702.62b]
#[test]
fn not_cast_when_the_last_counter_is_removed() {
    let s = scene().hand(A, "Rift Bolt").battlefield(A, "Mountain").start(A, PrecombatMain);
    let mut s = s;
    s.special("Rift Bolt").pay();
    s.to_turn(B, PrecombatMain).to_turn(A, Upkeep).resolve();
    s.pass().pass().select(&[]);
    assert_eq!(s.names(A, Zone::Exile), ["Rift Bolt"]);
    s.to_turn(B, PrecombatMain).to_turn(A, Upkeep);
    assert!(s.stack().is_empty());
}
#[test] // [CR 702.62a, 702.62d]
fn rift_bolt() {
    let mut s = scene().hand(A, "Rift Bolt").battlefield(A, "Mountain").start(A, PrecombatMain);
    s.special("Rift Bolt").pay();
    s.to_turn(B, PrecombatMain).to_turn(A, Upkeep).resolve();
    s.pass().pass().select(&["Rift Bolt"]).target(&["B"]).resolve();
    assert_eq!((s.life(B), s.names(A, Zone::Graveyard)), (17, vec!["Rift Bolt".to_string()]));
}
// Only when it could be cast: a sorcery in a main phase, a creature not if creature spells can't
// be cast. That it has no mana cost, or that there is no target, doesn't matter.
// [CR 116.2f, 702.62a, 702.62c]
#[test]
fn when_a_card_can_be_suspended() {
    let hand = "Ancestral Vision; Riftwing Cloudskate; Rift Bolt";
    let on = |s: Scenario| s.hand(A, hand).battlefield(A, "2 Island; 2 Mountain");
    let all = |s: &Play| {
        ["Ancestral Vision", "Riftwing Cloudskate", "Rift Bolt"].map(|n| s.allows_special(n))
    };
    let mut s = on(scene()).start(A, Upkeep);
    assert_eq!(all(&s), [false; 3]);
    s.to(PrecombatMain);
    assert_eq!(all(&s), [true; 3]);
    s.special("Ancestral Vision").pay();
    assert_eq!(time(&s, "Ancestral Vision"), 4);
    let s = on(scene().battlefield(B, "No Creatures")).start(A, PrecombatMain);
    assert_eq!(all(&s), [true, false, true]);
    // As though it had flash.
    let s = on(scene().battlefield(A, "Quick Thoughts")).start(A, Upkeep);
    assert_eq!(all(&s), [true; 3]);
}
// "If it doesn't have suspend, it gains suspend". [CR 702.62a, 702.62b]
#[test]
fn jhoira() {
    let s = scene().hand(A, "Hill Giant").battlefield(A, "Jhoira of the Ghitu; 2 Island");
    let mut s = s.start(A, PrecombatMain);
    s.activate("Jhoira of the Ghitu").pay();
    s.resolve();
    assert_eq!(time(&s, "Hill Giant"), 4);
    for _ in 0..4 {
        s.to_turn(B, PrecombatMain).to_turn(A, Upkeep).resolve();
    }
    s.pass().pass().select(&["Hill Giant"]).resolve();
    assert!(has(&s, "Hill Giant", Keyword::Haste));
}
// Its owner removes the counters, and casts it from exile, not from their hand.
// [CR 702.62a, 400.7]
#[test]
fn epochrasite() {
    let s = scene().hand(A, "Epochrasite; Kill").battlefield(A, "2 Island");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Epochrasite").resolve();
    let size = |s: &Play| s.game.chars(s.permanent("Epochrasite")).power.unwrap();
    assert_eq!(size(&s), 1);
    s.cast_at(A, "Kill", "Epochrasite").resolve().resolve();
    assert_eq!(time(&s, "Epochrasite"), 3);
    for _ in 0..3 {
        s.to_turn(B, PrecombatMain).to_turn(A, Upkeep).resolve();
    }
    s.pass().pass().select(&["Epochrasite"]).resolve();
    assert_eq!(size(&s), 4);
}

// ---- Time travel ----

// "Choose any number of permanents you control with one or more time counters on them and/or
// suspended cards you own ... and, for each of those objects, put a time counter on it or remove a
// time counter from it." [CR 701.56a]
#[test]
fn time_travel() {
    let s = scene().hand(A, "Ancestral Vision; Rift Bolt; Wibbly-wobbly, Timey-wimey");
    let s = s.battlefield(A, "2 Island; 2 Mountain").battlefield(B, "Sand Clock");
    let mut s = s.start(A, PrecombatMain);
    s.special("Ancestral Vision").pay().special("Rift Bolt").pay();
    s.cast(A, "Wibbly-wobbly, Timey-wimey").pass().pass();
    // Those to put one on, then those to remove one from.
    assert_eq!(s.candidates(), ["Ancestral Vision", "Rift Bolt"]);
    s.select(&["Rift Bolt"]);
    assert_eq!(s.candidates(), ["Ancestral Vision"]);
    s.select(&["Ancestral Vision"]);
    assert_eq!((time(&s, "Ancestral Vision"), time(&s, "Rift Bolt")), (3, 2));
}

// ---- Foretell ----

// "Any time a player has priority during their turn, that player may pay {2} and exile a card with
// foretell from their hand face down. ... They may cast that card after the current turn has ended
// by paying any foretell cost it has". [CR 702.143a, 702.143b, 116.2h, 406.3a]
#[test]
fn foretell() {
    let s = scene().hand(A, "Augury Raven; Island").battlefield(A, "2 Island");
    let mut s = s.start(A, Upkeep);
    s.special("Augury Raven").pay();
    assert!(s.stack().is_empty());
    let card = s.game.zone(Zone::Exile, A)[0];
    let seen = |s: &Play, p| {
        let all = s.game.observe(p);
        let it = all.exile.into_iter().find(|o| o.id == card).unwrap();
        (it.face.map(|c| c.name.to_string()), it.chars.abilities.len())
    };
    assert_eq!(seen(&s, A), (Some("Augury Raven".into()), 0));
    // Others see neither the card nor what it would cost.
    assert_eq!(seen(&s, B), (None, 0));
    assert!(s.game.chars(card).designations.contains(Designation::Foretold));
    s.to(PrecombatMain);
    assert!(!s.offers("Augury Raven"), "not this turn");
    s.to_turn(B, PrecombatMain).priority(A);
    assert!(!s.offers("Augury Raven"), "it is a creature");
    s.to_turn(A, PrecombatMain).cast(A, "Augury Raven");
    // Two Islands were enough.
    s.resolve();
    assert_eq!(s.names(A, Zone::Battlefield).len(), 3);
}
// Not in another player's turn. An instant can be cast in the next one, for the foretell cost only.
// [CR 702.143a, 116.2h]
#[test]
fn foretelling_an_instant() {
    let s = scene().hand(A, "2 Saw It Coming").hand(B, "Memnite").battlefield(A, "4 Island");
    let mut s = s.start(A, PrecombatMain);
    s.special("Saw It Coming").pay();
    s.to_turn(B, PrecombatMain).cast(B, "Memnite").priority(A);
    assert!(!s.allows_special("Saw It Coming"));
    s.begin_cast(A, "Saw It Coming");
    s.target(&["Memnite"]).pay().resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
}
// "If this spell was foretold": it was a foretold card before it was cast. [CR 702.143c]
#[test]
fn poison_the_cup() {
    let s = scene().hand(A, "2 Poison the Cup").battlefield(A, "4 Swamp");
    let mut s =
        s.battlefield(B, "Memnite; Hill Giant; Gray Ogre").hand(A, "Ashes").start(A, PrecombatMain);
    s.special("Poison the Cup").pay();
    s.to_turn(B, PrecombatMain).priority(A);
    let exiled = s.game.zone(Zone::Exile, A)[0];
    s.choose(Choice::Cast(exiled)).target(&["Memnite"]).pay();
    // A copy wasn't a card at all before.
    s.cast_at(A, "Ashes", "Poison the Cup").pass().pass().target(&["Hill Giant"]).resolve();
    s.expects(B, Reason::Priority);
    s.pass().pass().expects(A, Reason::ChooseObjects);
}
#[test] // [CR 702.143c]
fn poison_the_cup_from_a_hand() {
    let s = scene().hand(A, "Poison the Cup").battlefield(A, "3 Swamp").battlefield(B, "Memnite");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Poison the Cup", "Memnite").resolve();
    assert_eq!(s.names(B, Zone::Graveyard), ["Memnite"]);
}
// A card that has foretell because of an effect as it is foretold keeps that cost.
// [CR 702.143a, 702.143c]
#[test]
fn dream_devourer() {
    let s =
        scene().hand(A, "Hill Giant; Forest; Kill").battlefield(A, "Dream Devourer; 2 Mountain");
    let mut s = s.start(A, PrecombatMain);
    assert!(!s.allows_special("Forest"));
    s.special("Hill Giant").pay();
    assert_eq!(s.stack().len(), 1);
    s.resolve();
    assert_eq!(s.game.chars(s.permanent("Dream Devourer")).power, Some(2));
    s.cast_at(A, "Kill", "Dream Devourer").resolve();
    // {3}{R} less {2}.
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain).cast(A, "Hill Giant").resolve();
    assert_eq!(s.names(A, Zone::Battlefield).len(), 3);
}
// "It becomes foretold": it can be cast for any foretell cost it has, the one it is given and its
// own. [CR 702.143d]
#[test]
fn ethereal_valkyrie() {
    for (card, ways) in [("Hill Giant", 0), ("Augury Raven", 2)] {
        let s = scene().hand(A, card).battlefield(A, "Ethereal Valkyrie; 2 Mountain; 2 Island");
        let mut s = s.start(A, BeginCombat);
        s.attack(&["Ethereal Valkyrie"]).pass().pass().select(&[card]);
        assert!(!s.allows_special(card));
        s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
        s.begin_cast(A, card);
        let offered =
            s.options().iter().filter(|c| matches!(c, Choice::AlternativeCost(_))).count();
        assert_eq!(offered, ways, "{card}");
        if ways > 0 {
            s.choose(s.options()[0]);
        }
        s.pay().resolve();
        assert!(s.names(A, Zone::Battlefield).contains(&card.into()));
    }
}

// Whose foretold cards are which can be told apart, in the order in which they were foretold. At the
// end of the game, all of them are shown. [CR 702.143e, 702.143f]
#[test]
fn foretold_cards_are_shown_at_the_end() {
    let s = scene().hand(A, "Augury Raven; Saw It Coming").battlefield(A, "4 Island");
    let mut s = s.start(A, PrecombatMain);
    s.special("Saw It Coming").pay().special("Augury Raven").pay();
    let seen = |s: &Play, p| -> Vec<_> {
        let all = s.game.observe(p).exile;
        all.into_iter().map(|o| (o.id, o.face.map(|c| c.name.to_string()))).collect()
    };
    let named = seen(&s, A);
    let names: Vec<_> = named.iter().map(|(_, n)| n.as_deref().unwrap()).collect();
    assert_eq!(names, ["Saw It Coming", "Augury Raven"]);
    assert_eq!(seen(&s, B), [(named[0].0, None), (named[1].0, None)]);
    s.game.concede(B);
    assert_eq!(seen(&s, B), named);
}
// Which card it is shows as it is cast. [CR 406.3a, 702.143a]
#[test]
fn a_foretold_card_is_turned_face_up_to_be_cast() {
    let s = scene().hand(A, "Augury Raven").battlefield(A, "2 Island").start(A, PrecombatMain);
    let mut s = s;
    s.special("Augury Raven").pay().to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    s.begin_cast(A, "Augury Raven");
    let stack = s.game.observe(B).stack;
    assert_eq!(&*stack[0].chars.name, "Augury Raven");
}
// "A player may cast such a spell only if they are allowed to look at the face-down card in exile
// and if the resulting spell has the specified qualities." [CR 406.3b, 601.3f]
#[test]
fn creature_spells_from_among_face_down_cards() {
    for (vault, able) in [("Vault", false), ("Glass Vault", true)] {
        let s = Scenario::new().define(CARDS).library(A, "Memnite; Shock; Hill Giant; 5 Forest");
        let s = s.library(B, "9 Forest").hand(A, vault).battlefield(A, "4 Mountain");
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, vault).resolve();
        assert_eq!(s.names(A, Zone::Exile).len(), 3);
        let can = ["Memnite", "Shock", "Hill Giant"].map(|n| s.offers(n));
        assert_eq!(can, [able, false, able], "{vault}");
    }
}

// ---- Plot ----

// "Any time you have priority during your main phase while the stack is empty, you may exile this
// card from your hand and pay [cost]", and its owner may cast it without paying its mana cost at
// such a time in a later turn. [CR 702.170a, 702.170b, 702.170d, 116.2k]
#[test]
fn plot() {
    let s = scene().hand(A, "Longhorn Sharpshooter").battlefield(A, "3 Forest; Mountain");
    let mut s = s.start(A, Upkeep);
    assert!(!s.allows_special("Longhorn Sharpshooter"));
    s.to(PrecombatMain).special("Longhorn Sharpshooter").pay();
    // "When this card becomes plotted". [CR 702.170c]
    s.target(&["B"]).resolve();
    assert_eq!(s.life(B), 18);
    assert!(!s.offers("Longhorn Sharpshooter"));
    s.to_turn(B, PrecombatMain).to_turn(A, Upkeep);
    assert!(!s.offers("Longhorn Sharpshooter"));
    s.to(PrecombatMain).cast(A, "Longhorn Sharpshooter").resolve();
    assert_eq!(s.names(A, Zone::Battlefield).len(), 5);
    assert!(!s.tapped("Mountain"));
}
// A card that an effect plots doesn't have to have plot. Though it is an instant, it can be cast
// only in its owner's main phase. [CR 702.170c, 702.170d]
#[test]
fn an_effect_that_plots() {
    let s = scene().hand(A, "Aven Interrupter").battlefield(A, "3 Plains").hand(B, "Shock");
    let mut s = s.battlefield(B, "3 Mountain").start(B, Upkeep);
    s.cast_at(B, "Shock", "A").priority(A).cast(A, "Aven Interrupter").resolve();
    s.target(&["Shock"]).resolve();
    assert_eq!((s.life(A), s.names(B, Zone::Exile)), (20, vec!["Shock".to_string()]));
    s.to(PrecombatMain);
    assert!(!s.offers("Shock"));
    s.to_turn(A, PrecombatMain);
    assert!(!s.offers("Shock"), "its owner may");
    s.priority(B);
    assert!(!s.offers("Shock"));
    // "Spells your opponents cast from ... exile cost {2} more to cast."
    s.to_turn(B, PrecombatMain).begin_cast(B, "Shock").target(&["A"]).pay().resolve();
    assert_eq!(s.life(A), 18);
    let tapped = s.game.zone(Zone::Battlefield, B).iter();
    assert_eq!(tapped.filter(|o| s.game.object(**o).unwrap().tapped).count(), 2);
}
// Plotting and foretelling a card are the special actions. It isn't plotting or foretelling if an
// effect makes a card plotted or foretold. [CR 702.143c, 702.170e]
#[test]
fn whenever_you_plot_or_foretell_a_card() {
    let s = scene().hand(A, "Djinn of Fool's Fall; Augury Raven; Plot That; Forest");
    let s = s.graveyard(A, "Memnite").battlefield(A, "Planner; Ethereal Valkyrie; 6 Island");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Plot That", "Memnite").resolve();
    assert_eq!((s.names(A, Zone::Exile), s.life(A)), (vec!["Memnite".to_string()], 20));
    s.special("Djinn of Fool's Fall").pay().resolve();
    assert_eq!(s.life(A), 21);
    s.special("Augury Raven").pay().resolve();
    assert_eq!(s.life(A), 22);
    s.attack(&["Ethereal Valkyrie"]).pass().pass().select(&["Forest#1"]);
    assert!(s.stack().is_empty());
}
// "You may plot nonland cards from the top of your library." [CR 702.170f]
#[test]
fn plotting_from_a_library() {
    for (top, able) in [("Goblin Piker", true), ("Forest", false)] {
        let s = Scenario::new().define(CARDS).library(A, top).library(B, "9 Forest");
        let s = s.battlefield(A, "Fblthp, Lost on the Range; 2 Mountain");
        let mut s = s.start(A, PrecombatMain);
        assert_eq!(s.allows_special(top), able, "{top}");
        if able {
            s.special(top).pay();
            assert_eq!(s.names(A, Zone::Exile), [top]);
        }
    }
}

// ---- Warp ----

// "You may cast this card from your hand by paying [cost] rather than its mana cost" and "exile
// the permanent this spell becomes at the beginning of the next end step. Its owner may cast this
// card after the current turn has ended for as long as it remains exiled." [CR 702.185a, 702.185b]
#[test]
fn warp() {
    let s = scene().hand(A, "Knight Luminary").battlefield(A, "2 Plains").start(A, PrecombatMain);
    let mut s = s;
    s.cast(A, "Knight Luminary").resolve().resolve();
    s.to(End).resolve();
    assert_eq!(s.names(A, Zone::Exile), ["Knight Luminary"]);
    let card = s.game.zone(Zone::Exile, A)[0];
    assert!(s.game.chars(card).designations.contains(Designation::Warped));
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain);
    // Two Plains aren't enough: it can be warped only from a hand.
    assert!(!s.offers("Knight Luminary"));
}
#[test] // [CR 702.185a]
fn casting_a_warped_card_again() {
    let s = scene().hand(A, "Knight Luminary").battlefield(A, "4 Plains").start(A, PrecombatMain);
    let mut s = s;
    s.begin_cast(A, "Knight Luminary").expects(A, Reason::WhichCost);
    let warp = *s.options().iter().find(|c| matches!(c, Choice::AlternativeCost(_))).unwrap();
    s.choose(warp).pay().resolve().resolve().to(End).resolve();
    s.to_turn(B, PrecombatMain).to_turn(A, PrecombatMain).cast(A, "Knight Luminary");
    s.resolve().resolve().to(End);
    assert!(s.stack().is_empty(), "now it stays");
}
// "If a nonland permanent left the battlefield this turn or a spell was warped this turn", even if
// that was countered. [CR 702.185c]
#[test]
fn a_spell_was_warped() {
    let deals = |before: &dyn Fn(&mut Play)| {
        let s = scene().hand(A, "Plasma Bolt; Knight Luminary; Counterspell Now; Kill; Memnite");
        let mut s = s.battlefield(A, "2 Plains; Mountain; Memnite").start(A, PrecombatMain);
        before(&mut s);
        s.cast_at(A, "Plasma Bolt", "B").resolve();
        20 - s.life(B)
    };
    assert_eq!(deals(&|_| {}), 2);
    let entered = deals(&|s| {
        s.cast(A, "Memnite").resolve();
    });
    let died = deals(&|s| {
        s.cast_at(A, "Kill", "Memnite").resolve();
    });
    assert_eq!((entered, died), (2, 3));
    assert_eq!(
        deals(&|s| {
            s.cast(A, "Knight Luminary").cast_at(A, "Counterspell Now", "Knight Luminary");
            s.resolve();
        }),
        3
    );
    // Cast for its mana cost, it wasn't warped.
    let s = scene().hand(A, "Plasma Bolt; Knight Luminary; Counterspell Now");
    let mut s = s.battlefield(A, "4 Plains; Mountain").start(A, PrecombatMain);
    s.begin_cast(A, "Knight Luminary").expects(A, Reason::WhichCost).choose(Choice::NormalCost);
    s.pay().cast_at(A, "Counterspell Now", "Knight Luminary").resolve();
    s.cast_at(A, "Plasma Bolt", "B").resolve();
    assert_eq!(s.life(B), 18);
}

// ---- Companions ----

fn with_companion(deck: &str, side: &str) -> Play {
    let s = Scenario::with(|c| c.first = First::Player(A));
    s.library(A, deck).library(B, "20 Forest").sideboard(A, side).new_game()
}
// "Before the game begins, you may reveal one card you own from outside the game with a companion
// ability whose condition is fulfilled by your starting deck." [CR 103.2b, 702.139a, 702.139b]
#[test]
fn choosing_a_companion() {
    let side = "Kaheera, the Orphanguard; Obosh, the Preypiercer; Hill Giant";
    let offered = |deck: &str| {
        let s = with_companion(deck, side);
        if s.decision().reason == Reason::Companion { s.candidates() } else { vec![] }
    };
    let (kaheera, obosh) = ("Kaheera, the Orphanguard", "Obosh, the Preypiercer");
    assert_eq!(offered("20 Forest"), [kaheera, obosh]);
    // Mana value 4, and a Giant; the sideboard doesn't count.
    assert_eq!(offered("20 Forest; Hill Giant"), Vec::<String>::new());
    assert_eq!(offered("20 Forest; Shock"), [kaheera, obosh]);
    // Mana value 2, and a Goblin.
    assert_eq!(offered("20 Forest; Epochrasite"), Vec::<String>::new());
}
// "Once during the game, any time you have priority and the stack is empty, but only during a main
// phase of your turn, you may pay {3} and put that card into your hand."
// [CR 702.139a, 702.139c, 116.2g]
#[test]
fn using_a_companion() {
    let name = "Kaheera, the Orphanguard";
    for chosen in [true, false] {
        let mut s = with_companion("20 Forest", "Kaheera, the Orphanguard; Hill Giant");
        let all: &[&str] = if chosen { &[name] } else { &[] };
        s.expects(A, Reason::Companion).select(all);
        let sees = s.game.observe(B).players[0].sideboard.len();
        assert_eq!(sees, usize::from(chosen));
        while s.decision().reason == Reason::Mulligan {
            s.answer(Answer::YesNo(false));
        }
        for turn in 0..3 {
            for p in [A, B] {
                if (turn, p) == (0, A) {
                    s.to(PrecombatMain);
                } else {
                    s.to_turn(p, PrecombatMain);
                }
                assert!(!s.allows_special(name));
                let land = *s.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).unwrap();
                s.choose(land);
            }
        }
        s.to_turn(A, Upkeep);
        assert!(!s.allows_special(name));
        s.to(PrecombatMain);
        assert_eq!(s.allows_special(name), chosen);
        if chosen {
            s.special(name).pay();
            assert!(s.names(A, Zone::Hand).contains(&name.into()) && s.stack().is_empty());
            assert!(!s.allows_special(name));
        }
    }
}
#[test] // [CR 702.139a]
fn kaheera() {
    let s = scene().battlefield(A, "Kaheera, the Orphanguard; Memnite").start(A, PrecombatMain);
    let c = s.game.chars(s.permanent("Kaheera, the Orphanguard"));
    assert!(c.is(CardType::Creature) && c.power == Some(3));
}
