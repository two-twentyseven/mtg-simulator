# Experiment 15: smaller steps at the end, and the search on five decks

1 January 2027, night. Rung 2. The criteria were written before any result.

`champion` of [experiment 14](14-rung2-night.md) had levelled off after four hours (51.1% ±0.8 against its snapshot of two hours before; the limit was 52%) and was stopped at round 1375.

**A. Smaller steps.** On rung 1 a third of the learning rate brought about 2 points at the end of a long run ([experiment 8](8-flat.md)). The same here: 120 minutes from round 1375
with `--top-rate 0.0001`, seed 151, everything else as before. **It is kept if** it wins 51% or more against round 1375 in 4,800 games and the lower end is above 50%.

**B. Does the search of bot 4 gain here, too?** `both:80,attacks,blocks,casts,2+0` on round 1375, against its twin, round 1300 of `new`, the champion of rung 1, and `heuristic`; 600 games each, and
the network alone against the same with 2,400. **The search counts as a gain if** it adds 3 points or more on average against the three that aren't its twin.

## A. Smaller steps: kept

The last snapshot, round 575 after 120 minutes, against round 1375: 51.9% ±1.2 and 52.2% ±1.1 with other cards, together **52.0% ±0.8** (4,800 games). Asked for were 51%.
Against round 1900 of `new` 51.2% ±1.3, against `heuristic` 74.5% ±1.5. It is the champion of rung 2 for now. About 2 points, as on rung 1.

## B. The search: not the gain that was asked for

Round 1375, 600 games with the search (12 to 13 ms for a decision), 2,400 alone:

| Opponent | Alone | With search | Gain |
|---|---|---|---|
| its twin | 50% | 55.7% ±2.4 | 5.7 |
| `new`, round 1300 | 50.4% ±1.3 | 54.0% ±2.6 | 3.6 |
| champion of rung 1 | 80.8% ±1.6 | 79.8% ±3.2 | -1.0 |
| `heuristic` | 72.9% ±1.5 | 76.8% ±2.9 | 3.9 |

**Against the three others 2.2 points on average, ±1.9; 3 were asked for.** So it probably helps a little, less than the 4.6 ±1.6 of rung 1. 

**Four turns ahead instead of two** (600 games each, 32 to 37 ms): twin 55.8% ±2.5, `new` 57.0% ±2.8, champion of rung 1 79.7% ±3.2, `heuristic` 77.3% ±3.0. Against the three others 3.3 points on average, ±1.9.
That is over the 3 that were asked for, but it is a second try, not clearly different from the 2.2 with two turns, and takes almost three times as long. Not settled.

## Where round 1375 stands, without the search

Not a verdict: the conditions for leaving the rung are for its final champion.

| | Result |
|---|---|
| at least 70% against each script (±1.5) | `heuristic` 72.9%, `holds` 77.8%, `always` 74.7%, `never` 80.3% |
| at least 55% against the champion of rung 1 | 80.8% ±1.6 |
| uses open mana (of 10 twins, of 10 controls) | 7 and 4. Champion of rung 1: 7 and 2. `new`, round 1300: 2 and 7 |
| puzzles, at most 3 points lost | 15.6. Champion of rung 1: 15.3. `new`: 16.9 |

- **`new` and `champion` are about equal in games, and opposite with open mana.** `new` mostly attacks into it, `champion` mostly stays home. So strength in games says little about this skill,
  and the two networks made up their own habits, each from its beginning.

## Against the playtester's "2027"

2 January 2027. The champion of rung 2 (round 575 of this experiment) against `search:80,answers,targets` ([BOT.md](../BOT.md), 26), on the five decks, 300 games each:

| | Wins | Milliseconds for a decision, its own and 2027's |
|---|---|---|
| the network alone | 61.7% ±4.9 | under 0.1, 25 |
| with the search, `both:80,attacks,blocks,casts,2+0` | 64.7% ±4.7 | 13, 25 |

The network in the playtester is another one, which learned from draft decks, and lost to "2027" with search (42.0%) with the decks there. This champion has only played five decks, so nothing follows for the playtester.
