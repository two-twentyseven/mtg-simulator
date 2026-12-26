import threading
import time
from typing import get_args

import pytest

import mtg_sim
from mtg_sim import DeckWithSideboard, Game, _native, play, random_agent, simulate, types

GREEN = {"Forest": 17, "Runeclaw Bear": 12, "Centaur Courser": 11}
RED = "17 Mountain\n12 Goblin Piker  # not a bear\n\n11 Hill Giant\n"


def test_python_agents_play_a_whole_game() -> None:
    for seed in range(5):
        game = Game([GREEN, RED], seed=seed, check_invariants=True)
        outcome = play(game, [random_agent(1), random_agent(2)])
        assert outcome.aborted is None
        assert game.decision is None
        assert game.outcome == outcome
        again = play(Game([GREEN, RED], seed=seed), [random_agent(1), random_agent(2)])
        assert again == outcome


def test_built_in_agents() -> None:
    """Each can play against each, and the heuristic one plays much better than a random one."""
    for agent in mtg_sim.BUILT_IN_AGENTS:
        game = Game([GREEN, RED], seed=1)
        while (d := game.decision) is not None and game.observe(0).turn < 4:
            game.submit(game.suggest(agent, seed=d.decider))
    games = simulate([GREEN, RED], games=40, seed=2, agents=["Heuristic", "Random"])
    assert sum(g.winner == 0 for g in games) >= 38
    games = simulate([GREEN, RED], games=10, seed=2, agents=["Heuristic", "Idle"])
    assert all(g.winner == 0 and g.life[0] == 20 for g in games)
    with pytest.raises(ValueError, match="unknown agents"):
        simulate([GREEN, RED], games=1, agents="Perfect")


def test_a_game_goes_on_when_somebody_has_lost() -> None:
    """With three players, two have lost before the last one wins (CR 800.4, 104.2a)."""
    for seed in range(3):
        game = Game([GREEN, RED, GREEN], seed=seed, check_invariants=True)
        assert len(game.observe(2).players) == 3
        game.concede(1)
        assert game.outcome is None
        outcome = play(game, [random_agent(n) for n in range(3)])
        assert outcome.winner in (0, 2)
        assert outcome.lost[1] == "Conceded"
        assert [reason is None for reason in outcome.lost].count(True) == 1


def test_limited_range() -> None:
    """Who is within range, and one defending player at a time (CR 801.2, 507.1)."""
    game = Game([GREEN] * 4, seed=2, first=0, ranges=[1], attacks="One")
    view = game.observe(2)
    assert [p.reach for p in view.players] == [(0, 1, 3), (0, 1, 2), (1, 2, 3), (0, 2, 3)]
    assert view.defending is None
    defending = set()
    agents = [random_agent(n) for n in range(4)]
    while (d := game.decision) is not None:
        view = game.observe(d.decider)
        if view.defending is not None:
            defending.add((view.active, view.defending))
            assert view.defending in view.players[view.active].reach
        game.submit(agents[d.decider](view))
    assert len(defending) > 4


def test_commanders() -> None:
    """Commanders begin in the command zone, and everybody sees them (CR 903.6, 903.7)."""
    piper = DeckWithSideboard(GREEN, commanders=[("The Prismatic Piper", "Green")])
    wilson = DeckWithSideboard(GREEN, commanders=["Wilson, Refined Grizzly", "Raised by Giants"])
    game = Game([piper, wilson], seed=3, first=0, commander="Commander")
    view = game.observe(1)
    assert [p.life for p in view.players] == [40, 40]
    assert len(view.command) == 3 and all(o.commander for o in view.command)
    assert [c.name for c in view.players[1].commanders] == [
        "Wilson, Refined Grizzly",
        "Raised by Giants",
    ]
    agents = [random_agent(5), random_agent(6)]
    play(game, agents)
    assert sum(c.casts for p in game.observe(0).players for c in p.commanders) > 0
    assert Game([piper, wilson], first=0, commander="Brawl").observe(0).players[0].life == 25
    with pytest.raises(ValueError, match="only in Commander games"):
        Game([piper, wilson])
    with pytest.raises(ValueError, match="more than two"):
        Game([DeckWithSideboard(GREEN, commanders=["Memnite"] * 3)] * 2, commander="Brawl")


def test_deck_problems() -> None:
    """The rules for making decks (CR 100.2a, 100.2b, 903.5)."""
    assert mtg_sim.deck_problems({"Forest": 56, "Runeclaw Bear": 4}, "Constructed") == []
    assert (
        mtg_sim.deck_problems(GREEN, "Limited", pool="12 Runeclaw Bear\n11 Centaur Courser") == []
    )
    assert len(mtg_sim.deck_problems(GREEN, "Constructed")) == 3
    deck = DeckWithSideboard({"Mountain": 99}, commanders=["Wilson, Refined Grizzly"])
    assert mtg_sim.deck_problems(deck, "Commander") == ["Mountain is Red, and the commander isn't"]
    drafted = DeckWithSideboard("60 Island", commanders=[("The Prismatic Piper", "Blue")])
    problems = mtg_sim.deck_problems(drafted, "CommanderDraft", boosters=["CommanderLegends"])
    assert problems == []


def test_grand_melee() -> None:
    """Several turns go on at the same time (CR 807.4)."""
    game = Game([GREEN] * 8, seed=1, first=0, turn_markers=True, ranges=[1], attacks="Left")
    while (d := game.decision) is not None and d.reason == "Mulligan":
        game.submit(types.YesNo(False))
    view = game.observe(0)
    assert (view.marker, view.active) == (1, 0)
    [other] = view.other_turns
    assert (other.marker, other.player, other.waits) == (2, 4, False)
    assert not other.stack and not other.combat


def test_teams() -> None:
    """A team wins and loses together (CR 102.3, 104.2c, 809.2)."""
    options = mtg_sim.team_options("Emperor", [3, 3])
    assert options["teams"] == [0, 0, 0, 1, 1, 1]
    assert options["ranges"] == [1, 2, 1, 1, 2, 1]
    game = Game([GREEN] * 6, seed=1, **options)
    view = game.observe(0)
    assert [p.team for p in view.players] == options["teams"]
    assert [p.emperor for p in view.players] == [False, True, False] * 2
    assert [len(p.hand) for p in view.players] == [7, 7, 7, 0, 0, 0]
    game.concede(4)
    assert game.outcome is not None
    assert game.outcome.winners == (0, 1, 2)
    assert game.outcome.winner is None and not game.outcome.draw
    game = Game([GREEN] * 4, seed=1, first=2, **mtg_sim.team_options("TwoHeadedGiant", [2, 2]))
    view = game.observe(0)
    assert view.active == 2
    assert [p.life for p in view.players] == [30] * 4
    game.concede(3)
    assert game.outcome is not None and game.outcome.winners == (0, 1)
    with pytest.raises(ValueError, match="at least three"):
        mtg_sim.team_options("Emperor", [2, 2])


def test_casual_variants() -> None:
    """Vanguards, schemes, and conspiracies (CR 902, 904, 905.4)."""
    vanguards, schemes = mtg_sim.vanguard_names(), mtg_sim.scheme_names()
    conspiracies = mtg_sim.conspiracy_names()
    assert "Gerrard" in vanguards and "Power Play" in conspiracies
    assert not {*vanguards, *schemes, *conspiracies} & set(mtg_sim.card_names())

    game = Game([mtg_sim.DeckWithSideboard(GREEN, vanguard="Gerrard"), GREEN], first=1)
    view = game.observe(1)
    [card] = view.command
    assert (card.name, card.life_modifier, card.hand_modifier) == ("Gerrard", 0, -4)
    assert [p.hand_size for p in view.players] == [3, 7]

    villain = mtg_sim.DeckWithSideboard(
        GREEN, dict.fromkeys(conspiracies, 1), schemes=dict.fromkeys(schemes, 2)
    )
    decks: list[mtg_sim.Deck] = [villain, GREEN, GREEN]
    seen: set[str] = set()
    choose = random_agent(5)
    for options in (
        mtg_sim.team_options("Archenemy", [1, 2]),
        mtg_sim.team_options("SupervillainRumble", [1, 1, 1]),
    ):
        game = Game(decks, seed=3, first=0, check_invariants=True, **options)
        assert game.decision is not None and game.decision.reason == "Conspiracies"
        assert game.observe(0).players[0].scheme_deck_size == 2 * len(schemes)
        seen.clear()
        while game.outcome is None:
            assert game.decision is not None
            view = game.observe(game.decision.player)
            seen.update(t for card in view.command for t in card.types)
            game.submit(choose(view))
        assert seen == {"Scheme", "Conspiracy"}
    commander = mtg_sim.team_options("ArchenemyCommander", [1, 2])
    assert commander["commander"] == "Commander"
    assert [p.life for p in Game([GREEN] * 3, **commander).observe(0).players] == [60] * 3
    for sizes in [2, 2], [1]:
        with pytest.raises(ValueError, match="one archenemy"):
            mtg_sim.team_options("Archenemy", sizes)
    with pytest.raises(ValueError):
        Game([villain, GREEN])


def test_planechase() -> None:
    """A planar deck for each player, or one for all (CR 901)."""
    names = mtg_sim.planar_names()
    assert {"Panopticon", "Mutual Epiphany"} <= set(names)
    assert not set(names) & set(mtg_sim.card_names())

    def traveler(share: int) -> mtg_sim.DeckWithSideboard:
        return mtg_sim.DeckWithSideboard(GREEN, planes=dict.fromkeys(names[share::3], 1))

    decks: list[mtg_sim.Deck] = [traveler(i) for i in range(3)]
    size = sum(len(names[i::3]) for i in range(3))
    choose = random_agent(7)
    for option, deck_size in ("Each", len(names[::3])), ("One", size):
        game = Game(decks, seed=4, check_invariants=True, planechase=option)
        assert game.observe(1).players[0].planar_deck_size == deck_size
        seen: set[str] = set()
        rolls = 0
        while game.outcome is None:
            assert game.decision is not None
            view = game.observe(game.decision.player)
            seen.update(card.name for card in view.command)
            rolls = max(rolls, *(p.planar_rolls for p in view.players))
            game.submit(choose(view))
        assert len(seen & set(names)) > 1 and rolls > 0
    with pytest.raises(ValueError):
        Game([decks[0], GREEN], planechase="Each")
    with pytest.raises(ValueError):
        Game([decks[0], GREEN])


def test_ante_and_drafts() -> None:
    """Cards for ante (CR 407), and what was noted or set aside in a draft (CR 607.2n, 905.2b)."""
    names = mtg_sim.ante_names()
    assert "Jeweled Bird" in names and not set(names) & set(mtg_sim.card_names())
    lands = dict.fromkeys(("Swamp", "Forest", "Mountain", "Island"), 8)
    drafted = mtg_sim.DeckWithSideboard(
        lands | dict.fromkeys(names, 1) | {"Arcane Savant": 1, "Lurking Automaton": 1},
        "2 Divination",
        notes={"Lurking Automaton": [3, 5], "Regicide": ["Red"]},
    )
    with pytest.raises(ValueError, match="ante"):
        Game([drafted, GREEN])
    game = Game([drafted, GREEN], ante=True, first=0, seed=2, check_invariants=True)
    assert game.decision is not None and game.decision.reason == "RevealFromDeck"
    view = game.observe(1)
    assert view.players[0].notes == (
        ("Lurking Automaton", 3),
        ("Lurking Automaton", 5),
        ("Regicide", "Red"),
    )
    choose = random_agent(3)
    while game.outcome is None:
        assert game.decision is not None
        view = game.observe(game.decision.player)
        game.submit(choose(view))
    # The winner owns the ante.
    owners = {card.owner for card in game.observe(0).ante}
    assert owners == {game.outcome.winner}


def test_types_match_the_engine() -> None:
    assert set(get_args(types.Reason)) == set(_native.variants("Reason"))
    assert len(get_args(types.Choice)) == len(_native.variants("Choice"))
    assert len(get_args(types.Kind)) == len(_native.variants("Kind"))


def test_python_understands_every_card() -> None:
    """Games with all cards never show Python something it can't read."""
    names = mtg_sim.card_names()
    lands = ["Mountain", "Island", "City of Brass", "Plains", "Swamp"]
    main = dict.fromkeys(names, 1) | dict.fromkeys(lands, len(names) // 12)
    attractions = dict.fromkeys(mtg_sim.attraction_names(), 1)
    assert attractions and not attractions.keys() & main.keys()
    deck = mtg_sim.DeckWithSideboard(main, "", attractions, mtg_sim.sticker_sheet_names())
    seen: set[str] = set()
    choose = random_agent(1)

    def agent(view: mtg_sim.Observation) -> types.Answer:
        assert view.decision is not None
        if isinstance(view.decision.kind, types.ChooseOne):
            seen.update(type(o).__name__ for o in view.decision.kind.options)
        return choose(view)

    for seed in range(10):
        play(Game([deck, deck], seed=seed, auto_forced=False), [agent, agent])
    assert len(seen) > 12


def test_observation_hides_the_opponents_cards() -> None:
    game = Game([GREEN, RED], seed=3, first=0)
    mine = game.observe(0)
    assert mine.decision is not None and mine.decision.reason == "Mulligan"
    assert len(mine.players[0].hand) == 7
    assert {c.name for c in mine.players[0].hand} <= set(GREEN)
    assert mine.players[1].hand == () and mine.players[1].hand_size == 7
    assert game.observe(1).decision is None
    # A sampled game keeps what player 0 sees but shuffles what they don't.
    others = {game.sample(0, seed).observe(1).players[1].hand for seed in range(5)}
    assert len(others) > 1
    assert all(game.sample(0, seed).observe(0) == mine for seed in range(5))


def test_illegal_answers_change_nothing() -> None:
    game = Game([GREEN, RED], first=0)
    before = game.state_hash
    wrong: list[types.Answer] = [types.Choose(0), types.Select((1,)), types.Attack({})]
    for bad in wrong:
        with pytest.raises(ValueError):
            game.submit(bad)
    assert game.state_hash == before
    game.submit(types.YesNo(False))
    assert game.state_hash != before


def test_copy_and_save() -> None:
    game = Game([GREEN, RED], seed=7)
    for _ in range(60):
        game.submit(game.suggest(seed=5))
    twin, loaded = game.copy(), Game.load(game.save())
    assert twin.state_hash == loaded.state_hash == game.state_hash
    answer = game.suggest(seed=9)
    for g in (game, twin, loaded):
        g.submit(answer)
    assert twin.state_hash == loaded.state_hash == game.state_hash


def test_building_an_answer_in_steps() -> None:
    game = Game([GREEN, RED], first=1)
    assert game.next_picks() == ["Yes", "No"]
    assert game.next_picks([1]) == types.YesNo(False)
    for bad in ([2], [0, 0]):
        with pytest.raises(ValueError):
            game.next_picks(bad)


def test_combat_answers() -> None:
    deck = {"Mountain": 20, "Forest": 14, "Boggart Brute": 9, "Juggernaut": 8, "Memnite": 9}
    choose = random_agent(3)
    attacks = blocks = 0

    def agent(view: types.Observation) -> types.Answer:
        nonlocal attacks, blocks
        assert view.decision is not None
        answer = choose(view)
        assert view.decision.allows(answer)
        kind = view.decision.kind
        if isinstance(kind, types.DeclareAttackers):
            assert isinstance(answer, types.Attack)
            assert set(kind.options) >= set(answer.attackers)
            # A legal answer obeys as many requirements as possible.
            assert view.decision.allows(types.Attack({})) == (kind.needed == 0)
            attacks += 1
        if isinstance(kind, types.DeclareBlockers):
            assert isinstance(answer, types.Block)
            assert set(kind.options) >= set(answer.blocks)
            blocks += 1
        return answer

    for seed in range(5):
        play(Game([deck, deck], seed=seed, auto_forced=False), [agent, agent])
    assert attacks and blocks


def test_simulate_is_reproducible() -> None:
    one = simulate([GREEN, RED], games=60, seed=4, threads=1)
    assert one == simulate([GREEN, RED], games=60, seed=4)
    assert one[:20] == simulate([GREEN, RED], games=20, seed=4)
    assert [r.first for r in one] == [0, 1] * 30
    assert one != simulate([GREEN, RED], games=60, seed=5)
    assert {r.first for r in simulate([GREEN, RED], games=60, alternate_first=False)} == {0, 1}


def test_simulate_with_checks() -> None:
    results = simulate([GREEN, RED], games=50, check=20)
    assert results == simulate([GREEN, RED], games=50)


def test_simulate_releases_the_gil() -> None:
    ticks = 0
    done = threading.Event()

    def work() -> None:
        simulate([GREEN, RED], games=100, threads=2, check=100)
        done.set()

    worker = threading.Thread(target=work)
    worker.start()
    while not done.is_set():
        time.sleep(0.001)
        ticks += 1
    worker.join()
    assert ticks > 5


def test_sideboards() -> None:
    deck = mtg_sim.DeckWithSideboard({"Forest": 40}, "2 Shock\n1 Living Wish")
    view = Game([deck, GREEN]).observe(0)
    assert sorted(c.name for c in view.players[0].sideboard) == ["Living Wish", "Shock", "Shock"]
    assert view.players[1].sideboard == ()
    results = simulate([deck, deck], games=4, check=10)
    assert len(results) == 4


def test_attractions() -> None:
    rides = "1 Fortune Teller (2 4 6)\n1 Trash Bin\n1 Clown Extruder"
    deck = mtg_sim.DeckWithSideboard({"Swamp": 40}, "", rides)
    view = Game([deck, GREEN]).observe(1)
    assert [p.attraction_deck_size for p in view.players] == [3, 0]
    with pytest.raises(ValueError, match="unknown card"):
        Game([mtg_sim.DeckWithSideboard(GREEN, "", "1 Trash Bin (1 2)"), GREEN])


def test_stickers() -> None:
    sheets = mtg_sim.sticker_sheet_names()
    assert "Ancestral Hot Dog Minotaur" in sheets
    deck = mtg_sim.DeckWithSideboard({"Swamp": 20, "Ticketomaton": 20}, "", stickers=sheets)
    seen: set[str] = set()
    choose = random_agent(3)

    def agent(view: mtg_sim.Observation) -> types.Answer:
        stickers = view.players[0].stickers
        assert len(stickers) == 30 and len({s.sheet for s in stickers}) == 3
        assert view.players[1].stickers == ()
        seen.update(s.kind for s in stickers if s.on is not None)
        for s in stickers:
            assert (s.word is not None) == (s.kind == "Name")
            assert (s.power is not None) == (s.kind == "PowerToughness")
        return choose(view)

    for seed in range(5):
        play(Game([deck, GREEN], seed=seed), [agent, agent])
    assert {"Name", "Art"} <= seen
    with pytest.raises(ValueError, match="unknown sticker sheet"):
        Game([mtg_sim.DeckWithSideboard(GREEN, "", stickers=["Hot Dog"]), GREEN])


def test_piles() -> None:
    deck = {"Island": 24, "Fact or Fiction": 36}
    choose = random_agent(4)
    seen: list[tuple[int, ...]] = []

    def agent(view: mtg_sim.Observation) -> types.Answer:
        d = view.decision
        assert d is not None
        if d.reason == "ChoosePile":
            one, two = view.piles
            # The top five cards, or all of a smaller library.
            me = view.players[d.player]
            assert len(one) + len(two) == min(5, me.library_size) and not set(one) & set(two)
            known = {c.id for c in me.library.values()}
            assert set(one + two) <= known
            seen.append(one)
        else:
            assert view.piles == ()
        return choose(view)

    for seed in range(5):
        play(Game([deck, deck], seed=seed), [agent, agent])
    assert seen


def test_sectors() -> None:
    deck = {"City of Brass": 24, "Space Beleren": 12, "Memnite": 24}
    choose = random_agent(5)
    asked = 0
    seen: set[str | None] = set()

    def agent(view: mtg_sim.Observation) -> types.Answer:
        nonlocal asked
        d = view.decision
        assert d is not None
        seen.update(c.sector for c in view.battlefield)
        if d.reason == "AssignSector":
            assert isinstance(d.kind, types.ChooseOne)
            assert [o.sector for o in d.kind.options if isinstance(o, types.ChooseSector)] == [
                "Alpha",
                "Beta",
                "Gamma",
            ]
            asked += 1
        return choose(view)

    for seed in range(15):
        # City of Brass hurts.
        play(Game([deck, deck], seed=seed, starting_life=100), [agent, agent])
    assert asked and seen == {None, "Alpha", "Beta", "Gamma"}


def test_permissions() -> None:
    # City of Brass hurts. Wilds are put into the graveyard, and two angels let them be played.
    deck = {"City of Brass": 24, "Evolving Wilds": 12, "Serra Paragon": 24}
    choose = random_agent(6)
    asked = 0

    def agent(view: mtg_sim.Observation) -> types.Answer:
        nonlocal asked
        d = view.decision
        assert d is not None
        if d.reason == "Permission":
            assert isinstance(d.kind, types.ChooseOne)
            names = {c.id: c.name for c in view.battlefield}
            of = [o.source for o in d.kind.options if isinstance(o, types.UsePermission)]
            assert len(of) > 1 and {names[o] for o in of} == {"Serra Paragon"}
            asked += 1
        if d.reason == "Priority" and isinstance(d.kind, types.ChooseOne):
            # Tapping lands for nothing would leave too little for angels.
            wilds = {c.id for c in view.battlefield if c.name == "Evolving Wilds"}
            for i, o in enumerate(d.kind.options):
                if (
                    isinstance(o, types.PlayLand | types.Cast)
                    or isinstance(o, types.Activate)
                    and o.source in wilds
                ):
                    return types.Choose(i)
            return types.Choose(d.kind.options.index(types.Pass()))
        return choose(view)

    for seed in range(5):
        play(Game([deck, deck], seed=seed, starting_life=100), [agent, agent])
    assert asked


def test_circled_colors() -> None:
    assert "Cryptic Spires (W U)" in mtg_sim.card_names()
    Game([{"Cryptic Spires (B G)": 60}, GREEN])
    with pytest.raises(ValueError, match="Cryptic Spires"):
        Game([{"Cryptic Spires": 60}, GREEN])


def test_mistakes_are_reported() -> None:
    with pytest.raises(ValueError, match="unknown card"):
        Game([{"Black Lotuss": 1}, GREEN])
    with pytest.raises(TypeError, match="unknown options"):
        Game([GREEN, GREEN], starting_live=3)
    with pytest.raises(ValueError, match="unknown agents"):
        simulate([GREEN, RED], games=1, agents="Perfect")
    for players in (1, 17):
        with pytest.raises(ValueError, match="2 to 16 players"):
            Game([GREEN] * players)
    with pytest.raises(ValueError, match="count"):
        mtg_sim.parse_decklist("Forest")


def test_options_and_conceding() -> None:
    game = Game([GREEN, RED], first=0, starting_life=7, hand_size=3, record_log=True)
    view = game.observe(1)
    assert (view.players[0].life, view.players[0].hand_size) == (7, 3)
    assert game.log
    game.concede(0)
    assert game.outcome is not None
    assert (game.outcome.winner, game.outcome.lost) == (1, ("Conceded", None))
