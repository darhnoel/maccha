# Release and crates.io Publish

This repository publishes binaries and two Rust crates from a version tag: the
`mermaidrs` library, then the `mmdr` CLI that depends on it. Both crates share
one version number; `scripts/check_repo.py` enforces that.

## One-time setup

Add the release credentials to GitHub repository secrets:

1. `CARGO_REGISTRY_TOKEN`: a crates.io API token with publish permission for
   the `mermaidrs` and `mmdr` crates.

Add it under `Settings -> Secrets and variables -> Actions` before creating a
tag.

## Release checklist

1. Update the version in `Cargo.toml` and in `crates/mmdr/Cargo.toml` (and the
   `mermaidrs` dependency version in `crates/mmdr/Cargo.toml`).
2. Update `CHANGELOG.md`.
3. Run local checks:
```bash
python3 scripts/check_repo.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features --lib --bins --tests --examples
cargo test --locked -p mermaidrs --no-default-features --lib
cargo test --locked --workspace --doc --all-features
cargo package --locked -p mermaidrs -p mmdr   # mmdr is verified against the locally packaged mermaidrs
cargo build --locked --release --bin mmdr
python3 scripts/hard_gate.py
cargo publish --dry-run --locked -p mermaidrs -p mmdr
```
4. Commit and push to `master`.
5. Verify the tree is clean, derive the version from Cargo metadata, then create
   and push an annotated tag:
```bash
git diff --exit-code
git diff --cached --exit-code
version="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "mermaidrs"))')"
git tag -a "v${version}" -m "Release v${version}"
git push origin master "v${version}"
```

## What CI does on tag push

Workflow: `.github/workflows/release.yml`

- Builds release binaries for Linux/macOS/Windows.
- Uploads assets to GitHub Release.
- Publishes `mermaidrs`, then `mmdr`, to crates.io.
- Verifies tag version matches `Cargo.toml`.
- Verifies the tagged commit is reachable from `master` and reruns release gates.
- Dry-run packages and verifies both crates (`mmdr` against the locally packaged
  `mermaidrs`) before any publish.
- Skips the publish of each crate whose exact version already exists.

## Verify publish

```bash
cargo search mermaidrs --limit 1
cargo info mermaidrs
cargo info mmdr
```

## Manual fallback (if needed)

If CI publish fails but the release commit and dry run are verified, set the
token only for the current shell and publish the locked dependency graph:

```bash
read -rsp "crates.io token: " CARGO_REGISTRY_TOKEN && echo
export CARGO_REGISTRY_TOKEN
cargo publish --dry-run --locked -p mermaidrs -p mmdr
cargo publish --locked -p mermaidrs
cargo publish --locked -p mmdr
unset CARGO_REGISTRY_TOKEN
```
