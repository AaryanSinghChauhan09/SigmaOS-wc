# SigmaOS-wc — Current Working & Connection Status

## Component

- **Name:** SigmaOS-wc
- **Description:** wc(1)-compatible text counting/output tool
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: AAA-pattern integration tests under `tests/`; where the component mirrors a standard Unix tool, output is verified byte-identical against the reference implementation.

## Contract

- Provides:  `wc`
- Depends on:  
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

## Debian-Track Readiness (Debian/Mint-style stability)

`sigmaos-wc` provides text counting used in Debian-track packaging and CI flows:

- [ ] Signed `.deb` publish into `trixie-sigmaos` via `SigmaOS-pkgs-deb/scripts/publish-deb.sh` (maintainer GPG key `SIGMAOS_DEB_SIGN_KEY` from CI secrets).
- [ ] Repo served over HTTPS at `SIGMAOS_DEB_REPO_URL`; referenced when building the Debian live image.
- [ ] Installed-system verification on clean trixie: `apt install sigmaos-wc`; `piuparts` install/upgrade and `autopkgtest` smoke green in CI.
- [ ] wc output byte-identical to Debian `coreutils` wc on trixie (line/word/byte counts, flags, exit codes).

## Maintenance & R&D (Debian-like stability)

- Track Debian `coreutils` stable releases and backport safe counting semantics compatible with SigmaOS identity.
- Maintain a compatibility matrix: every wc flag vs. Debian reference behavior, with exit-code fidelity notes.
- Regression watch: run wc tests on every Debian point release in CI; record results in `wiki/Regression-matrix.md`.
- Research: reproducible counting output for deterministic CI log fixtures.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Test evidence:** wc integration tests green
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
