#!/usr/bin/env python3
"""Validate repository documentation, tooling, packaging, and CI policy."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def read(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def check_markdown_links(errors: list[str]) -> None:
    link_pattern = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
    for path in [ROOT / "README.md", *sorted((ROOT / "docs").glob("*.md"))]:
        for match in link_pattern.finditer(path.read_text(encoding="utf-8")):
            target = match.group(1).strip().split("#", 1)[0]
            if not target or "://" in target or target.startswith("mailto:"):
                continue
            if not (path.parent / target).exists():
                errors.append(f"{path.relative_to(ROOT)}: missing link target {target}")


def check_versions(errors: list[str]) -> None:
    cargo = tomllib.loads(read("Cargo.toml"))
    version = cargo["workspace"]["package"]["version"]
    if cargo["package"]["version"] != {"workspace": True}:
        errors.append("Cargo.toml: package version must be `version.workspace = true`")
    cli_version = tomllib.loads(read("crates/mmdr/Cargo.toml"))["package"]["version"]
    if cli_version != {"workspace": True}:
        errors.append(
            "crates/mmdr/Cargo.toml: version must be `version.workspace = true`"
        )
    expected = {
        "README.md": [
            rf'maccha = "{re.escape(version)}"',
            rf'maccha = \{{ version = "{re.escape(version)}", default-features = false \}}',
        ],
        "src/lib.rs": [
            rf'maccha = \{{ version = "{re.escape(version)}", default-features = false \}}'
        ],
    }
    for path, patterns in expected.items():
        text = read(path)
        for pattern in patterns:
            if re.search(pattern, text) is None:
                errors.append(f"{path}: crate dependency example is not synchronized to {version}")

    release = read("docs/release.md")
    if re.search(r"git (?:tag|push origin) v\d+\.\d+\.\d+", release):
        errors.append("docs/release.md: release commands must derive the version, not hardcode it")
    stale_claim = "remains **100x+ faster** even for 200-node diagrams"
    if stale_claim in read("README.md"):
        errors.append("README.md: 200-node speedup claim contradicts the benchmark table")


def check_python_tools(errors: list[str]) -> None:
    for path in sorted((ROOT / "scripts").glob("*.py")):
        try:
            result = subprocess.run(
                [sys.executable, str(path), "--help"],
                cwd=ROOT,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
                text=True,
                timeout=20,
            )
        except subprocess.TimeoutExpired:
            errors.append(f"{path.relative_to(ROOT)}: --help timed out")
            continue
        if result.returncode != 0:
            detail = " ".join(result.stderr.split())[:240]
            errors.append(f"{path.relative_to(ROOT)}: --help failed: {detail}")

    scripts = "\n".join(path.read_text(encoding="utf-8") for path in (ROOT / "scripts").glob("*" ) if path.is_file())
    if re.search(r"/(?:home|Users)/[^/]+/", scripts):
        errors.append("scripts/: developer-specific absolute home path found")
    bench_render = read("scripts/bench_render.py")
    if 'Path("/tmp/' in bench_render or "Path('/tmp/" in bench_render:
        errors.append("scripts/bench_render.py: fixed Unix temporary path found")
    bench_batch = read("scripts/bench_batch.py")
    if "tempfile.gettempdir()" in bench_batch:
        errors.append("scripts/bench_batch.py: fixed shared temp paths are not concurrency-safe")
    if "shlex.split(args.mmdc)" not in bench_batch:
        errors.append("scripts/bench_batch.py: mermaid-cli command must preserve quoted arguments")
    profile_summary = read("scripts/profile_summary.py")
    if "NamedTemporaryFile" in profile_summary and "delete=False" in profile_summary:
        errors.append("scripts/profile_summary.py: timing outputs leak temporary files")
    for path in sorted((ROOT / "scripts").glob("*.py")):
        if path.name == Path(__file__).name:
            continue
        text = path.read_text(encoding="utf-8")
        if re.search(r'\["cargo", "build", "--release"', text):
            errors.append(f"{path.relative_to(ROOT)}: automated Cargo build must use --locked")


def check_package_metadata(errors: list[str]) -> None:
    package = json.loads(read("package.json"))
    lock = json.loads(read("package-lock.json"))
    if package.get("private") is not True:
        errors.append("package.json: development-only package must be private")
    if package.get("name") != lock.get("name"):
        errors.append("package-lock.json: root name differs from package.json")
    lock_root = lock.get("packages", {}).get("", {})
    if package.get("name") != lock_root.get("name"):
        errors.append("package-lock.json: package root name differs from package.json")
    if package.get("dependencies") != lock_root.get("dependencies"):
        errors.append("package-lock.json: root dependencies differ from package.json")
    if not (ROOT / "flake.lock").is_file():
        errors.append("flake.lock: missing reproducible Nix input lock")

    dependabot = read(".github/dependabot.yml")
    for ecosystem in ("cargo", "github-actions", "npm"):
        if f"package-ecosystem: {ecosystem}" not in dependabot:
            errors.append(f".github/dependabot.yml: missing {ecosystem} updates")

    baseline = json.loads(read("tests/quality_baseline.json"))
    baseline_paths = [baseline.get("config", ""), *baseline.get("fixtures", [])]
    baseline_paths.extend(baseline.get("metrics", {}).keys())
    for value in baseline_paths:
        normalized = str(value).replace("\\", "/")
        if normalized.startswith("/") or re.match(r"^[A-Za-z]:/", normalized):
            errors.append("tests/quality_baseline.json: machine-specific absolute path found")
            break
    quality_gate = read("scripts/quality_gate.py")
    if '"config": stable_fixture_key(config_path)' not in quality_gate:
        errors.append("scripts/quality_gate.py: baseline writer must emit portable paths")


def check_workflows(errors: list[str]) -> None:
    ci = read(".github/workflows/ci.yml")
    release = read(".github/workflows/release.yml")
    required_ci = [
        "python3 scripts/check_repo.py",
        "python3 scripts/check_fn_sizes.py",
        "python3 scripts/check_public_api.py",
        "RUSTFLAGS: --cfg maccha_api_check",
        "CARGO_TARGET_DIR: target/api-check",
        "cargo check --locked -p maccha --lib --all-features",
        "cargo check --locked -p maccha --lib --no-default-features",
        "python3 scripts/check_layout_imports.py",
        "docker://rhysd/actionlint:1.7.12",
        "shellcheck scripts/remote-cargo.sh",
        "python3 -m compileall -q scripts",
        "os: [macos-latest, windows-latest]",
        "cachix/install-nix-action@v31.10.7",
        "nix flake check --all-systems --no-build --print-build-logs",
        "nix build .#packages.x86_64-linux.default --print-build-logs",
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets --all-features -- -D warnings",
        "cargo clippy --locked -p maccha --lib --no-default-features -- -D warnings",
        "cargo check --locked -p maccha --no-default-features",
        "cargo check --locked -p maccha --no-default-features --features png",
        'deps="$(cargo tree --locked -p maccha --no-default-features -e normal)"',
        "cargo test --locked -p maccha --no-default-features --lib",
        "cargo test --locked --workspace --doc --all-features",
        "MACCHA_SNAPSHOTS=check cargo test --locked -p maccha --test snapshot_suite -- --ignored",
        "python3 scripts/check_element_wrappers.py --base snapshots-quality-batch3",
        "cargo check --locked -p mmdr --no-default-features",
        "cargo test --locked --workspace --all-features --lib --bins --tests --examples",
        "cargo package --locked -p maccha -p mmdr",
        "cargo build --locked --release --bin mmdr",
        "sudo apt-get update && sudo apt-get install -y valgrind",
        "budget_base:",
        "BUDGET_BASE: ${{ inputs.budget_base || 'm0' }}",
        "budget_profile:",
        "BUDGET_PROFILE: ${{ inputs.budget_profile || 'release' }}",
        'python3 scripts/instruction_budget.py --base "$BUDGET_BASE" --profile "$BUDGET_PROFILE"',
        "timeout-minutes: 90",
        "python: [\"3.9\", \"3.13\"]",
        "os: [ubuntu-latest, macos-latest, windows-latest]",
        "uv venv --seed --python ${{ matrix.python }} .venv",
        "astral-sh/setup-uv@v6",
        'python -m pip install "maturin>=1.9,<2" pytest mypy',
        "cargo build --locked --profile release-fast -p mmdr",
        "maturin develop --features test-hooks",
        "pytest python/tests -q",
        "mypy --strict python/maccha python/tests/typing_check.py",
    ]
    for item in required_ci:
        if item not in ci:
            errors.append(f".github/workflows/ci.yml: missing {item}")
    if "cargo test --all-targets --all-features" in ci:
        errors.append(".github/workflows/ci.yml: test command unintentionally includes criterion benches")

    required_release = [
        "contents: read",
        "verify-release:",
        "fetch-depth: 0",
        "git merge-base --is-ancestor",
        "cargo build --locked --release --bin mmdr",
        "cargo build --locked --release --target ${{ matrix.target }} --bin mmdr",
        "cargo publish --dry-run --locked -p maccha -p mmdr",
        "cargo publish --locked -p maccha",
        "cargo publish --locked -p mmdr",
        'case "$status" in',
    ]
    for item in required_release:
        if item not in release:
            errors.append(f".github/workflows/release.yml: missing {item}")
    build_section = release.split("\n  build:", 1)[-1].split("\n  publish-crate:", 1)[0]
    if "permissions:\n      contents: write" not in build_section:
        errors.append(".github/workflows/release.yml: only the release-asset job should receive contents: write")
    if "1jehuang" in release:
        errors.append(".github/workflows/release.yml: must not publish to upstream-owned repositories or taps")
    release_docs = read("docs/release.md")
    for secret in ("CARGO_REGISTRY_TOKEN",):
        if secret not in release_docs:
            errors.append(f"docs/release.md: missing setup for {secret}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    errors: list[str] = []
    check_markdown_links(errors)
    check_versions(errors)
    check_python_tools(errors)
    check_package_metadata(errors)
    check_workflows(errors)
    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    print("repository checks passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
