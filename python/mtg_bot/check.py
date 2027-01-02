"""Whether the bot and its training are in order, with one command and without trusting anybody:

    uv run --group bot python -m mtg_bot.check
    uv run --group bot python -m mtg_bot.check --net runs/SOME-RUN/net.bin

Each check names the error it would find. All of it takes about three minutes. With a network, its strength
against the fixed group is measured as well, which takes six more. What came out is kept in `runs/checks.jsonl`, and something that
got clearly worse since the last time is said.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Collection
from datetime import datetime
from pathlib import Path
from typing import Any

import torch

from . import games, known, playbook, referee
from .logbook import Log
from .net import HIDDEN, MEMORY, PARTS, Net, load, with_more
from .runs import RUNS, code, run
from .train import Compared, Settings, cards_in, exam, train, wrong_weights

DECKS = games.ROOT / "crates/bot/decks"
LIMITED = str(DECKS / "limited")
#: A game of the tiny problem has to be won by this turn.
TURNS = 12


def rust_tests(folder: Path) -> str:
    """Hidden cards reach the bot, games can't be repeated, or seats aren't fair."""
    command = ["cargo", "test", "-q", "--profile", "bot", "-p", "mtg-bot"]
    done = subprocess.run(command, cwd=games.ROOT, capture_output=True, text=True)
    assert not done.returncode, (done.stdout + done.stderr)[-3000:]
    return "passed"


def the_referees_tests(folder: Path) -> str:
    """Useless bots are promoted, good ones rejected, the log can be changed unnoticed, or bot 2's judge is misread.

    They are here and not in `python/tests` because they start programs, which `./verify` can't keep account of."""
    names = [f"test_{what}.py" for what in ("referee", "judge", "guess")]
    files = [str(Path(__file__).with_name(name)) for name in names]
    command = [sys.executable, "-m", "pytest", "-q", *files]
    done = subprocess.run(command, cwd=games.ROOT, capture_output=True, text=True)
    assert not done.returncode, (done.stdout + done.stderr)[-3000:]
    return done.stdout.strip().splitlines()[-1]


def a_run_is_stopped(folder: Path) -> str:
    """A run that hangs uses the computer forever, or one overwrites another."""
    hang = (
        "import time; from pathlib import Path; from mtg_bot import runs; runs.GRACE = 1.0\n"
        f"with runs.run('hang', 'a run that hangs', 0.02, {{}}, where=Path({str(folder)!r})):\n"
        "    time.sleep(60)"
    )
    start = time.time()
    path = str(games.ROOT / "python")
    done = subprocess.run([sys.executable, "-c", hang], cwd=path, capture_output=True)
    took = time.time() - start
    assert done.returncode != 0 and took < 30, f"it ran for {took:.0f} s"
    [log] = folder.glob("*-hang/log.jsonl")
    assert "longer than it said" in log.read_text()
    for minutes in (0.0, 61.0):
        try:
            with run("long", "a run that is too long", minutes, {}, where=folder):
                raise AssertionError("it may take longer than allowed")
        except ValueError:
            pass
    return f"stopped after {took:.0f} s"


def played(folder: Path, net: Net) -> games.Games:
    net.save(folder / "net.bin", {})
    file, who = folder / "games.bin", folder / "net.bin"
    games.play(a=who, b=who, decks=LIMITED, pairs=4, out=file)
    return games.read(file)[0]


#: All parts there are, whether or not training uses them, but for the one that cheats.
FAIR = tuple(p for p in PARTS if p != "peek")


def fresh(parts: Collection[str] = FAIR) -> Net:
    torch.manual_seed(1)
    return Net(cards_in(LIMITED), games.words(), parts=parts)


def the_same_twice(folder: Path) -> str:
    """The network plays otherwise than it learns, or games come from old weights."""
    net = fresh()
    # A new one finds everything about equally good, which would hide a difference.
    with torch.no_grad():
        for p in net.parameters():
            p.add_(0.05 * torch.randn_like(p))
    g = played(folder, net)
    off = wrong_weights(net, g, 4000)
    assert off < 1e-3, f"{off} off"
    with torch.no_grad():
        net.option.weight.mul_(1.05)
    changed = wrong_weights(net, g, 4000)
    assert changed > 1e-3, "other weights aren't noticed"
    return f"{off:.0e} off; {changed:.0e} with other weights"


def more_to_see(folder: Path) -> str:
    """A network that is shown more plays differently before it has learned anything from it, or never sees it."""
    net, out = fresh(("facts",)), []
    with torch.no_grad():
        for p in net.parameters():
            p.add_(0.05 * torch.randn_like(p))
    for part, width in (("memory", MEMORY), ("peek", len(HIDDEN))):
        more = with_more(net, (part,))
        g = played(folder, more)
        new = slice(more.sees[0] - width, more.sees[0])
        seen = (g.globals[:, new] != 0).float().mean().item()
        assert seen > 0.1, f"{part}: there is nothing to see"
        if part == "peek":
            assert torch.equal(g.globals[:, new], g.hidden), "it sees something else than the truth"
        else:
            assert not g.globals[:, more.sees[0] :].any(), "a fair network's games show the hand"
        off = max(wrong_weights(net, g, 4000), wrong_weights(more, g, 4000))
        assert off < 1e-3, f"{part}: {off} off"
        with torch.no_grad():
            more.state1.weight[:, new] = 0.5
        assert wrong_weights(more, g, 4000) > 1e-3, f"{part}: it doesn't see it"
        out.append(f"{part}: {off:.0e} off, {seen:.0%} of it isn't 0")
    return "; ".join(out)


def better_answers(folder: Path) -> str:
    """Comparing answers doesn't make the better ones likelier, or makes up what they are worth."""
    net = fresh()
    net.save(folder / "net.bin", {})
    decks, out = str(games.ROOT / "crates/bot/decks/answers"), folder / "compared.bin"
    games.compare(games.PROGRAM, folder / "net.bin", decks, "20,4,2,1", 3, out)
    all_ = Compared(*games.read(out))
    assert all_.decisions > 50, f"only {all_.decisions} decisions"
    assert (torch.bincount(all_.decision) > 1).all(), "nothing to compare with"
    assert wrong_weights(net, all_.g, 4000) < 1e-3, "these answers were written down wrongly"
    assert bool(((all_.worth >= 0) & (all_.worth <= 1)).all()), "that is no chance to win"
    best = torch.zeros(all_.decisions).scatter_reduce(0, all_.decision, all_.worth, "amax").mean()
    how = torch.optim.Adam(net.parameters(), lr=1e-3)
    said = []
    for _ in range(150):
        hopes = all_.expected(net).mean()
        said.append(hopes.item())
        how.zero_grad()
        (-hopes).backward()
        how.step()
    share = (said[-1] - said[0]) / (float(best) - said[0])
    assert share > 0.5, f"it gets only {share:.0%} of what it could"
    return f"{all_.decisions} decisions, {share:.0%} of what choosing better could gain"


def twins(g: games.Games, wanted: torch.Tensor) -> torch.Tensor:
    """Which options are the wanted one of their step, or look just like it: two copies of a card, for example.

    This goes by what the network is given, not by what it makes of it: one that is broken may find all equal.
    """
    each = [g.row_card[g.object_row][:, None].float(), g.row_about[g.object_row]]
    objects = torch.cat([*each, g.object_group[:, None].float(), g.object_count[:, None]], 1)
    objects = torch.cat([objects, torch.full((1, objects.shape[1]), -1.0)])
    looks = torch.cat([g.option_about, objects[g.option_from], objects[g.option_to]], 1)
    return (looks == looks[wanted][g.option_step]).all(1)


def one_batch_by_heart(folder: Path) -> str:
    """The network can't learn: a part of it isn't connected, or the wrong thing is made likelier."""
    net = fresh()
    g = played(folder, net)
    b = g.pick(torch.randperm(len(g))[:128])
    counts = torch.bincount(b.option_step, minlength=len(b))
    # Something made up, so that nothing but the memory of the network helps.
    want = b.first_option() + (torch.rand(len(b)) * counts).long()
    win = (torch.rand(len(b)) < 0.5).float()
    how = torch.optim.Adam(net.parameters(), lr=2e-3)
    for _ in range(800):
        logs, value = net(b)
        loss = -logs[want].mean() + torch.nn.functional.binary_cross_entropy_with_logits(value, win)
        how.zero_grad()
        loss.backward()
        how.step()
    chance = torch.zeros(len(b)).index_add_(0, b.option_step, logs.exp() * twins(b, want))
    likely = float((chance > 0.5).float().mean())
    right = float(((value > 0) == (win > 0.5)).float().mean())
    assert min(likely, right) > 0.9, f"{likely:.0%} of the choices, {right:.0%} of the results"
    return f"{likely:.0%} of the choices, {right:.0%} of the results"


def tiny_problem(folder: Path) -> str:
    """Learning by playing doesn't lead to good play: here it is known how often the best play wins."""
    s = Settings(
        str(DECKS / "tiny"),
        against=str(DECKS / "nothing"),
        opponent="idle",
        turns=TURNS,
        exam_every=0,
    )
    with run("tiny", "a tiny problem whose answer is known", 1.0, vars(s), where=folder) as this:
        net = train(this, s)
    # A game without a winner counts half.
    wins = 2 * exam(net, s, "idle", 2000, 77)["wins"] - 1
    best = known.burn(TURNS)
    assert best - 0.04 < wins < best + 0.03, f"{wins:.1%} won, and the best play wins {best:.1%}"
    return f"{wins:.1%} won, and the best play wins {best:.1%}"


def the_library_twice(folder: Path) -> str:
    """Python chooses rules that Rust then plays differently."""
    rules = [
        {"when": [["their_life", ">=", 15], ["my_turn", "=", 1]], "add": 0.02},
        {"when": [["looks_worth", "<=", 0]], "target": "Grizzly Bears", "add": -0.5},
    ]
    nodes = [["their_life", 18.5, 1, -1], ["my_hand", 3.0, -2, -3]]
    trees = [{"nodes": nodes, "leaves": [0.25, -0.125, 0.0625]}]
    # Never sure enough to do anything, so that only what it says is compared.
    book = folder / "library.json"
    book.write_text(json.dumps({"margin": 9, "rules": rules, "trees": trees}))
    file = folder / "1.bin"
    games.play(a=book, b=book, decks=LIMITED, pairs=4, seed=3, look=file, every=1, playouts=2)
    d = playbook.Looks([file])
    rust = [x for c in d.cases for x in c["text"]["judged"]]
    off = max(abs(a - b) for a, b in zip(rust, playbook.scores(d, book), strict=True))
    assert off < 1e-5, off
    assert len(set(rust)) > 3, "nothing was compared"
    return f"{len(rust)} answers, {off:.0e} off"


def the_referee_finds_planted_faults(folder: Path) -> str:
    """A bot that peeks, breaks down, or takes too long becomes the champion."""
    wrong = {
        "hand": "can't know", "library": "can't know", "crash": "wasn't finished",
        "illegal": "illegal answer", "slow": "too slow",
    }  # fmt: skip
    log, champion = Log(folder / "log.jsonl"), referee.Bot("heuristic")
    for fault, why in wrong.items():
        # Whole games with one that thinks for so long would take minutes.
        program = referee.Program(options=("turns=4",) if fault == "slow" else ())
        r = referee.judge(
            referee.Bot(f"planted:{fault}"), champion, referee.Setting(LIMITED), program, log,
            purpose="a fault that was planted", prediction={"gain": 0},
        )  # fmt: skip
        assert r["verdict"] == "rejected" and why in r["why"], f"{fault}: {r['why']}"
    return f"{len(wrong)} faults, {len(log.lines())} lines in the log"


def speed(folder: Path) -> float:
    """Games with real decks and a network, on the whole computer, in a second."""
    net = fresh(())
    net.save(folder / "net.bin", {})
    who = folder / "net.bin"
    r = games.play(a=who, b=who, decks=LIMITED, pairs=1000, seed=5)
    return float(r["games"] / r["seconds"])


def strength(net: Path) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for opponent, pairs in (("heuristic", 2000), ("montecarlo:40", 40)):
        r = games.play(a=net, b=opponent, decks=LIMITED, pairs=pairs, seed=9)
        out[opponent] = [round(r["wins"], 4), round(r["margin"], 4)]
    return out


CHECKS: list[Callable[[Path], str]] = [
    rust_tests, the_referees_tests, a_run_is_stopped, the_same_twice, more_to_see, better_answers, the_library_twice, one_batch_by_heart, tiny_problem,
    the_referee_finds_planted_faults,
]  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--net", type=Path, help="measure how strong this one is as well")
    args = ap.parse_args()
    games.build()
    failed = 0
    for check in CHECKS:
        start = time.time()
        with tempfile.TemporaryDirectory() as folder:
            try:
                said, ok = check(Path(folder)), True
            except Exception as e:
                said, ok = f"{type(e).__name__}: {e}", False
        failed += not ok
        name = check.__name__.replace("_", " ")
        print(
            f"{'ok  ' if ok else 'FAIL'} {name} ({time.time() - start:.0f} s): {said}", flush=True
        )
        if not ok:
            print(f"     This would mean: {check.__doc__}")
    result: dict[str, Any] = {
        "when": f"{datetime.now():%Y-%m-%d %H:%M}",
        "code": code(),
        "failed": failed,
    }
    with tempfile.TemporaryDirectory() as folder:
        result["speed"] = round(speed(Path(folder)), 1)
    print(f"     {result['speed']} games per second with real decks and a new network")
    if args.net:
        result["net"], result["about"] = str(args.net), load(args.net)[1]
        result["strength"] = strength(args.net)
        for who, (wins, margin) in result["strength"].items():
            print(f"     wins {wins:.1%} against {who}, give or take {margin:.1%}")
    file = RUNS / "checks.jsonl"
    before = [json.loads(x) for x in file.read_text().splitlines()] if file.exists() else []
    if before and result["speed"] < 0.8 * before[-1]["speed"]:
        print(f"LOOK at the speed: it was {before[-1]['speed']} on {before[-1]['when']}")
    RUNS.mkdir(exist_ok=True)
    with open(file, "a") as f:
        f.write(json.dumps(result) + "\n")
    print("CHECK FAILED" if failed else "CHECK PASSED")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
