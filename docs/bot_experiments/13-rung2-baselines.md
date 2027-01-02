# Baselines for rung 2, and experiment 13: does rung 1 help there?

1 January 2027. Measured before any development, as the [ladder](../bot_outline/6-ladder.md) asks. The five decks are in `crates/bot/decks/answers`: those of rung 1, and blue with
counterspells, black with removal, red with burn.

## Baselines

1,200 games each (±1.3 to 2.9), 200 with the search against `heuristic`, 150 with it against the champion.

| | Wins | black | blue | green | red | white |
|---|---|---|---|---|---|---|
| `holds` against `heuristic` | 46.8% | 36% | 59% | 41% | 54% | 46% |
| `never` against `heuristic` | 43.2% | 36% | 52% | 40% | 45% | 44% |
| `always` against `heuristic` | 42.4% | 40% | 38% | 52% | 48% | 34% |
| `search:30,attacks,blocks` against `heuristic` | 70.0% ±4.8 | 65% | 67% | 91% | 60% | 77% |
| champion of rung 1 against `heuristic` | **35.1%** | 15% | 15% | 77% | 14% | 54% |
| champion of rung 1 against `holds` | 41.9% | 21% | 21% | 80% | 15% | 66% |
| champion of rung 1 against `search:30,attacks,blocks` | 30.7% ±7.6 | 15% | 13% | 89% | 0% | 40% |

- **What the champion learned doesn't carry over to cards it has never played.** With its own two decks it still wins 77% and 54% against `heuristic`, with the three new ones about 15%.
  It can read a card's definition, but with only two decks in training it never had a reason to.
- **The search carries over:** 70% against `heuristic`, as on rung 1 (there 71 to 78% for the searches of experiment 3).

## Experiment 13: does it at least learn faster?

**Done: yes, by more than the 2 points asked for.** Two runs of 120 minutes on the five decks, two threads each, with the settings of night 1 and facts: `champion` begins as the champion of rung 1, `new` as a copy of
`heuristic` (20 rounds). Both are tested at 30, 60, 90, and 120 minutes against `heuristic` and each other, 2,400 games each.

**Before it began:** `champion` starts far behind. If it leads at 120 minutes by 2 points or more, rung 1 taught something general. If it is behind by as much, later rungs should begin afresh.

| Minutes | `champion` against `heuristic` | `new` against `heuristic` | `champion` against `new` |
|---|---|---|---|
| 30 | 59.2% ±1.8 | 59.1% ±1.5 | 57.1% ±1.8 |
| 60 | 64.2% ±1.7 | 62.1% ±1.6 | 60.5% ±1.6 |
| 90 | 67.1% ±1.6 | 62.2% ±1.6 | 59.8% ±1.5 |
| 120 | **67.2% ±1.6** | 64.5% ±1.6 | **57.8% ±1.5** |

`champion` against `new` at 120 minutes, by the deck that `champion` plays: green 77%, black 63%, blue 56%, white 50%, red 44%.

- **Rung 1 is a good beginning.** After half an hour `champion` has made up its lack of experience with the new decks, and it stays ahead.
- **How much of that is general is less clear.** The largest lead is with green, which it knew. With the three new decks it averages 54%, still ahead, but also because half of the
  opponents' decks are new to it and the others aren't. A single pair of runs, and equal runs differ by about 3 points.
- **The lead shrinks** from 60.5% to 57.8%, so `new` may catch up in a longer run.
- Both still improve at the end, so two hours are too short for this rung.
