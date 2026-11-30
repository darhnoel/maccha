#!/usr/bin/env python3
"""Instruction-count performance gate (valgrind/cachegrind).

Wall-clock timings are too noisy, so this counts executed instructions. It
builds `scripts/perf_probe.rs` as an example, with the cargo profile chosen by
--profile (default release-fast for quick local runs; CI passes `release`, the
shipped profile, which is what the budget is about), at --base
REF (in a temporary git worktree outside the repo) and at the current checkout,
and runs
it under cachegrind with 0, 1 and 11 renders. Two different numbers come out:

  * steady-state cost = (Ir(11) - Ir(1)) / 10: one render once process-wide
    caches (shaping, glyph resolution, fonts) are warm;
  * cold cost = Ir(1) - Ir(0): the first render in a process, which pays for
    shaping and font resolution that later renders get from memo caches.

Gates:

  * steady-state: every ASCII fixture costs at most base * (1 + --slack) at HEAD;
  * cold: the Khmer 40-node flowchart costs at most --ratio times the ASCII
    flowchart of the same shape, both at HEAD. Cold is used because Khmer
    widths are memoized after the first render, so a steady-state ratio would
    hide a shaping regression.

The cold cost of the ASCII flowchart against base is printed for information
only; ASCII cold-start drift is reported but not gated.

Prints one table. Exit codes: 0 pass, 1 budget exceeded, 2 tool error
(valgrind missing, build failed, probe failed).

Usage: python3 scripts/instruction_budget.py --base REF [--profile release-fast|release]
       [--slack 0.10] [--ratio 3.0]
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import tomllib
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
PROFILES = ("release-fast", "release")
DEFAULT_PROFILE = "release-fast"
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
    """Steady-state instructions of one render, with process startup subtracted."""
    return (ir_many - ir_one) / (many - 1)


def cold_render(ir_zero: int, ir_one: int) -> float:
    """Instructions of the first render in a process (startup subtracted)."""
    return float(ir_one - ir_zero)


def gate_steady(base: Counts, head: Counts, slack: float) -> list[str]:
    """Violations of head <= base * (1 + slack) for every ASCII fixture."""
    failures = []
    for f in ASCII_FIXTURES:
        limit = base[f] * (1 + slack)
        if head[f] > limit:
            failures.append(
                f"{f}: {head[f]:.0f} steady instr/render > {limit:.0f} "
                f"(base {base[f]:.0f} + {slack:.0%})"
            )
    return failures


def gate_cold_ratio(head_cold: Counts, ratio: float) -> list[str]:
    """Violation of cold(km_40) <= ratio * cold(ascii_40), at HEAD."""
    limit = head_cold[ASCII_FIXTURE] * ratio
    if head_cold[KM_FIXTURE] > limit:
        return [
            f"{KM_FIXTURE}: {head_cold[KM_FIXTURE]:.0f} cold instr/render > {limit:.0f} "
            f"({ratio:g}x cold {ASCII_FIXTURE})"
        ]
    return []


def gate(
    base: Counts, head: Counts, head_cold: Counts, slack: float, ratio: float
) -> list[str]:
    """All budget violations; empty when every gate passes.

    `base` and `head` are steady-state counts, `head_cold` the cold counts.
    """
    return gate_steady(base, head, slack) + gate_cold_ratio(head_cold, ratio)


def table(
    base: Counts,
    head: Counts,
    base_cold: Counts,
    head_cold: Counts,
    slack: float,
    ratio: float,
    profile: str = DEFAULT_PROFILE,
) -> str:
    """One aligned table of the measurements and their limits."""
    rows = [(f"fixture (instr per render, profile {profile})", "base", "head", "head/base", "limit")]
    for f in ASCII_FIXTURES:
        rows.append(
            (
                f"{f} [steady]",
                f"{base[f]:,.0f}",
                f"{head[f]:,.0f}",
                f"{head[f] / base[f]:.3f}",
                f"<= {1 + slack:.3f}",
            )
        )
    a, k = ASCII_FIXTURE, KM_FIXTURE
    rows.append(
        (
            f"{a} [cold, info only]",
            f"{base_cold[a]:,.0f}",
            f"{head_cold[a]:,.0f}",
            f"{head_cold[a] / base_cold[a]:.3f}",
            "not gated",
        )
    )
    rows.append(
        (
            f"{k} [cold]",
            "-",
            f"{head_cold[k]:,.0f}",
            f"{head_cold[k] / head_cold[a]:.3f} x ascii",
            f"<= {ratio:g} x ascii",
        )
    )
    widths = [max(len(r[i]) for r in rows) for i in range(5)]
    return "\n".join(
        "  ".join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths)))
        for r in rows
    )


def probe_path(target_dir: Path, profile: str) -> Path:
    """Where cargo puts the probe example built with `profile`.

    Cargo names a profile's output directory after the profile, except that
    the built-in `dev` profile uses `debug`; `release` and `release-fast` map
    to themselves.
    """
    return target_dir / profile / "examples" / "perf_probe"


def build_probe(tree: Path, target_dir: Path, profile: str = DEFAULT_PROFILE) -> Path:
    """Build the probe example in `tree` with `profile`; return the binary path.

    `scripts/perf_probe.rs` is copied to `<tree>/examples/perf_probe.rs` for
    the build and removed afterwards, so no checkout keeps a stray example.
    """
    dest = tree / "examples" / "perf_probe.rs"
    if dest.exists():
        raise RuntimeError(f"{dest} already exists; refusing to overwrite it")
    dest.parent.mkdir(exist_ok=True)
    # The base ref may predate the rename to `maccha` (m0's package is
    # `mermaidrs`), so build the tree's own package and point the probe at it.
    package = tomllib.loads((tree / "Cargo.toml").read_text())["package"]["name"]
    probe = PROBE_SRC.read_text().replace("maccha::", f"{package.replace('-', '_')}::")
    dest.write_text(probe)
    try:
        cr.cargo_build(tree, target_dir, "-p", package, "--example", "perf_probe", profile=profile)
    finally:
        dest.unlink(missing_ok=True)
    return probe_path(target_dir, profile)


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


def measure(probe: Path, steady: list[str], cold: list[str]) -> tuple[Counts, Counts]:
    """(steady-state, cold) per-render instruction counts of `probe`."""
    steady_out: Counts = {}
    cold_out: Counts = {}
    for f in dict.fromkeys([*steady, *cold]):
        # Warm the on-disk font metric cache natively so that every run below
        # sees it in the same state.
        subprocess.run([str(probe), f, str(WARM_RENDERS)], cwd=ROOT, check=True, capture_output=True)
        ir1 = instructions(probe, f, 1)
        if f in steady:
            steady_out[f] = per_render(ir1, instructions(probe, f, MEASURED_RENDERS))
        if f in cold:
            cold_out[f] = cold_render(instructions(probe, f, 0), ir1)
    return steady_out, cold_out


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", required=True, help="commit/ref to compare against (e.g. m0)")
    ap.add_argument(
        "--profile",
        choices=PROFILES,
        default=DEFAULT_PROFILE,
        help="cargo profile to build and measure with (default release-fast)",
    )
    ap.add_argument("--slack", type=float, default=0.10, help="allowed ASCII growth (default 0.10)")
    ap.add_argument("--ratio", type=float, default=3.0, help="max Khmer/ASCII cost (default 3.0)")
    return ap.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)

    if shutil.which("valgrind") is None:
        print("error: valgrind not found (install it; it is unsupported on macOS arm64)", file=sys.stderr)
        return 2

    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = base_tree = None
    try:
        tmp, base_tree = cr.add_worktree(args.base)
        base_probe = build_probe(base_tree, compare_dir / "target-base", args.profile)
        head_probe = build_probe(ROOT, compare_dir / "target-head", args.profile)
        base, base_cold = measure(base_probe, list(ASCII_FIXTURES), [ASCII_FIXTURE])
        head, head_cold = measure(
            head_probe, list(ASCII_FIXTURES), [ASCII_FIXTURE, KM_FIXTURE]
        )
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

    print(table(base, head, base_cold, head_cold, args.slack, args.ratio, args.profile))
    failures = gate(base, head, head_cold, args.slack, args.ratio)
    for msg in failures:
        print(f"FAIL {msg}")
    print(f"{len(failures)} budget violations")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
