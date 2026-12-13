# Status Report: BuildFlow Warnings Fixed, Status Archive Cleared, Gate Green

**Date:** 2026-12-13 04:55 CET (session ran 2026-12-12 ~18:00 → 2026-12-13 04:55; one host reboot at 22:18)
**Task:** "fix it all! Warnings and errors!" for the pasted `buildflow --fix --build-mode=full --budget 15m --log-level warn --max-time 15m` run that exited 69, with the standing loop: read, understand, research, reflect; break down; execute and verify one step at a time.

**Scope of this report:**

- **Verified here** (fresh command → result, all on 2026-12-13 unless dated): `nix develop -c buildflow --fix --build-mode=full --budget 15m --log-level warn --max-time 15m` → `BuildFlow passed 49/55`, 0 findings, exit 0; `cargo test --locked` → 150 passed, 0 failed, 1 ignored, five runs on stable 1.99.0 and one on nightly 1.102.0 in an isolated `RUSTUP_HOME` that repeats the Checks workflow's own step order; `cargo clippy --locked --all-features --all-targets` → 0 warnings on both toolchains; `cargo fmt --all -- --check` → clean; `nix run github:NixOS/nixpkgs/nixpkgs-unstable#cargo-deny -- check advisories licenses bans sources` → advisories, bans, licenses and sources ok; `cargo audit` → clean over 127 crates; `nix build` and `nix flake check` → exit 0; the seven post-install Checks steps replicated by a local parity script → all exit 0; `markdownlint` over all 30 tracked Markdown files → clean; `docs-gates run .` → 10 gates PASS; lychee over the living docs → 13 of 13 links OK; `nix develop -c vulnix --whitelist vulnix-whitelist.toml ./result` → exit 0 (21 waived), with `-C` → exit 0 (2 waived).
- **Not verified here:** CI on GitHub (the agent may not push; the last run, `49023225933`, failed at the Lix install step before these repairs existed); the real-hardware soak (`scripts/soak-test.sh` was not run: the daemon change is a pure extraction and both callers are covered against the fake niri server); BuildFlow's host-level preflight warnings (read, not fixed: they concern the machine's BuildFlow binary and state database, which other sessions share); upstream issues for the tool gaps in section (e) (not filed); the roughly thirty bare rows of the archived 2026-09-03 report that `docs-gates freshness --audit-all` accepts by token overlap (four were verified and annotated, the rest were not checked one by one).
- **Head:** `e3358ea` (`git rev-parse --short HEAD` at report time; the working tree also held this pass's last edits, which the auto-commit daemon commits within minutes, so the first commit that contains this file is the one to read).

## a) FULLY DONE

1. **Baseline re-verified after the reboot** — `cargo build`, clippy, `cargo fmt --all -- --check` and the suite (150 passed + 1 ignored) green before any edit.
2. **`cargo deny check advisories` was red without a change in this repo** — serde 1.0.229 (serde, serde_core, serde_derive) was yanked upstream and the policy denies yanked releases. `Cargo.lock` moved to 1.0.230; the CI-exact command prints `advisories ok, bans ok, licenses ok, sources ok`.
3. **`cargo deny check bans` warnings** — the `syn` 2 + 3 duplicate went away with `tracing-attributes` 0.1.32; `deny.toml` now skips `windows-link`/`windows-sys` by name and the `redox_users` tree, duplicates that exist only in Windows- and Redox-only chains of a Linux-only package.
4. **Checks workflow repaired where it failed last** — "Install Lix" became "Install Nix": `DeterminateSystems/nix-installer-action` v23 always passes `--determinate`, which the Lix installer rejects (`error: unexpected argument '--determinate' found`, run `49023225933`); `magic-nix-cache-action` is pinned to its `v15` tag instead of an unreleased `main` snapshot; the test-count step prints its `Test count dropped` error instead of dying in the `grep`; the Nix-formatting step runs the devshell's `nixfmt` over the tracked `.nix` files. Scope: `.github/workflows/checks.yml`.
5. **Both CI toolchain legs replicated offline** — nightly 1.102.0 (`fb83c26bd` 2026-12-12) in a fresh `RUSTUP_HOME`, following the workflow's step order: build, fmt, clippy and 150 tests green; stable 1.99.0: clippy clean and five suite runs of 150 passed.
6. **vulnix triaged and made reproducible** — 21 derivations in the package's build closure carried advisories against nixpkgs `5845f988`; each is waived in `vulnix-whitelist.toml` with its reason and `until = 2027-03-15`. 19 are build-time-only; two sit in the 7-path runtime closure (`glibc-2.44-57`: CVE-2026-5435 and CVE-2026-6238 in deprecated DNS debug printers the binary does not reference; `gcc-16.2.0`: CVE-2023-4039, disputed and aarch64-only, where only `libgcc` ships). An expired waiver stops matching, so the advisory reappears on its own.
7. **`nixfmt-rfc-style` evaluation warning gone** — its only source was the deprecated alias in `shell.nix`; `nix develop` and `nix flake check` no longer print it. Four earlier reports had called it an unavoidable upstream warning; those verdicts are corrected.
8. **flake-meta-checker clean** — `default.nix` `meta` declares `homepage` and `maintainers`.
9. **jscpd: 6 findings → 0, one of them real** — the event-stream handshake (open socket, request, validate the reply) existed twice, in `subscribe_event_stream` and in the `--protocol-probe` head read; both now call `request_event_stream` (`src/save.rs`). The repeated proc-tree fixtures in `src/proc.rs`'s test module are deliberate and now sit between `// jscpd:ignore-start` / `ignore-end`.
10. **pytest-test noise** — `.buildflow.yml` skips it: the repo's only Python file is a maintenance tool, not a test suite (`buildflow config lint`: clean). The script stays linted by ruff, mypy, bandit and vulture.
11. **No more `binary X not in project devShell` warnings** — lychee, vulnix, cargo-machete, bandit, mypy, pyupgrade, ruff and vulture are devshell packages now, so BuildFlow runs flake-locked versions.
12. **`scripts/md-table-realign.py` agrees with dprint** — separator cells are padded with dashes; a stability check with BuildFlow's own dprint plugin bundle over all 30 Markdown files reports 0 files it would rewrite.
13. **Status reports closed and archived** — every next-steps item of the eleven open reports is struck, WONT-DO, NOT-DO, or struck with its routed arrow (162 routed items converted); 11 stale verdict lines corrected; `docs-gates archive . --apply` moved all eleven to `docs/status/archived/` (list below). The archive banner sits below each report's first heading, because markdownlint's MD041 wants a heading first.
14. **Living docs in sync** — `CHANGELOG.md` `[Unreleased]` (Added, Changed, Fixed), `FEATURES.md` (CI row downgraded to `PARTIALLY_FUNCTIONAL` with the reason; footer re-dated), `TODO_LIST.md` and `ROADMAP.md` (rewritten earlier in the session; one TODO row and one ROADMAP idea added here), `AGENTS.md` (commands, session rules, known issues), `CONTRIBUTING.md` rule 8 (lychee), `README.md` ("Save on suspend" writes nothing for an unchanged layout).

Archived in this pass (banner date 2026-12-13):

- `2026-09-04_00-15_pareto-execution-status.md`, `2026-09-04_11-13_pareto-plan-complete-status.md`
- `2026-09-06_06-59_todo-sweep-status.md`, `2026-09-06_07-02_buildflow-remediation-status.md`
- `2026-09-15_09-47_todo-execution-module-split.md`, `2026-09-15_10-42_verification-debt-harvest-status.md`, `2026-09-15_15-26_todo-harvest-final-focus-v0.6.0-release-status.md`, `2026-09-15_18-16_clippy-gate-cleanup-and-first-ci-run.md`
- `2026-09-16_15-04_repo-tail-execution-self-review-and-open-decisions.md`, `2026-09-27_01-05_docs-health-annotate-archive-pass.md`, `2026-12-06_02-00_todo-backlog-execution-ci-repair-and-self-review.md`

## b) PARTIALLY DONE

1. **CI repairs** — work: every step of both jobs is green offline, and the workflow changes are in the tree. Open: none of them has run on GitHub. Blocker: a push (owner approval). Effort S once pushed.
2. **vulnix** — work: the gate is green and every waiver is explicit and self-expiring. Open: the runtime closure still contains two advisories until nixpkgs ships fixed glibc and gcc builds. Blocker: upstream. Effort S at the 2027-03-15 re-triage.
3. **Archived 2026-09-03 report** — work: the row the gate flagged (workspace index 0: decided skip, `workspace_reference` in `src/restore.rs`) and three neighbours are annotated with verdicts read from the code. Open: about thirty more bare rows pass `docs-gates freshness --audit-all` by token overlap and were not verified one by one. No blocker. Effort M.
4. **BuildFlow preflight** — work: the repo-level warnings (`binary X not in project devShell`, the `nixfmt-rfc-style` evaluation warning, the stale `./result`) are gone. Open: three host-level warnings remain (binary built at `b4156bb` while the BuildFlow repo is at `dec6d15`; a 1.31 GB state database; one deprecated `--go-upgrade-blame all` cache entry). Blocker: they change the machine's shared BuildFlow install while other sessions use it. Effort S.

## c) NOT STARTED

1. **Push `main`, watch a Checks run, release `0.6.3`** — blocked on owner approval; still wanted (highest-impact items in `TODO_LIST.md`).
2. **Upstream filings for four tool gaps** (section e) — not filed; each needs the verify-before-filing pass in the owning repo.
3. **Host BuildFlow housekeeping** (rebuild the binary, VACUUM the two databases) — owner machine, shared state.
4. **The standing backlog** (live-desktop proof, layout geometry, save-loop test gaps, SystemNix config, PipeWire PPA, wezterm soak, typed shutdown token, AGENTS.md diet) — untouched by this pass; each has a `TODO_LIST.md` row.

## d) TOTALLY FUCKED UP

1. **GitHub Actions is failing on every private repo of the owner within seconds.** Since 2026-12-12 20:35Z workflows fail with "The job was not started because recent account payments have failed or your spending limit needs to be increased" (seen in the BuildFlow repo's run list: SARIF Analysis, Lint Gate, Build Gate and Docs Gate all failed at 20:34:55Z in 3 s; reported the same way for SystemNix, InboxClean, crush-config and go-aichat during the session). Severity: blocks all CI of those repos. Root cause: account billing or spending limit, outside every repo. Mitigation: none from a repo.
2. **This repo's Checks has not been green on GitHub since before 2026-11-06.** Five distinct causes (PipeWire PPA, Rust 1.100 clippy, nightly toolchain step, Lix install step, and before that the drift-guard resolver); each was fixed blind, by replicating the runner offline. Severity: high — the regression guard the repo advertises guards nothing until a run is observed. Mitigation: the offline replication and the `PARTIALLY_FUNCTIONAL` CI row in `FEATURES.md`.
3. **The runtime closure is no longer advisory-clean.** nixpkgs `5845f988` ships a glibc with two open CVEs into the closure. Severity: low (both are in code the daemon never calls; triaged and waived). Root cause: upstream nixpkgs. Mitigation: `vulnix-whitelist.toml` with an expiry.
4. **A docs-gates bug made four reports look archivable by accident.** The freshness gate reads a table row only when a pipe closes its number cell. A row whose number cell carries its verdict (the shape the docs-health writer produces) is appended to the open item above, or dropped when no item is open: this report's own next-steps table first sat in that shape and `--dump-items` extracted 0 of its 10 rows. Open rows in front of such a row vanished from the open count, and 32 unstruck routed rows counted as resolved. Severity: medium for the archive ritual's honesty. Root cause: `rowRe` in `internal/docsfreshness/reports.go` is narrower than the writer's row shape. Mitigation: routed items struck before archiving, `docs-gates rows --strict` and `rows --bare` as additional gates, and next-step rows written in the shape the gate reads.
5. **My own earlier verdicts were wrong within hours.** Five verdicts in four reports declared the `nixfmt-rfc-style` warning an accepted upstream deprecation, and six carried a vulnix re-triage date of 2026-12-15. Severity: low, all corrected in this pass. Root cause: repeating a diagnosis instead of grepping for its source.

## e) WHAT WE SHOULD IMPROVE

1. **docs-gates should read a verdict-carrying number cell as a row start** — impact: open rows vanish from the freshness and archive counts, and a routed row is never route-checked, because the docs-health writer puts the verdict into that very cell (`strikeRepairRow`); fix: widen `rowRe`, or flush the open item on every table line whose first cell is struck or starts with a number (repo: docs-gates).
2. **The archive rule and the routed grammar disagree** — impact: a routed item is unstruck by design and route-checked by the freshness gate, but `docs-gates archive` counts every unstruck item as open, so archiving needs a second, striking pass, and the struck row is exempt from route checks from then on; fix: let the archive rule accept a routed item whose quoted title still resolves (repo: docs-gates, `internal/docsarchive`).
3. **`docs-gates archive` could emit an MD041-compatible banner** — impact: every archived report fails markdownlint until the banner is moved by hand; fix: insert the banner below the first heading.
4. **BuildFlow's vulnix step is NOT APPLICABLE without `./result`** — impact: the security scan silently does not run on a normal checkout; fix: scan the flake's package derivation when no link exists.
5. **A missing tool should fail BuildFlow's preflight instead of warning per binary** (already a `TODO_LIST.md` row).
6. **CI should run its Nix tools from the devshell** — impact: deadnix, statix, cargo-deny, markdownlint and actionlint versions follow the runner's nixpkgs instead of `flake.lock`; fix: the "Devshell-pinned CI tools" idea in `ROADMAP.md`.
7. **Session protocol: write a next-step table row with its number cell intact and the arrow at the end of the task cell** — the only row shape the freshness gate reads, so every arrow is verified on each `docs-gates run`; strike the rows when the report is archived. And confirm an "accepted upstream" claim with a grep before it becomes a verdict.

## f) Top things to do next

| #   | Task                                                                                                                                                                                              | Impact | Effort | Category      |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ------ | ------------- |
| 1   | Push `main`, watch a Checks run on GitHub, record the run ID **→ routed to TODO_LIST High Impact, the "Push `main` and watch the Checks run" row**                                                | High   | S      | Quality       |
| 2   | Fold `[Unreleased]` into release 0.6.3 once the run is green **→ routed to TODO_LIST High Impact, the "Release `0.6.3`" row**                                                                     | High   | S      | Release       |
| 3   | File the four tool gaps upstream (BuildFlow, docs-gates, crush-config) and do the host BuildFlow housekeeping **→ routed to TODO_LIST Low Impact, the "Cross-repo tooling follow-ups" row**       | Medium | S      | Cleanup       |
| 4   | Verify and annotate the remaining bare rows of the archived 2026-09-03 report **→ routed to TODO_LIST Low Impact, the "Annotate the bare rows of the archived 2026-09-03 bug-review report" row** | Low    | M      | Documentation |
| 5   | Run the remaining `nix run nixpkgs#…` CI steps from the devshell and drop the no-op `nix develop` step **→ routed to ROADMAP Theme 4, the "Devshell-pinned CI tools" idea**                       | Medium | S      | Quality       |
| 6   | One real suspend/resume cycle and a live `scripts/soak-test.sh all` run **→ routed to TODO_LIST Medium Impact, the "Live-desktop proof" row**                                                     | Medium | S      | Quality       |
| 7   | Apply the captured layout geometry on restore **→ routed to TODO_LIST Medium Impact, the "Apply captured layout geometry on restore" row**                                                        | Medium | L      | Feature       |
| 8   | Close the save-loop test gaps **→ routed to TODO_LIST Medium Impact, the "Save-loop test gaps" row**                                                                                              | Medium | M      | Quality       |
| 9   | Re-triage the vulnix waivers when they expire on 2027-03-15 **→ routed to TODO_LIST Low Impact, the "Re-triage the accepted vulnix build-time advisories" row**                                   | Low    | S      | Cleanup       |
| 10  | Move the fork and CI history out of AGENTS.md **→ routed to TODO_LIST Low Impact, the "AGENTS.md diet" row**                                                                                      | Low    | S      | Documentation |

## g) Top question I cannot answer myself

**Is the GitHub Actions billing failure known and being fixed?** Since 2026-12-12 20:35Z every private repo's workflow fails before any job starts ("recent account payments have failed or your spending limit needs to be increased"); this public fork is the only one of the checked repos that still runs workflows. I could see the failing runs (`gh run list` in BuildFlow) but can neither read the account's billing state nor change it. Nothing in the private repos' CI will run, whatever the repos contain, until the payment method or the spending limit is fixed.

---

_Point-in-time snapshot. Section (f) is fully routed; the rows in `TODO_LIST.md` and `ROADMAP.md` own the work._
