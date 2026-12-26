"""How often do you get stuck on lands? Simulated, and checked against exact values.

uv run python python/examples/mana_screw.py --games 8000

For decks with 15 to 18 lands of 40 cards, this counts how often a player has fewer than four lands on
the battlefield in their fourth turn. The heuristic player keeps hands with two to five lands and
plays a land in each turn if it can, so the exact chance follows from drawing cards without putting
them back: the opening hand is hypergeometric, and so is every draw after it. Only games without
mulligans are counted.
"""

import argparse
from math import comb

from mtg_sim import share, simulate

DECK = 40
TURN = 4


def opening(lands: int, k: int) -> float:
    """The chance of exactly k lands in the first seven cards (hypergeometric)."""
    return comb(lands, k) * comb(DECK - lands, 7 - k) / comb(DECK, 7)


def stuck(lands: int, draws_first: bool) -> float:
    """The exact chance of fewer than TURN lands in play in that turn, for a hand that is kept."""
    # The chance of each number of lands (in hand, in play) after each turn.
    now = {(k, 0): opening(lands, k) for k in range(2, 6)}
    kept = sum(now.values())
    seen = 7
    for turn in range(1, TURN + 1):
        after: dict[tuple[int, int], float] = {}
        draws = turn > 1 or draws_first
        for (hand, play), p in now.items():
            land = (lands - hand - play) / (DECK - seen) if draws else 0.0
            for drawn, q in ((1, land), (0, 1 - land)):
                have = hand + drawn
                state = (have - 1, play + 1) if have else (0, play)
                after[state] = after.get(state, 0.0) + p * q
        now = after
        seen += draws
    return sum(p for (_, play), p in now.items() if play < TURN) / kept


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--games", type=int, default=8000)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()

    print(f"Fewer than {TURN} lands in play in turn {TURN}, in {DECK} cards:")
    print("lands  first?  simulated                                    exact  within")
    inside = []
    for lands in (15, 16, 17, 18):
        # Nothing in this deck can be cast before turn six, so nothing gets in the way.
        deck = {"Forest": lands, "Craw Wurm": DECK - lands}
        results = simulate(
            [deck, {"Forest": DECK}],
            games=args.games,
            seed=args.seed,
            agents=["Heuristic", "Idle"],
            record=["turns"],
        )
        t = results.turns
        in_play = {
            game: n
            for game, player, own, active, n in zip(
                t["game"], t["player"], t["own_turn"], t["active"], t["lands"], strict=True
            )
            if player == 0 and active == 0 and own == TURN
        }
        for first in (True, False):
            some = [g for g in results if (g.first == 0) == first and g.mulligans[0] == 0]
            found = share(sum(in_play[g.index] < TURN for g in some), len(some))
            exact = stuck(lands, draws_first=not first)
            inside.append(exact in found)
            print(f"{lands:5}  {first!s:6}  {found!s:43}  {exact:.1%}  {inside[-1]}")
    print(f"{sum(inside)} of {len(inside)} intervals contain the exact value; 95% are expected to.")


if __name__ == "__main__":
    main()
