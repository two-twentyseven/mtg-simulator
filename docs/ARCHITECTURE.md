# Architecture

Written before the engine, and kept up with it since. It describes what exists.
Section 10 says how each of the hard cases of the brief works.

## 1. Shape

```
crates/engine   pure rules core: no I/O, clock, globals, or outside randomness
crates/cards    card definitions as data (RON files), parsed into engine types
crates/sim      agents and the parallel batch runner
crates/python   PyO3 bindings
python/         the Python package (the product), examples, tests
rules/          CR parser, ledger
```

A `Game` is one plain value: `Clone + Serialize + Hash`. It owns everything,
including unfinished work and its RNG. There are three ways in:

```
game.run()            -> Some(&Decision) | None when the game is over
game.submit(answer)   -> Ok | Err(why it is illegal), state untouched on Err
game.observe(player)  -> Observation
```

## 2. Control flow: a stack of frames

The engine never recurses into unfinished rules work and never calls an agent.
`game.frames: Vec<Frame>` is the call stack, as data. The driver loop steps the
top frame; a step may finish, push a child, or set `game.pending = Decision`.
`submit` validates against `pending`, stores the answer, and the asking frame
consumes it on its next step. A frame stepped without an answer asks again, so a
question can be withdrawn and asked afresh. Results pass to the parent through
`game.committed` (the last batch) and `game.paid`.

| Frame | Rules | Notes |
|---|---|---|
| `Setup`, `Mulligan`, `Opening` | 103 | |
| `Turn`, `Phase`, `Step`, `Untap`, `Ending` | 500–514, 725 | `Turn` is the bottom of the stack for the whole game |
| `Priority`, `Triggers` | 117, 603.3 | SBA → triggers → SBA loop, then the decision |
| `Announce` | 601.2, 602.2, 603.3c–d | one enum state per lettered step |
| `Pay` | 118, 601.2f–h | total cost, mana window, then payment |
| `ManaAbility` | 605 | |
| `Defender`, `Attack`, `Block`, `CombatDamage` | 507–510 | |
| `Run` | 608 | what an ability says: its effects, how far it has got, and its slots |
| `Events` | 614–616, 120.4 | one batch being replaced, then committed |
| `Instead`, `Aftermath` | 614.5, 615.5 | what has been applied, and what is done afterwards |
| `TeamDraws`, `DrawCards`, `Draws` | 121.2 | each player's draws, one at a time |

Consequences: cloning mid-resolution is `clone()`; saving is serialization;
nothing special is needed for tree search.

Every question goes through one function, `ask(player, kind)`. It applies
player control (724), handles players who have left (800.4f–h), auto-answers
forced choices if configured, and records the choice either way.

### Decisions
`Decision { player, decider, kind }`. `player` is whose choice it is under the
rules; `decider` is who answers. Kinds are few and structural (choose an action,
select some of these, order these, divide N among these, yes/no, number,
attackers, blockers, pay), each with a machine-readable `reason`.

A complete `Answer` is checked by `submit`. Large option sets are never listed.
Instead `Decision::next(picks)` offers the legal next small steps, so any agent
can construct any legal answer by picking from short lists.

## 3. State

**Ids.** `CardId` is a physical card, fixed for the game. `ObjId` is an object;
every zone change allocates a fresh one (400.7). Ids are never reused.

**Object.** `{ id, zone, owner, controller, components, status, counters,
timestamp, entered_turn, ... }`. An object is nearly always one thing: a card, a
token, or a copy (`ObjKind`). A melded permanent (713) or a merged one (731) is an
`ObjKind::Merged` (`merged.rs`), which holds several of those.
Abilities on the stack and emblems are objects with an ability payload and no
component, so card, token, copy, ability, and emblem stay distinct.

**Departure.** An object that leaves a zone is not deleted. It is marked
departed, keeps the characteristics it had just before the event (its last-known
information), and records `became: Vec<ObjId>`, the list of new objects. The
exceptions in 400.7 are explicit reads of `became`; nothing else follows it.
Departed objects are collected at end of turn if nothing refers to them.

**Views.** All reads of characteristics go through a computed `View` (§5).
Reading an `ObjId` gives current values if it is still there and last-known
values otherwise. Static abilities may not use last-known values (604.7), so the
layer engine has no access to departed objects.

**Cheap clones.** Objects sit behind `Arc` with copy-on-write; card definitions,
programs, and views are shared `Arc`s.

**RNG.** A small in-tree generator. Each player's shuffles use a separate stream
from everything else, so two versions of a deck can be compared with common
random numbers. Agents have their own seeds, outside the game.

## 4. Events

`Event` is the only description of a change and `commit` the only code that
mutates. A batch is a list of simultaneous events.

1. **Propose** a batch.
2. **Replace.** For each event, collect applicable replacement and prevention
   effects not already in its `applied` list. The affected player (or controller,
   or owner; several players in APNAP order) picks one, restricted to the highest
   nonempty tier of 616.1a–e. Apply it, record it, and repeat. Events derived
   from an event inherit `applied`, which is all 614.5 needs.
3. **Lower.** An event may contain others (616.1g). `Destroy` contains a move to
   the graveyard; `CreateTokens` contains entries; `Damage` contains its results
   (120.4). The outer event is settled first, then lowered, and the inner events
   go through step 2.
4. **Commit** the whole batch at once: keep the old `View`, mutate, build the new
   `View`.
5. **Observe.** Match triggers against (events, old view, new view). Those listed
   in 603.10 use the old view and the rest the new one. Because both views cover
   the whole batch, creatures dying together see each other die.

A draw of N cards is N successive batches, not one (121.2). Costs are paid with
the same events, so replacement effects see them (118.11).

**Entering the battlefield.** The proposed `Enter` event carries everything still
undecided: controller, copy source, face, tapped, counters, attachments, and
choices. Replacements edit those fields. Which replacements apply is decided from
the permanent *as it would exist* (614.12): clone the game, enter it there, and
look. Cheap clones make this honest approach affordable, and it only runs when
some such effect could exist.

**Afterwards.** What an effect does besides changing the event (615.5), or instead of it, is
a list of effects that runs directly after the batch, before whatever proposed it goes on. A
`Frame::Instead` marker below it holds what has been applied to the event; `propose` gives that
to everything proposed above it, so that 614.5 holds across a replaced draw as well.

**"Can't"** effects (614.17) are checked before replacements and block an event,
leaving only self-replacement effects able to act on it.

## 5. Characteristics

`layers.rs` works out the characteristics and controller of every object after 613
and keeps them in the object (`Object::current`, absent if they are the base ones).
It does so from scratch after every commit, before triggers look at anything. The
property tests do it once more after every step and compare.

For each layer and sublayer in order:

1. Collect the effects that apply here: stored effects (from resolutions, with
   their locked object sets, 611.2c), effects of static abilities *that exist in
   the working state at this moment*, and effects that already began in an earlier
   layer, which keep their object set even if the ability is gone (613.6).
2. Characteristic-defining abilities first (613.3).
3. Pick the next effect: the earliest timestamp among those that depend on no
   other remaining effect; if there is a dependency loop, the earliest in the
   loop. Apply it, then re-evaluate everything (613.8c).

**Dependency is computed, not declared.** A depends on B if, on a scratch copy,
applying B changes whether A exists, what it applies to, or what it does
(613.8a). A cheap test of what each effect reads and writes skips pairs that
cannot interact.

"Settled" effects, from resolutions, depend on nothing, with one exception: a
subtype does nothing unless it fits the card types (205.3d), so an effect that gives
one depends on those that change card types.

**Timestamps.** `Game::clock` goes up with every event, so no two objects get the same
timestamp. Objects that arrive together are sorted before they do, in APNAP order and
as their controllers choose (613.7m). An `AbilityId` says which effect gave an ability
and when, which keeps abilities and their links apart (607.5, 613.7a).

**What an object is without effects** is one of: its face-down values, the values it
copies, or its printed ones, in that order (613.2, 708.2). Copy effects store the
copiable values captured when they began (707.2b–c).
Player and rule-modifying effects (613.10–11) are applied after objects.

**Several sets of characteristics.** `Chars::other` lists what else an object could be (a back face,
an Adventure, each half of a split card), and `Object::side` says which it is: 0 for the ordinary
one, n for the nth of those. Moving resets it, except where a face or prototype stays from the stack to
the battlefield. A card is offered as `CastAs { form: Side(n) }` when a copy of the game in which it
is that (`Game::with_form`) would let it be cast. Being double-faced isn't copiable, so `copiable()`
leaves the faces out; `made_as_copy()` keeps both for tokens and copies made as copies. For flip
cards and Rooms the permanent's `flipped` and `doors` choose instead (`Game::face_up_chars`), after
copy effects have applied, so a copy goes by its own status.

## 6. The effect language

Cards are serde data: RON when written by hand, JSON for tools, one schema. An
ability is `Spell`, `Activated`, `Triggered`, `Static`, or `Keyword`. Bodies are
lists of typed `Effect`s over typed `Value`s, `Filter`s, `Ref`s, `Condition`s,
and `Duration`s. Results are bound to named slots so later text can say "that
card". Keywords expand to the same primitives wherever the CR defines them that
way; the few that change core procedures (e.g. first strike) are flags the core
reads. The engine never compares a name to a constant.

**Keyword actions (701)** that are made of other instructions are templates in the same
language (`actions.ron`), and the engine has no code for any single one. `Effect::Act`
proposes `Event::Do`, which effects can replace ("if you would scry"); the template runs for
those that are left, and ends with `Event::Did`, which abilities trigger on.

**Linked abilities (607).** Abilities that refer to each other share a `link` key
in the definition. What the first did is stored in the game, not on the
permanent, under `(ObjId, instance, link)`. `instance` identifies the grant that
supplied the pair, so pairs acquired separately cannot mix (607.5).

**Targets** are stored as object ids plus the filter, and rechecked on resolution.

## 7. Casting, activating, and reversing

`Announce` walks 601.2a–i. Its first step stores `before: Arc<Game>`, the state just
before the proposal, frames included. Mana abilities activated along the way are
journaled as their *committed* batches.

To reverse (734.1): restore `before`, except for the random number generators
(randomness is never replayed) and the card table (see §8), then re-commit the batches of those mana
abilities that must stay or that the player chooses to keep. Committed events
name concrete objects and the ids they produced, so they re-apply without
re-running any choice or replacement. A batch must stay if it moved cards to or
from a library, shuffled, or revealed library cards. Mana spent on another
retained mana ability ties the two together.

What a player learned is kept too: knowledge (§8) is merged forward, not restored.

Actions offered at priority are filtered by a payability check. The check may
only say "no" when it is certain, so nothing castable is hidden.

## 8. Hidden information

Each object records which players know its identity. Looking, revealing, and
public zones add to it; it survives while the object keeps its id. Shuffling
gives every card in the library a new id in the new order, so an id says nothing
about where a card used to be. `observe(p)` emits an unknown object as its id,
zone, and owner only. It includes what a player controlled by `p` can see (724.4).

`sample(p, seed)` returns a full game consistent with `observe(p)`: relabel the
cards unknown to `p`, within each owner, and reseed the RNG. It changes the card
table, not the objects, so saved states inside frames stay consistent. A pending
question for another player is withdrawn, because its options show their hand. Games that `p` can't tell apart have the
same samples. Drawing uniformly is exact for unseen libraries and hands but ignores
inference from behavior; that limit is documented for users.

## 9. Ending and loops

`GameResult` is `Win`, `Draw { reason }`, or `Aborted { reason }`.

- **Mandatory loop (104.4b).** Since the last time any player had a real
  alternative, record a canonical hash at each priority (ids renumbered by
  position, timestamps by rank). A repeat proves a loop: draw.
- A mandatory sequence that keeps growing never repeats exactly. The decision limit
  ends it as `Aborted { DecisionLimit }`, because the engine has not proved a loop. The same
  limit ends games in which players go on forever by choice.

## 10. Hard cases

**Humility and Opalescence.** Opalescence (types, layer 4; P/T, 7b) starts
applying to Humility in layer 4. In layer 6 Humility removes all creatures'
abilities, including its own and any on Opalescence if that is a creature. Both
effects have begun, so both still apply in 7b (613.6), in timestamp order. This
needs only the "already began" list in §5 step 1.

**Blood Moon and Urborg.** Both apply in layer 4. On a scratch copy, applying
Blood Moon to nonbasic lands makes Urborg a Mountain without its ability, so
Urborg's effect stops existing: Urborg depends on Blood Moon and waits. When its
turn comes it no longer exists. No special case.

**Clone copying a creature that enters with counters, plus another
replacement.** The `Enter` event starts as Clone. The copy effect is the only one
in tier 616.1c, so it goes first and fills `copy`. The preview is rebuilt, now
showing "enters with counters", which joins the outside replacement (e.g.
doubling counters) in tier 616.1e, and the player orders those. If the copied
creature is itself a Clone-like card, its copy effect becomes applicable the same
way, and 707.9e falls out because extra copy riders are stored on the `copy`
field and overwritten with it.

**Several replacements on one event, each at most once.** §4 step 2: `applied`
travels with the event and everything derived from it.

**Panglacial Wurm.** A search is a decision of the `Run` frame. While it waits, objects
whose abilities allow casting "while searching" are offered beside the search
choices. Choosing one pushes `Announce` on top. When it finishes, or is reversed to
`before` (which includes the `Run` frame), the search is still there. The spell
goes on the stack above the resolving one, and nobody gets priority (608.2g).

**A mana ability that reveals or draws, during an illegal cast.** Under the
pinned 605.1a, an ability whose own cost or effect moves cards to or from a
library is not a mana ability. It can still happen through replacement effects
(paying life replaced by exiling library cards). Those batches are flagged as
irreversible and re-committed after the restore (§7). Merely replaying the
player's inputs would be wrong: if the spell came from the top of the library, it
is back on top, and the replay would exile it.

**Mindslaver** (`ending.rs`). `ask` sets `decider` from the player-control effects; the latest
wins (724.1a). `player` is unchanged, so costs, permissions, and objects are the
controlled player's (724.5a). Conceding is not a decision the engine asks for; it
is a separate call by the real player (724.6).

**Subgames** (`new_games.rs`). While a subgame is played, it is the `Game`, and the main game is
kept inside it (`Game::main`), so running, deciding, and observing need nothing special. Both
have the same table of cards; each card has an object in only one of them. `Game::sample`
exchanges unknown cards across both, since a player doesn't know which cards the opponent's hand
in the main game keeps out of the subgame. When the subgame has a result, `run` puts the main
game back, with the cards in its libraries, and goes on with the effect.

**Teams** (`teams.rs`). `Config::teams` says who plays together. If they share their turns,
`turn.active` is the first of them, and `is_active` is true for all; if they share a life total,
events change it for each of them.

**Several turns at once** (`markers.rs`). In a Grand Melee game, `Game::turn`, `stack`, and `frames`
belong to one of the turn markers. `change_turn` puts them away and goes on with the next one, which
happens only where players would begin to pass, so that nothing is unfinished.

**Cards that stay in the command zone** (`casual.rs`). Vanguards, schemes, and conspiracies are
controlled by their owners while they are face up there, and `Object::works_in` lets the abilities of
anything controlled in that zone work. `must_stay` stops every move out of it. Scheme decks are
`Zone::Schemes`; a scheme is set in motion by a template in `actions.ron`, and a state-based action
puts it back.

**Planechase** (`planes.rs`). Planar decks are `Zone::Planes`. Nobody stores who the planar controller
is: it follows from the active player, and `hand_over_planes` changes the controller of what is face up
as a turn begins and before a player leaves. Planeswalking is a template in `actions.ron`. The
planeswalking ability is in `rules.ron`, like other abilities without a source. The planar die has an
event of its own, `Event::PlanarDie`, so nothing that asks for a number sees it.

**Ante** (`ante.rs`). `Zone::Ante` is a shared zone like exile. The owner of a card can change
(`Event::Own`), in `Game::cards` as well as in the object, and then it changes hands if each player has
such a zone of their own.

**What a draft leaves behind** (`drafts.rs`). `Player::notes` holds what a player noted, which everybody
can see. `Object::set_aside` of a card in exile is the name of the card it was exiled for before the game.

**Restarting** (`new_games.rs`). A new game takes the place of the old one, with objects for all
cards but the exempted ones, which keep theirs. The rest of the resolving effect is a frame
between the setup and the first turn (728.4).

**Merged and melded permanents changing zones.** One object departs, one `Move`
event is committed, and `became` and `also` list one new object per component. "A creature
dies" matches the event once; "a card is put into a graveyard" counts components.
Effects that follow the object get all of them (713.8c, 731.3c).
A replacement applies to the event and so to all components (713.8d); 731.3e
(token and card components) splits the destination per component.

**Phasing with attachments** (`phasing.rs`). A phased-out permanent keeps its zone and
everything on it, but is in the list `phased_out` instead of `battlefield`, and
`Game::present` doesn't find it, so code that means to see it has to ask for it. Its
characteristics stay as they were. `Object.phased` says what it phased out with, if that
was "indirectly" (it returns with it), and whether it waits for an event (610.4). One that
phased out directly rechecks its host (702.26i). No event is a zone change.

**Oblivion Ring leaving early.** The leaves trigger resolves first and reads
`(ring, instance, link)`: empty, so nothing returns. The enters trigger then
exiles its target and writes to the same key. Nothing reads it again, so the card
stays exiled. Storage outlives the permanent because it is in the game.

**A source acting after it left.** Damage and values name the source by `ObjId`.
Reading a departed object yields its last-known information (608.2h, 113.7a), so
lifelink, color, power, and controller are right. A static ability cannot do this,
because the layer engine sees only present objects (604.7).

**A player leaves a four-player game.** `leave(p)` follows 800.4a in order: end
effects giving `p` control, remove everything `p` owns (phased-out included),
remove `p`'s non-card objects from the stack, exile what `p` still controls. It is
run immediately from the driver, not as an SBA. Later rules are guards in one
place each: entering or creating under an absent player (800.4b, d), `ask`
(800.4f–h), turn advance (800.4k, m), and an absent active player (800.4j).
`default_controller` is stored separately from `controller` for 800.4c.

## 11. Attacks on this design

- *Input replay for reversal.* Rejected; see the mana case above. This is why
  committed events must carry the ids they created.
- *Triggers checked after each event.* Would break simultaneous deaths, so
  matching happens once per batch with two views.
- *Storing link data on the permanent.* Lost when it leaves; moved to the game.
- *Preview by asking only the entering object's own abilities.* Misses external
  effects that grant or remove abilities (Yixlid Jailer, Blood Moon and shocklands),
  so the preview uses the full layer engine.
- *Object ids as information.* Sequential ids would reveal a card's library slot
  after a shuffle; hence new ids on shuffle.
- *Forced choices skipped silently.* They would be missing from replays and from
  loop detection, so `ask` records them as automatic.
- *Known weakness: rebuild cost.* Computing dependency by trial is quadratic in
  the effects of a layer. The read/write test keeps it rare enough: `PROGRESS.md` has the
  number of games per second.
- *Known weakness: arbitrary-depth lookahead in 601.4–601.5* ("may consider any
  other choices"). The legality check for an early choice must search later ones.
  Plan: a bounded search over the remaining announcement, on clones.
