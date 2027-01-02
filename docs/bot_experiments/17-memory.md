# Experiment 17: a network that remembers what the opponent did

2 January 2027, night. Rung 2. Written before the runs began.

**Why:** on both rungs, self-play levels off, and how networks treat open mana is a habit that differs from run to run ([experiment 15](15-small-steps.md)). Of the past, a network sees only how much mana the
opponent left at the end of their last turn, and how often. But [experiment 6](6-habits.md) says that what they did and didn't do gives away much of their hand: forecasts of a trick
improve from 0.43 to 0.26. So it may lack what it needs to do better.

**What's new:** the part `memory` (`crates/bot/src/memory.rs`), 14 numbers that everybody at the table could write down: whether they played a land in their last turn, mana left unused, chances to
use a trick that they let pass, turns since their last spell, spells cast in my turn or in a fight, how often they attack, whether they attack into something bigger. A trained network gets it with weights of 0, so that it
plays as before until it learns to use it. It costs no time that shows (600 games in 8 seconds with and without).

**Method:** two pairs of runs from the champion (round 575 of experiment 15), 120 minutes each, seeds 171 and 172, two threads each: `memory` with `--parts facts,memory`, `plain` without. Rate 0.0003, 400 pairs, rest as before.
Both runs of a pair go at the same time. The second pair begins when the attackers of experiment 16 are done.

**Decided beforehand:**

- **It works if** `memory` wins 53% or more against `plain` of the same pair, on average over both pairs, 4,800 games for each pair, and both are above 50%. Then it stays.
- Between 51 and 53%: it stays, since it costs nothing, but the limit isn't there.
- Below: it goes, and the next idea is that the network has to be made to guess the hand, as a second task besides who wins.
- Looked at besides, without deciding anything: twins and controls, and the puzzles.

## Results

**Done: no.** 2,400 games in each cell, 4,800 for `memory` against `plain`:

| Seed | `memory` against `plain` | `memory` against the champion | `plain` against the champion | `memory`, `plain` against `heuristic` |
|---|---|---|---|---|
| 171 | 50.2% ±0.9 | 49.8% ±1.2 | 49.6% ±1.1 | 73.0%, 72.1% |
| 172 | 50.0% ±0.8 | 48.7% ±1.1 | 48.5% ±1.2 | 72.4%, 73.2% |

- **On average 50.1%.** By the rule above it goes: new networks don't get it. The code stays, switched off.
- It fits what [experiment 18](18-guess.md) found: even a network that learns nothing but guessing the hand hardly gains from these numbers.
- **All four are no better than the champion they began from,** after two hours. With the normal rate, the champion has reached its level.

Besides, without deciding anything:

| | Twins, controls | Puzzles, points lost |
|---|---|---|
| `memory` 171, 172 | 7 and 5, 7 and 5 | 13.4, 11.7 |
| `plain` 171, 172 | 7 and 3, 7 and 5 | 24.0, 19.2 |

Both with memory lose fewer points in the puzzles. But those positions have no past to remember, and equal networks differ widely there, so this may well be luck.
