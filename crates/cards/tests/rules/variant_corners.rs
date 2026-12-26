//! More about commanders, schemes, planes, and the ante. CR 407, 701.33, 901, 903, 904.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::{
    commanders::{CommanderGame, color_identity},
    planes::PlanarDecks,
    types::Color,
};

const CARDS: &str = r#"[
  (name: "Lead", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 7, toughness: 7),
  (name: "Second", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 7,
   toughness: 7),
  (name: "Pinger", mana_cost: "{1}", supertypes: [Legendary], types: [Creature], power: 1,
   toughness: 1, abilities: [
    Activated(cost: [], body: (targets: [(what: [Player])],
      effects: [Damage(to: Target(0), amount: N(21))]))]),
  (name: "Double", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Create(token: CopyOf(of: Target(0)))])]),
  (name: "Seize", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)], until: Forever)])]),
  (name: "Take Over", mana_cost: "{0}", types: [Instant], abilities: [
    DeckRule(OnlyForAnte),
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Own(what: Target(0)),
      Lasting(what: Target(0), does: [Control(You), Gain([Keyword(Haste)])], until: Forever)])]),
  (name: "Slay", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Battlefield)])], effects: [Destroy(Target(0))])]),
  (name: "No", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [In(Stack), Spell])], effects: [Counter(Target(0))])]),
  (name: "Free", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [CastFree(what: All([In(Command), OwnedBy(You)]))])]),
  (name: "Abandon All", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Abandon, what: All([In(Command)]))])]),
  (name: "Riot", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: ChaosEnsues)])]),
  (name: "Walk", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Planeswalk, who: Players)])]),
  (name: "Counting", types: [Phenomenon], abilities: [
    Triggered(when: Does(act: Planeswalk, who: You, what: [This]), body: (effects: [
      ForEach(what: Players, slot: "p", do: [
        MayPay(who: Slot("p"), cost: [Life(N(1))], or_else: [GainLife(who: Slot("p"), amount: N(1))])]),
      GainLife(who: You, amount: N(10))]))]),
  (name: "Void", types: [Plane], subtypes: ["Ir"]),
  (name: "Blank Space", types: [Plane], subtypes: ["Xerex"]),
]"#;

fn scene_with(n: usize, change: impl FnOnce(&mut Config)) -> Scenario {
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for i in 0..n {
        s = s.library(PlayerId(i as u8), "20 Wastes");
    }
    s
}
fn commanders(n: usize) -> Scenario {
    scene_with(n, |c| c.commander = Some(CommanderGame::Commander))
}
fn concede(s: &mut Play, p: PlayerId) {
    s.game.concede(p);
    s.game.run();
}
fn command(s: &Play) -> Vec<String> {
    s.game.command().iter().map(|o| s.name(*o)).collect()
}
/// How much each commander of this player has dealt to C.
fn dealt_to_c(s: &Play, p: PlayerId) -> Vec<u32> {
    s.game.observe(A).players[p.index()].commanders.iter().map(|c| c.dealt[2]).collect()
}

// ---- Commanders ----

// It is the same commander whoever controls it, and even if it has another owner. Damage of another
// one is counted apart. [CR 407.3, 903.3, 903.10a]
#[test]
fn a_commander_with_a_new_owner() {
    let s = scene_with(3, |c| (c.ante, c.commander) = (true, Some(CommanderGame::Commander)));
    let s = s.battlefield(A, "Lead (commander)").battlefield(B, "Second (commander)").life(C, 60);
    let mut s = s.hand(A, "Take Over").start(B, BeginCombat);
    s.attack_at(&[("Second", "C")]).to(PostcombatMain).priority(A);
    s.cast_at(A, "Take Over", "Second").resolve();
    assert_eq!(s.game.object(s.permanent("Second")).unwrap().owner, A);
    s.to_turn(A, BeginCombat);
    s.attack_at(&[("Second", "C"), ("Lead", "C")]).to(PostcombatMain);
    assert_eq!((s.life(C), dealt_to_c(&s, A), dealt_to_c(&s, B)), (39, vec![7], vec![14]));
    assert_eq!(s.game.player(C).lost, None);
    s.to_turn(B, Upkeep).to_turn(A, BeginCombat);
    s.attack_at(&[("Second", "C")]).to(PostcombatMain);
    assert_eq!(s.game.player(C).lost, Some(LossReason::CommanderDamage));
}
// Its own owner can lose to it as well. [CR 903.10a]
#[test]
fn a_commander_that_was_taken() {
    let s = commanders(2).battlefield(A, "Lead (commander)").hand(B, "Seize");
    let mut s = s.start(A, BeginCombat);
    s.attack(&["Lead"]).to_turn(B, PrecombatMain).cast_at(B, "Seize", "Lead").resolve();
    for _ in 0..3 {
        assert_eq!(s.result(), None);
        s.to_turn(A, Upkeep).to_turn(B, BeginCombat).attack(&["Lead"]);
        while s.result().is_none() && s.game.turn().step != PostcombatMain {
            s.pass_or_decline();
        }
    }
    assert_eq!((s.life(A), s.result()), (19, Some(&GameResult::Win(B))));
    assert_eq!(s.game.player(A).lost, Some(LossReason::CommanderDamage));
}
// Only combat damage counts, and not that of a copy. [CR 903.3, 903.10a]
#[test]
fn damage_that_doesnt_count() {
    let s = commanders(2).battlefield(A, "Pinger (commander)").start(A, PrecombatMain);
    let mut s = s;
    s.activate("Pinger").target(&["B"]).resolve();
    assert_eq!((s.life(B), s.result()), (19, None));
    let s = commanders(2).battlefield(A, "Lead (commander)").hand(A, "Double").life(B, 60);
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Double", "Lead").resolve();
    // The one that stays is the token.
    let token = *s.game.battlefield().last().unwrap();
    s.answer(Answer::Select(vec![token.into()])).expects(A, Reason::CommandZone).select(&[]);
    assert_eq!(s.game.battlefield(), [token]);
    while s.decision().reason != Reason::Priority {
        s.pass_or_decline();
    }
    for _ in 0..3 {
        s.to_turn(B, Upkeep).to_turn(A, BeginCombat).attack(&["Lead"]).to(PostcombatMain);
    }
    assert_eq!((s.life(B), s.result()), (39, None));
}
// Each of two partners has its own tax, whether or not it resolved, and an effect that lets a player
// cast one for free doesn't cover it. [CR 118.8d, 702.124d, 903.8]
#[test]
fn taxes_of_commanders() {
    let s = commanders(2).commander(A, "Lead").commander(A, "Second").battlefield(A, "9 Wastes");
    let mut s = s.hand(A, "2 Slay; Free").hand(B, "No").start(A, PrecombatMain);
    let tapped = |s: &Play| {
        s.game.battlefield().iter().filter(|o| s.game.object(**o).unwrap().tapped).count()
    };
    s.cast(A, "Lead").pass().cast_at(B, "No", "Lead").resolve();
    s.expects(A, Reason::CommandZone).select(&["Lead"]);
    assert_eq!((command(&s), tapped(&s)), (vec!["Second".into(), "Lead".into()], 1));
    s.cast(A, "Lead");
    assert_eq!(tapped(&s), 4);
    s.resolve().cast(A, "Second");
    assert_eq!(tapped(&s), 5);
    s.resolve().cast_at(A, "Slay", "Second").resolve();
    s.expects(A, Reason::CommandZone).select(&["Second"]);
    s.cast(A, "Free").pass().pass().select(&["Second"]);
    while s.stack() != ["Second"] {
        s.pay();
    }
    assert_eq!(tapped(&s), 7);
}
// Its owner decides, whoever controls it. [CR 903.9a]
#[test]
fn a_taken_commander_dies() {
    let s = commanders(2).battlefield(A, "Lead (commander)").hand(B, "Seize; Slay");
    let mut s = s.start(B, PrecombatMain);
    s.cast_at(B, "Seize", "Lead").resolve();
    s.cast_at(B, "Slay", "Lead").resolve();
    s.expects(A, Reason::CommandZone).select(&["Lead"]);
    assert_eq!(command(&s), ["Lead"]);
    assert_eq!(s.game.object(s.game.command()[0]).unwrap().owner, A);
}
// Both cards are put into the graveyard, and only the commander may go on. [CR 903.3b, 903.9a]
#[test]
fn a_melded_commander_dies() {
    let s = commanders(2).battlefield(A, "Graf Rats (commander); Midnight Scavengers");
    let mut s = s.hand(A, "Slay").start(A, PrecombatMain);
    s.to(BeginCombat).pass().pass().expects(A, Reason::ChooseObjects);
    s.select(&["Midnight Scavengers"]);
    while !s.stack().is_empty() {
        s.pass_or_decline();
    }
    s.cast_at(A, "Slay", "Chittering Host").resolve();
    s.expects(A, Reason::CommandZone);
    assert_eq!(s.candidates(), ["Graf Rats"]);
    s.select(&["Graf Rats"]);
    assert_eq!(command(&s), ["Graf Rats"]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Midnight Scavengers", "Slay"]);
}
// Of the other part of a card, of Phyrexian mana, and of what defines a card's color.
// [CR 903.4, 903.4c, 903.4e]
#[test]
fn more_color_identities() {
    let text = r#"[(name: "Traveler", mana_cost: "{G}", types: [Creature], power: 1, toughness: 1,
        other: Adventure(name: "Trip", mana_cost: "{U}", types: [Instant], subtypes: ["Adventure"]))]"#;
    let mut traveler = mtg_cards::CardDb::default();
    traveler.add_ron(text).unwrap();
    let colors = |c: &mtg_engine::card::CardDef| color_identity(c).iter().collect::<Vec<_>>();
    assert_eq!(colors(&traveler.find("Traveler").unwrap()), [Color::Blue, Color::Green]);
    let of = |name: &str| colors(&mtg_cards::CardDb::fixtures().find(name).unwrap());
    assert_eq!(of("Gut Shot"), [Color::Red]);
    assert_eq!(of("Transguild Courier").len(), 5);
    // It has no color, but a red mana symbol.
    assert_eq!(of("Ghostfire"), [Color::Red]);
}

// ---- Schemes ----

fn archenemy(rules: Config) -> Scenario {
    let n = 3;
    scene_with(n, |c| {
        let Config { teams, archenemies, shared_turns, shared_life, commander, .. } = rules;
        *c = Config { teams, archenemies, shared_turns, shared_life, commander, ..c.clone() };
    })
}
// Only the ongoing one of them. [CR 701.33a]
#[test]
fn abandoning_several_schemes() {
    let s = archenemy(Config::archenemy(2)).hand(A, "Abandon All");
    let s = s.schemes(A, "The Very Soil Shall Shake; Roots of All Evil; Look Skyward and Despair");
    let mut s = s.start(A, Draw);
    s.to(PrecombatMain);
    assert_eq!(command(&s), ["The Very Soil Shall Shake"]);
    s.to_turn(A, PrecombatMain);
    assert_eq!(s.stack(), ["Roots of All Evil ability"]);
    s.cast_and_resolve(A, "Abandon All");
    assert_eq!(command(&s), ["Roots of All Evil"]);
    assert_eq!(
        s.names(A, Zone::Schemes),
        ["The Very Soil Shall Shake", "Look Skyward and Despair"]
    );
}
// A trigger of any scheme keeps all of them, also that of another archenemy. [CR 314.6, 904.10]
#[test]
fn schemes_of_two_archenemies() {
    let s = archenemy(Config::supervillain_rumble(3)).command(A, "Look Skyward and Despair");
    let s = s.schemes(B, "Roots of All Evil; Look Skyward and Despair");
    let mut s = s.start(B, Draw);
    // Without any trigger, that of A is over at once.
    assert!(command(&s).is_empty());
    s.to(PrecombatMain);
    assert_eq!((command(&s), s.stack().len()), (vec!["Roots of All Evil".into()], 1));
    s.resolve();
    assert!(command(&s).is_empty());
}
// The rules for commanders apply: the tax, and too much damage from one of them, which a team
// loses to together. [CR 810.8a, 903.8, 903.10a, 904.13a]
#[test]
fn commanders_of_an_archenemy() {
    let rules = Config::archenemy_commander(2);
    let s = archenemy(rules).battlefield(A, "Lead (commander); 9 Wastes").hand(A, "Slay");
    let mut s = s.start(A, PrecombatMain);
    for n in 1..=3 {
        s.to_turn(B, Upkeep).to_turn(A, BeginCombat).attack_at(&[("Lead", "C")]);
        while s.result().is_none() && s.game.turn().step != PostcombatMain {
            s.pass_or_decline();
        }
        assert_eq!((s.life(B), s.result().is_some()), (60 - 7 * n, n == 3));
    }
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A])));
}

// ---- Planes ----

// Whoever else leaves, the planar controller owns the communal deck. [CR 901.15b]
#[test]
fn a_communal_deck_when_somebody_else_leaves() {
    let s = scene_with(3, |c| c.planechase = Some(PlanarDecks::One));
    let s = s.planes(A, "Void; Blank Space").planes(B, "Void").command(A, "Blank Space");
    let mut s = s.start(A, PrecombatMain);
    concede(&mut s, B);
    let all = s.game.zone(Zone::Planes, A).iter().chain(s.game.command());
    let owners: Vec<_> = all.map(|o| s.game.object(*o).unwrap().owner).collect();
    assert_eq!(owners, [A; 4]);
}
// An ability of a phenomenon goes on, controlled by the next planar controller, even if it was about
// to resolve. [CR 800.4f, 901.10b]
#[test]
fn leaving_while_an_ability_of_a_phenomenon_resolves() {
    let s = scene_with(3, |c| c.planechase = Some(PlanarDecks::Each)).command(A, "Void");
    let s = s.planes(A, "Counting; Void").planes(B, "Blank Space").planes(C, "Void");
    let mut s = s.hand(A, "Walk").start(A, PrecombatMain);
    s.cast_and_resolve(A, "Walk");
    s.pass().pass().pass().expects(A, Reason::MayPay);
    concede(&mut s, A);
    s.yes_no(B, Reason::MayPay, true).yes_no(C, Reason::MayPay, false);
    assert_eq!((s.life(B), s.life(C), s.stack().len()), (29, 21, 0));
}

// ---- The ante ----

// A token isn't there for long. [CR 111.7, 407.4, 704.5d]
#[test]
fn anteing_a_token() {
    let s = scene_with(2, |c| c.ante = true).battlefield(A, "Jeweled Bird").ante(A, "Memnite");
    let mut s = s.hand(A, "Double").start(A, PrecombatMain);
    s.cast_at(A, "Double", "Jeweled Bird").resolve();
    let token = *s.game.battlefield().last().unwrap();
    s.choose(Choice::Activate { obj: token, ability: 1 }).resolve();
    assert!(s.game.zone(Zone::Ante, A).is_empty());
    assert_eq!(s.names(A, Zone::Hand).len(), 1);
}
