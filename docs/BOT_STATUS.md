# Where the bot stands

Read this first, and leave it true. The rules for working with it are in
[the skill](../.claude/skills/bot-swarm/SKILL.md). The task itself is [Part 1 of BOT.md](BOT.md#part-1-the-brief).

| | |
|---|---|
| **Stage** | 2: building, after [the outline](BOT_OUTLINE.md) |
| **State** | merged into `main` up to experiment 9, and playable in the playtester ([section 26](BOT.md)). Rung 2, the five decks, goes on in pull request 8 (`bot-m1`). Rung 1 was left with two gaps (below) |
| **Next** | the first row of the board that isn't done |
| **Outline approved by the owner** | yes, 30 December 2026 |
| **Last session** | 2 January 2027: experiments 14 to 19 done; what holds the networks back is how they learn to choose |

## Board for stage 2

`open`, `running` (with the date), `done`, or `blocked` (with the reason). Only the lead changes this file.
Limits and what each result means are in section 7 of the outline, results in [`bot_experiments/`](bot_experiments/).

| Step | What | Needs | State |
|---|---|---|---|
| E2 | Four small rules on top of `Heuristic` | | done: only double blocks help, 55.7% ±1.1 |
| E1 | Speed, and six equal training runs | | [done](bot_experiments/1-speed.md): 16,000 to 21,000 decisions a second; equal runs differ by 2 to 3 points, so short runs settle nothing |
| E1b | Six 2-hour runs with an equal number of decisions | E1 | [done](bot_experiments/1-long.md): stronger (64.9% against the 40-minute runs), but still 3 points apart. An idea needs about three runs of each kind to show 5 points |
| M0a | Player with double blocks (`doubles`); bot 1 (`search:80,hand,attacks`): worlds *List*, *Hand*, *All* | E2 | done: `crates/bot/src/search.rs` |
| M0b | Referee: stages, SPRT, log, planted faults, 200 copies | | built: `python -m mtg_bot.referee`; the 200 copies are open |
| M0c | Solvers for tiny games and for one turn; the entrance exam | | done: `mtg-bot tiny`, `mtg-bot exam PILOT TIMES` |
| M0d | Record of public events in the engine; opponents with a fixed style (`always`, `never`, `holds`) | | done: `Game::happened`, `crates/bot/src/scripts.rs` |
| E3 | Where the search gains its points | M0a | [done](bot_experiments/3-search.md): attacks bring 75% of 28 points; casting adds nothing that shows. Before it: [the repairs](bot_experiments/3-inside.md) |
| E4 | What the hidden hand is worth | M0a, E3 | [done](bot_experiments/4-hidden-hand.md): 5.3 points ±1.6 with tricks, nothing without. So habits, then learned beliefs. Open: why seeing everything doesn't help. [Entrance exam](bot_experiments/4-exam.md): 9.5 of 10 |
| M1 | Bot 1 at least 55% against `montecarlo:40` at equal time | E3, E4 | [passed](bot_experiments/m1.md): 71.6% ±1.6 |
| E5 | Long self-play | E1b | night 1 [levelled off](bot_experiments/5-recalibrated.md) and was stopped after 551 minutes; 2 and 3 are dropped |
| M2 | Bot 2: a judge learned from who won, instead of `worth` | M1 | the judge [passed its exam](bot_experiments/m2.md); the match was stopped without a result: overtaken by M4 |
| H | Guess the hand by simple habits | E4 | built, [forecasts much better](bot_experiments/6-habits.md); to be tried with bot 4 |
| M4 | A network with a search for attacks, blocks, and spells | | [works](bot_experiments/m4.md): 57.8% ±2.5 against its twin, 4.6 points ±1.6 more against four others. Open: tricks, and opponents unlike itself |
| E7 | The search teaches the network | M4 | [failed](bot_experiments/7-teacher.md): 34% against the network it began with |
| E8 | Why night 1 levelled off: four settings | E5 | [done](bot_experiments/8-flat.md): not because of its settings. Smaller steps bring about 2 points |
| E9 | The same with the part `facts`, which night 1 should have had | E8 | [done](bot_experiments/9-facts.md): about 55% against night 1, then level again |
| E10 | Is the network too small? One twice as wide | E9 | [no](bot_experiments/10-wide.md): 47.9% ±1.0 against the one it copied |
| E11 | Do more varied opponents help? | E10 | [hardly](bot_experiments/11-others.md): 1.0 points against strangers, 2 were asked for |
| E12 | Can somebody learn to beat the champion? A condition for leaving rung 1 | E9 | [no](bot_experiments/12-exploiter.md): 51.3% ±1.1 at best. Three of the five conditions are met, open mana half, [the puzzles](bot_experiments/12-puzzles.md) not |
| E13 | Baselines for rung 2, and whether rung 1 helps there | | [done](bot_experiments/13-rung2-baselines.md): the champion wins 15% with new decks at first, but after two hours 57.8% against a network that began afresh |
| E14 | A long night on the five decks, from the champion of rung 1 and afresh | E13 | [done](bot_experiments/14-rung2-night.md): both level off, after four and six hours, at the same strength. The head start only saves time |
| E15 | Smaller steps after E14's `champion` levelled off, and the search of bot 4 on five decks | E14 | [done](bot_experiments/15-small-steps.md): smaller steps 52.0% ±0.8, kept. The search gains 2.2 points ±1.9 against others, 3 were asked for |
| E16 | Can somebody learn to beat the champion of rung 2? | E15 | [no](bot_experiments/16-exploiter2.md): 48.8% ±0.9 at best. But the attackers got worse by training, so it is a weak test |
| E17 | A memory of what the opponent did, as inputs of the network | E15 | [no](bot_experiments/17-memory.md): 50.1% on average over two pairs |
| E18 | What networks know about the hidden hand; guessing it as a second task | E17 | [no](bot_experiments/18-guess.md): they learn to guess as well as can be, and win 48.5% against those that don't |
| E19 | Would it help to see the hand? A network that cheats | E18 | [no](bot_experiments/19-peek.md): 50.9% ±0.6. Its forecasts use what it sees, its choices hardly do. So how choices are learned is what holds the networks back |
| E20 | Learn choices from comparing answers in the same imagined games, by how much each is better | E19 | running: [20](bot_experiments/20-compare.md) |

Stage 1, the outline, is done: 12 steps, two reviews. Its notes are in [`bot_outline/`](bot_outline/README.md).

## What the owner decided

30 December 2026: the outline is approved. The bot is for **research on hidden information**. It runs on the **M2 Max**. Runs up to
**10 hours** are allowed, but by day the computer has to stay usable (`nice`, about 5 threads, one heavy job at a time).
Changes to the engine are allowed: a record of public events, worlds with other decklists, starting with attackers declared.

1 January 2027: **on to rung 2 with two gaps of rung 1 written down.** The champion respects open mana only half as well as asked, and loses 15.3 points on average in
[the puzzles](bot_experiments/12-puzzles.md) instead of at most 3. Both are tested again on rung 2.

## Waiting for the owner

Nothing blocks the work. Until the owner says otherwise, the lead's advice holds:

1. A second account on the Mac for the referee and the sealed decks (about 30 minutes), or an encrypted file? *Advice:* the account.
2. Shut FRA, HOB, and MSH until rung 5 is passed? *Advice:* yes.
3. Thinking time per decision. *Advice:* 150 ms on average, to be set when bot 4 is measured.
4. Decklists for rung 6: which source? Not urgent.

## Log

Newest first. For each session: date, what was finished, where exactly it stopped, what the next one should know, and what
didn't work.

- **2 January 2027, night.** Experiments 14 to 19 on rung 2. Self-play levels off after four to six hours whatever it begins with. What didn't work: a memory of what the opponent did, guessing
  the hand as a second task, and even seeing the hand. The networks know more and play the same. Next: experiment 20, another way to learn choices. The old branch before the move
  onto `main` is `backup/bot-m1-before-rebase`, only on the owner's computer.
- **1 January 2027, afternoon.** Experiments 10 to 13: width and varied opponents don't help on rung 1, and nobody learned to beat the champion there. The decks of rung 2 and their
  baselines are ready. Next: the owner's word on rung 2; the puzzles are measured, and not passed.
- **1 January 2027.** Experiments 8 and 9: night 1 levelled off because it ran without the part `facts`, not because of its settings. With facts it gets 5 points further
  and levels off again. Bot 4 with that network gains against others, too. What didn't work: starting a 10-hour run without reading what E8 in `BOT.md` had
  already found. Next: opponents unlike itself, in training or inside the search.
- **31 December 2026, evening.** Bot 4 (`both.rs`) is stronger than its network, mostly against its twin. Night 1 levelled off. What didn't work: the search as a teacher
  (experiment 7), and the guess that the networks are too timid. `heuristic` no longer shows progress: compare networks with earlier ones.
  Next: the result of experiment 8, then bot 4 with the network of round 2800 against others.
- **31 December 2026.** Experiments 1 (again), 3, and 4 are done, the test positions for 5 too. What didn't work: longer runs aren't more equal; the repairs from the
  entrance exam don't measurably help the search in games; three guesses why seeing both libraries hurts, two of them refuted.
  Next: the nights of experiment 5 (`5-night.sh`, then `5-judge.sh`). M1 is passed.
- **30 December 2026, afternoon.** Experiment 1 is done, M0d too, and the full `./verify` passed. What didn't work: training with the same seed
  doesn't repeat a run, equal rounds aren't equal runs (`--decisions` is new for that), and the finder of twins found one in over an
  hour: it needs a better method, not more time. `mtg_bot.check` needs `pytest` as well.
- **30 December 2026.** The owner approved the outline; stage 2 began. Experiment 2 is done. What didn't work: three of its four
  rules, although two of them were high on our list of costly problems. `uv run --group bot` builds the whole engine first;
  `uv sync --only-group bot --no-install-project` and then `PYTHONPATH=python .venv/bin/python -m mtg_bot.train` doesn't.
- **29 December 2026, second session.** Steps 1 to 12, all with subagents, on the branch `bot`. Only documents changed. Stopped after the repairs:
  nothing is half done. Good to know: `data/` and `runs/` don't exist on the M2 Max, so there are no networks and only three draft decks here. The
  decks of rung 1 are in note 6, section 1.1. What didn't work: the outline grew to 6,600 words with the repairs, and was cut to
  6,000 again. Not checked by anyone: the test positions in the table of the 100 problems (nothing was run), and the learning speed, which is
  experiment 1. The reviewers' reports aren't stored; what they changed is in the outline and in `bot_outline/README.md`.
- **29 December 2026.** The brief and the 100 problems became Parts 1 and 2 of `BOT.md`; everything before it is Part 3.
  The board above was written. The full `./verify` hasn't run on the bot's code since E7, by the owner's choice; the
  bot's own tests passed.
