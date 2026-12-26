# Decisions

Interpretations of the CR and significant engineering choices, newest last.

- **CR version.** Pinned to the text effective November 6, 2026 (`rules/PINNED.toml`),
  the version linked from the rules page on 2026-12-22. The text is copyrighted,
  so it is downloaded, not committed; the ledger holds hashes only.
- **RNG in-tree.** Reproducibility must survive dependency upgrades.
- **Card files are RON, with JSON accepted.** RON writes Rust enums without the
  noise of tagged JSON, which matters for hand-written fixtures. Both go through
  the same serde types, so tools can emit JSON.
- **Examples get their own ids** (`601.2c#1`), so coverage of CR examples is
  counted separately from coverage of rules.
- **Graveyard order is asked** (404.3), unless `ask_graveyard_order` is off. It
  matters only to old cards, but it is a choice the rules give.
- **Unknown cards in a hand are counted, not listed.** Their ids would show how
  long each has been held. A human could track that too; the CR does not say
  players may, so observations leave it out.
- **A spell can be announced without enough mana for it** and is then reversed
  (734.1). Agents that build answers with `Decision::next` are offered that only
  when nothing else is possible.
- **Casting is offered only if the player's mana could pay.** The estimate errs
  towards offering.
- **A draw by 104.4b** is declared when the same state comes back three times
  after 50 checks for priority in which nobody could do anything but pass. Choices
  that have to be made, such as targets, count as a way out only if they are one:
  a copy of the game tries them all, up to 300 states, and if that isn't enough the
  game goes on. A
  mandatory loop in which something grows never repeats a state, so it ends at
  the decision limit, as `aborted`.
- **Undoing an action** (734.1): a player decides for each mana ability whether to
  undo it. One stays if the mana it made was spent on another that stays, or if
  it moved cards to or from a library.
- **A payment begun and not completed** while something resolves counts as not paid,
  and the game goes back to before it, including mana abilities activated for it
  (118.3, 118.12). It is offered only if all its parts can be paid together.
- **Payment order isn't asked** unless `ask_payment_order` is on. It hardly ever
  matters, and would add a question to many spells.
- **Counters are chosen by position**: the kinds on a permanent are in alphabetical
  order, so a choice is a small number instead of a string.
- **Mana remembers what comes with it**, not the ability that made it. Who controls
  a "when that mana is spent" trigger is whoever controlled that ability, even if
  the mana has moved to another player (106.13, 603.7d).
- **Choices still open while proposing a spell are taken to go whichever way makes it
  legal**, so an action can be offered that then proves illegal and is reversed
  (601.2e, 734.1). An X nobody has announced yet is treated the same way.
- **An arranged library** ("put them back in any order") is new objects, known only to
  the player who arranged them.
- **Invented cards in tests** are allowed only where no real card was found that shows
  what a rule says (`Scenario::define`); the test says so.
- **Two blockers that each block the same two attackers with trample**: what has to be
  left for the second attacker is worked out blocker by blocker, so in a few such
  cases a legal division of the first one's damage isn't offered (702.19b). An illegal
  one never is.
- **"The next time" covers all the damage dealt at once** that the effect applies to, by one
  source or several, to one recipient or several (615.8). What else the effect does counts all
  of it. A shield for an amount is divided by the affected player in one decision (615.7).
- **Self-replacement effects** (614.15) are part of how the spell's instruction is worked out,
  before an event is proposed. They come first, and can act on what can't happen, by themselves.
- **A shield for "the next time" isn't used up by damage that can't be prevented** (615.12
  says so of shields in general).
- **What enters is worked out in advance** (614.12): its future characteristics come from a
  scratch copy of the game in which only that event has happened. The result is kept under the
  ID it will have, as an object that is not there yet, so nothing counts or targets it.
- **Costs paid "as this enters" are paid before it enters**, one permanent after another, so what
  was paid for one can't be used for the next (614.12b).
- **Whoever would control a permanent chooses among the effects on how it enters**, also once an
  effect has changed that (616.1, ruling for Gather Specimens).
- **Loyalty and defense counters are counters it enters with** (306.5b, 310.4b), so effects that
  add to the counters put on something apply to them.
- **If several permanents enter and a player has choices for them**, that player chooses which one
  comes next only while more than one of them has a choice left (101.4c).
- **A static ability that makes something a copy** ("enchanted creature is a copy of the chosen
  creature") uses what was copied when the creature was chosen (707.2c, ruling for Metamorphic
  Alteration), with the timestamp of its source. If one makes the source of another a copy,
  they apply in timestamp order.
- **Life gained for prevented damage is part of the damage event** (120.4d, second example: Awe
  Strike and Worship), although 615.5 puts the rest of such an effect directly afterward.
  Anything else a prevention effect does, such as drawing cards (121.7), happens afterward.
- **"Damage that would reduce your life total to less than 1"** looks at the player's life after
  everything in the same event, so two attackers together can't take the last life.
- **A card drawn while a spell is being cast** (121.8) can't be seen by anybody, its owner
  included, until the spell has been cast.
- **"You may look at an additional two cards each time you surveil"** (701.25b) is written as an
  optional replacement: surveil two more. The player decides for each such permanent separately.
- **Several players who would scry different numbers at once** (after "scry that many plus one"
  for one of them) do so one number after the other, not all at the same time (701.22c).

## Cards from outside the game (400.11, 100.4)

`Zone::Outside` holds each player's sideboard. The rules say that it isn't a zone; it is one here
only so that cards there can be found and moved like others. Nothing looks there without naming it.
A player's cards outside the game are always their sideboard, never a larger collection, as in
tournaments. `Game::sample` treats the split between deck and sideboard as known (as it does the
decklist) until a card has been brought in without being shown.

## Keyword abilities (702)

- **Variants count as the keyword itself** wherever something looks for it, takes it away, or changes
  its costs: typecycling for cycling (702.29f says so), megamorph for morph (702.37b), equip
  planeswalker for equip, and trample over planeswalkers for trample. For the last two the rules only
  say "variant".
- **Changing a word in the text of a card** (612.2) changes what stands after a keyword, not the words
  in the rule that defines it: fear still says "black".
- **Protection from a player** (702.16k) also stops that player's abilities when their source is
  controlled by somebody else.
- **"Already attached"** (702.16p) goes by timestamps: what is attached with a timestamp not later
  than that of the Aura giving the protection was there before.
- **Counters from combat damage** (wither, infect, toxic) aren't put by an effect (609.1), so Doubling
  Season doesn't change them; those from other damage are.
- **All life from one source with lifelink at one time** is one event, also when the damage goes to
  several places (702.15e, ruling for Ajani's Pridemate).
- **Banding and trample (702.22j).** The defending player divides the damage of an attacker blocked
  by a creature with banding "among any creatures blocking it", so none of it tramples over.
  Forming bands is a series of questions, one for each creature that can begin a band.
- **Modes that can't be paid for aren't offered** (700.2h, 702.120a): with {R} and four more mana,
  a spell with spree gets only one mode for {2}. The same goes for entwining and for declining an
  offering that is the only way to pay, or to cast the spell now.
- **Reducing a cost by hybrid mana** (118.7e): the payer is asked for a half (`Reason::ReduceBy`) if
  more than one would take something off.
- **A card discarded with madness** that isn't cast is found by effects that refer to it (400.7k),
  also when a replacement effect puts it somewhere else than the graveyard, if that is public.
- **"Remains revealed"** (702.49b, 702.57b): once revealed, a card in a hand stays known to everybody
  until it leaves the hand, even after the time those rules name. The players have seen it, and the
  observation never forgets what a player knew.
- **A card with recover that dies as a creature** isn't in the graveyard before the event. Its own
  ability functions only there and doesn't look back, so the reminder text's "another" is left out.
- **A copy of a foretold spell** wasn't foretold: 702.143c speaks of "a spell that was a foretold
  card before it was cast", and a copy never was a card.
- **Suspend** (702.62c): whether the card "could begin to be cast" goes by its type and by effects
  that forbid it, not by whether it has targets or could be paid for.
- **The foretell cost of another player's card** isn't shown, as it would tell which card it is.
  Two cards foretold by one player can be told apart by their order (702.143e).
- **What a creature was attacking** (702.190b) is a record of the past, so a static ability may use
  it although the creature has left. 604.7 forbids last-known information, not that.
- **A paradigm spell's copy** (702.192a) is made from the object as it last was, wherever its card is
  by then: the text says "this object", not "the exiled card".
- **Morph and disguise on one card** don't occur together. If they did, it would be cast with
  disguise.
- **Several cards cloaked or manifested from a library** (701.40e, 701.58e) enter one after another;
  those from exile, as in "cloak those cards", at the same time.
- **Compleated** (702.150a) changes how many loyalty counters are put on the permanent as it enters,
  so its controller orders it with other effects about counters (616.1).
- **Bestow and splice** are remembered with the choices made while casting (`Announced`), and what
  they change follows from that. So a copy of the spell has them too (702.103c, 707.10; the rulings
  for Everdream and Fork say so for splice), and a copy of the permanent doesn't.
- **Assist** (702.132a): a spell is offered if the player could pay for it with as much generic mana
  as another player could be seen to have: from their mana pool and public zones, not from their
  hand, since offering it would give that away. If less help comes, the spell is taken back, and
  each player decides about undoing their own mana abilities (734.1).
- **Abilities without a source** (speed, 702.179d) belong to a hidden object that is in no zone.
- **Piles of face-down cards in exile** (406.4) are the cards exiled by one event, so at the same
  time and in the same way. A player who chooses one they can't look at gets a random card of its
  pile, whichever they named. That goes for costs too (Cryptic Cruiser). The card is revealed by
  being put into the graveyard, although 406.4 would keep it hidden until the cost is fully paid.
- **"Casts it if able"** (118.8c, Wild Evocation): it is optional if it has a mandatory cost about
  cards with a stated quality in a hidden zone, or one that needs mana which isn't in the pool yet,
  as nobody has to activate mana abilities (118.3c).
- **"If you cast it any time a sorcery couldn't have been cast"** (Armor of Thorns): by the ruling,
  only if nothing but its own ability allowed it. With another permission there, that one is used.
- **The Ring** (701.54c): the emblem has all four abilities from the beginning; those that need the
  Ring to have tempted its player more often are triggered abilities with that as a condition. It
  only ever goes up, so nobody can tell the difference. By the rulings, the emblem comes first, then
  the count, then the choice, and choosing the same creature again counts as choosing it.
- **Several instances of one keyword** (607.1, 607.5, 702.157b): what was paid is remembered with
  the name of the cost and with which effect gave the ability (`paid_as`). Those that are printed
  twice on a card are told apart when it is read.
- **Delayed abilities of dash, blitz, and warp** (608.3g) come from the spell, not from what the
  permanent is. An effect that gives only the spell dash still returns the permanent.
- **Sunburst on something that enters as a copy** (702.44a): only effects of layer 4 are
  "type-changing effects", so what it copies counts.
- **Cards revealed for a time** (forecast, 702.57b) stay in the observations of who has seen them.
- **Designations** (701.54b, 701.60b) aren't characteristics. Effects in every layer can see them,
  whatever layer the abilities that come with them apply in.
- **Checking stays complete in every `./verify`.** Playing fewer games with older decks in ordinary
  runs was considered, to save time, and not done: a change to the engine can break any deck.
  The time was found in the builds instead: `.cargo/config.toml` gives the tests the linker flags
  that maturin uses, so the engine isn't compiled a second time for Python (macOS only; there an
  undefined symbol shows when a program starts, not when it is linked).
- **A copy of a Room spell** becomes a token with the same half unlocked. By the letter of 709.5d
  neither half of it "was cast", but the release notes for Duskmourn say that the copy keeps which door
  was cast and that the token enters with it unlocked. A Room that is put onto the battlefield, or a
  token that copies a Room permanent, has both halves locked.
- **Daybound and nightbound turn permanents at once** (702.145c, 702.145f), as part of the event that
  made it day or night. So an effect that would replace the transforming doesn't apply; no card with
  daybound has one of its own.
- **The card reference is given to a game** (108.1, 201.4): all fixtures, for games started from
  Python or by the batch runner. It is kept, and saved with the game, only if a card of the game
  has somebody choose a card name. Without one, players choose among the names of the cards
  they own, since any other list would give away what their opponents play.
- **A prepared permanent's copy is created right after the batch** in which it became prepared
  (723.3c), before triggers are looked for, from what the permanent is then.
- **Card data with a field that doesn't exist is refused.** Four fixtures had one, which
  had been ignored and made them do something else than their text.
- **A melded permanent is one object of its own kind** (`ObjKind::Merged`), which holds its
  characteristics and its cards. Each card is known by the object it was before, so that its owner can
  put them in an order (713.8a). One event moves them all; the cards it becomes are the event's
  `became` and `also`. In a graveyard they can lie apart (404.3).
- **An order in exile is asked for only with `ask_timestamp_order`** (713.8b): it is about timestamps.
- **What a merged permanent is, is worked out from its components** (`Game::remerge`) whenever one of
  them changes: it merges, turns over, or is flipped. Each knows when it merged, and whether over or
  under what was there, so a copy effect from between two mergings replaces only what was there
  (731.2a, 613.2a). The object's own status is that of the topmost component.
- **A mutating creature spell has its target from a spell ability** of the keyword, which is there only
  if the mutate cost was paid, and resolves by doing what that says. If the target is illegal, it
  goes on as a creature spell (702.140b).
- **Observations name the face-down components of a permanent only to its controller** (708.5).
- **Each player owns one of every dungeon card in the `Reference`** of the game, since dungeon cards
  are no part of a deck or sideboard (309.2). Without a reference nobody owns any, and venturing
  does nothing. They aren't objects until they are brought into the game.
- **"For each nonland card milled this way, that player loses 1 life"** of rad counters (729.1) is one
  loss of that much life, as with other effects that count something.
- **Instructions after "end the turn"** (Glorious End) are followed right after the stack is exiled,
  before the check of state-based actions, since the spell has not finished resolving (725.1).
- **Who controls another player learns what that player sees** (724.4), and goes on knowing it once
  the control ends, as with revealed cards. Their sideboard stays hidden.
- **Sideboards go along into a subgame** and stay outside it (730.4), so that cards from there can be
  brought in. What has been brought in is one of the cards that go into the main library (730.5).
- **Conceding during a subgame** concedes the subgame, as the game that is being played (104.3a).
- **Names "originally printed in" an expansion** (206.3) are generated from the lists in the rules by
  `rules/gen_expansions.py`, like the subtypes. No other card data has an expansion.
- **"Nth from the top"** (401.7) is `nth` of a `Move` to a library, counted from 1.
- **Tokens by the name of a card** (111.11) come from the `Reference` a game is given, or else from
  the cards in the game. If neither has the name, no token is created.
- **Calling a coin is no decision**: both calls are equally good, so a flip is won or lost (705.2).
  With Krark's Thumb the player chooses which coin counts only if the coins differ.
- **Which of several tied lowest rolls is ignored isn't asked** (706.6): the dice are of one kind, so
  nothing depends on it.
- **After a roll, its player is offered every way to change it in one list**, rerolls first and then
  increases and decreases (706.2b), each ability once for each die. Dice count as rolled, and
  abilities trigger, once nobody changes anything any more. A rerolled die is still the same roll.
- **An action in which a coin was flipped or a die rolled isn't taken back**, like one that revealed a
  card (734.1 names only libraries): otherwise players could try again until the result suits them.
- **Attraction decks are a zone of their own here** (`Zone::Attractions`), though the rules put them in
  the command zone (718.2): face down, in an order nobody knows, and never touched by effects. The
  junkyard is the owner's cards in the ordinary command zone (718.6a). They do nothing there.
- **Attractions are visited together** (701.52a): one event for each, at the same time, so that
  "whenever you visit an Attraction" triggers for each and nobody orders the visits.
- **A sticker goes where a blank line is, if its place is chosen there** (123.6a, 123.6b): "Wolf in
  _____ Clothing" with "Minotaur" after two words is "Wolf in Minotaur Clothing", as the card is meant.
  The rules only say that the line isn't a word.
- **The game picks three sticker sheets at random itself** if a player brings more (103.2d). Fewer are
  allowed: that there are at least ten different ones (123.2a) is a matter of deck checking.
- **Stickers on things in the main game are in use during a subgame** (123.3): they are on objects that
  the player owns. In a restarted game they are all free again.
- **How big an Attraction deck has to be isn't checked by a game**, like the size of a deck. That it
  has only Attractions, and that other decks have none, is (108.5, 718.2).
- **The layers pass over cards nothing has happened to** (`Objects::settled`, `Card::plain`): most cards
  in libraries, hands, and graveyards. Any change to an object lifts that; a change of the card
  table has to call `Objects::unsettle`. The invariant check works everything out without it.
- **The property tests use the allocator mimalloc** (a dev-dependency), which makes them about an eighth
  faster. The engine and the Python module don't.
- **Which permission a card is played with is asked** (601.3, 611.3d) only if it matters: if one of them
  can be used once a turn or gives the card something (Serra Paragon) and there is another.
- **What would be put into two zones at once** (400.6) is asked of its controller, or of its owner if
  it has none, as part of the event in which it happens.
- **"Plays that card if able" (Word of Command) is tried once** (724.7): if what the controlling player
  chooses turns out to be illegal, the game goes back and nobody has to try again. All mana from
  abilities activated along the way has to be spent on it, or the attempt is illegal.
- **A subgame can fetch cards from the main game only if their owner knows which they are** (730.4,
  730.4a): those in public zones, and those the owner has seen. A permanent made of several cards
  isn't offered: no rule says which of its cards would come, or whether all of them would.
- **Modes that need a kicker** (601.4): a player chooses modes first, as in 601.2b. If their number is
  only allowed with the kicker, that has to be paid later, so they are offered only if it can be.
- **Players who keep undoing each other's actions** (733.3): after 40 actions in a turn, the game
  compares states whenever a player gets priority. If several players led it back to one, the first of
  them in turn order can't do the same thing in it again. How often an ability was used doesn't count,
  nor how much life was lost this turn and the like once it is over 30; the same goes for draws by
  a mandatory loop. One player alone may go on up to the decision limit.
- **A mandatory loop that can end by itself isn't a draw** (104.4b, 733.4): what is left of a "prevent the
  next N damage" shield is part of the state that is compared, and if coins, dice, or shuffling play
  a part, the same state has to come up 1000 times instead of 3. A way out that chance can take is
  then as good as certain to have been taken.
- **There are no shortcuts** (733.1, 733.2): agents make every choice, which a shortcut only announces.
- **Circled colors are part of a card's name in a deck list** (207.5): "Cryptic Spires (W U)". The plain
  name is refused with a hint, since the colors are chosen as the deck is made.
- **Questions about abilities name the kinds they are about** (`Game::working(&[Has::Cant])`, `kinds.rs`), so
  that objects without any are passed over. `Objects` remembers the kinds of each object until it
  changes; the invariant check compares them with the real ones. A new kind that is asked about has
  to be added to the list there.
- **Dependencies are built with full optimisation for tests**: that happens once, and makes the random
  games about 4% faster. More for the engine or the tests costs as much in building as it saves.

## Several players (8xx)
- **Whoever leaves in the middle of something** (800.4a): what they were casting, activating, paying for,
  attacking, or blocking with isn't finished, and their spells and abilities stop resolving where they
  are. If another player is in the middle of casting or paying for something at that moment, they
  finish that first, and what was about to happen at once happens.
- **A concession can't be undone** (104.3a): if casting a spell is taken back (734.1), whoever conceded
  meanwhile has still left.
- **Who declares again when somebody leaves** (508.1, 509.1, 805.10): the rest of a team that was attacking or
  blocking begins its declaration anew. Other defending players keep what they have declared.
- **If the starting player leaves before the first turn**, the next player has that turn, and nobody skips a draw.
- **Last known information about a player beats old rulings** (800.4i): an old ruling makes Entropic
  Specter 0/0 when the chosen player leaves. The rule now says that effects use what was last known
  about that player, so it keeps the size of their hand. That goes for the cards in their hand,
  library, and graveyard, and for the permanents they controlled.
- **Who answers for somebody who has left** (800.4g, 800.4h): for a spell or ability, its controller chooses
  another opponent, or answers if there is none; for a rule, the next player in turn order does.
- **Cards that were face down are named to everybody as their owner leaves** (702.143f, 708.9):
  `PlayerView.shown` lists them, since the cards themselves aren't in the game any more.
- **Redistributing life totals** (119.7, 119.8): each player gets one of the totals, and a player is only
  offered those they can get, so that everybody can have one in the end.
- **"Nobody else blocks" is known once the last defending player has declared blockers** (802.4a), so
  "blocks alone" triggers only then, although defending players block one after another.
- **Players sit in the order in which they are given** (800.5). Seating them at random (806.3) is up to
  whoever makes the game, later the batch runner.
- **Limited range of influence works in one place** (801): `has_qualities` says no to whatever is out of range
  of the controller of a spell or ability. Targets, choices, effects, triggers, and prevention all ask it.
  Named objects such as "that player" are checked as an effect looks them up (`refs`). Combat damage
  isn't limited, since creatures can only attack within range anyway. Other damage is limited by the range of
  its source's controller (801.2, 801.10).
- **Seats close up as the next turn begins** (801.2c). Attacking left or right (803.1a, 803.1b) goes by the
  next player who is still in the game, at once.
- **Players for whom the game is a draw, while others go on** (104.4e, 104.4f), leave it with the reason `Drawn`.
  The game's result is that of the players who go on.
- **Who is part of a loop** (801.16): the controllers of what is next to resolve while the states come round
  again. What waits below on the stack all the while isn't part of it.

## Teams (804, 808, 809, 811)
- **Teams, ranges, and whom one can attack are separate options** (`Config`), and `teams.rs` sets them as
  each variant usually does. Seats are in the order of the decks, so a team decides its order that way.
- **A team wins with everybody on it** (104.2c), also those who had lost before: `TeamWin` lists them all.
- **If an effect says that a player wins**, that player's opponents lose (104.2b, 801.14), and so the whole
  team wins unless an opponent was out of range.
- **Teammates always know each other's hands** (808.5, 809.7), instead of asking to look. In Alternating Teams
  only those who sit next to each other do (811.5), and that includes two whose neighbor in between has left.
- **The creatures' ability to be deployed** (804.2) is given in layer 6 before all other effects there, so
  "loses all abilities" takes it away.

## Shared turns and Two-Headed Giant (805, 810)
- **`turn.active` is the first player of the active team** in the order of seats who is still in the game (the
  primary player, 805.2). `is_active` says whether it is somebody's turn, and `side` who shares it. Because a team
  sits together, turn order already goes through one team after the other.
- **The primary player makes the team's joint choices**: attacks, blocks, and the order of all abilities that the
  team puts on the stack (805.7, 805.10b, 805.10d). The team can't be asked to agree.
- **Where a team may act in any order it likes**, the primary player says who goes first
  (`Reason::TeamOrder`) for mulligans (805.3a), actions with opening hands (103.6c, 805.3b), simultaneous choices
  (805.6: discarding, sacrificing, searching, "each player ..."), and draws if an effect that everybody can
  see may let them choose something as they draw (121.2d). They aren't asked if fewer than two of them have
  something to choose. A team is asked once the teams before it have chosen.
- **A team has priority as long as one of its players hasn't passed** since anybody has done something (805.5). Whoever
  has just done something is asked first, then their teammates.
- **Each player has the life total and poison counters of the team** (810.4, 810.10); what happens to one player is
  applied to all of them, but counts as life lost or gained only for that player (810.9).
- **An ability about "each player's upkeep" triggers once for each active player** if its text has
  `TriggeringPlayer`, and once otherwise (805.4d).
- **Shared turns and shared life are two options**, since Archenemy uses only the first (805.1, 904).

## Grand Melee (807)
- **The game goes on with one turn at a time** (`markers.rs`). `Game::turn` and `Game::stack` belong to that turn; the
  others are put away with everything that is counted per turn. Every time players would begin to pass, another turn
  goes on. So the turns take place at the same time, but each question still has one definite place in an order.
- **Which stack something goes on** (807.5b) is the one the player has priority for when casting it. Somebody with
  priority for two of them is asked for each in turn, which is how they choose.
- **"This turn" is the turn in which an effect began.** Damage is removed from all permanents in every cleanup step,
  as 514.2 says.
- **"It's your turn" is true during any turn of that player**, but sorceries wait for the player's own turn to go on.
- **There is always one marker**, even with fewer than four players (807.4a would give none).
- **The game doesn't change turns while there may be a loop**, or the loop would never be noticed.

## Vanguard, Archenemy, and conspiracies (902, 904, 905)
- **Their cards are given apart from the deck** (`Deck.vanguard`, `Deck.schemes`); conspiracies are in the
  sideboard, and their owner is asked which to use. A vanguard works in any game, so that experiments can mix them.
- **A scheme deck is a zone of its own** (`Zone::Schemes`), although it is a part of the command zone (904.4). That way
  hidden schemes are treated like the cards of any other deck.
- **"Set a scheme in motion" means the top one** unless the instruction names one that is face up.
- **An archenemy goes first in subgames and restarted games too** (103.1b). Power Play applies there as well (103.1c).
- **Vanguards go into a subgame, conspiracies stay behind** (730.2b says so only for vanguards); more conspiracies can
  be put into the subgame's command zone from the sideboard, and they go back there afterwards.
- **In a restarted game conspiracies are there from the start** and new names are chosen, since the old choice belongs
  to the game that ended (728.2).
- **In Archenemy Commander, one player with ten poison counters loses the game for the team** (904.13c): the shared life
  total brings the rules of 810.8 along, by which a team loses together.
- **What others know about a face-down conspiracy** is that it is one with hidden agenda. `Game::sample` guesses the card
  and its names; it draws names from the owner's deck, since any other would be pointless.

## Planechase (901)
- **`Config.planechase` says whether each player has a planar deck or everybody shares one.** For a shared deck, the
  cards the players bring along are put together. It is kept in the first player's list, and its cards change owners
  with the planar controller (901.15b).
- **A teammate who may planeswalk does so for the planar controller** (901.12): the ability belongs to whoever rolled
  (901.8), but only the planar controller can planeswalk (701.31a), and the die would do nothing otherwise.
- **"You" on a plane is both teammates** for effects and triggers (901.12c).
- **A planeswalking ability ends when a plane leaves the game** if it is on the stack right then (901.10a). One that
  triggers later isn't affected. A phenomenon that leaves doesn't end it. An ability of a phenomenon goes on under the
  next planar controller (901.10b), also if it is resolving right then.
- **In Grand Melee, there is a plane for each turn marker.** A planar controller who leaves takes their plane along
  if a marker goes too (901.14b), but the rules may designate another player's marker. When that one is removed, its plane
  stays for the turn that has none. If no turn needs it, it is put away without planeswalking.
- **The planar die isn't affected by "roll that many dice plus one and ignore the lowest"**, which compares numbers (706.7).
- **In a subgame the planar decks are used without what is face up**, and if a deck has no plane left there is no
  starting plane, because looking for one would never end (103.7).
- **Not covered:** cards that change what rolling results in as a whole, such as Fixed Point in Time, and a second
  planar deck such as that of Norn's Seedcore.

## Ante and drafting (407, 905.1, 905.2)
- **A game is played for ante only if `Config.ante` says so.** Otherwise a deck with cards about ante is refused,
  although other illegal decks aren't: 407.3 says that these can't be brought into the game at all.
- **Changes of ownership last**, also from a subgame to its main game and into a restarted game. In a subgame, everybody
  antes again, and its winner owns what is there (407.2, 730.2).
- **When a team wins, the ante stays with its owners**: 407.2 knows only one winner.
- **A draft isn't simulated.** Games start from decks, and what was noted (905.2b) is part of a deck (`Deck.notes`). The
  cards that were drafted and aren't played are the sideboard, from which cards are set aside before the game (607.2n).

## Making decks (100.2, 100.4, 903.5)
- **Checking a deck is apart from playing** (`decks.rs`, `deck_problems` in Python): games take any deck,
  so that experiments can be made with any cards. The checker lists everything that is wrong.
- **What a format bans or restricts isn't checked**: that is in no rule of the Comprehensive Rules, and
  neither is which cards belong to Standard (903.12b).
- **A card pool is given without added basic lands.** What a limited deck doesn't use has to be in its
  sideboard (100.4b). Drafting itself (903.13b to d) isn't part of the engine.
- **A Commander deck can name a companion as its sideboard** of one card, because it comes from outside the
  game. It has to fit the commander (903.11a).
- **Faceless One can be the only commander**, although it is a Background: 702.124k asks for a commander with
  "choose a Background", and it has that itself.

## Commander (903)
- **A deck's commanders are given apart from its other cards** (`Deck.commanders`), each perhaps with
  the color chosen for it (607.2p), since that choice applies while the deck is made. A game only refuses
  more than two. Whether a deck is legal is for the deck checker, so that experiments can bend it.
- **Color identity is worked out from the card data** (903.4): mana symbols in costs and abilities, color
  indicators, and what defines colors, on every face. `check_oracle.py` compares it with Scryfall for
  every card. Basic land types are apart from it (903.5d).
- **The state-based action asks once** (903.9a): one question to the owner for all of their commanders that
  have just been put into a graveyard or exile. An owner who can't know that a face-down exiled card
  is their commander isn't asked, because the question would tell them.
- **Going to the command zone instead of a hand or library** (903.9b) is an ordinary replacement effect
  without a source. It alone can apply again to the same event.
- **Cards from outside a Commander game** (903.11a) that don't fit the commander, or that share a name
  with a card their owner has in the game, aren't among those that can be chosen. For a companion, its
  special action isn't offered.

## Built-in players (brief, section 8)
- **Only what the player can see.** An agent gets a `Seat`, which gives it the question, an
  observation, and sampled games, never the true one. `Game::sample` sorts the unknown cards before it
  shuffles them, so games a player can't tell apart have the same samples, and the same agent gives
  the same answer in them. A test plays both and compares every answer.
- **The heuristic player tries things out** in one sampled game per decision and takes what `worth`
  likes best once the stack is empty, or after combat damage. Rules of thumb decide about mulligans,
  paying, attacks, and blocks. So it needs no knowledge of single cards, but it never plans for a later
  turn, holds nothing back, and doesn't play around what an opponent could have.
- **A budget in answers, not in time.** Each decision may go through a fixed number of answers, so
  that results are the same on any computer. On crowded boards it looks less far.
- **What fails isn't tried again.** An attack or a spell whose costs can't be paid after all is taken
  back (734.1). Whoever then chose the same again would go on forever, so it remembers for the step.
- **The idle player** keeps and passes: the opponent for goldfishing.
- **The Monte Carlo player** compares what the heuristic player would do with other answers, all in
  the same sampled games and with the same luck. It takes another one only if that is better by more
  than a standard error. When the heuristic player passes, it passes too: the rules of thumb that play
  on use up cards too early, which made it look good to waste one, and it lost more than it won.

## Experiments (brief, section 8)
- **Paired comparisons** pair single games: both versions get the same seed and the same first player,
  who changes from game to game. Playing each seed with everybody going first in turn was tried: 92%
  of those games had the same winner, so it doubled the cost and added little.
- **The interval of a comparison** is that of Bonett and Price for paired shares. Student's, which came
  first, contained the true difference in only 75% of cases when few pairs differ.
- **Who went first in a position** is worked out from the turn number, as if everybody had taken their
  turns in order.
- **Results have the numbers of the decks**, also with random seats (806.3, 807.3). Only the raw log has
  those of the seats. Teams, ranges, and archenemies go by seats, so random seats are refused there.
- **A position begins a turn of its active player**, so that turn is their first in `own_turn`.
- **Recording is part of the config** but not of the state: it changes neither hashes nor results, and
  sampled games have none of it, since the log can name hidden cards.

## From the last reading of the rules (M10)
- **"Defending player" where there are several** (508.5a, 802.2a): `Ref::Defender` is the player that the
  creature attacks, or the only one there is. A card that lets its controller choose says
  `Choose(from: [Defending], …)`, and one that targets says `ControlledBy(All([Defending]))`.
- **What a permanent could produce** (106.7) follows every replacement effect that applies if it is tapped
  for mana. If several do, any of them could be the last, and each one's mana counts.
- **A commander that comes back from a subgame** (730.5, 903.9b) waits in the main game's command zone while
  its owner is asked whether it stays there. If not, it goes to the library before that is shuffled.
- **Dungeons and emblems never leave the command zone** (309.2c), whatever an effect says. For emblems no
  rule says so, but none says where else one could be.
- **"Up to one target" and something that must be a target** (601.2c): the number of targets is announced
  first and can be none. Whoever chooses at least one has to choose what must be one.
- **An option that begins with choosing something** (608.2d) can't be chosen if there are fewer things to
  choose from than it says, also if nobody else can see that.
