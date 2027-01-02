# Experiment 20: learning to choose by comparing

2 January 2027, morning. Rung 2. Written before the two long runs began.

**Why:** [experiment 19](19-peek.md) showed that the networks learn to judge, but hardly to choose. In self-play a choice is judged by how one game went on from there, and that is nearly all luck.

**Idea:** now and then an attack, block, or cast is looked into. Each of several answers is played on in the same four imagined games with the same luck, for two turns, and then the network's own forecast is
the judge. The network then makes the better answers likelier **by how much better they were**. That is the difference to [experiment 7](7-teacher.md), where it only learned the best answer, and got worse.
What an answer is worth hardly changes while the network does, so each comparison is learned from several times, in the next 30 rounds.

## How clear is the signal?

Measured first, in a few minutes: the direction in which a network should change, from 8 to 12 independent batches of games each. What these agree on is signal, the rest is luck. In the table:
signal against luck for 1,000 seconds of playing on one core, and twice its standard error.

| Network | Self-play | Comparing |
|---|---|---|
| Young (round 100) | 13.6 ±16 | 22.3 ±32 |
| Middle (round 400) | 2.2 ±3.6 | 18.8 ±14 |
| Champion | 0.0 ±1.9 | 1.5 ±2.0 |

- **For the champion, a round of self-play has no measurable signal left**, in 120,000 decisions. That is what levelling off looks like from the inside.
- Comparing looks better for the middle network. For the champion, these errors are too wide to say so.
- Judging at the player's next decision instead of two turns later gives a much clearer signal (28), but it may be a clear mistake: it agrees with itself, and what it agrees on is the forecast, not the game.
- The best of the compared answers is on average 1.3 to 1.9 points better than what the champion can expect from its own mixture, luck included. There isn't much left to gain in single decisions of these kinds, as far as two turns and its own forecast can tell.

## Method

From the champion, 120 minutes, seeds 171 and 172, two threads each: as `plain` of [experiment 17](17-memory.md), which is the control. `--compare 120,4,4,2 --pairs 100 --epochs 3`: in each round 120 games with one of four
decisions looked into, and 100 pairs of usual games, from which it learns only to judge.

**Decided beforehand,** from 4,800 games for each seed against `plain` of the same seed, on average over both:

- **52% or more:** it works. Then a long run with it, and a new champion if that one passes.
- **Under 51%:** it doesn't help within two hours. Then the limit of this network is probably not the way it learns, and the next question is its size or what it can express.
- Between: repeated with two more seeds.
