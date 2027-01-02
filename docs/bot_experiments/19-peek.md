# Experiment 19: would it help to see the hand?

2 January 2027, morning. Rung 2. Written before the runs began.

**Why:** [the memory](17-memory.md) and [guessing the hand](18-guess.md) brought nothing, although the second one made the networks know the hand much better. Is perfect knowledge worth anything to them?

**Method:** a network that **cheats**: the part `peek` shows it the true answers to the six questions of experiment 18 (does the opponent hold a trick, a counterspell, fast or slow removal, a creature, a land?).
Everything else is as for `plain` of experiment 17: from the champion, 120 minutes, seeds 171 and 172, two threads each. It begins with weights of 0 for what it sees, and so plays like the champion at first. It is only
for this measurement, and the referee's check for leaks has to reject it.

**What it would mean,** decided beforehand, from 4,800 games for each seed against `plain` of the same seed, on average over both:

- **53% or more:** the information is worth something and training can use it. Then the trouble is that forecasts aren't good enough, or that the network doesn't connect them with its choices.
- **Under 51%:** even the truth doesn't help. Then this training can't improve these networks any more, whatever they know, and the learning itself has to change before anything about hidden cards can be measured with it.
- Between: worth little to this kind of player. For comparison, [the search](4-hidden-hand.md) gained 5.3 points from seeing the hand on rung 1.

## Results

**Done: even the truth doesn't help these networks.** 4,800 games for each seed against `plain`, 2,400 otherwise:

| Seed | Against `plain` after 30 minutes | after 120 | Against the champion | Against `heuristic` |
|---|---|---|---|---|
| 171 | 50.2% ±0.8 | 51.3% ±0.9 | 50.1% ±1.2 | 73.5% |
| 172 | 50.2% ±0.8 | 50.5% ±0.8 | 49.5% ±1.2 | 74.6% |

On average **50.9% ±0.6** after two hours: under 51%, though only just. So by the rule above, this training can't improve these networks any more, whatever they know.

**Do they use what they see?** The same 30,000 steps again, but without the hand, or with that of another step:

| After | Forecast of who wins changes by | Choices change by |
|---|---|---|
| 30 minutes | 4.3 and 4.9 points | 0.7% and 0.7% |
| 120 minutes | 6.0 and 5.7 points | 1.5% and 1.6% |

- **The half that judges learns from it, the half that chooses hardly does.** The forecasts get clearly better with the hand (what they cost rises from 0.377 to 0.399 without it).
- This explains experiments 17 and 18 as well: whatever a network knows, its play barely moves.
- **Likely cause, a guess:** a choice is judged by how one game went on from there, which is nearly all luck. That smaller steps bring 2 points each time ([8](8-flat.md), [15](15-small-steps.md)) fits: luck
  shakes the network about as much as learning moves it.
- **What isn't known:** how much a perfect player of this kind would gain from the six answers. The [search](4-hidden-hand.md) gained 5.3 points from the whole hand, on rung 1.
