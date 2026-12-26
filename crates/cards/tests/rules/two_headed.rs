//! Teams that share their turns, and Two-Headed Giant. CR 805, 810.
//!
//! A and B are one team, C and D the other. A and C are the primary players.

use Step::*;
use mtg_cards::{CardDb, scenario::*};
use mtg_engine::{
    Deck, Game,
    decision::Reason,
    event::Event,
    state::{Attacks, Config, First, LossReason},
    types::{CounterKind, TimeOfDay},
};

const CARDS: &str = r#"[
  (name: "Hit", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [Damage(to: Target(0), amount: N(1))])]),
  (name: "Doom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [LoseGame(Target(0))])]),
  (name: "Victory", mana_cost: "{0}", types: [Instant], abilities: [Spell(effects: [WinGame(You)])]),
  (name: "Ten", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [SetLife(who: Target(0), to: N(10))])]),
  (name: "All Ten", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [SetLife(who: Players, to: N(10))])]),
  (name: "Swap", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player], min: N(2), max: N(2))], effects: [ExchangeLife(Target(0))])]),
  (name: "Tax Everybody", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [ForEach(what: Players, slot: "p", do: [
      MayPay(who: Slot("p"), cost: [Life(N(4))], then: [Draw(who: You)])])])]),
  (name: "Venom", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      PutCounters(kind: "poison", on: Target(0), count: N(3))])]),
  (name: "Antidote", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      RemoveCounters(kind: "poison", from: Target(0), count: N(2))])]),
  (name: "Charge", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [
      PutCounters(kind: "energy", on: Target(0), count: N(1))])]),
  (name: "Spread", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Act(act: Proliferate)])]),
  (name: "Poison Count", types: [Creature], abilities: [
    Defines([Base(power: Counters("poison", Opponents), toughness: N(9))])]),
  (name: "Mithridates", types: [Artifact], abilities: [
    Cant(what: PutCounters([Among(You)]))]),
  (name: "No Gain", types: [Artifact], abilities: [Cant(what: GainLife(You))]),
  (name: "No Loss", types: [Artifact], abilities: [Cant(what: LoseLife(You))]),
  (name: "Heal", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(targets: [(what: [Player])], effects: [GainLife(who: Target(0), amount: N(3))])]),
  (name: "Price", types: [Artifact], abilities: [
    Activated(cost: [Life(N(1))], body: (effects: [Draw(who: You)]))]),
  (name: "Bleeding", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Upkeep, whose: Players),
      body: (effects: [LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Bleeding Opponents", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Upkeep, whose: Opponents),
      body: (effects: [LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Mending", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Upkeep, whose: Players),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "Dawn", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Upkeep, whose: You), body: (targets: [(what: [Player])],
      effects: [LoseLife(who: Target(0), amount: N(1))]))]),
  (name: "Dusk", types: [Enchantment], abilities: [
    Triggered(when: Step(step: Upkeep, whose: You), body: (targets: [(what: [Player])],
      effects: [LoseLife(who: Target(0), amount: N(1))]))]),
  (name: "Wolf", types: [Creature], power: 1, toughness: 1, abilities: [Keyword(Daybound)]),
  (name: "Main", types: [Enchantment], abilities: [
    Triggered(when: MainPhase(whose: Players, nth: 1), body: (effects: [
      LoseLife(who: TriggeringPlayer, amount: N(1))]))]),
  (name: "Encore", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [ExtraTurn(who: Team)])]),
  (name: "Again", mana_cost: "{0}", types: [Sorcery], abilities: [Spell(effects: [ExtraTurn()])]),
  (name: "Strife", mana_cost: "{0}", types: [Sorcery], abilities: [
    Spell(effects: [Extra(what: [Combat, Main], who: You)])]),
  (name: "Sleep", types: [Enchantment], abilities: [
    Replace(would: Step(step: Draw, whose: You), does: [Do([])])]),
  (name: "Attention", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Choose(from: [ActivePlayer], slot: "it"), LoseLife(who: Slot("it"), amount: N(1)),
      Draw(who: Slot("it"))])]),
  (name: "Everybody Draws", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Draw(who: Players, count: N(2))])]),
  (name: "Everybody Discards", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Discard(who: Players, count: N(1))])]),
  (name: "Until Then", mana_cost: "{0}", types: [Instant], abilities: [
    Spell(effects: [Lasting(what: All([Type(Creature)]),
      does: [Boost(power: N(1), toughness: N(1))], until: NextTurn(You))])]),
  (name: "Toll", types: [Enchantment], abilities: [AttackCost(whom: You, cost: [Mana("{1}")])]),
  (name: "Bridge", types: [Enchantment], abilities: [
    BlockCost(what: [], whom: [], cost: [Mana("{1}")])]),
  (name: "Drill", types: [Enchantment], abilities: [
    Triggered(when: AttacksWith(who: You, what: [Type(Creature)], least: 2),
      body: (effects: [GainLife(who: You, amount: N(1))]))]),
  (name: "One By One", types: [Enchantment], abilities: [
    Cant(what: AttackMoreThan(n: 1, what: []))]),
  (name: "Hiker", types: [Creature], power: 1, toughness: 1, abilities: [
    Landwalk([Subtype("Mountain")])]),
  (name: "Trampler", types: [Creature], power: 3, toughness: 3, abilities: [Keyword(Trample)]),
  (name: "Fort", types: [Creature], power: 1, toughness: 1),
  (name: "Lazy", types: [Land], abilities: [MayStayTapped([This])]),
]"#;

fn scene() -> Scenario {
    scene_with(|_| {})
}
fn scene_with(change: impl FnOnce(&mut Config)) -> Scenario {
    let rules = Config::two_headed_giant(2);
    let mut s = Scenario::of_with(4, |c| {
        (c.teams, c.shared_turns, c.shared_life) =
            (rules.teams, rules.shared_turns, rules.shared_life);
        change(c);
    });
    s = s.define(CARDS);
    for p in [A, B, C, D] {
        s = s.library(p, "20 Island");
    }
    s
}
/// The life totals of the two teams.
fn lives(s: &Play) -> [i32; 2] {
    assert_eq!((s.life(A), s.life(C)), (s.life(B), s.life(D)), "teammates share it");
    [s.life(A), s.life(C)]
}
/// How much life this player has lost themselves.
fn lost(s: &Play, p: PlayerId) -> u32 {
    let each = s.batches().flatten().map(|e| match e {
        Event::LoseLife { player, amount, .. } if *player == p => *amount,
        _ => 0,
    });
    each.sum()
}
fn poison(s: &Play, p: PlayerId) -> u32 {
    s.game.player(p).counters.get(&CounterKind::new("poison")).copied().unwrap_or(0)
}
/// Pass until nothing is on the stack.
/// The team of `asked` says that this one of them goes first.
#[track_caller]
fn first(s: &mut Play, asked: PlayerId, p: PlayerId) {
    s.expects(asked, Reason::TeamOrder).choose(Choice::Player(p));
}
fn settle(s: &mut Play) {
    while s.result().is_none() && !s.stack().is_empty() {
        s.pass();
    }
}
fn in_any_order(s: &mut Play) {
    while s.decision().reason == Reason::TriggerOrder {
        let first = s.options().swap_remove(0);
        s.choose(first);
    }
}
fn a_wins() -> Option<GameResult> {
    Some(GameResult::TeamWin(vec![A, B]))
}
fn c_wins() -> Option<GameResult> {
    Some(GameResult::TeamWin(vec![C, D]))
}
fn forests(players: usize) -> Vec<Deck> {
    vec![CardDb::fixtures().deck(&[(60, "Forest")]).unwrap().into(); players]
}

// ---- Beginning ----

// [CR 103.4a, 119.1a, 810.1, 810.4, 810.11]
#[test]
fn starting_life_of_a_team() {
    for (heads, life) in [(2, 30), (3, 45), (4, 60)] {
        let game = Game::new(Config::two_headed_giant(heads), forests(2 * heads)).unwrap();
        assert!(game.players().iter().all(|p| p.life == life));
    }
}

// A random player picks the team that begins, and its primary player has the first turn.
// [CR 103.1a, 805.2, 805.3]
#[test]
fn the_starting_team() {
    for seed in 0..8 {
        let config = Config { seed, first: First::RandomChooser, ..Config::two_headed_giant(2) };
        let mut game = Game::new(config, forests(4)).unwrap();
        let d = game.run().unwrap().clone();
        assert_eq!(d.reason, Reason::StartingPlayer);
        assert!([A, C].contains(&d.player));
        let mtg_engine::decision::Kind::Choose { options, .. } = d.kind else { panic!() };
        assert_eq!(options.len(), 2);
        assert!(options.iter().all(|c| [Choice::Player(A), Choice::Player(C)].contains(c)));
    }
}

// The team whose turn it is declares first. Somebody can take another mulligan after a teammate has
// kept their hand. [CR 103.5d, 805.3a]
#[test]
fn mulligans_of_teams() {
    let mut s = scene_with(|c| c.first = First::Player(D)).new_game();
    // In whatever order each team likes.
    first(&mut s, C, D);
    s.yes_no(D, Reason::Mulligan, false).yes_no(C, Reason::Mulligan, true);
    first(&mut s, A, A);
    s.yes_no(A, Reason::Mulligan, false).yes_no(B, Reason::Mulligan, true);
    // There is only one of each team left.
    s.yes_no(C, Reason::Mulligan, true).yes_no(B, Reason::Mulligan, false);
    // Only the first one was free.
    s.expects(C, Reason::MulliganBottom).select(&["Island"]).expects(C, Reason::Mulligan);
}

// [CR 103.6c, 805.3b]
#[test]
fn beginning_with_cards_on_the_battlefield() {
    let mut s = Scenario::of_with(4, |c| {
        *c = Config {
            seed: 1,
            auto_forced: false,
            first: First::Player(C),
            ..Config::two_headed_giant(2)
        };
    });
    for p in [A, B, C, D] {
        s = s.library(p, "20 Leyline of Sanctity");
    }
    let mut s = s.new_game();
    for p in [C, D, A, B] {
        if [C, A].contains(&p) {
            first(&mut s, p, p);
        }
        s.yes_no(p, Reason::Mulligan, false);
    }
    // Each team in the order it likes.
    s.expects(C, Reason::TeamOrder).choose(Choice::Player(D));
    for p in [D, C] {
        s.expects(p, Reason::OpeningHand).choose(Choice::Done);
    }
    s.expects(A, Reason::TeamOrder).choose(Choice::Player(A));
    for p in [A, B] {
        s.expects(p, Reason::OpeningHand).choose(Choice::Done);
    }
}

// The first team skips its draw step, and then every player of a team draws. Both can play a land.
// [CR 103.8b, 800.7, 805.4, 805.4a, 805.4b, 805.4c, 810.2, 810.6]
#[test]
fn turns_of_teams() {
    let mut s = scene().new_game();
    for p in [A, B, C, D] {
        if [A, C].contains(&p) {
            first(&mut s, p, p);
        }
        s.yes_no(p, Reason::Mulligan, false);
    }
    let hands = |s: &Play| [A, B, C, D].map(|p| s.names(p, Zone::Hand).len());
    s.to(PrecombatMain);
    assert_eq!(hands(&s), [7, 7, 7, 7]);
    s.play_land(A, "Island").pass().play_land(B, "Island");
    assert!(!s.offers("Island"), "one for each");
    s.to_turn(C, PrecombatMain);
    assert_eq!(hands(&s), [6, 6, 8, 8]);
    assert_eq!(s.game.turn().number, 2);
    s.play_land(C, "Island").pass().play_land(D, "Island");
    s.to_turn(A, PrecombatMain);
    assert_eq!((hands(&s), s.game.turn().number), ([7, 7, 7, 7], 3));
    assert!([A, B].iter().all(|p| s.game.is_active(*p)) && !s.game.is_active(C));
}

// ---- Priority ----

// A team passes when both of its players do, and gets priority again when one has done something.
// [CR 117.6, 805.5, 805.5a, 805.5b]
#[test]
fn teams_have_priority() {
    let mut s = scene().hand(B, "Hit").hand(D, "Hit").start(A, Upkeep);
    s.expects(A, Reason::Priority).pass();
    s.expects(B, Reason::Priority).cast_at(B, "Hit", "C");
    // Whoever has done something comes first.
    for p in [B, A, C] {
        s.expects(p, Reason::Priority).pass();
    }
    s.cast_at(D, "Hit", "A");
    for p in [D, C, A, B] {
        assert_eq!(s.stack().len(), 2);
        s.expects(p, Reason::Priority).pass();
    }
    assert_eq!((s.stack().len(), lives(&s)), (1, [29, 30]));
    for p in [A, B, C, D] {
        s.expects(p, Reason::Priority).pass();
    }
    assert_eq!((s.stack().len(), lives(&s)), (0, [29, 29]));
    for p in [A, B, C, D] {
        assert_eq!(s.game.turn().step, Upkeep);
        s.expects(p, Reason::Priority).pass();
    }
    assert_eq!(s.game.turn().step, Draw);
}

// Sorceries can be cast by either of them. [CR 805.4a, 805.5a]
#[test]
fn sorceries_of_both_players() {
    let mut s = scene().hand(A, "Again").hand(B, "Again").hand(C, "Again").start(A, PrecombatMain);
    assert!(s.offers("Again"));
    s.pass().expects(B, Reason::Priority);
    assert!(s.offers("Again"));
    s.pass().expects(C, Reason::Priority);
    assert!(!s.offers("Again"));
}

// The abilities of a team are ordered together, and each player chooses for their own. The active
// team's go first. [CR 805.2, 805.6, 805.7]
#[test]
fn triggers_of_a_team() {
    let s =
        scene().battlefield(A, "Dawn; Mending").battlefield(B, "Dusk").battlefield(C, "Mending");
    let mut s = s.start(A, Untap);
    s.expects(A, Reason::TriggerOrder);
    assert_eq!(s.options().len(), 3);
    s.trigger("Dusk").expects(B, Reason::Targets).target(&["C"]);
    s.expects(A, Reason::TriggerOrder).trigger("Mending").expects(A, Reason::Targets);
    s.target(&["D"]).expects(A, Reason::Priority);
    assert_eq!(s.stack().len(), 4);
    settle(&mut s);
    assert_eq!(lives(&s), [31, 29]);
}

// It triggers once for each player if it is about that player, and otherwise once.
// [CR 805.4d]
#[test]
fn the_step_of_several_players() {
    let after = |card: &str, whose: PlayerId| {
        let mut s = scene().battlefield(A, card).start(whose, Untap);
        in_any_order(&mut s);
        let n = s.stack().len();
        settle(&mut s);
        (n, lives(&s))
    };
    assert_eq!(after("Bleeding", A), (2, [28, 30]));
    assert_eq!(after("Bleeding", C), (2, [30, 28]));
    assert_eq!(after("Bleeding Opponents", A), (0, [30, 30]));
    assert_eq!(after("Bleeding Opponents", C), (2, [30, 28]));
    assert_eq!(after("Mending", C), (1, [31, 30]));
    let mut s = scene().battlefield(D, "Main").start(A, Draw);
    while s.decision().reason == Reason::Priority && s.stack().is_empty() {
        s.pass();
    }
    in_any_order(&mut s);
    assert_eq!(s.stack().len(), 2);
}

// [CR 805.6, 805.6a, 121.2d]
#[test]
fn everybody_in_the_order_of_teams() {
    let mut s = scene().hand(C, "Everybody Draws; Everybody Discards").start(C, PrecombatMain);
    s.cast(C, "Everybody Draws").resolve();
    let who = |e: &Event| match e {
        Event::Draw { player } => Some(*player),
        _ => None,
    };
    let mut drew: Vec<_> = s.batches().flatten().filter_map(who).collect();
    drew.dedup();
    assert_eq!(drew, [C, D, A, B]);
    s.cast(C, "Everybody Discards");
    for _ in 0..4 {
        s.pass();
    }
    first(&mut s, C, D);
    for p in [D, C] {
        s.expects(p, Reason::Discard).select(&["Island"]);
    }
    // The other team decides once it is their turn to choose.
    first(&mut s, A, A);
    for p in [A, B] {
        s.expects(p, Reason::Discard).select(&["Island"]);
    }
}

// Sacrificing, searching, and what is done for each player. Whoever has nothing to choose isn't
// asked about. [CR 101.4, 701.23i, 805.6]
#[test]
fn teams_choose_who_goes_first() {
    let cards = r#"[
      (name: "Edict", mana_cost: "{0}", types: [Sorcery], abilities: [
        Spell(effects: [Sacrifice(who: Players, what: [Type(Creature)])])]),
      (name: "Quest", mana_cost: "{0}", types: [Sorcery], abilities: [
        Spell(effects: [
          Search(who: Players, what: [Type(Creature)], optional: "they do", slot: "it"),
          Move(what: Slot("it"), to: Battlefield, under: Owner)])]),
      (name: "Offer", mana_cost: "{0}", types: [Sorcery], abilities: [
        Spell(effects: [ForEach(what: Players, slot: "p", do: [
          MayPay(who: Slot("p"), cost: [Life(N(1))], then: [Draw(who: Slot("p"))])])])]),
      (name: "Bounty", mana_cost: "{0}", types: [Sorcery], abilities: [
        Spell(effects: [ForEach(what: Players, slot: "p", do: [
          GainLife(who: Slot("p"), amount: N(1))])])]),
    ]"#;
    let start = |card: &str| {
        let mut s = scene().define(cards);
        for (p, own) in
            [(A, "Memnite; Phyrexian Walker"), (B, "Memnite; Phyrexian Walker"), (C, "Memnite")]
        {
            s = s.battlefield(p, own);
        }
        let s = s.battlefield(D, "Memnite; Phyrexian Walker").hand(A, card);
        let mut s = s.start(A, PrecombatMain);
        s.cast(A, card);
        for _ in 0..4 {
            s.pass();
        }
        s
    };
    // C has only one creature.
    let mut s = start("Edict");
    first(&mut s, A, B);
    for p in [B, A, D] {
        s.expects(p, Reason::Sacrifice).select(&["Memnite"]);
    }
    assert_eq!([A, B, C, D].map(|p| s.names(p, Zone::Battlefield).len()), [1, 1, 0, 1]);
    // First they all say whether they do, then they look.
    let mut s = start("Quest");
    first(&mut s, A, B);
    s.yes_no(B, Reason::May, true).yes_no(A, Reason::May, true);
    first(&mut s, C, C);
    s.yes_no(C, Reason::May, true).yes_no(D, Reason::May, false);
    s.expects(A, Reason::TeamOrder);
    let mut s = start("Offer");
    first(&mut s, A, B);
    s.yes_no(B, Reason::MayPay, true).yes_no(A, Reason::MayPay, false);
    first(&mut s, C, D);
    s.yes_no(D, Reason::MayPay, false).yes_no(C, Reason::MayPay, false);
    assert_eq!(lives(&s), [29, 30]);
    // Nobody has anything to choose.
    let mut s = start("Bounty");
    assert_eq!(s.priority(A).stack().len(), 0);
    assert_eq!(lives(&s), [32, 32]);
}

// ---- Turns, phases, and steps ----

// A team takes one extra turn if an effect gives one to both of its players. [CR 805.8]
#[test]
fn extra_turns_of_a_team() {
    for (card, by) in [("Encore", A), ("Again", B)] {
        let mut s = scene().hand(by, card).start(A, PrecombatMain);
        let now = s.game.turn().number;
        s.priority(by).cast(by, card);
        settle(&mut s);
        s.to_turn(A, Upkeep).to_turn(C, Upkeep);
        assert_eq!(s.game.turn().number, now + 2);
    }
}

// Whoever of them has it, the whole team gets another combat phase or skips a step. [CR 805.8]
#[test]
fn extra_and_skipped_steps_of_a_team() {
    let mut s = scene().hand(B, "Strife").start(A, PostcombatMain);
    let now = s.game.turn().number;
    s.priority(B).cast(B, "Strife");
    settle(&mut s);
    s.to(BeginCombat);
    assert_eq!(s.game.turn().number, now);
    let mut s = scene().battlefield(D, "Sleep").start(A, PrecombatMain);
    s.to_turn(C, PrecombatMain);
    assert!(s.names(C, Zone::Hand).is_empty() && s.names(D, Zone::Hand).is_empty());
}

// [CR 805.8, 724.1]
#[test]
fn controlling_a_team() {
    let mut s = scene().battlefield(A, "Mindslaver; 4 Forest").start(A, PrecombatMain);
    s.activate("Mindslaver").target(&["D"]).pay();
    settle(&mut s);
    s.to_turn(C, Upkeep);
    assert_eq!([A, B, C, D].map(|p| s.game.decider(p)), [A, B, A, A]);
    s.to_turn(A, Upkeep);
    assert_eq!([A, B, C, D].map(|p| s.game.decider(p)), [A, B, C, D]);
}

// Permanents of both untap, and each player has their own limits. Both discard down to seven cards.
// [CR 805.4]
#[test]
fn untapping_and_discarding_of_a_team() {
    let s = scene().battlefield(C, "2 Forest (tapped); Winter Orb");
    let s = s.battlefield(D, "2 Mountain (tapped); Memnite (tapped)");
    let mut s = s.start(A, End);
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.expects(C, Reason::Untap).select(&["Forest"]);
    s.expects(D, Reason::Untap).select(&["Mountain"]).expects(C, Reason::Priority);
    let tapped = s.game.battlefield().iter().filter(|o| s.game.object(**o).unwrap().tapped);
    assert_eq!(tapped.count(), 2);
    let mut s = scene().hand(A, "8 Forest").hand(B, "8 Forest; Mountain").start(A, End);
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    first(&mut s, A, B);
    s.expects(B, Reason::HandSize).select(&["Forest", "Mountain"]);
    s.expects(B, Reason::GraveyardOrder).select(&["Forest", "Mountain"]);
    s.expects(A, Reason::HandSize).select(&["Forest"]);
    s.expects(C, Reason::Priority);
    assert_eq!([A, B].map(|p| s.names(p, Zone::Hand).len()), [7, 7]);
}

// [CR 805.4, 500.4]
#[test]
fn until_the_next_turn_of_the_team() {
    let mut s = scene().hand(B, "Until Then").battlefield(D, "Fort").start(A, PrecombatMain);
    s.priority(B).cast(B, "Until Then");
    settle(&mut s);
    let power = |s: &Play| s.game.chars(s.permanent("Fort")).power;
    s.to_turn(C, Upkeep);
    assert_eq!(power(&s), Some(2));
    s.to_turn(A, Upkeep);
    assert_eq!(power(&s), Some(1));
}

// It becomes night if nobody on the team has cast a spell, and day if one of them has cast two.
// [CR 502.2a, 732.2a, 732.2b]
#[test]
fn day_and_night_for_teams() {
    let s = scene().battlefield(D, "Wolf").hand(C, "Hit").hand(D, "Hit").hand(B, "3 Hit");
    let mut s = s.start(A, PrecombatMain);
    s.priority(B).cast_at(B, "Hit", "C");
    settle(&mut s);
    s.to_turn(C, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(TimeOfDay::Day));
    s.to_turn(A, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(TimeOfDay::Night));
    // One each isn't enough.
    s.to_turn(C, Upkeep).cast_at(C, "Hit", "A");
    settle(&mut s);
    s.priority(D).cast_at(D, "Hit", "A");
    settle(&mut s);
    s.to_turn(A, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(TimeOfDay::Night));
    for _ in 0..2 {
        s.priority(B).cast_at(B, "Hit", "C");
        settle(&mut s);
    }
    s.to_turn(C, Upkeep);
    assert_eq!(s.game.time_of_day(), Some(TimeOfDay::Day));
}

// Its controller chooses which of the active players it is about. [CR 805.9]
#[test]
fn one_of_the_active_players() {
    let mut s = scene().hand(D, "Attention").start(A, PrecombatMain);
    s.priority(D).cast(D, "Attention");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(D, Reason::ChooseObjects);
    assert_eq!(s.candidates(), ["A", "B"]);
    s.select(&["B"]);
    assert_eq!([A, B].map(|p| s.names(p, Zone::Hand).len()), [0, 1]);
}

// ---- Combat ----

// The team attacks as one, and so does the other one block: also what attacks a teammate.
// [CR 506.2b, 805.10, 805.10a, 805.10b, 805.10d, 810.7]
#[test]
fn combat_between_teams() {
    let s = scene().battlefield(A, "Memnite").battlefield(B, "Hill Giant; Fort");
    let mut s = s.battlefield(C, "Runeclaw Bear").battlefield(D, "Gray Ogre").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let it = s.permanent("Memnite");
    s.refuses(Answer::Attack(vec![(it, B.into())]));
    s.attack_at(&[("Memnite", "C"), ("Hill Giant", "D"), ("Fort", "D")]);
    s.to(DeclareBlockers).expects(C, Reason::Blockers);
    s.block(&[("Gray Ogre", "Memnite"), ("Runeclaw Bear", "Fort")]);
    s.to(EndCombat);
    assert_eq!(lives(&s), [30, 27]);
    assert_eq!(s.names(A, Zone::Graveyard), ["Memnite"]);
    assert_eq!(s.names(B, Zone::Graveyard), ["Fort"]);
}

// All of these creatures together have to be a legal attack. [CR 805.10b]
#[test]
fn restrictions_for_the_whole_attack() {
    let s = scene().battlefield(A, "Memnite").battlefield(B, "Fort").battlefield(D, "One By One");
    let mut s = s.start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let [x, y] = ["Memnite", "Fort"].map(|n| s.permanent(n));
    s.refuses(Answer::Attack(vec![(x, C.into()), (y, D.into())]));
    s.answer(Answer::Attack(vec![(y, D.into())]));
}

// Each pays for their own creatures. [CR 805.10a, 508.1h]
#[test]
fn costs_of_a_combined_attack() {
    let s = scene().battlefield(A, "Memnite; Forest").battlefield(B, "Hill Giant; Fort; Mountain");
    let mut s = s.battlefield(C, "Toll").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let [x, y, z] = ["Memnite", "Hill Giant", "Fort"].map(|n| s.permanent(n));
    // B has only one land.
    let both = Answer::Attack(vec![(x, C.into()), (y, C.into()), (z, D.into())]);
    s.answer(both).expects(A, Reason::ManaAbilities).pay().expects(A, Reason::Priority);
    assert!(s.tapped("Forest") && s.tapped("Mountain"));
    assert_eq!(s.game.turn().attackers.len(), 3);
}

// [CR 805.10d, 509.1d]
#[test]
fn costs_of_a_combined_block() {
    let s = scene().battlefield(A, "Memnite; Trampler").battlefield(C, "Fort; Forest; Bridge");
    let mut s = s.battlefield(D, "Hill Giant; Mountain").start(A, BeginCombat);
    s.attack_at(&[("Memnite", "C"), ("Trampler", "D")]).to(DeclareBlockers);
    let of: Vec<_> = s.game.turn().attackers.iter().map(|a| a.obj).collect();
    let [x, y] = ["Fort", "Hill Giant"].map(|n| s.permanent(n));
    s.answer(Answer::Block(vec![(x, of[1]), (y, of[0])]));
    s.expects(C, Reason::ManaAbilities).pay().expects(A, Reason::Priority);
    assert!(s.tapped("Forest") && s.tapped("Mountain"));
    let blocked = s.game.turn().attackers.iter().filter(|a| !a.blockers.is_empty());
    assert_eq!(blocked.count(), 2);
}

// "Whenever you attack with two or more creatures" is about one attacking player. [CR 805.10c]
#[test]
fn one_attacking_player() {
    let s = scene().battlefield(A, "Memnite; Drill").battlefield(B, "Fort; Hill Giant");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("Memnite", "C"), ("Fort", "C"), ("Hill Giant", "C")]);
    assert!(s.stack().is_empty());
    let s = scene().battlefield(B, "Fort; Hill Giant; Drill").start(A, BeginCombat);
    let mut s = s;
    s.attack_at(&[("Fort", "C"), ("Hill Giant", "D")]);
    assert_eq!(s.stack(), ["Drill ability"]);
}

// Goblin Goon compares with the player who controls the creature it would block, and with the one
// whom it attacks. [CR 805.10c, 805.10e]
#[test]
fn goblin_goon() {
    let s = scene().battlefield(A, "Memnite").battlefield(B, "Fort; 2 Hill Giant");
    let mut s = s.battlefield(C, "Goblin Goon; Runeclaw Bear").start(A, BeginCombat);
    s.attack_at(&[("Memnite", "C"), ("Fort", "C")]).to(DeclareBlockers);
    assert_eq!(s.can_block("Goblin Goon"), ["Memnite"]);
    let s = scene().battlefield(A, "Goblin Goon; Memnite").battlefield(C, "Fort");
    let mut s = s.battlefield(D, "2 Hill Giant").start(A, BeginCombat);
    s.to(DeclareAttackers).expects(A, Reason::Attackers);
    let it = s.permanent("Goblin Goon");
    s.refuses(Answer::Attack(vec![(it, D.into())]));
    s.answer(Answer::Attack(vec![(it, C.into())]));
}

// Mountainwalk is about the player whom it attacks, whoever would block. [CR 805.10e]
#[test]
fn one_defending_player_of_a_team() {
    let s = scene().battlefield(A, "Hiker").battlefield(B, "Hiker");
    let s = s.battlefield(C, "Mountain").battlefield(D, "Fort");
    let mut s = s.start(A, BeginCombat);
    s.attack_at(&[("A's Hiker", "C"), ("B's Hiker", "D")]).to(DeclareBlockers);
    let of: Vec<_> = s.game.turn().attackers.iter().map(|a| (a.obj, a.defender)).collect();
    let at = |p| of.iter().find(|x| x.1 == p).unwrap().0;
    let it = s.permanent("Fort");
    s.refuses(Answer::Block(vec![(it, at(C))]));
    s.answer(Answer::Block(vec![(it, at(D))]));
}

// First the active team, then the other one. [CR 805.10f]
#[test]
fn assigning_damage_of_teams() {
    let s = scene().battlefield(A, "Trampler").battlefield(B, "Trampler");
    let mut s = s.battlefield(D, "2 Fort").start(A, BeginCombat);
    s.attack_at(&[("A's Trampler", "C"), ("B's Trampler", "D")]).to(DeclareBlockers);
    let of: Vec<_> = s.game.turn().attackers.iter().map(|a| a.obj).collect();
    let forts: Vec<_> = s.game.battlefield().to_vec();
    let forts: Vec<_> = forts.into_iter().filter(|o| s.name(*o) == "Fort").collect();
    s.answer(Answer::Block(vec![(forts[0], of[0]), (forts[1], of[1])]));
    while s.decision().reason == Reason::Priority {
        s.pass();
    }
    s.expects(A, Reason::CombatDamage).divide(&[("Fort", 1), ("C", 2)]);
    s.expects(B, Reason::CombatDamage).divide(&[("Fort", 1), ("D", 2)]);
    assert_eq!(lives(&s), [30, 26]);
}

// ---- Winning and losing ----

// [CR 704.6a, 810.8, 810.8c, 810.8a]
#[test]
fn no_life_left() {
    let mut s = scene().life(A, 1).hand(C, "Hit").start(A, Upkeep);
    s.priority(C).cast_at(C, "Hit", "B");
    settle(&mut s);
    assert_eq!(s.result().cloned(), c_wins());
}

// Transcendence works for the whole team. [CR 810.8a, 810.8a#1]
#[test]
fn transcendence() {
    let mut s =
        scene().life(A, 1).battlefield(B, "Transcendence").hand(C, "2 Hit").start(C, Upkeep);
    s.cast_at(C, "Hit", "A");
    settle(&mut s);
    assert_eq!((lives(&s), s.result()), ([0, 30], None));
}

// [CR 810.8a, 810.8a#2]
#[test]
fn an_empty_library() {
    let mut s = Scenario::of_with(4, |c| {
        let rules = Config::two_headed_giant(2);
        (c.teams, c.shared_turns, c.shared_life) = (rules.teams, true, true);
    });
    for p in [A, B, C] {
        s = s.library(p, "20 Island");
    }
    let mut s = s.start(A, End);
    while s.result().is_none() {
        s.pass_or_decline();
    }
    assert_eq!(s.result().cloned(), a_wins());
    assert_eq!(s.game.player(D).lost, Some(LossReason::EmptyLibrary));
    assert_eq!(s.game.player(C).lost, Some(LossReason::Teammate));
}

// Neither of the team can lose, and neither of the other can win. [CR 810.8a, 810.8a#3]
#[test]
fn platinum_angel() {
    let s = scene().battlefield(A, "Platinum Angel").hand(C, "Doom; Victory").hand(D, "Victory");
    let mut s = s.start(C, Upkeep);
    s.cast_at(C, "Doom", "B");
    settle(&mut s);
    s.cast(C, "Victory");
    settle(&mut s);
    s.priority(D).cast(D, "Victory");
    settle(&mut s);
    assert_eq!(s.result(), None);
}

// If one of them wins, both do. [CR 810.8a]
#[test]
fn one_player_wins_for_the_team() {
    let mut s = scene().hand(D, "Victory").start(A, Upkeep);
    s.priority(D).cast(D, "Victory");
    settle(&mut s);
    assert_eq!(s.result().cloned(), c_wins());
}

// [CR 810.8b]
#[test]
fn conceding_for_the_team() {
    let mut s = scene().battlefield(A, "Platinum Angel").start(A, Upkeep);
    s.game.concede(B);
    assert_eq!(s.result().cloned(), c_wins());
    assert_eq!(s.game.player(A).lost, Some(LossReason::Teammate));
}

// [CR 704.6b, 810.8d, 810.10, 810.11]
#[test]
fn deadly_poison() {
    let mut s = scene().counters(C, 9, "poison").hand(A, "Venom; Venom").start(A, Upkeep);
    s.cast_at(A, "Venom", "D");
    settle(&mut s);
    assert_eq!((poison(&s, C), poison(&s, D), s.result()), (12, 12, None));
    s.cast_at(A, "Venom", "C");
    settle(&mut s);
    assert_eq!(s.result().cloned(), a_wins());
    let lost = [C, D].map(|p| s.game.player(p).lost);
    assert_eq!(lost, [Some(LossReason::Poison); 2]);
    // It takes 20 for a team of three.
    let rules = Config::two_headed_giant(3);
    let mut s = Scenario::of_with(6, |c| {
        (c.teams, c.shared_turns, c.shared_life) = (rules.teams, true, true);
    });
    s = s.define(CARDS).counters(D, 15, "poison").hand(A, "2 Venom");
    let mut s = s.start(A, Upkeep);
    s.cast_at(A, "Venom", "D");
    settle(&mut s);
    assert_eq!((poison(&s, PlayerId(5)), s.result()), (18, None));
    s.cast_at(A, "Venom", "D");
    settle(&mut s);
    assert_eq!(s.result(), Some(&GameResult::TeamWin(vec![A, B, C])));
}

// Without a shared life total, players leave one by one. The rest of the team goes on with their turn,
// and has the next one. [CR 805.4, 805.2]
#[test]
fn a_primary_player_leaves() {
    let s = scene_with(|c| c.shared_life = false).battlefield(B, "Memnite").hand(B, "Doom");
    let mut s = s.start(A, BeginCombat);
    s.priority(B).cast_at(B, "Doom", "A");
    settle(&mut s);
    assert_eq!((s.result(), s.game.is_playing(A), s.game.turn().step), (None, false, BeginCombat));
    s.to(DeclareAttackers).expects(B, Reason::Attackers);
    s.attack_at(&[("Memnite", "D")]).to_turn(C, Upkeep);
    assert_eq!([C, D].map(|p| s.life(p)), [20, 19]);
    s.to_turn(B, PrecombatMain);
    assert!(s.game.is_active(B) && s.names(B, Zone::Hand).len() == 1);
    s.game.concede(B);
    assert_eq!(s.result().cloned(), c_wins());
}

// ---- Life totals ----

// [CR 810.9, 810.9#1]
#[test]
fn flame_rift() {
    let mut s = scene().battlefield(A, "2 Mountain").hand(A, "Flame Rift").start(A, PrecombatMain);
    s.cast(A, "Flame Rift").resolve();
    assert_eq!(lives(&s), [22, 22]);
    assert_eq!([A, B, C, D].map(|p| lost(&s, p)), [4; 4]);
}

// [CR 810.9a, 810.9a#1]
#[test]
fn beacon_of_immortality() {
    let s = scene().life(A, 17).battlefield(A, "6 Plains").hand(A, "Beacon of Immortality");
    let mut s = s.start(A, PrecombatMain);
    s.cast_at(A, "Beacon of Immortality", "B").resolve();
    assert_eq!(lives(&s), [34, 30]);
}

// [CR 810.9a, 810.9a#2]
#[test]
fn test_of_endurance() {
    for (life, wins) in [(50, true), (49, false)] {
        let mut s = scene().life(A, life).battlefield(B, "Test of Endurance").start(A, Untap);
        settle(&mut s);
        assert_eq!(s.result().cloned(), a_wins().filter(|_| wins));
    }
}

// [CR 810.9a, 810.9a#3, 119.4a]
#[test]
fn lurking_evil() {
    let mut s = scene().life(A, 11).battlefield(A, "Lurking Evil").start(A, Upkeep);
    s.activate("Lurking Evil").resolve();
    assert_eq!(lives(&s), [5, 30]);
    let c = s.game.chars(s.permanent("Lurking Evil"));
    assert_eq!((c.power, c.toughness), (Some(4), Some(4)));
    assert!(c.subtypes.iter().any(|t| t.name() == "Horror"));
}

// Together they can't pay more than the team has. [CR 119.4a, 810.9b]
#[test]
fn both_pay_life() {
    let s = scene().life(A, 7).hand(A, "Tax Everybody").start(A, Upkeep);
    let mut s = s;
    s.cast(A, "Tax Everybody");
    for _ in 0..4 {
        s.pass();
    }
    first(&mut s, A, A);
    s.yes_no(A, Reason::MayPay, true);
    // B can't pay another 4 of the 3 that are left.
    first(&mut s, C, C);
    s.expects(C, Reason::MayPay);
    assert_eq!(lives(&s), [3, 30]);
}

// [CR 810.9c, 810.9c#1]
#[test]
fn life_total_becomes_ten() {
    let mut s = scene().life(C, 25).hand(A, "Ten").start(A, Upkeep);
    s.cast_at(A, "Ten", "D").resolve();
    assert_eq!(lives(&s), [30, 10]);
    assert_eq!([C, D].map(|p| lost(&s, p)), [0, 15]);
}

// Each team chooses who of them is affected. [CR 810.9d, 810.9d#1]
#[test]
fn repay_in_kind() {
    let s = scene().life(A, 13).life(C, 7).battlefield(C, "7 Swamp").hand(C, "Repay in Kind");
    let mut s = s.start(C, PrecombatMain);
    s.cast(C, "Repay in Kind");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(C, Reason::OneOfTeam);
    assert_eq!(s.options(), [Choice::Player(C), Choice::Player(D)]);
    s.choose(Choice::Player(C)).expects(A, Reason::OneOfTeam).choose(Choice::Player(B));
    assert_eq!(lives(&s), [7, 7]);
    assert_eq!([A, B].map(|p| lost(&s, p)), [0, 6]);
}

// Nothing happens between teammates. [CR 810.9e]
#[test]
fn exchanging_life_totals() {
    for (with, after) in [("B", [30, 12]), ("C", [12, 30])] {
        let mut s = scene().life(C, 12).hand(A, "Swap").start(A, Upkeep);
        s.begin_cast(A, "Swap").target(&["A", with]);
        settle(&mut s);
        assert_eq!(lives(&s), after);
    }
}

// Only one player of each team can be among those whose life totals are redistributed, and whoever
// does it chooses which. [CR 810.9f]
#[test]
fn reverse_the_sands() {
    let s = scene().life(A, 5).battlefield(A, "8 Plains").hand(A, "Reverse the Sands");
    let mut s = s.start(A, PrecombatMain);
    s.cast(A, "Reverse the Sands");
    for _ in 0..4 {
        s.pass();
    }
    s.expects(A, Reason::OneOfTeam).choose(Choice::Player(B));
    s.expects(A, Reason::OneOfTeam).choose(Choice::Player(C));
    s.expects(A, Reason::LifeTotal);
    s.choose(Choice::LifeTotal { player: B, of: C });
    assert_eq!(lives(&s), [30, 5]);
}

// [CR 810.9g, 810.9h]
#[test]
fn no_gaining_or_losing_for_the_team() {
    let s = scene().battlefield(B, "No Gain; No Loss").battlefield(A, "Price").hand(A, "Heal; Hit");
    let mut s = s.start(A, Upkeep);
    assert!(!s.can_activate("Price"));
    s.cast_at(A, "Heal", "A").resolve();
    s.cast_at(A, "Hit", "A").resolve();
    assert_eq!(lives(&s), [30, 30]);
}

// ---- Poison counters ----

// [CR 810.10, 810.10a, 810.10b]
#[test]
fn poison_counters_of_a_team() {
    let s = scene().battlefield(A, "Poison Count").hand(A, "Venom; Antidote");
    let mut s = s.start(A, Upkeep);
    s.cast_at(A, "Venom", "C").resolve();
    assert_eq!([A, B, C, D].map(|p| poison(&s, p)), [0, 0, 3, 3]);
    assert_eq!(s.game.chars(s.permanent("Poison Count")).power, Some(3));
    s.cast_at(A, "Antidote", "D").resolve();
    assert_eq!([A, B, C, D].map(|p| poison(&s, p)), [0, 0, 1, 1]);
}

// [CR 810.10c]
#[test]
fn no_poison_for_the_team() {
    let mut s = scene().battlefield(D, "Mithridates").hand(A, "Venom; Charge").start(A, Upkeep);
    s.cast_at(A, "Venom", "C").resolve();
    assert_eq!(poison(&s, C), 0);
    // Other counters are each player's own.
    s.cast_at(A, "Charge", "C").resolve();
    assert_eq!(s.game.player(C).counters.len(), 1);
}

// Both have the kinds of counters that the team has, but only one gets another poison counter.
// [CR 701.34b, 810.10d]
#[test]
fn proliferating_for_a_team() {
    let s = scene().hand(A, "Venom; Charge; Spread");
    let mut s = s.start(A, Upkeep);
    s.cast_at(A, "Venom", "C").resolve();
    s.cast_at(A, "Charge", "D").resolve();
    s.cast(A, "Spread");
    for _ in 0..4 {
        s.pass();
    }
    assert_eq!(s.candidates(), ["C", "D"]);
    s.select(&["C", "D"]).expects(A, Reason::OneOfTeam).choose(Choice::Player(C));
    assert_eq!([C, D].map(|p| poison(&s, p)), [4, 4]);
    let energy = &s.game.player(D).counters[&CounterKind::new("energy")];
    assert_eq!(*energy, 2);
}

// ---- What isn't shared, and what isn't possible ----

// [CR 810.3, 810.5]
#[test]
fn hands_and_mana_are_not_shared() {
    let s = scene().battlefield(A, "Forest").hand(B, "Gray Ogre").battlefield(B, "2 Mountain");
    let s = s.start(A, PrecombatMain);
    assert_eq!(s.game.observe(A).players[1].hand.len(), 1);
    assert_eq!(s.game.observe(C).players[1].hand.len(), 0);
    let mut s = s;
    s.pass().expects(B, Reason::Priority);
    assert!(!s.offers("Gray Ogre"), "with two of its three mana");
}

// [CR 805.1]
#[test]
fn teams_that_cant_share_turns() {
    let build = |change: &dyn Fn(&mut Config), players: usize| {
        let mut config = Config::two_headed_giant(2);
        change(&mut config);
        Game::new(config, forests(players)).is_ok()
    };
    assert!(build(&|_| {}, 4));
    assert!(!build(&|c| c.teams = vec![0, 1, 0, 1], 4));
    assert!(build(&|c| c.teams = vec![0, 1, 1, 0], 4));
    assert!(!build(&|c| c.teams = vec![], 4));
    assert!(!build(&|c| c.attacks = Attacks::Left, 4));
    assert!(!build(&|c| c.teams = vec![0, 0, 1], 3));
}
