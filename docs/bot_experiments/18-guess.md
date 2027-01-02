# Experiment 18: a network that also has to guess the hand

2 January 2027, night. Rung 2.

## First: what do the networks know about the hidden hand?

Six questions about the opponent's hand: does it have a trick, a counterspell, fast removal, slow removal, a creature, a land? The truth is written down during the games, apart from what a network sees
(`truly_holds` in `think.rs`), and only the lesson looks at it. Forecasts cost -log of the chance given to the truth, less is better. Games of round 400 of `memory` (seed 171, [experiment 17](17-memory.md)) against itself,
3,000 pairs: 950,000 steps to learn from, 150,000 from other pairs to ask about.

| Who guesses | Trick | Counterspell | Fast removal | Creature | Land | All |
|---|---|---|---|---|---|---|
| a small reader of what the trained network makes of the situation | 0.070 | 0.076 | 0.267 | 0.270 | 0.226 | **0.152** |
| the same network, after all of it learned to guess and nothing else | 0.056 | 0.064 | 0.213 | 0.193 | 0.173 | **0.116** |
| the same without the part `memory` (from `plain`) | 0.056 | 0.066 | 0.215 | 0.191 | 0.183 | **0.118** |

(No deck here has slow removal. Always saying the average costs about 0.43. `python -m mtg_bot.known_hand` has the first kind of question, for smaller amounts: 0.1792 for `plain`, 0.1763 for `memory`.)

- **Networks that only learn to win know a good deal about the hand,** far more than the average, without ever having been told one.
- **But about a quarter of what their forecasts cost is for nothing:** it could be read off the table, and winning alone doesn't teach them to.
- **The memory hardly matters,** 0.116 or 0.118. What the opponent holds shows in the board, the lands, and the graveyard.

## The experiment

**Method:** the part `guess` has the network answer the six questions as well, from the same layer that its choices and its forecast come from. The network plays without it. Two runs from the champion
(round 575 of [experiment 15](15-small-steps.md)) for 120 minutes, seeds 171 and 172, `--parts facts,guess --guessing 1`, all else like `plain` of experiment 17 with the same seed, which they are compared with.

**Written down before they began:**

- **It is a test at all** only if the forecasts of the trained networks cost clearly less: 0.135 or less, measured as in the table, first row.
- **It works if** the two win 53% or more against `plain` of the same seed on average, 4,800 games each, and both are above 50%.
- Between 51 and 53% it stays, since it costs next to nothing.
- **Below that, knowing the hand better isn't what these networks lack.** Then they would rather lack what to do with it, and the search is the place to look.

## Results

**Done: they learn to guess, and play no better.**

| Seed | Forecasts cost (small reader, as above) | against `plain`, 4,800 games | against the champion | against `heuristic` |
|---|---|---|---|---|
| 171 | 0.1158 | 48.8% ±0.9 | 48.0% ±1.2 | 71.8% |
| 172 | 0.1155 | 48.3% ±0.9 | 47.1% ±1.2 | 72.7% |

- **It was a real test:** 0.116 is what a network reaches that learns nothing else, and far under the 0.135 that was asked for.
- **On average 48.5% against `plain`.** So it goes. If anything, the second task takes a little away from the first one.
- Twins and controls 5 and 3, 7 and 3; puzzles 16.3 and 13.4 points lost: nothing there either.
- **Knowing better what the opponent holds isn't what these networks lack.** Either they can't turn such knowledge into better play, or it isn't worth much. [Experiment 19](19-peek.md) tells the two apart.
