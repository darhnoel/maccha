# Release and crates.io Publish

This repository publishes binaries and two Rust crates from a version tag: the
`mermaidrs` library, then the `mmdr` CLI that depends on it. It also publishes
the `mermaidrs` Python package to PyPI from a separate `py-v*` tag (see
[Python package](#python-package-pypi)). All of them share one version number,
`[workspace.package] version` in the root `Cargo.toml`, which the library, the
CLI and the Python binding crate inherit; `scripts/check_repo.py` enforces that.

## One-time setup

Add the release credentials to GitHub repository secrets:

1. `CARGO_REGISTRY_TOKEN`: a crates.io API token with publish permission for
   the `mermaidrs` and `mmdr` crates.

Add it under `Settings -> Secrets and variables -> Actions` before creating a
tag.

## Release checklist

1. Update `[workspace.package] version` in the root `Cargo.toml`, and the
   `mermaidrs` dependency version in `crates/mmdr/Cargo.toml`.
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

## Python package (PyPI)

Workflow: `.github/workflows/release-python.yml`, triggered by a `py-v*` tag
(or by hand, with "Run workflow", to build and test the wheels without
publishing).

- Builds one `abi3` wheel (Python 3.9 and newer) for each of: manylinux x86_64
  and aarch64, musllinux x86_64, macOS arm64 and x86_64, Windows x64; plus an
  sdist.
- Checks that each wheel carries the Noto Sans Khmer license, installs it into
  a fresh virtualenv and renders a diagram to SVG and PNG.
- Publishes with PyPI trusted publishing (`environment: pypi`, OIDC, no token),
  only when the ref is a `py-v*` tag AND the repository variable
  `PYPI_ENABLED` is `true`. Without the variable, a tag builds and tests the
  wheels and publishes nothing.
- On a tag, fails early unless `py-vX.Y.Z` matches the workspace version and
  the tagged commit is on `master`.

### One-time PyPI setup (owner)

Do this once, before the first Python release:

1. On <https://pypi.org>, create the project `mermaidrs`: either register a
   "pending publisher" (Account settings -> Publishing), which creates it on the
   first upload, or upload a first release by hand.
2. Add a trusted publisher to the project: owner `darhnoel`, repository
   `mermaid-rs`, workflow `release-python.yml`, environment `pypi`.
3. In the GitHub repository, create the environment `pypi`
   (`Settings -> Environments`); optionally require a reviewer there.
4. Add the repository variable `PYPI_ENABLED` with the value `true`
   (`Settings -> Secrets and variables -> Actions -> Variables`).

### Python release steps

1. Update the version (see the checklist above) and `CHANGELOG.md`, and merge to
   `master`.
2. Check locally (needs Python 3.9 or newer):
```bash
python3 -m venv .venv && .venv/bin/pip install "maturin>=1.9,<2" pytest
.venv/bin/maturin develop --release
.venv/bin/pytest python/tests -q
```
3. Optionally run the workflow by hand first (Actions -> release-python -> Run
   workflow) to see all wheels build and pass the smoke test.
4. Create and push the tag, which must name the same version:
```bash
version="$(cargo metadata --no-deps --format-version 1 \
  | python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "mermaidrs"))')"
git tag -a "py-v${version}" -m "Python release v${version}"
git push origin "py-v${version}"
```
5. Check <https://pypi.org/project/mermaidrs/> and, in a clean virtualenv,
   `pip install mermaidrs` and `python -c "import mermaidrs; print(mermaidrs.__version__)"`.

PyPI never accepts the same version twice, and the publish step uses
`skip-existing`, so re-running a tag after a partial upload is safe. To fix a
bad release, bump the version.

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
