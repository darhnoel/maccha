#!/usr/bin/env python3
"""Enforce a per-file line limit on Rust sources.

Files over the limit must be listed in scripts/file_size_budget.json with a
maximum line count; those budgets may only shrink. After splitting a file, run
`python3 scripts/check_file_sizes.py --update` to ratchet the budget down.
"""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUDGET_PATH = ROOT / "scripts" / "file_size_budget.json"


def line_counts(root):
    """Map repo-relative path -> line count for src/**/*.rs and crates/*/src/**/*.rs."""
    files = set(root.glob("src/**/*.rs")) | set(root.glob("crates/*/src/**/*.rs"))
    counts = {}
    for path in files:
        if path.is_file():
            text = path.read_text(encoding="utf-8", errors="replace")
            counts[path.relative_to(root).as_posix()] = len(text.splitlines())
    return counts


def check(root, budget):
    limit = budget["limit"]
    exceptions = budget.get("exceptions", {})
    counts = line_counts(root)
    errors = []
    for rel in sorted(counts):
        n = counts[rel]
        if rel in exceptions:
            if n > exceptions[rel]:
                errors.append(f"{rel}: {n} lines > budget {exceptions[rel]}")
        elif n > limit:
            errors.append(f"{rel}: {n} lines > limit {limit}")
    for rel in sorted(exceptions):
        if rel not in counts:
            errors.append(f"{rel}: in budget but missing; run --update")
    return errors


def updated(root, budget):
    """Lower budgets to current sizes; drop entries within the limit or missing. Never raise."""
    limit = budget["limit"]
    counts = line_counts(root)
    exceptions = {}
    for rel, allowed in budget.get("exceptions", {}).items():
        n = counts.get(rel)
        if n is None or n <= limit:
            continue
        exceptions[rel] = min(allowed, n)
    return {"limit": limit, "exceptions": exceptions}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--update", action="store_true",
                        help="lower budgets to current sizes and drop resolved entries")
    args = parser.parse_args(argv)
    budget = json.loads(BUDGET_PATH.read_text(encoding="utf-8"))
    if args.update:
        new = updated(ROOT, budget)
        old_ex, new_ex = budget["exceptions"], new["exceptions"]
        for rel in sorted(old_ex):
            if rel not in new_ex:
                print(f"dropped {rel} (was {old_ex[rel]})")
            elif new_ex[rel] != old_ex[rel]:
                print(f"lowered {rel}: {old_ex[rel]} -> {new_ex[rel]}")
        BUDGET_PATH.write_text(json.dumps(new, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return 0
    errors = check(ROOT, budget)
    for e in errors:
        print(e)
    print(f"{len(errors)} violations")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
