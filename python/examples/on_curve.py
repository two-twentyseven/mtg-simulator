"""How likely can you cast a spell on curve? With real color requirements and lands that enter tapped.

uv run python python/examples/on_curve.py --games 4000

The spell is in the opening hand with six random cards, and there are no mulligans. Going first, it
is on curve if it is cast in the turn whose number is its mana value. For decks with basic lands only,
the exact chance is there too. For lands that enter tapped, it depends on when they are played, which
the heuristic player decides here.
"""

import argparse
from itertools import product
from math import comb

from mtg_sim import Position, Side, share, simulate

#: A spell, its mana value, and how much white and green mana it needs.
SPELLS = [
    ("Savannah Lions", 1, 1, 0),
    ("White Knight", 2, 2, 0),
    ("Watchwolf", 2, 1, 1),
    ("Serra Angel", 5, 2, 0),
]
DECK = 40
LANDS = 17


def exact(plains: int, forests: int, value: int, white: int, green: int) -> float:
    """The chance that the right lands are among the cards seen, if all lands enter untapped.

    That they came late doesn't matter: one is played in each turn, so there are enough in play if
    in each turn there was one to play."""
    # Follow the number of lands of each kind, and whether a land could be played every turn.
    total, first = DECK - 1, 6
    others = total - plains - forests
    now: dict[tuple[int, int], float] = {}
    for w, g in product(range(first + 1), repeat=2):
        if w + g <= first:
            ways = comb(plains, w) * comb(forests, g) * comb(others, first - w - g)
            now[w, g] = ways / comb(total, first)
    for turn in range(1, value + 1):
        if turn > 1:
            after: dict[tuple[int, int], float] = {}
            left = total - first - (turn - 2)
            for (w, g), p in now.items():
                chances = ((plains - w) / left, (forests - g) / left)
                for state, q in (((w + 1, g), chances[0]), ((w, g + 1), chances[1])):
                    after[state] = after.get(state, 0.0) + p * q
                after[w, g] = after.get((w, g), 0.0) + p * (1 - sum(chances))
            now = after
        now = {(w, g): p for (w, g), p in now.items() if w + g >= turn}
    return sum(p for (w, g), p in now.items() if w >= white and g >= green)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--games", type=int, default=4000)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()

    print("spell           Plains Forest tapped  on curve                                    exact")
    for name, value, white, green in SPELLS:
        for tapped in (0, 4, 8):
            plains = (LANDS - tapped + 1) // 2
            forests = LANDS - tapped - plains
            # What else is in the deck costs too much to get in the way.
            library = {
                "Plains": plains,
                "Forest": forests,
                "Cryptic Spires (W G)": tapped,
                "Craw Wurm": DECK - 1 - LANDS,
            }
            me = Side(hand=[name], random_hand=6, library={c: n for c, n in library.items() if n})
            start = Position([me, Side(library={"Forest": DECK})], turn=1)
            results = simulate(
                start,
                games=args.games,
                seed=args.seed,
                agents=["Heuristic", "Idle"],
                record=["plays"],
            )
            p = results.plays
            cast = {
                game
                for game, card, turn in zip(p["game"], p["card"], p["own_turn"], strict=True)
                if card == name and turn <= value
            }
            found = share(len(cast), len(results))
            known = "" if tapped else f"{exact(plains, forests, value, white, green):.1%}"
            print(f"{name:15} {plains:6} {forests:6} {tapped:6}  {found!s:43} {known}")


if __name__ == "__main__":
    main()
