# Experiment 11: do more varied opponents help?

1 January 2027, rung 1. **Done: too little to count.**

**Why:** self-play has levelled off in every form so far: longer, calmer, with facts, and wider. And the search gains least against those who play least like the network. Whoever only
ever meets itself may learn answers to itself.

**Method:** two runs from the last network with facts, seed 93 (round 1575), side by side for 120 minutes, two threads each:

- `alone`: as before, 20% of the rounds against its own older snapshots
- `others`: the same, and 40% of the rounds against one of six: night 1 (round 2800), the network with facts of seed 92, the wide one, 2-hour network 14, `heuristic`, and `holds`

**The exam** has opponents that neither has met: the 2-hour networks 11, 12, and 13, `always`, `never`, and `search:30,attacks,blocks`. 2,400 games each, 300 against the search.

**Before it began:** `others` passes if it does at least 2 points better than `alone` on average over the six, and doesn't lose more than 3 points against `alone` itself. Then it
is repeated with another seed.

A caveat: `always` and `never` are `Heuristic` with one thing changed, and `others` trains against `heuristic` and `holds`. So these two are only partly strangers.

## Result

2,400 games each (±1.3 to 1.7), 300 against the search (±5). `start` is the network that both began with.

| Opponent | `start` | `alone` | `others` | `others` better than `alone` by |
|---|---|---|---|---|
| network 11 | 67.9% | 70.2% | 70.1% | −0.1 |
| network 12 | 63.4% | 65.1% | 66.2% | 1.1 |
| network 13 | 63.6% | 64.6% | 66.6% | 2.0 |
| `always` | 79.8% | 79.5% | 81.0% | 1.5 |
| `never` | 85.8% | 84.8% | 87.6% | 2.8 |
| `search:30,attacks,blocks` | 68.0% | 69.7% | 68.3% | −1.4 |
| **Average** | 71.4% | 72.3% | 73.3% | **1.0** |

Against `alone` itself, `others` wins 47.8% ±1.1. Against `start`, `alone` wins 50.6% ±1.4 and `others` 48.5% ±1.4.

- **It doesn't pass:** 1.0 points instead of 2. The direction fits the idea (a little better against strangers, a little worse against its own kind), but the size is that of luck between equal runs.
- So the plateau has now stood against finer settings, twice the width, and other opponents. Only facts and the search got past it. Whether it is a real limit or a shared
  blind spot is the question of [experiment 12](12-exploiter.md).
