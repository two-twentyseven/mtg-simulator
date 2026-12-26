# MTG rules engine

A Magic: The Gathering rules engine in Rust with a Python API, built from the official
Comprehensive Rules. It is unfinished: `docs/PROGRESS.md` says what works and what is next.

## Set up on a new computer

You need git, a C linker (on macOS: `xcode-select --install`), Python 3.12 or newer as
`python3`, [Rust](https://rustup.rs) with clippy and rustfmt, and
[uv](https://docs.astral.sh/uv/). Last used with Rust 1.100.1 and uv 0.13.7 on an Apple silicon Mac.

```bash
git clone https://github.com/two-twentyseven/mtg-simulator.git
cd mtg-simulator
python3 rules/ledger.py fetch   # downloads the pinned rules text, which isn't in the repo
uv sync                         # Python environment, and a first build of the engine
./verify                        # every check; takes 10 minutes or more
```

If the rules can't be downloaded, copy `rules/source/cr.txt` from another computer. Its
hash is checked against `rules/PINNED.toml`.

## Continue the work

- With Claude Code, open this folder and say "continue". `CLAUDE.md` tells it to read the
  brief, the progress notes, and the architecture, and to go on from "Next step".
- `main` holds only commits that passed `./verify`. Work that wasn't committed and pushed
  is only on the computer where it was done, so push before you switch.
- Work on one computer at a time, and `git pull` before you start.
- To keep a personal email out of the public history, set the GitHub no-reply address in each
  new clone: `git config user.email "<id>+<user>@users.noreply.github.com"`.

## Documents

- `docs/BRIEF.md`: what is being built, and how
- `docs/PROGRESS.md`: what is done, the next step, known problems
- `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`: the design, and choices where the rules are unclear
- `docs/CARD_FORMAT.md`: how to define cards, and `docs/CARD_REFERENCE.md`, every part of the format
- `rules/ledger/`: the status, code, and tests of every rule
