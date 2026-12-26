"""The worked examples run, and those with exact values agree with them."""

import runpy
import sys
from pathlib import Path

import pytest

EXAMPLES = Path(__file__).parent.parent / "examples"


def run(name: str, *args: str, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(sys, "argv", [name, *args])
    runpy.run_path(str(EXAMPLES / f"{name}.py"), run_name="__main__")


@pytest.mark.parametrize("name", sorted(p.stem for p in EXAMPLES.glob("*.py")))
def test_example_runs(
    name: str, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    run(name, "--games", "40", monkeypatch=monkeypatch)
    assert len(capsys.readouterr().out.splitlines()) >= 4


def test_lands_agree_with_exact_values(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    run("mana_screw", "--games", "4000", "--seed", "3", monkeypatch=monkeypatch)
    last = capsys.readouterr().out.splitlines()[-1]
    # Each of the 8 intervals misses in one of 20 cases; three misses are a chance of 0.6%.
    assert int(last.split()[0]) >= 6, last


def test_curve_agrees_with_exact_values(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    run("on_curve", "--games", "2000", "--seed", "3", monkeypatch=monkeypatch)
    checked = 0
    for line in capsys.readouterr().out.splitlines()[1:]:
        shares = [float(w.strip("(,)%")) / 100 for w in line.split() if "%" in w and "95%" not in w]
        if len(shares) == 4:
            checked += 1
            value, _, _, exact = shares
            # Three and a half standard errors.
            assert abs(value - exact) < 3.5 * (exact * (1 - exact) / 2000) ** 0.5 + 0.001, line
    assert checked == 4
