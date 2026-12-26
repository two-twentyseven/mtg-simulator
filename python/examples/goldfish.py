"""In which turn does a deck win if nobody stops it? A goldfish kill-turn distribution.

uv run python python/examples/goldfish.py --games 5000
"""

import argparse
from collections import Counter

from mtg_sim import mean, simulate

DECKS = {
    "red": {"Mountain": 20, "Raging Goblin": 12, "Goblin Piker": 12, "Lightning Bolt": 16},
    "green": {"Forest": 24, "Llanowar Elves": 8, "Centaur Courser": 16, "Craw Wurm": 12},
}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--games", type=int, default=5000)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()

    for name, deck in DECKS.items():
        # The opponent has nothing but lands and does nothing.
        results = simulate(
            [deck, {"Forest": 60}],
            games=args.games,
            seed=args.seed,
            agents=["Heuristic", "Idle"],
            record=["turns"],
        )
        t = results.turns
        # How many turns of its own the deck had begun when the game ended.
        mine = {
            game: own
            for game, player, own in zip(t["game"], t["player"], t["own_turn"], strict=True)
            if player == 0
        }
        kills = [mine[g.index] for g in results if g.winner == 0]
        print(f"{name}: wins in turn {mean(kills)}")
        so_far = 0
        for turn, n in sorted(Counter(kills).items()):
            so_far += n
            bar = "#" * round(60 * n / len(kills))
            print(
                f"  turn {turn:2}  {n / len(kills):6.1%}  by then {so_far / len(kills):6.1%}  {bar}"
            )
        if len(kills) < len(results):
            print(f"  no win in {len(results) - len(kills)} of {len(results)} games")


if __name__ == "__main__":
    main()
