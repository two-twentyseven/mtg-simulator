# Experiment 14: a long night on the five decks

Begun 1 January 2027, evening. The criteria were written while the first minutes of training ran, before any test.

**Question:** how far does self-play get on rung 2, and does a network that began afresh catch up with one that began as the champion of rung 1?
In [experiment 13](13-rung2-baselines.md) both still improved after two hours.

**Two runs side by side**, up to 10 hours each, 3 threads, `nice`. `champion` goes on from the last network of its run in experiment 13 (round 450), `new` from its own (round 400).
Everything else is as there: decks `crates/bot/decks/answers`, `--trace 0.9 --magnet 0.1 --top-rate 0.0003`, 400 pairs each round, seeds 141 and 142.
The learning rate and the optimizer's memory begin anew, so the first rounds may lose a little.

**Tested every two hours** with the snapshots of that time, on shuffles that training never saw: each against its own snapshot of two hours before (4,800 games),
against each other, and against `heuristic` (2,400 games each).

**Decided beforehand:**

- **Stop** a run when two hours bring less than 2 points against its own snapshot (below 52%).
- **`new` has caught up** if it wins 48.5% or more against `champion` at the end. If `champion` still wins 55% or more, later rungs begin with the network of the rung before.
  Between the two: begin with the older network, because it costs nothing, but claim nothing. It is one pair of runs, and equal runs differ by about 3 points.
- **The better of the two** goes on to the conditions for leaving rung 2 ([ladder](../bot_outline/6-ladder.md)), with new shuffles, and gets the search of bot 4.

## Results

Hours are those of this experiment; both networks had trained two hours before it. 2,400 games each, 4,800 against the own snapshot.

| Hours | `champion`, own snapshot 2 h before | `new`, own snapshot 2 h before | `champion` against `new` | `champion` against `heuristic` | `new` against `heuristic` |
|---|---|---|---|---|---|
| 0 (experiment 13) | | | 57.8% ±1.5 | 67.2% ±1.6 | 64.5% ±1.6 |
| 2 | 54.8% ±1.0 | 61.9% ±1.1 | 53.9% ±1.4 | 71.5% ±1.5 | 70.2% ±1.6 |
| 4 | **51.1% ±0.8** | 53.4% ±0.9 | 52.1% ±1.3 | 72.8% ±1.5 | 71.7% ±1.5 |
| 6 | stopped | **50.8% ±0.9** | 49.6% ±1.3 | 71.0% ±1.5 | 73.2% ±1.5 |

- After two hours both were far above the limit of 52%.
- After four, `champion` was under it, and was stopped at round 1375. `new` goes on: it still gains, and the lead of `champion` has shrunk from 57.8% to 52.1%.
- After six, `new` was under it too, and was stopped at round 1900. **Done.**
- **`new` has caught up:** it wins 50.4% against `champion` at round 1375; 48.5% was asked for. The head start from rung 1 saves about two hours and changes nothing about where it ends.
- **Both level off at the same place,** about 72% against `heuristic`, although they began differently and have opposite habits with open mana ([experiment 15](15-small-steps.md)). As on rung 1, so it isn't
  the decks.
