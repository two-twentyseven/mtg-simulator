"""Two decks against each other, and how much going first is worth.

uv run python python/examples/head_to_head.py --games 4000

With pandas installed, --csv FILE writes a row for each game.
"""

import argparse

from mtg_sim import simulate

WHITE = {
    "Plains": 17,
    "Savannah Lions": 11,
    "White Knight": 8,
    "Serra Angel": 4,
}
GREEN = {
    "Forest": 17,
    "Llanowar Elves": 3,
    "Runeclaw Bear": 7,
    "Centaur Courser": 6,
    "Rumbling Baloth": 4,
    "Craw Wurm": 3,
}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--games", type=int, default=4000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--agent", default="Heuristic")
    ap.add_argument("--csv")
    args = ap.parse_args()

    # Each deck goes first in every other game.
    results = simulate([WHITE, GREEN], games=args.games, seed=args.seed, agents=args.agent)
    print(f"white wins            {results.win_rate(0)}")
    print(f"  going first         {results.win_rate(0, first=True)}")
    print(f"  going second        {results.win_rate(0, first=False)}")
    print(f"whoever goes first    {results.first_player_wins()}")
    print(f"length in turns       {results.mean(lambda g: g.turns)}")
    print(f"These are win rates as piloted by the agent {args.agent!r}, not of perfect play.")
    if args.csv:
        results.to_frame("games").to_csv(args.csv, index=False)


if __name__ == "__main__":
    main()
