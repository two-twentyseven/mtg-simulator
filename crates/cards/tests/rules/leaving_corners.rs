//! More about players who leave a game at an odd moment, and about ranges and teams.
//! CR 104.3, 800.4, 801.7, 802, 805.10, 810.8.

use Step::*;
use mtg_cards::scenario::*;
use mtg_engine::decision::Reason;

const CARDS: &str = r#"[
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Heal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [GainLife(who: You, amount: N(3))])]),
  (name: "Borrow", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Type(Creature)])], effects: [
      Lasting(what: Target(0), does: [Control(You)])])]),
  (name: "Puppet", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [ControlNextTurn(who: Target(0))])]),
  (name: "Until Turn", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Lasting(what: All([Type(Creature)]), does: [Boost(power: N(1))], until: NextTurn(You))])]),
  (name: "Until Step", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Lasting(what: All([Type(Creature)]), does: [Boost(power: N(1))], until: NextStepOf(End, You))])]),
  (name: "Until Untap", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Lasting(what: All([Type(Creature)]), does: [Boost(power: N(1))], until: AfterUntap(You))])]),
  (name: "Until Turn Ends", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [
    Lasting(what: All([Type(Creature)]), does: [Boost(power: N(1))], until: EndOfNextTurn(You))])]),
  (name: "Fort", types: [Creature], power: 0, toughness: 9),
  (name: "Trampler", types: [Creature], power: 5, toughness: 5, abilities: [Keyword(Trample)]),
  (name: "Watching", types: [Enchantment], subtypes: ["Aura"], abilities: [
    Enchant([Type(Creature)]),
    Triggered(when: Blocks(what: [Among(Host(This))]),
      body: (effects: [GainLife(who: You, amount: N(1))])),
    Triggered(when: Damage(source: [], to: [Among(Host(This))]),
      body: (effects: [GainLife(who: You, amount: N(10))])),
    Triggered(when: BecomesBlocked(what: [Among(Host(This))], by: [Type(Creature)]),
      body: (effects: [GainLife(who: You, amount: N(100))]))]),
  (name: "No Winning", types: [Artifact], abilities: [Cant(what: WinGame(You))]),
  (name: "Victory", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [WinGame(You)])]),
  (name: "Rest", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Rules(until: Forever, rules: [
      Replace(would: Turn(who: Opponents), next: Time, does: [Do([])])])])]),
  (name: "No Loss", types: [Artifact], abilities: [Cant(what: LoseLife(You))]),
  (name: "Nothing To Pay", types: [Artifact], abilities: [
    Activated(cost: [Life(N(0))], body: (effects: [GainLife(who: Opponents, amount: N(1))]))]),
]"#;
const E: PlayerId = PlayerId(4);

fn scene_with(n: usize, change: impl FnOnce(&mut Config)) -> Scenario {
    let mut s = Scenario::of_with(n, change).define(CARDS);
    for i in 0..n {
        s = s.library(PlayerId(i as u8), "20 Island");
    }
    s
}
fn scene(n: usize) -> Scenario {
    scene_with(n, |_| {})
}
fn concede(s: &mut Play, p: PlayerId) {
    s.game.concede(p);
    s.game.run();
}
fn lives(s: &Play) -> Vec<i32> {
    (0..s.game.players().len()).map(|i| s.life(PlayerId(i as u8))).collect()
}

// ---- Before the first turn ----

// The first turn doesn't begin, and the next player has one. Once, this went on forever.
// [CR 800.4k]
#[test]
fn the_starting_player_leaves_before_the_game_begins() {
    let mut s = scene(3).new_game();
    s.expects(A, Reason::Mulligan);
    concede(&mut s, A);
    s.yes_no(B, Reason::Mulligan, false).yes_no(C, Reason::Mulligan, false);
    s.expects(B, Reason::Priority);
    let t = s.game.turn();
    assert_eq!((t.active, t.step, t.number), (B, Upkeep, 1));
    s.to(End);
    assert_eq!(s.names(B, Zone::Hand).len(), 8); // Nobody skips a draw.
}
// Somebody else is asked nothing twice, and nobody is passed over. [CR 103.2b, 103.5]
#[test]
fn leaving_as_the_game_is_set_up() {
    let rules = |c: &mut Config| c.auto_forced = false;
    let mut s = scene_with(4, rules);
    for p in [A, B, C, D] {
        s = s.library(p, "Arcane Savant").sideboard(p, "Divination");
    }
    let mut s = s.new_game();
    s.yes_no(A, Reason::RevealFromDeck, false).yes_no(B, Reason::RevealFromDeck, false);
    s.expects(C, Reason::RevealFromDeck);
    concede(&mut s, B);
    s.yes_no(C, Reason::RevealFromDeck, false).yes_no(D, Reason::RevealFromDeck, false);
    s.yes_no(A, Reason::Mulligan, false).expects(C, Reason::Mulligan);
    concede(&mut s, C);
    s.yes_no(D, Reason::Mulligan, false).expects(A, Reason::Priority);
}

// Nothing is set aside for whoever has left meanwhile. [CR 607.2n, 800.4a]
#[test]
fn leaving_as_cards_are_set_aside() {
    let mut s = scene_with(3, |c| c.auto_forced = false);
    for p in [A, B, C] {
        s = s.library(p, "Arcane Savant").sideboard(p, "Divination");
    }
    let mut s = s.new_game();
    s.yes_no(A, Reason::RevealFromDeck, true).expects(A, Reason::SetAside);
    concede(&mut s, A);
    s.yes_no(B, Reason::RevealFromDeck, true).expects(B, Reason::SetAside).select(&["Divination"]);
    s.yes_no(C, Reason::RevealFromDeck, false).yes_no(B, Reason::Mulligan, false);
    s.yes_no(C, Reason::Mulligan, false).expects(B, Reason::Priority);
    assert_eq!(s.names(B, Zone::Exile), ["Divination"]);
}

// ---- In the middle of something ----

// What another player does then may be undone, but not that. [CR 104.3a, 734.1, 800.4a]
#[test]
fn conceding_while_a_spell_is_cast() {
    let s = scene(3).hand(A, "Runeclaw Bear").battlefield(A, "Mountain; Forest");
    let mut s = s.battlefield(B, "Fort").start(A, PrecombatMain);
    s.begin_cast(A, "Runeclaw Bear").activate("Mountain");
    s.game.concede(B);
    s.game.run();
    let mountain = s.permanent("Mountain");
    s.choose(Choice::Pay).choose(Choice::Undo(mountain));
    s.expects(A, Reason::Priority);
    assert_eq!(s.names(A, Zone::Hand), ["Runeclaw Bear"]);
    assert_eq!(s.game.player(B).lost, Some(LossReason::Conceded));
    assert!(s.names(B, Zone::Battlefield).is_empty());
    s.to_turn(C, Upkeep);
}
// The others who are attacked still block. [CR 800.4a, 800.4e, 802.4]
#[test]
fn another_defending_player_leaves() {
    for who in [B, C] {
        let s = scene(3).battlefield(A, "Hill Giant; Memnite").battlefield(B, "Fort");
        let mut s = s.battlefield(C, "Runeclaw Bear").start(A, BeginCombat);
        s.attack_at(&[("Hill Giant", "B"), ("Memnite", "C")]).to(DeclareBlockers);
        s.expects(B, Reason::Blockers);
        concede(&mut s, who);
        let (left, blocks) =
            if who == B { (C, ("Runeclaw Bear", "Memnite")) } else { (B, ("Fort", "Hill Giant")) };
        s.expects(left, Reason::Blockers).block(&[blocks]);
        s.to(PostcombatMain);
        assert_eq!(s.life(left), 20);
        assert_eq!(s.names(A, Zone::Battlefield).contains(&"Memnite".into()), who == C);
    }
}
// Whom they attack leaves while the attack is still being declared: as bands are formed, or as costs
// are paid. [CR 508.1, 800.4a, 800.4e]
#[test]
fn an_attacked_player_leaves_during_the_declaration() {
    let s = scene(3).battlefield(A, "Benalish Hero; Memnite").start(A, BeginCombat);
    let mut s = s;
    s.attack_at(&[("Benalish Hero", "B"), ("Memnite", "B")]).expects(A, Reason::Band);
    concede(&mut s, B);
    s.expects(A, Reason::Attackers).attack_at(&[("Memnite", "C")]).to(PostcombatMain);
    assert_eq!(s.life(C), 19);

    let toll = r#"[(name: "Toll", types: [Enchantment], abilities: [
        AttackCost(whom: Players, cost: [Mana("{1}")])])]"#;
    let s = scene(3).define(toll).battlefield(A, "2 Memnite; 2 Wastes; Toll");
    let mut s = s.start(A, BeginCombat);
    s.to(DeclareAttackers);
    let [x, y] = [0, 1].map(|i| s.game.battlefield()[i]);
    s.answer(Answer::Attack(vec![(x, B.into()), (y, C.into())])).expects(A, Reason::ManaAbilities);
    concede(&mut s, B);
    s.pay().to(PostcombatMain);
    assert_eq!(s.life(C), 19);
}
// Blocked by a creature that has left, a creature with trample assigns nothing to a player who has.
// [CR 702.19e, 800.4e]
#[test]
fn trampling_over_nobody() {
    let s = scene(3).battlefield(A, "Trampler").battlefield(C, "Memnite").start(A, BeginCombat);
    let mut s = s;
    s.attack_at(&[("Trampler", "C")]).block(&[("Memnite", "Trampler")]);
    concede(&mut s, C);
    s.to(PostcombatMain);
    assert_eq!(lives(&s)[..2], [20, 20]);
    assert_eq!(s.names(A, Zone::Battlefield), ["Trampler"]);
}
// The rest of a team attacks and blocks. [CR 805.10b, 805.10d]
#[test]
fn a_primary_player_leaves_during_a_declaration() {
    let heroes = || {
        let s = scene_with(3, |c| {
            let rules = Config::archenemy(2);
            (c.teams, c.archenemies) = (rules.teams, rules.archenemies);
            c.shared_turns = true;
        });
        s.battlefield(A, "Runeclaw Bear").battlefield(B, "Memnite")
    };
    let mut s = heroes().battlefield(C, "Hill Giant").start(B, BeginCombat);
    s.to(DeclareAttackers).expects(B, Reason::Attackers);
    concede(&mut s, B);
    s.expects(C, Reason::Attackers).attack_at(&[("Hill Giant", "A")]).block(&[]);
    s.to(PostcombatMain);
    assert_eq!(s.life(A), 37);
    let mut s = heroes().battlefield(C, "Hill Giant").start(A, BeginCombat);
    s.attack_at(&[("Runeclaw Bear", "C")]).to(DeclareBlockers).expects(B, Reason::Blockers);
    concede(&mut s, B);
    s.expects(C, Reason::Blockers).block(&[("Hill Giant", "Runeclaw Bear")]);
    s.to(PostcombatMain);
    assert_eq!((s.life(C), s.names(A, Zone::Graveyard)), (20, vec!["Runeclaw Bear".into()]));
}
// The turn goes on without them: what is on the stack resolves, and combat goes on. [CR 800.4j]
#[test]
fn the_active_player_leaves() {
    let mut s = scene(4).hand(B, "Heal").start(A, PrecombatMain);
    s.pass().cast(B, "Heal");
    concede(&mut s, A);
    assert_eq!(s.stack(), ["Heal"]);
    for p in [B, C, D] {
        s.expects(p, Reason::Priority).pass();
    }
    assert_eq!((s.life(B), s.game.turn().active, s.game.turn().step), (23, A, PrecombatMain));
    s.expects(B, Reason::Priority).to_turn(B, Upkeep);
    let mut s = scene(4).battlefield(A, "Hill Giant").start(A, BeginCombat);
    s.attack_at(&[("Hill Giant", "B")]);
    concede(&mut s, A);
    assert_eq!(s.game.turn().step, DeclareAttackers);
    s.to(PostcombatMain);
    assert_eq!((s.game.turn().active, lives(&s)[1..].to_vec()), (A, vec![20; 3]));
}

// ---- What ends, and what doesn't happen ----

// A has a creature of B's for good. While C has it, A leaves, and then nobody is left to have it.
// [CR 800.4c]
#[test]
fn control_ends_when_nobody_else_has_it() {
    let s = scene(3).library(B, "Serra Angel").battlefield(A, "5 Island").hand(C, "Borrow");
    let mut s = s.hand(A, "Bribery; Doom").start(A, PrecombatMain);
    s.cast_at(A, "Bribery", "B").pass().pass().pass().select(&["Serra Angel"]);
    s.priority(C).cast_at(C, "Borrow", "Serra Angel").resolve();
    s.priority(A).cast_at(A, "Doom", "A").resolve();
    assert_eq!(s.names(C, Zone::Battlefield), ["Serra Angel"]);
    s.to_turn(B, Upkeep);
    assert!(s.game.battlefield().is_empty());
    assert_eq!(s.names(B, Zone::Exile), ["Serra Angel"]);
}
// [CR 800.4b]
#[test]
fn a_turn_that_somebody_who_left_would_control() {
    for leaves in [false, true] {
        let mut s = scene(3).hand(A, "Puppet").hand(B, "Memnite").start(A, PrecombatMain);
        s.cast_at(A, "Puppet", "B").resolve();
        if leaves {
            concede(&mut s, A);
        }
        s.to_turn(B, PrecombatMain);
        assert_eq!(s.decision().decider, if leaves { B } else { A });
    }
}
// Effects last until their next turn would have begun, even if they should last until something in
// that turn. [CR 800.4m]
#[test]
fn until_a_turn_that_never_begins() {
    for card in ["Until Turn", "Until Step", "Until Untap", "Until Turn Ends"] {
        // Not until the end step of this turn.
        let step = if card == "Until Step" { End } else { PrecombatMain };
        let mut s = scene(3).hand(A, card).battlefield(B, "Memnite").start(A, step);
        s.cast_and_resolve(A, card);
        let power = |s: &Play| s.game.chars(s.permanent("Memnite")).power;
        concede(&mut s, A);
        s.to_turn(C, End);
        assert_eq!(power(&s), Some(2), "{card}");
        s.to_turn(B, Upkeep);
        assert_eq!(power(&s), Some(1), "{card}");
    }
}

// ---- Ranges and attacks ----

// B's Aura is on a creature of C's, and D is out of B's range. What a trigger event doesn't mention
// doesn't matter, and what it mentions does. [CR 801.7]
#[test]
fn events_that_are_partly_in_range() {
    let near = |c: &mut Config| c.ranges = vec![1];
    let s = scene_with(5, near).battlefield(C, "Fort").battlefield(D, "Memnite");
    let s = s.battlefield(B, "Watching (on Fort)");
    let mut s = s.start(D, BeginCombat);
    s.attack_at(&[("Memnite", "C")]).block(&[("Fort", "Memnite")]);
    s.to(PostcombatMain);
    assert_eq!((s.life(B), s.life(E)), (31, 20));
    let s = scene_with(5, near).battlefield(C, "Memnite").battlefield(D, "Fort");
    let mut s = s.battlefield(B, "Watching (on Memnite)").start(C, BeginCombat);
    s.attack_at(&[("Memnite", "D")]).block(&[("Fort", "Memnite")]);
    s.to(PostcombatMain);
    assert_eq!(s.life(B), 20);
}
// A limit counts creatures that attack different players together. [CR 802.3a]
#[test]
fn a_limit_for_the_whole_attack() {
    let s = scene(3).battlefield(A, "2 Memnite; Silent Arbiter").start(A, BeginCombat);
    let mut s = s;
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let [x, y] = [0, 1].map(|i| s.game.battlefield()[i]);
    s.refuses(Answer::Attack(vec![(x, B.into()), (y, C.into())]));
    s.attack_at(&[("Memnite", "B")]);
}

// ---- Teams ----

fn giants() -> Scenario {
    scene_with(4, |c| {
        let rules = Config::two_headed_giant(2);
        (c.teams, c.shared_turns, c.shared_life) = (rules.teams, true, true);
    })
}
// [CR 810.8a]
#[test]
fn a_team_that_cant_win() {
    for (who, wins) in [(A, false), (B, false), (C, true)] {
        let s = giants().battlefield(who, "No Winning").hand(B, "Victory");
        let mut s = s.start(A, PrecombatMain);
        s.cast(B, "Victory");
        while !s.stack().is_empty() && s.result().is_none() {
            s.pass();
        }
        assert_eq!(s.result().is_some(), wins);
    }
}
// If one effect has both of them skip a turn, the team skips one. [CR 805.8]
#[test]
fn a_team_skips_one_turn() {
    let mut s = giants().hand(A, "Rest").start(A, PrecombatMain);
    s.cast(A, "Rest");
    while !s.stack().is_empty() {
        s.pass();
    }
    let mut turns = vec![];
    for _ in 0..3 {
        let n = s.game.turn().number;
        while s.game.turn().number == n {
            s.pass_or_decline();
        }
        turns.push(s.game.turn().active);
    }
    assert_eq!(turns, [A, C, A]);
}
// A team that can't lose life can still pay 0 life. [CR 119.4b, 810.9h]
#[test]
fn paying_no_life() {
    let s = giants().battlefield(B, "No Loss").battlefield(A, "Nothing To Pay; Lurking Evil");
    let s = s.start(A, PrecombatMain);
    assert!(s.can_activate("Nothing To Pay") && !s.can_activate("Lurking Evil"));
}
