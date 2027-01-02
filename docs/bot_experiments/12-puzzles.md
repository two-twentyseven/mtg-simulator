# The puzzles of rung 1, with the networks

1 January 2027. **Not passed:** 15 to 21 points lost on average, 3 were allowed.

**Method:** `mtg-bot tiny PILOT TIMES`. In each situation of the four tiny games the pilot is asked 50 times what it does. Then it is worked out exactly how much a perfect opponent,
who knows how the pilot plays but not its cards, wins more than against the best play. In points of winning chance, for player 0 and player 1. Once everything is known, both
play on without a mistake, which flatters every pilot.

| Pilot | bluff | open mana | stay home | hidden card | Average |
|---|---|---|---|---|---|
| champion (facts, seed 93) | 4, 20 | 0, 3 | 0, 40 | 50, 5 | **15.3** |
| facts, seed 92 | 5, 20 | 0, 0 | 43, 35 | 50, 0 | 19.2 |
| varied opponents (experiment 11) | 23, 30 | 0, 18 | 0, 40 | 50, 0 | 20.1 |
| night 1, round 2800 | 1, 7 | 0, 45 | 30, 36 | 50, 0 | 21.1 |
| `heuristic` (20 times) | 30, 0 | 0, 50 | 0, 40 | 50, 0 | 21.3 |
| at random (30 times) | 29, 54 | 18, 43 | 51, 40 | 49, 12 | 36.8 |

Bot 4, with the search, wasn't finished after nine minutes and has no result.

- **The champion bluffs, but not by measure.** In "bluff" it attacks with the Bear every time, with the trick in hand and without it. Right would be always with it and 58% of the time without it.
  `heuristic` loses 30 points there.
- **"Hidden card" beats all of them:** they play out a card that they should keep back, or stay home when they should attack.
- **How far to trust this:** one wrong habit in one position can cost 50 points, because a perfect opponent aims at just that. Such endgames, with one or two lands and hardly a library, are
  rare in training, and the networks differ a lot from puzzle to puzzle. So it shows that they haven't worked out the principle, not how much it costs in ordinary games.
