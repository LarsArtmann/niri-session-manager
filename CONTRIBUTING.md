# Contributing to niri-session-manager

Thanks for helping make session restore trustworthy. This project's bar:
**restores correctly, never duplicates windows, never loses data, and every
claim is tested.**

## Environment

The project is Nix-first (NixOS module + flake). Dependencies and toolchains
come from the flake — no global installs.

```bash
direnv allow          # or: nix develop
cargo test --locked   # full suite (unit + fake-IPC integration tests)
cargo clippy --locked --all-features --all-targets   # pedantic+nursery denies are enforced, tests included; keep it green
cargo fmt --all -- --check
nix build             # package builds
nix flake check       # flake + module + formatting
```

## Ground rules

1. **Tests are the contract.** Restore/save behavior changes need tests:
   pure logic gets unit tests in `src/tests.rs`, IPC paths get tests against
   the fake niri server in `src/fake_niri.rs` (it speaks the real protocol
   over a Unix socket — set `$NIRI_SOCKET` via `FakeNiri::env()`).
2. **Keep clippy green.** `[lints.clippy]` in `Cargo.toml` denies pedantic,
   nursery, `unwrap_used`, `panic`, `as_conversions`, and friends. Use
   `context`/`bail`, `saturating_*`, `try_from`, and `Option` combinators.
3. **Verify before you trust.** A green claim from an earlier session, a
   stale LSP diagnostic, or your own memory of "I already applied that" is
   not evidence. Re-run the gate. After scripted/bulk edits, assert the edit
   actually landed (grep the expected marker) — silently lost edits have
   happened here.
4. **Dry-run stays honest.** `--dry-run` must never spawn windows and never
   write files (including the restore marker). Regression tests guard this;
   keep them passing.
5. **Restore is idempotent by design.** Re-running a restore spawns only the
   deficit (`saved − running` per app, workspace-first matching). Don't
   regress this for convenience.
6. **Docs are load-bearing.** `README.md` sells the tool; `TODO_LIST.md`,
   `FEATURES.md`, `ROADMAP.md`, `CHANGELOG.md` track reality. If you cite a
   file:line in docs, `scripts/docs-citations.sh` (CI) will verify it —
   keep citations fresh. After editing a Markdown table, run
   `python3 scripts/md-table-realign.py <file>`: CI enforces the aligned
   pipe style (MD060), and a cell that outgrew its column fails the build.
   The script's output is a fixed point of dprint's markdown plugin, so the
   BuildFlow format pass leaves a realigned table alone; `--self-test` (a CI
   step) pins that with 54 golden tables captured from the plugin, so a change
   to the script or to the plugin that breaks the parity fails the build.
7. **Environment-touching tests take the lock exactly once.** Tests that set
   `$NIRI_SOCKET` or `$XDG_CONFIG_HOME` hold `IPC_ENV_LOCK` through
   `FakeNiri::env()` / `FakeNiri::env_without_socket()` or
   `ConfigHomeEnv::at(dir)`. The lock is not reentrant: two of these guards in
   one test hang the whole suite instead of failing it.
8. **Know the lint and docs tooling.** Clippy denies live in one place,
   `[lints.clippy]` in `Cargo.toml`. The three test modules carry a scoped
   `#![allow(...)]` block because tests assert with `unwrap`/`expect`; a new
   test module copies that block (CI lints tests too, via `--all-targets`).
   Markdown is checked by markdownlint (`.markdownlint.json`, enforced in CI)
   and formatted by dprint (`dprint.json`, which excludes `CHANGELOG.md`).
   `jscpd` flags the deliberate test-fixture similarity in `src/proc.rs` and
   `src/fake_niri.rs`: each clone is that test's input data, not shared logic,
   and is not extracted. Status reports under `docs/status/` are maintained
   with the `docs-gates` battery (annotate, freshness, cadence) and are
   annotated per cell (`~~cell~~ verdict`), never with a whole-row strike,
   which a formatter can re-wrap. A live report keeps its next-step table
   rows unstruck and routed, with the number cell intact and the arrow at
   the end of the task cell; that is the row shape the freshness gate reads
   and route-checks (AGENTS.md, Docs map). External links are checked by lychee
   (`.lycheeignore` + `lychee.toml`: fsf.org and gnu.org are ignored, the
   first is unreachable for checkers and the second rate-limits this machine); it runs through BuildFlow, not through CI, and
   `scripts/docs-citations.sh` fails when either config file disappears.

## Single source of truth

- The version lives **only** in `Cargo.toml`; `default.nix` reads it.
- Terminal CLI profiles live **only** in `TerminalProfile` (`src/terminal.rs`);
  they are verified against the terminals' official docs.

## Releases

1. Update `CHANGELOG.md` (Keep a Changelog style; reference fix commits).
2. Bump `Cargo.toml` version.
3. Verify: `cargo test --locked`, `cargo clippy --locked --all-features
   --all-targets`, `cargo fmt --all -- --check`, `nix build`,
   `nix flake check`, and the supply chain
   (`nix develop -c cargo deny check advisories licenses bans sources`).
4. When the restore path changed, re-run the ignored benchmark
   (`cargo test restore_burst --release -- --ignored --nocapture`) and refresh
   `docs/benchmarks/restore-burst.md`.
5. Tag `vX.Y.Z` (annotated) and push `main` + the tag.

## Commit style

First line under 72 characters, imperative, explains _why_ it matters —
readable by someone who has never seen the codebase. Example:
`release: v0.4.1 — deliver 0.4.0 behavior fixes to flake consumers`.
