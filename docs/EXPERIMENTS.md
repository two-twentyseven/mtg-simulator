# Experiments

How to ask questions such as "is an 18th land worth it?" from Python. The docstrings of
`mtg_sim` have the details; `python/examples` has five worked examples.

**A win rate measures a deck as piloted by the agent that played it.** The built-in agents are far
from good players. They misjudge cards that need planning, bluffing, or patience, so a card can
look worse than it is. Compare versions of a deck under the same agent, check with a second agent
whether the answer stays the same, and don't read the numbers as what a good player would get.

## Series of games

```python
from mtg_sim import simulate
results = simulate([deck_a, deck_b], games=4000, seed=1, agents="Heuristic", record=["turns"])
print(results.win_rate(0))              # 41.0% (95% CI 39.5% to 42.6%, n=4000)
print(results.win_rate(0, first=True))  # only the games in which it went first
frame = results.to_frame("turns")       # needs pandas: the extra mtg-sim[pandas]
```

- Game `i` depends only on `seed` and `i`: the number of threads and the computer make no difference.
- By default the decks take turns going first. `random_seats=True` seats players at random.
- Tables: `games` always; `turns`, `plays`, and `events` if `record` has "turns", "plays", or "log".
  They are dictionaries of columns, so nothing but `to_frame` needs pandas.
- Intervals: Wilson's for shares, Student's for means. Games that hit `decision_limit` are left out
  of both, and `games` shows which they are.

## Agents

| Agent | What it does | Games per second and core |
|---|---|---|
| `"Random"` | any legal choice | 120 to 140 |
| `"Heuristic"` | tries out what it could do now, takes what leaves it best off | 45 to 115 |
| `MonteCarlo(playouts)` | plays games to the end in its head, in sampled worlds | 0.2 to 0.6 with 40 playouts |
| `"Idle"` | keeps its hand and passes: for goldfishing | |

With three simple decks, Heuristic won all of 300 games against Random with each, and
`MonteCarlo(40)` won 69%, 59%, and 58% of 200 games against Heuristic (each ±7). A Python function
from an observation to an answer is an agent too: see `play`. It is slower.

Sampled worlds deal hidden cards uniformly. No agent draws conclusions from how others have played.

## From a position

`Position` takes the place of the decks and answers "how often do I win from here?". Each game deals
`random_hand` cards from the rest of the deck, and shuffles what is left. A position can't have tokens,
emblems, attackers, a monarch, known cards on top of a library, commander tax or damage so far, or
permanents under somebody else's control except through an Aura. Choices for permanents that make one
as they enter, such as a color, can't be given either.

## Two versions of a deck

`compare(old, new, against, games=...)` plays the same games with both: the same shuffles, the same
player first. The interval is one for paired shares (Bonett and Price), also right if few pairs differ. With one card changed, 93% of
the pairs ended the same way in a test, so far fewer games are needed than for two separate series.
The more the versions differ, the less this helps.

## Worked examples

| Script | Question | Checked against |
|---|---|---|
| `mana_screw.py` | how often do 15 to 18 lands leave you stuck? | exact values from hypergeometric draws |
| `on_curve.py` | how likely is a spell cast on curve, with its colors and tapped lands? | exact values for basic lands |
| `land_count.py` | 16, 17, or 18 lands? | |
| `goldfish.py` | in which turn does a deck win undisturbed? | |
| `head_to_head.py` | which deck wins, and what is going first worth? | |
