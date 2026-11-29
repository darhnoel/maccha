#!/usr/bin/env python3
"""Instruction-count performance gate (valgrind/cachegrind).

Wall-clock timings are too noisy, so this counts executed instructions. It
builds `scripts/perf_probe.rs` as a release-fast example at --base REF (in a
temporary git worktree outside the repo) and at the current checkout, then
measures per-render instructions as (Ir with 11 renders - Ir with 1 render) / 10
for each fixture. Gates:

  * every ASCII fixture costs at most base * (1 + --slack) at HEAD;
  * the Khmer flowchart costs at most --ratio times the ASCII flowchart of the
    same shape at HEAD.

Prints one table. Exit codes: 0 pass, 1 budget exceeded, 2 tool error
(valgrind missing, build failed, probe failed).

Usage: python3 scripts/instruction_budget.py --base REF [--slack 0.10] [--ratio 3.0]
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
from pathlib import Path

import compare_renders as cr

ROOT = cr.ROOT
PROBE_SRC = ROOT / "scripts" / "perf_probe.rs"
ASCII_FIXTURE = "tests/perf/flowchart_ascii_40.mmd"
KM_FIXTURE = "tests/perf/flowchart_km_40.mmd"
ASCII_FIXTURES = (
    ASCII_FIXTURE,
    "benches/fixtures/flowchart_medium.mmd",
    "benches/fixtures/sequence_medium.mmd",
    "benches/fixtures/class_medium.mmd",
)
WARM_RENDERS = 1
MEASURED_RENDERS = 11
IR_RE = re.compile(r"I\s+refs:\s+([\d,]+)")

Counts = dict[str, float]


def parse_ir(output: str) -> int:
    """Total instructions (`I refs`) from cachegrind's summary."""
    m = IR_RE.search(output)
    if m is None:
        raise ValueError("no `I refs` line in valgrind output")
    return int(m.group(1).replace(",", ""))


def per_render(ir_one: int, ir_many: int, many: int = MEASURED_RENDERS) -> float:
    """Instructions of one render, with process startup subtracted out."""
    return (ir_many - ir_one) / (many - 1)


def gate(base: Counts, head: Counts, slack: float, ratio: float) -> list[str]:
    """Human-readable budget violations; empty when every gate passes."""
    failures = []
    for f in ASCII_FIXTURES:
        limit = base[f] * (1 + slack)
        if head[f] > limit:
            failures.append(
                f"{f}: {head[f]:.0f} instr/render > {limit:.0f} "
                f"(base {base[f]:.0f} + {slack:.0%})"
            )
    limit = head[ASCII_FIXTURE] * ratio
    if head[KM_FIXTURE] > limit:
        failures.append(
            f"{KM_FIXTURE}: {head[KM_FIXTURE]:.0f} instr/render > {limit:.0f} "
            f"({ratio:g}x {ASCII_FIXTURE})"
        )
    return failures


def table(base: Counts, head: Counts, slack: float, ratio: float) -> str:
    """One aligned table of the measurements and their limits."""
    rows = [("fixture", "base", "head", "head/base", "limit")]
    for f in ASCII_FIXTURES:
        rows.append(
            (f, f"{base[f]:,.0f}", f"{head[f]:,.0f}", f"{head[f] / base[f]:.3f}", f"<= {1 + slack:.3f}")
        )
    km, ascii_ = head[KM_FIXTURE], head[ASCII_FIXTURE]
    rows.append((KM_FIXTURE, "-", f"{km:,.0f}", f"{km / ascii_:.3f} x ascii", f"<= {ratio:g} x ascii"))
    widths = [max(len(r[i]) for r in rows) for i in range(5)]
    return "\n".join(
        "  ".join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths)))
        for r in rows
    )


def build_probe(tree: Path, target_dir: Path) -> Path:
    """Build the probe example in `tree`; return the binary path.

    `scripts/perf_probe.rs` is copied to `<tree>/examples/perf_probe.rs` for
    the build and removed afterwards, so no checkout keeps a stray example.
    """
    dest = tree / "examples" / "perf_probe.rs"
    if dest.exists():
        raise RuntimeError(f"{dest} already exists; refusing to overwrite it")
    dest.parent.mkdir(exist_ok=True)
    shutil.copyfile(PROBE_SRC, dest)
    try:
        cr.cargo_build(tree, target_dir, "-p", "mermaidrs", "--example", "perf_probe")
    finally:
        dest.unlink(missing_ok=True)
    return target_dir / "release-fast" / "examples" / "perf_probe"


def instructions(probe: Path, fixture: str, iterations: int) -> int:
    """Instructions executed by `probe <fixture> <iterations>` under cachegrind."""
    p = subprocess.run(
        [
            "valgrind",
            "--tool=cachegrind",
            "--cache-sim=no",
            "--cachegrind-out-file=/dev/null",
            str(probe),
            fixture,
            str(iterations),
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if p.returncode != 0:
        raise RuntimeError(f"valgrind {probe.name} {fixture} {iterations} exited {p.returncode}:\n{p.stderr}")
    return parse_ir(p.stderr)


def measure(probe: Path, fixtures: list[str]) -> Counts:
    """Per-render instruction count of `probe` for each fixture."""
    out: Counts = {}
    for f in fixtures:
        # Warm the on-disk font metric cache natively so that the 1- and
        # 11-render runs below both see it in the same state.
        subprocess.run([str(probe), f, str(WARM_RENDERS)], cwd=ROOT, check=True, capture_output=True)
        out[f] = per_render(instructions(probe, f, 1), instructions(probe, f, MEASURED_RENDERS))
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref to compare against (e.g. m0)")
    ap.add_argument("--slack", type=float, default=0.10, help="allowed ASCII growth (default 0.10)")
    ap.add_argument("--ratio", type=float, default=3.0, help="max Khmer/ASCII cost (default 3.0)")
    args = ap.parse_args(argv)

    if shutil.which("valgrind") is None:
        print("error: valgrind not found (install it; it is unsupported on macOS arm64)", file=sys.stderr)
        return 2

    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = base_tree = None
    try:
        tmp, base_tree = cr.add_worktree(args.base)
        base_probe = build_probe(base_tree, compare_dir / "target-base")
        head_probe = build_probe(ROOT, compare_dir / "target-head")
        base = measure(base_probe, list(ASCII_FIXTURES))
        head = measure(head_probe, [*ASCII_FIXTURES, KM_FIXTURE])
    except subprocess.CalledProcessError as e:
        cmd = " ".join(map(str, e.cmd))
        print(f"error: `{cmd}` failed with exit code {e.returncode}", file=sys.stderr)
        return 2
    except (RuntimeError, ValueError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    finally:
        if tmp is not None and base_tree is not None:
            cr.remove_worktree(tmp, base_tree)

    print(table(base, head, args.slack, args.ratio))
    failures = gate(base, head, args.slack, args.ratio)
    for msg in failures:
        print(f"FAIL {msg}")
    print(f"{len(failures)} budget violations")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
