#!/usr/bin/env python3
"""Record and compare Criterion benchmark baselines for regression checks.

record:  run the Criterion benches and save mean times to
         benches/baselines/<name>-<machine>-<system>.json
compare: run the benches again and fail if any bench is slower than the
         baseline by more than --tolerance (default 10%)

Baselines are machine-specific: compare only against one recorded on the
same machine.

By default only the fast groups run (parse, layout, render_svg, end_to_end),
with 30 samples, 1 s warm-up and 3 s measurement each: the harness's own
settings (10 samples, 300 ms) drift by more than 10% on unchanged code. The
dense edge-routing benches take over a minute per iteration; select them
explicitly with --filter 'edge_routing' when routing code changes.

Results are ADVISORY on a developer laptop. Measured on an Apple Silicon Mac
with ordinary desktop apps open, two back-to-back runs of unchanged code
differed by up to +/-25% per bench and +/-22% in a group's geometric mean, so
a 10% budget cannot be enforced from wall-clock time here. An enforceable
gate needs instruction counts on Linux CI (to be designed in milestone M2).
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRITERION_DIR = ROOT / "target" / "criterion"
BASELINE_DIR = ROOT / "benches" / "baselines"
FAST_GROUPS = r"^(parse|layout|render_svg|end_to_end)/"
SAMPLE_SIZE = "30"
WARM_UP_SECONDS = "1"
MEASUREMENT_SECONDS = "3"


def collect(criterion_dir: Path, baseline: str) -> dict[str, float]:
    """Mean point estimates (ns) for every bench saved under `baseline`."""
    results: dict[str, float] = {}
    for estimates in sorted(criterion_dir.glob(f"**/{baseline}/estimates.json")):
        bench_dir = estimates.parent.parent
        key = "/".join(bench_dir.relative_to(criterion_dir).parts)
        data = json.loads(estimates.read_text(encoding="utf-8"))
        results[key] = float(data["mean"]["point_estimate"])
    return results


RESERVED_NAMES = frozenset({"base", "new", "change", "report"})


def validate_name(name: str) -> str:
    """A baseline name that is safe to use in a glob and as a directory name."""
    if not re.fullmatch(r"[A-Za-z0-9_-]+", name):
        raise ValueError(
            f"invalid baseline name {name!r}: use only letters, digits, '_' and '-'"
        )
    if name in RESERVED_NAMES:
        raise ValueError(
            f"invalid baseline name {name!r}: reserved by Criterion "
            f"({', '.join(sorted(RESERVED_NAMES))})"
        )
    return name


def clear_baseline(criterion_dir: Path, baseline: str) -> None:
    """Remove every saved `<baseline>` directory so stale runs cannot leak in."""
    validate_name(baseline)
    base = criterion_dir.resolve()
    for stale in list(criterion_dir.glob(f"**/{baseline}")):
        if stale.is_dir() and stale.resolve().is_relative_to(base) and stale.resolve() != base:
            shutil.rmtree(stale)


def regressions(
    base: dict[str, float], cur: dict[str, float], tolerance: float
) -> list[tuple[str, float, float]]:
    """Benches present in both runs whose current mean exceeds base * (1 + tolerance)."""
    return [
        (name, base[name], cur[name])
        for name in sorted(base.keys() & cur.keys())
        if cur[name] > base[name] * (1.0 + tolerance)
    ]


def missing(base: dict[str, float], cur: dict[str, float]) -> list[str]:
    """Benches in the baseline that the current run did not produce."""
    return sorted(base.keys() - cur.keys())


def bench_command(name: str, bench_filter: str | None) -> tuple[list[str], dict[str, str]]:
    """The cargo command and environment for one Criterion run.

    benches/renderer.rs only runs Criterion when MMDR_RUN_CRITERION_BENCHES is
    set; otherwise it just smoke-validates its inputs and saves nothing.
    """
    command = [
        "cargo", "bench", "--locked", "--features", "benchmark", "--bench", "renderer",
        "--", "--save-baseline", name,
        "--sample-size", SAMPLE_SIZE,
        "--warm-up-time", WARM_UP_SECONDS,
        "--measurement-time", MEASUREMENT_SECONDS,
    ]
    if bench_filter:
        command.append(bench_filter)
    env = dict(os.environ, MMDR_RUN_CRITERION_BENCHES="1")
    return command, env


def run_benches(name: str, bench_filter: str | None) -> dict[str, float]:
    command, env = bench_command(name, bench_filter)
    clear_baseline(CRITERION_DIR, name)
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    return collect(CRITERION_DIR, name)


def filtered(values: dict[str, float], bench_filter: str | None) -> dict[str, float]:
    if not bench_filter:
        return values
    pattern = re.compile(bench_filter)
    return {k: v for k, v in values.items() if pattern.search(k)}


def record(args: argparse.Namespace) -> int:
    validate_name(args.name)
    results = filtered(run_benches(args.name, args.filter), args.filter)
    if not results:
        print("no Criterion results found", file=sys.stderr)
        return 1
    machine, system = platform.machine(), platform.system()
    BASELINE_DIR.mkdir(parents=True, exist_ok=True)
    out = BASELINE_DIR / f"{args.name}-{machine}-{system}.json"
    payload = {"name": args.name, "machine": machine, "system": system, "benches": results}
    out.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"recorded {len(results)} benches to {out.relative_to(ROOT)}")
    return 0


def compare(args: argparse.Namespace) -> int:
    baseline = json.loads(Path(args.baseline).read_text(encoding="utf-8"))
    base = filtered(baseline["benches"], args.filter)
    cur = filtered(run_benches("current", args.filter), args.filter)
    print(f"{'bench':60} {'baseline ns':>14} {'current ns':>14} {'change':>8}")
    for name in sorted(base.keys() & cur.keys()):
        change = (cur[name] / base[name] - 1.0) * 100.0
        print(f"{name:60} {base[name]:14.0f} {cur[name]:14.0f} {change:+7.1f}%")
    slow = regressions(base, cur, args.tolerance)
    gone = missing(base, cur)
    for name, b, c in slow:
        print(f"REGRESSION {name}: {b:.0f} ns -> {c:.0f} ns", file=sys.stderr)
    for name in gone:
        print(f"MISSING {name}: in baseline but not in this run", file=sys.stderr)
    return 1 if slow or gone else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    rec = sub.add_parser("record", help="run benches and save a named baseline")
    rec.add_argument("--name", required=True, help="baseline name, e.g. m0")
    rec.add_argument("--filter", default=FAST_GROUPS, help=f"Criterion bench filter regex (default: {FAST_GROUPS})")
    rec.set_defaults(func=record)
    cmp_ = sub.add_parser("compare", help="run benches and compare with a saved baseline")
    cmp_.add_argument("--baseline", required=True, help="path to a baseline JSON file")
    cmp_.add_argument("--tolerance", type=float, default=0.10, help="allowed slowdown fraction (default 0.10)")
    cmp_.add_argument("--filter", default=FAST_GROUPS, help=f"Criterion bench filter regex (default: {FAST_GROUPS})")
    cmp_.set_defaults(func=compare)
    args = parser.parse_args()
    try:
        return args.func(args)
    except ValueError as err:
        parser.error(str(err))


if __name__ == "__main__":
    sys.exit(main())
