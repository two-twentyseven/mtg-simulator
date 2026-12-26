"""Series of games, positions, tables, and estimates."""

import math
import random

import pandas
import pytest

import mtg_sim
from mtg_sim import DeckWithSideboard, Game, Permanent, Position, Side, compare, simulate, types

GREEN = {"Forest": 17, "Runeclaw Bear": 12, "Centaur Courser": 11}
RED = {"Mountain": 17, "Goblin Piker": 12, "Hill Giant": 11}


def test_games_from_a_position() -> None:
    """How often do I win from here? (Brief, section 8)"""
    me = Side(
        ["Mountain", Permanent("Mountain", tapped=True)],
        hand=["Lightning Bolt"],
        library={"Mountain": 30},
        life=2,
    )
    you = Side(["Hill Giant"], random_hand=2, library="15 Mountain\n15 Hill Giant", life=3)
    at = Position([me, you], turn=9)
    game = Game(at, seed=1)
    view = game.observe(0)
    assert (view.turn, view.active, view.step) == (9, 0, "PrecombatMain")
    assert [p.life for p in view.players] == [2, 3]
    assert [p.hand_size for p in view.players] == [1, 2]
    assert [o.tapped for o in view.battlefield] == [False, True, False]
    # The engine's promises hold here too: replaying, saving, hidden information, and so on.
    results = simulate(at, games=50, agents="Heuristic", check=3)
    assert results.win_rate(0).value == 1
    assert all(g.turns == 9 for g in results)
    # Without the spell, the giant wins.
    me = Side(["Mountain"], library={"Mountain": 30}, life=2)
    results = simulate(Position([me, you]), games=50, agents="Heuristic")
    assert results.win_rate(1).value == 1


def test_everything_a_position_can_have() -> None:
    bear = Permanent("Runeclaw Bear", damage=1, counters={"+1/+1": 2}, sick=True)
    me = Side(
        [Permanent("Spectra Ward", on=bear), Permanent("Serra Angel", face_down="Manifested")],
        graveyard=["Opt"],
        exile=["Forest"],
        counters={"poison": 3},
        library=DeckWithSideboard({"Forest": 10}, sideboard={"Opt": 1}),
        lands_played=1,
    )
    game = Game(Position([me, Side([bear], library={"Forest": 5})], active=1, step="Upkeep"))
    view = game.observe(0)
    by_name = {o.name: o for o in view.battlefield}
    host = by_name["Runeclaw Bear"]
    # 2 and two counters, and +2/+2 from the Aura.
    assert (host.power, host.damage, host.summoning_sick) == (6, 1, True)
    assert by_name["Spectra Ward"].attached == host.id
    assert (view.players[0].life, dict(view.players[0].counters)) == (20, {"poison": 3})
    assert [o.name for o in view.players[0].graveyard] == ["Opt"]
    assert [o.name for o in view.exile] == ["Forest"]
    # It began in the upkeep, in which nobody can do anything, so that they have drawn a card.
    assert (view.active, view.step) == (1, "PrecombatMain")
    assert (view.players[1].hand_size, view.players[1].library_size) == (1, 4)

    # The other player can't see what is face down.
    faces = [[o.face for o in game.observe(p).battlefield if o.face_down] for p in (0, 1)]
    assert [f.name for f in faces[0] if f] == ["Serra Angel"] and faces[1] == [None]

    with pytest.raises(ValueError, match="isn't on the battlefield"):
        Game(Position([Side([Permanent("Spectra Ward", on=bear)]), Side()]))
    with pytest.raises(ValueError, match="twice"):
        Game(Position([Side([bear]), Side([bear])]))
    with pytest.raises(ValueError, match="unknown card"):
        Game(Position([Side(["Nothing"]), Side()]))
    with pytest.raises(ValueError, match="that many cards"):
        Game(Position([Side(random_hand=1), Side()]))
    with pytest.raises(ValueError, match="no player"):
        Game(Position([Side(), Side()], active=2))
    with pytest.raises(TypeError, match="list of names"):
        Game(Position([Side(hand="Opt"), Side()]))


def test_a_land_that_was_played_counts() -> None:
    def can_play(played: int) -> bool:
        me = Side(hand=["Forest", "Lightning Bolt"], battlefield=["Mountain"], lands_played=played)
        d = Game(Position([me, Side()])).decision
        assert d is not None and isinstance(d.kind, types.ChooseOne)
        return any(isinstance(o, types.PlayLand) for o in d.kind.options)

    assert can_play(0) and not can_play(1)


def test_who_went_first_in_a_position() -> None:
    side = Side(["Forest"], library={"Forest": 5})
    for active, turn, first in [(1, 5, 1), (1, 6, 0), (0, 5, 0), (0, 6, 1)]:
        for g in simulate(Position([side, side], active=active, turn=turn), games=3):
            assert (g.first, g.began) == (first, (first,))
    three = Position([side] * 3, active=0, turn=5)
    assert simulate(three, games=1)[0].first == 2


def test_no_card_is_drawn_in_the_first_turn() -> None:
    """CR 103.8a holds for a position too."""
    side = Side(hand=["Forest"], library={"Forest": 5})
    for turn, drawn in [(1, 0), (3, 1)]:
        view = Game(Position([side, side], step="Upkeep", turn=turn)).observe(0)
        assert (view.step, view.players[0].library_size) == ("PrecombatMain", 5 - drawn)


def test_a_position_can_be_used_again() -> None:
    me = Side(
        (c for c in ["Mountain"]), hand=iter(["Lightning Bolt"]), library={"Mountain": 9}, life=9
    )
    at = Position([me, Side(library={"Mountain": 9}, life=3)])
    for _ in range(2):
        assert simulate(at, games=5, agents="Heuristic").win_rate(0).value == 1


def test_a_commander_on_the_battlefield() -> None:
    general = Permanent("Isamaru, Hound of Konda", commander=True)
    me = Side([general], library={"Plains": 20})
    game = Game(Position([me, Side(library={"Plains": 20})]), commander="Commander")
    assert [o.commander for o in game.observe(1).battlefield] == [True]


def test_tables() -> None:
    """They load straight into pandas (brief, section 8)."""
    results = simulate(
        [GREEN, RED], games=20, seed=3, agents="Heuristic", record=["turns", "plays", "log"]
    )
    games = results.to_frame()
    assert len(games) == 20
    assert (games.won_0 | games.won_1).all()
    assert games.won_0.mean() == results.win_rate(0).value
    assert set(games["first"]) == {0, 1}
    turns = pandas.DataFrame(results.turns)
    assert len(turns) == 2 * games.turns.sum()
    last = turns[turns.turn == turns.game.map(games.set_index("game").turns)]
    assert list(last[last.player == 0].life) == list(games.life_0)
    plays = results.to_frame("plays")
    assert set(plays.what) == {"Land", "Spell"}
    played = turns.lands_played.sum() + turns.spells.sum()
    assert len(plays) == played
    assert set(plays[plays.player == 1].card) == set(RED)
    events = results.to_frame("events")
    assert (events.kind == "Decision").sum() == games.decisions.sum()
    assert "TurnBegins" in set(events.kind)
    # The same games again, without anything else.
    again = simulate([GREEN, RED], games=20, seed=3, agents="Heuristic")
    assert again.outcomes == results.outcomes
    with pytest.raises(ValueError, match='record=\\["turns"\\]'):
        _ = again.turns
    assert results[3:5].games["game"] == [3, 4]
    assert len(results[3:5].turns["turn"]) == 2 * sum(g.turns for g in results[3:5])


def test_results_do_not_depend_on_threads() -> None:
    one, many = (
        simulate(
            [GREEN, RED, GREEN],
            games=12,
            seed=5,
            threads=n,
            random_seats=True,
            agents="Heuristic",
            record=["turns"],
        )
        for n in (1, 5)
    )
    assert one == many
    assert len({g.seats for g in one}) > 3


@pytest.mark.parametrize("agent", ["Random", "Idle", mtg_sim.MonteCarlo(3)])
def test_no_agent_depends_on_threads(agent: str | mtg_sim.MonteCarlo) -> None:
    kinds: list[mtg_sim.Record] = ["turns", "plays", "log"]
    one, many = (
        simulate([GREEN, RED], games=4, agents=agent, seed=2, threads=n, record=kinds)
        for n in (1, 4)
    )
    assert one == many


def test_teams() -> None:
    """Who wins with whom, and who goes first with whom."""
    lands = {"Forest": 40}
    options = mtg_sim.team_options("TwoHeadedGiant", [2, 2])
    results = simulate([GREEN, GREEN, lands, lands], games=8, agents="Heuristic", **options)
    assert all(g.winners == (0, 1) for g in results)
    assert {g.began for g in results} == {(0, 1), (2, 3)}
    for p in range(4):
        assert results.win_rate(p, first=True).n == 4
    assert results.first_player_wins().value == 0.5
    with pytest.raises(ValueError, match="can't sit at random"):
        simulate([GREEN, GREEN, lands, lands], games=1, random_seats=True, **options)


def test_the_same_player_can_always_go_first() -> None:
    assert {g.first for g in simulate([GREEN, RED], games=6, first=1)} == {1}
    seated = simulate([GREEN, RED, RED], games=9, first=2, random_seats=True)
    assert {g.first for g in seated} == {2} and len({g.seats for g in seated}) > 1
    with pytest.raises(ValueError, match="no player 2"):
        simulate([GREEN, RED], games=1, first=2)
    with pytest.raises(ValueError, match="already"):
        Game(Position([Side(), Side()]), first=1)


def test_turns_are_counted_right() -> None:
    """Also with extra turns, and when a card restarts the game, which begins at turn 1 again."""
    karn = Permanent("Karn Liberated", counters={"loyalty": 14})
    walk = {"Island": 20, "Time Walk": 10}
    at = Position([Side([karn], library=walk), Side(library=walk)])
    results = simulate(at, games=30, seed=1, record=["turns"])
    t = results.to_frame("turns")
    assert t.restarts.max() > 0
    assert not t.duplicated(["game", "restarts", "turn", "player"]).any()
    for (_, _, player), rows in t.groupby(["game", "restarts", "player"]):
        assert list(rows.own_turn) == list((rows.active == player).cumsum())
    # Somebody has had two turns in a row.
    one = t[t.player == 0]
    again = (one.active == one.active.shift()) & (one.restarts == one.restarts.shift())
    assert (again & (one.game == one.game.shift())).any()


def test_shares() -> None:
    """The interval of Wilson, against values worked out by hand, and how often it is right."""
    e = mtg_sim.share(8, 10)
    assert (round(e.low, 4), round(e.high, 4)) == (0.4902, 0.9433)
    assert str(e) == "80.0% (95% CI 49.0% to 94.3%, n=10)"
    never = mtg_sim.share(0, 20)
    assert never.low == 0 and round(never.high, 4) == 0.1611
    assert mtg_sim.share(20, 20).high == 1
    assert math.isnan(mtg_sim.share(0, 0).value)
    rng = random.Random(1)
    for p in (0.1, 0.5):
        hits = sum(
            p in mtg_sim.share(sum(rng.random() < p for _ in range(60)), 60) for _ in range(2000)
        )
        assert 0.93 < hits / 2000 < 0.98


def test_means() -> None:
    """The interval of Student: quantiles from the usual tables."""
    # The mean of 1..5 is 3, with a standard error of 0.7071, and t(4) is 2.776.
    e = mtg_sim.mean([1, 2, 3, 4, 5])
    assert (e.value, round(e.low, 2), round(e.high, 2)) == (3, 1.04, 4.96)
    assert mtg_sim.mean([1, 2, 3, 4, 5], 0.999).high == pytest.approx(3 + 8.610 * 0.7071, abs=0.001)
    # t(1) is 12.706, t(2) is 4.303.
    assert mtg_sim.mean([0, 2]).high == pytest.approx(1 + 12.706, abs=0.001)
    assert mtg_sim.mean([0, 1, 2]).high == pytest.approx(1 + 4.303 / math.sqrt(3), abs=0.001)
    rng = random.Random(2)
    for n in (4, 40):
        hits = sum(5 in mtg_sim.mean(rng.gauss(5, 3) for _ in range(n)) for _ in range(3000))
        assert 0.93 < hits / 3000 < 0.97


def test_rates_leave_out_what_was_cut_short() -> None:
    results = simulate([GREEN, RED], games=10, seed=1, decision_limit=60)
    assert all(g.aborted == "DecisionLimit" for g in results)
    assert results.win_rate(0).n == 0
    first = simulate([GREEN, RED], games=40, seed=1)
    goes, waits = first.win_rate(0, first=True), first.win_rate(0, first=False)
    assert goes.n == waits.n == 20
    assert goes.value + waits.value == 2 * first.win_rate(0).value
    ahead = sum(g.winner == g.first for g in first)
    assert first.first_player_wins().value == ahead / 40


def test_paired_differences() -> None:
    """How often the interval contains the true difference, for many changes and for few."""
    rng = random.Random(3)
    for n, p, q in [(20, 0.05, 0.02), (400, 0.02, 0.005), (300, 0.3, 0.1)]:
        hits = 0
        for _ in range(1000):
            changes = [rng.random() for _ in range(n)]
            better, worse = sum(x < p for x in changes), sum(p <= x < p + q for x in changes)
            hits += p - q in mtg_sim.paired_difference(better, worse, n)
        assert hits / 1000 > 0.93


def test_comparing_a_deck_with_itself() -> None:
    """Common random numbers: with nothing changed, all games are the same."""
    same = compare(GREEN, dict(reversed(GREEN.items())), RED, games=20, seed=4)
    assert same.old == same.new
    d = same.difference
    # That nothing changed in 20 games doesn't mean that it never does.
    assert (d.value, d.n) == (0, 20)
    assert -0.2 < d.low < 0 < d.high < 0.2
    assert [g.first for g in same.old[:4]] == [0, 1, 0, 1]
    assert len({g.seed for g in same.old}) == 20


def test_comparing_versions() -> None:
    """Pairs of games show the difference between two versions with less noise than two separate
    series would."""
    better = {"Forest": 17, "Runeclaw Bear": 12, "Centaur Courser": 9, "Craw Wurm": 2}
    c = compare(GREEN, better, RED, games=400, seed=6)
    assert [g.seed for g in c.old] == [g.seed for g in c.new]
    assert [g.first for g in c.old] == [g.first for g in c.new]
    assert c.difference.value == pytest.approx(c.new_rate.value - c.old_rate.value)
    p, q = c.old_rate.value, c.new_rate.value
    apart = 1.96 * math.sqrt((p * (1 - p) + q * (1 - q)) / 400)
    assert (c.difference.high - c.difference.low) / 2 < 0.7 * apart
    assert "percentage points" in str(c)

    several = compare(GREEN, better, [RED, GREEN], games=31, seed=6)
    assert len(several.old) == 33 and several.difference.n == 33


def test_mistakes_are_named() -> None:
    with pytest.raises(ValueError, match="can't record"):
        simulate([GREEN, RED], games=1, record=["nothing"])  # type: ignore[list-item]
    with pytest.raises(TypeError, match="use record"):
        simulate([GREEN, RED], games=1, record_turns=True)
    with pytest.raises(ValueError, match="did you mean"):
        Permanent("Runeclaw Bear", counters={"+1+1": 1})
    with pytest.raises(ValueError, match="has to be on something"):
        Game(Position([Side(["Spectra Ward"]), Side()]))
    with pytest.raises(ValueError, match="no player 7"):
        Game(Position([Side([Permanent("Spectra Ward", on=7)]), Side()]))
    with pytest.raises(ValueError, match="negative"):
        simulate([GREEN, RED], games=-1)
    assert len(simulate([GREEN, RED], games=0)) == 0
    assert types.Outcome.__dataclass_fields__["seats"]
