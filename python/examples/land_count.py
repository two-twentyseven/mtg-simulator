"""Should this deck play 16, 17, or 18 lands? Win rates, as piloted by the heuristic player.

uv run python python/examples/land_count.py --games 4000

Each version plays the same games against the same opponent, with the same luck wherever the decks
are the same. So the difference between two versions is known better than either win rate.
"""

import argparse

from mtg_sim import compare

SPELLS = [
    "Llanowar Elves",
    "Runeclaw Bear",
    "Centaur Courser",
    "Rumbling Baloth",
    "Giant Spider",
    "Craw Wurm",
]
OPPONENT = {
    "Forest": 17,
    "Runeclaw Bear": 8,
    "Centaur Courser": 8,
    "Rumbling Baloth": 4,
    "Craw Wurm": 3,
}


def deck(lands: int) -> dict[str, int]:
    """40 cards with this many lands. The 24th spell is one more big creature, and the 22nd is cut
    from the Spiders."""
    counts = [3, 5, 5, 4, 3, 3]
    extra = 17 - lands
    counts[5 if extra > 0 else 4] += extra
    return {"Forest": lands, **dict(zip(SPELLS, counts, strict=True))}


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--games", type=int, default=4000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--agent", default="Heuristic")
    args = ap.parse_args()

    for lands in (16, 18):
        result = compare(
            deck(17), deck(lands), OPPONENT, games=args.games, seed=args.seed, agents=args.agent
        )
        if lands == 16:
            print(f"17 lands win {result.old_rate}")
        print(f"{lands} lands win {result.new_rate}")
        d = result.difference
        print(f"  {d.value:+.1%} against 17 lands ({d.low:+.1%} to {d.high:+.1%})")
    print(f"These are win rates as piloted by the agent {args.agent!r}, not of perfect play.")


if __name__ == "__main__":
    main()
