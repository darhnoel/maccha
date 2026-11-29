#!/usr/bin/env python3
"""Dense-graph output baselines and timings (M2.5 Part B).

The dense routing work (Part B) must not change a single output byte unless a
task says so. This script renders a fixed set of dense and perf cases and
records or checks the SHA-256 of every SVG, and measures the per-stage layout
time that `mmdr --timing` reports.

Cases (`CASES`): the three dense flowcharts of `benches/renderer.rs` with the
default config (grid router on) and with the grid router disabled
(`*_heuristic`), plus the two `tests/perf` flowcharts.

Subcommands (all first write the generated inputs to
`target/dense-outputs/inputs/<case>.mmd` and `heuristic.json`):

  record [--ref REF] [--name NAME] [--profile P] [--jobs N]
      Build REF (default HEAD) in a temporary worktree, render every case and
      write `benches/baselines/<NAME>-dense-outputs-<machine>-<system>.json`
      ({name, ref, profile, machine, system, cases: {case: {sha256, bytes,
      total_us, layout_stage_us}}}). SVGs go to `target/dense-outputs/<sha>/`.
  check --baseline FILE [--profile P] [--jobs N]
      Build HEAD, render every case, print `DIFF <case>` lines and
      `<N> cases, <D> differences`. Exit 1 if D > 0, 2 if the baseline was
      recorded on another machine or a tool failed.
  time [--runs 3] [--case NAME]... [--json OUT] [--profile P]
      Build HEAD and print the median per-stage time (ms) of every case.

`record` and `check` render the cases on `--jobs N` threads (default: one per
core); the report and the recorded JSON match a serial run. `time` is always
serial, because parallel runs would skew the timings.

`--profile` is `release-fast` (default, quick iteration) or `release` (the
shipped profile, on which the speed target is judged).

Usage: python3 scripts/dense_outputs.py record --ref m25-split --name m25-split
"""

from __future__ import annotations

import argparse
import hashlib
import json
import platform
import subprocess
import sys
from pathlib import Path

import compare_renders as cr

ROOT = cr.ROOT
OUT_DIR = ROOT / "target" / "dense-outputs"
INPUT_DIR = OUT_DIR / "inputs"
BASELINE_DIR = ROOT / "benches" / "baselines"
HEURISTIC_CONFIG = '{"flowchart":{"routing":{"enableGridRouter":false}}}'
PROFILES = ("release-fast", "release")
DEFAULT_PROFILE = "release-fast"
STAGES = ("layered_layout_us", "port_assignment_us", "edge_routing_us", "label_placement_us")
DENSE_SHAPES = ((40, 80), (60, 180), (80, 320))
PERF_FIXTURES = (
    ("perf_ascii_40", "tests/perf/flowchart_ascii_40.mmd"),
    ("perf_km_40", "tests/perf/flowchart_km_40.mmd"),
)

Case = tuple[str, str, "str | None"]


def dense_flowchart_source(nodes: int, extra_edges: int) -> str:
    """Byte-identical port of `dense_flowchart_source` in benches/renderer.rs."""
    out = "flowchart LR\n"
    if nodes == 0:
        return out
    for i in range(nodes):
        out += f"  N{i}[Node {i}]\n"
    for i in range(max(nodes - 1, 0)):
        out += f"  N{i} --> N{i + 1}\n"
    count = 0
    for i in range(nodes):
        for j in range(i + 2, nodes):
            if count >= extra_edges:
                break
            out += f"  N{i} --> N{j}\n"
            count += 1
        if count >= extra_edges:
            break
    return out


def _cases() -> list[Case]:
    cases: list[Case] = []
    for suffix, cfg in (("", None), ("_heuristic", HEURISTIC_CONFIG)):
        for n, e in DENSE_SHAPES:
            cases.append((f"dense_{n}_{e}{suffix}", dense_flowchart_source(n, e), cfg))
    for name, path in PERF_FIXTURES:
        cases.append((name, (ROOT / path).read_text(encoding="utf-8"), None))
    return cases


CASES: list[Case] = _cases()


def differences(base: dict[str, str], head: dict[str, str]) -> list[str]:
    """Sorted case names whose hash differs or that exist on one side only."""
    return sorted(k for k in base.keys() | head.keys() if base.get(k) != head.get(k))


def baseline_matches(baseline: dict, machine: str, system: str) -> bool:
    """Whether a baseline was recorded on this machine and OS."""
    return baseline.get("machine") == machine and baseline.get("system") == system


def median(values: list[float]) -> float:
    s = sorted(values)
    mid = len(s) // 2
    return s[mid] if len(s) % 2 else (s[mid - 1] + s[mid]) / 2


def baseline_path(name: str, machine: str, system: str) -> Path:
    return BASELINE_DIR / f"{name}-dense-outputs-{machine}-{system}.json"


def write_inputs() -> None:
    """Write every case's input and the heuristic config under target/."""
    INPUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, source, _ in CASES:
        (INPUT_DIR / f"{name}.mmd").write_text(source, encoding="utf-8")
    (INPUT_DIR / "heuristic.json").write_text(HEURISTIC_CONFIG, encoding="utf-8")


def build_binary(tree: Path, target_dir: Path, profile: str) -> Path:
    cr.cargo_build(tree, target_dir, "--bin", "mmdr", profile=profile)
    return target_dir / profile / "mmdr"


def render_case(binary: Path, name: str, cfg: "str | None", out_svg: Path) -> dict:
    """Render one case; return {sha256, bytes, total_us, layout_stage_us}."""
    out_svg.parent.mkdir(parents=True, exist_ok=True)
    out_svg.unlink(missing_ok=True)  # a stale file must never be hashed
    cmd = [
        str(binary),
        "-i",
        str((INPUT_DIR / f"{name}.mmd").relative_to(ROOT)),
        "-o",
        str(out_svg),
        "-e",
        "svg",
        "--timing",
    ]
    if cfg is not None:
        cmd += ["-c", str((INPUT_DIR / "heuristic.json").relative_to(ROOT))]
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    if p.returncode != 0:
        raise RuntimeError(f"{name}: mmdr exited {p.returncode}:\n{p.stderr}")
    timing = parse_timing(p.stderr)
    data = out_svg.read_bytes()
    return {
        "sha256": hashlib.sha256(data).hexdigest(),
        "bytes": len(data),
        "total_us": timing["total_us"],
        "layout_stage_us": timing["layout_stage_us"],
    }


def parse_timing(stderr: str) -> dict:
    """The JSON object `mmdr --timing` prints (the last JSON line of stderr)."""
    for line in reversed(stderr.splitlines()):
        line = line.strip()
        if line.startswith("{"):
            return json.loads(line)
    raise ValueError("no --timing JSON in mmdr stderr")


def worker_count(args: argparse.Namespace) -> int:
    """Render threads for a subcommand: `time` is always 1, else `--jobs` or one per core."""
    if args.cmd == "time":
        return 1
    return cr.resolve_jobs(getattr(args, "jobs", None))


def render_all(
    binary: Path, svg_dir: Path, names: "list[str] | None" = None, jobs: int = 1
) -> dict[str, dict]:
    """Render the cases on `jobs` threads, each to its own SVG path.

    The dict keeps `CASES` order, whatever order the renders finish in.
    """
    selected = [(n, c) for n, _, c in CASES if names is None or n in names]
    results = cr.parallel_map(
        lambda case: render_case(binary, case[0], case[1], svg_dir / f"{case[0]}.svg"),
        selected,
        jobs,
    )
    return {case[0]: r for case, r in zip(selected, results)}


def head_sha() -> str:
    return subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.strip()


def resolve(ref: str) -> str:
    return subprocess.run(
        ["git", "rev-parse", "--verify", f"{ref}^{{commit}}"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()


def cmd_record(args: argparse.Namespace) -> int:
    machine, system = platform.machine(), platform.system()
    sha = resolve(args.ref)
    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    tmp = tree = None
    try:
        tmp, tree = cr.add_worktree(args.ref)
        binary = build_binary(tree, compare_dir / "target-base", args.profile)
        cases = render_all(binary, OUT_DIR / sha, jobs=worker_count(args))
    finally:
        if tmp is not None and tree is not None:
            cr.remove_worktree(tmp, tree)
    name = args.name or args.ref
    BASELINE_DIR.mkdir(parents=True, exist_ok=True)
    path = baseline_path(name, machine, system)
    doc = {
        "name": name,
        "ref": sha,
        "profile": args.profile,
        "machine": machine,
        "system": system,
        "cases": cases,
    }
    path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    for case, r in cases.items():
        print(f"{case}: {r['sha256'][:12]} {r['bytes']} bytes {r['total_us'] / 1000:.1f} ms")
    print(f"wrote {path.relative_to(ROOT)} ({len(cases)} cases)")
    return 0


def cmd_check(args: argparse.Namespace) -> int:
    baseline = json.loads(Path(args.baseline).read_text(encoding="utf-8"))
    if not baseline_matches(baseline, platform.machine(), platform.system()):
        print(
            f"error: baseline is for {baseline.get('machine')}/{baseline.get('system')}, "
            f"this is {platform.machine()}/{platform.system()}",
            file=sys.stderr,
        )
        return 2
    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    binary = build_binary(ROOT, compare_dir / "target-head", args.profile)
    head = render_all(binary, OUT_DIR / "head", jobs=worker_count(args))
    base_hashes = {k: v["sha256"] for k, v in baseline["cases"].items()}
    head_hashes = {k: v["sha256"] for k, v in head.items()}
    diffs = differences(base_hashes, head_hashes)
    for case in diffs:
        print(f"DIFF {case}")
    print(f"{len(head)} cases, {len(diffs)} differences")
    return 1 if diffs else 0


def cmd_time(args: argparse.Namespace) -> int:
    assert worker_count(args) == 1, "time mode must render serially"
    known = [name for name, _, _ in CASES]
    for c in args.case or []:
        if c not in known:
            print(f"error: unknown case {c}; known: {', '.join(known)}", file=sys.stderr)
            return 2
    compare_dir = ROOT / "target" / "compare"
    compare_dir.mkdir(parents=True, exist_ok=True)
    binary = build_binary(ROOT, compare_dir / "target-head", args.profile)
    names = args.case or known
    runs: dict[str, list[dict]] = {n: [] for n in names}
    for r in range(args.runs):
        for name, _, cfg in CASES:
            if name in runs:
                res = render_case(binary, name, cfg, OUT_DIR / "time" / f"{name}.svg")
                runs[name].append(res)
                print(f"run {r + 1}/{args.runs} {name}: {res['total_us'] / 1000:.1f} ms", file=sys.stderr)
    medians: dict[str, dict[str, float]] = {}
    for name, rs in runs.items():
        row = {"total_us": median([x["total_us"] for x in rs])}
        for stage in STAGES:
            row[stage] = median([x["layout_stage_us"][stage] for x in rs])
        medians[name] = row
    header = ("case", "total", *(s.removesuffix("_us") for s in STAGES))
    rows = [header] + [
        (n, *(f"{m[k] / 1000:.1f}" for k in ("total_us", *STAGES))) for n, m in medians.items()
    ]
    widths = [max(len(r[i]) for r in rows) for i in range(len(header))]
    print(f"median of {args.runs} runs, ms, profile {args.profile}")
    for r in rows:
        print("  ".join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths))))
    if args.json:
        out = Path(args.json)
        out.parent.mkdir(parents=True, exist_ok=True)
        doc = {
            "profile": args.profile,
            "runs": args.runs,
            "ref": head_sha(),
            "median_us": medians,
            "samples_us": {n: [x["total_us"] for x in rs] for n, rs in runs.items()},
        }
        out.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
    return 0


def parse_args(argv: "list[str] | None" = None) -> argparse.Namespace:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    def add_profile(p: argparse.ArgumentParser) -> None:
        p.add_argument("--profile", choices=PROFILES, default=DEFAULT_PROFILE)

    rec = sub.add_parser("record", help="render REF and write a baseline file")
    rec.add_argument("--ref", default="HEAD")
    rec.add_argument("--name", help="baseline name (default: the ref)")
    add_profile(rec)
    cr.add_jobs_arg(rec)
    chk = sub.add_parser("check", help="compare HEAD's outputs with a baseline")
    chk.add_argument("--baseline", required=True)
    add_profile(chk)
    cr.add_jobs_arg(chk)
    tm = sub.add_parser("time", help="median per-stage timings at HEAD")
    tm.add_argument("--runs", type=int, default=3)
    tm.add_argument("--case", action="append")
    tm.add_argument("--json")
    add_profile(tm)
    return ap.parse_args(argv)


def main(argv: "list[str] | None" = None) -> int:
    args = parse_args(argv)
    write_inputs()
    try:
        return {"record": cmd_record, "check": cmd_check, "time": cmd_time}[args.cmd](args)
    except subprocess.CalledProcessError as e:
        cmd = " ".join(map(str, e.cmd))
        print(f"error: `{cmd}` failed with exit code {e.returncode}", file=sys.stderr)
        return 2
    except (RuntimeError, ValueError, OSError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
