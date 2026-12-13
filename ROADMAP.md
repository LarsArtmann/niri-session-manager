# Roadmap

> Long-term direction and raw ideas. Items here are NOT actionable tasks.
> When an idea is refined into bounded work, it moves to TODO_LIST.md.

## Themes

### 1. Restore correctness as a guarantee

Today restore is best-effort: it runs once per boot, and a partial failure can
duplicate windows on retry. The destination is a restore that is _idempotent by
construction_ — safe to re-run at any time — with placement that survives
monitor changes.

Raw ideas:

- Count-based idempotent restore (spawn `saved − running` per app)
  _Shipped 2026-09-04 with workspace-first matching on top._
- Per-app spawn serialization to eliminate same-app workspace-swap races
  _Shipped 2026-09-04 (`SpawnLimiter`)._
- Output matching by EDID/position instead of name
  _Partially shipped: workspace-hosting output fallback. True position/EDID
  matching remains blocked — niri's IPC exposes no output positions._
- Window size / column-width capture — _capture shipped 2026-09-15_ as
  session-format v5 (`SavedWindowLayout` in `src/session.rs`; upstream
  `Window.layout` verified against the resolved crate source). Still raw:
  **applying** the captured geometry at restore — decide resize vs.
  column-index navigation first, and gate on the real-hardware soak test
  (the captured data currently has no consumer; see TODO_LIST for the
  layout geometry row).
- Watch niri upstream IPC for window-position application support before
  building our own geometry applier
- Multi-monitor soak scenarios: output rename/reorder while windows are open
- Duplicate-window dedup on save (distinct from single-instance dedup)
- Config hot-reload via file watching (inotify) — restart picks up changes today
- Per-app restore delay tuning, `--migrate` session-file migration command
- SSH suspend guard integration
- journald log-volume review (per-window restore info lines)
- Cross-platform CI job (macOS build-only; proc module is linux-gated)
- Overview-state IPC (niri v25.05): evaluate whether anything there is
  session-relevant
- ~~Spawn-timeout exponential backoff~~ done 2026-09-15: `--retry-delay` is the base of a capped exponential backoff (`next_retry_delay`, see `CHANGELOG.md` [0.6.0])
- ~~Split `src/main.rs` into modules once boundaries prove stable~~ done 2026-09-15: behavior-frozen split into config/ipc/session/terminal/restore/save (see `CHANGELOG.md` [0.6.0])

### 2. Reactive session keeping

**Shipped 2026-09-04:** niri event-stream subscription with debounced saves
and an interval fallback, plus focus restoration — see FEATURES.md. What
remains raw:

- Layout-change coalescing beyond the fixed 2s debounce (adaptive quiet
  windows during interactive drags)
- Save debounce as a config knob (today the fixed 2s const `SAVE_DEBOUNCE_SECS`)
- Event-flood safety valve in the save loop (cap saves/sec under window churn)
- Restore knowledge of focus across a multi-monitor focus history
- Revisit the polling-fallback default (the save interval while the stream is down)

### 3. Operability

Make the service observable and debuggable without reading its source.

Raw ideas:

- systemd notify readiness signaling (`Type=notify`)
- Dry-run output designed for humans _and_ for machine diffing
- IPC health/status endpoint beyond the `--health-check` one-shot
- Machine-readable `--health-check --json` output for scripting and monitoring
- Retry and backoff state in the health check
- `--print-config` support/debug mode (dump effective CLI+TOML config)
- `--explain` mode: why each saved window is or is not spawned
- Per-window outcome summary log line at restore end
- Structured journald fields (key=value pairs for filtering)
- Shell completions and a man page (`clap_complete`)
- JSON Schema for the session file (`--schema` or a generated file) for external tooling
- Module option for the session directory (today fixed by `XDG_DATA_HOME`)
- Export/import scope: decide and document whether the restore marker belongs in exports
- Backup compression or retention-policy review
- Age-based backup retention alongside the count cap
- Counter for sessions recovered from a backup (how often the fallback fires)
- Warn at save time about stale workspace names (a saved name no resolver will match)
- README troubleshooting section
- Demo cast (Asciinema/GIF) of `--dry-run` output for the README
- Lifecycle note for contributors (boot gate, `run_boot_restore`, the save loop)
- Soak gating: a `--save-once`-based timer check while a soak week runs
- fsync frequency versus battery evaluation (every save fsyncs the file and its directory)
- Revisit the `max_walk_depth` default
- `--retry-base-delay` rename decision (the flag now takes a base delay, not a fixed delay; a rename is a breaking CLI change for SystemNix — coordinate before pinning)
- `IPC_REQUEST_TIMEOUT` configurability — considered 2026-09-16 and deferred:
  the 5s const already bounds hangs with a logged error, nothing observed
  shows it too short under load, and plumbing a tunable through every IPC
  call site is a wide signature change (plus a module.nix option) for an
  unproven need. Revisit with evidence of a loaded machine timing out.

### 4. Supply chain and packaging

Raw ideas:

- Coverage reporting in CI
- Release workflow: on a `v*` tag, build and attach binary artifacts to a GitHub Release with notes from CHANGELOG (today the tag trigger only runs Checks)
- Unused-dependency lint in CI (`cargo-machete` or `cargo-udeps`); the supply-chain step is cargo-deny only
- cargo-deny must fail closed: a planted-advisory test proves the CI step goes red
- All-systems flake check in CI: `nix flake check --all-systems` (aarch64-linux and aarch64-darwin are declared in `flake.nix`, but a plain check on x86_64 omits them as incompatible, and CI runs no flake check at all); the alternative is restricting the flake's `systems` to the platforms the consumer actually uses
- Flake checks for `cargo test` and clippy (today the flake checks formatting only)
- NixOS module VM test (`nixosTests`) for the generated units
- Scheduled weekly Checks run (flake and advisory drift; the drift-guard covers niri-ipc only)
- lychee link checking in CI (`.lycheeignore` and `lychee.toml` exist; CI does not run lychee)
- Devshell-pinned CI tools: the deadnix, statix, cargo-deny, markdownlint and actionlint steps still run `nix run nixpkgs#…` (the runner's moving nixpkgs, not `flake.lock`), and the `nix develop` step enters nothing that later steps could use; only the nixfmt step runs from the devshell (since 2026-12-13)
- docs-gates battery in CI (freshness, annotate, routing, cadence run locally through BuildFlow only)
- Config TOML structural fuzzing beyond arbitrary-input no-panic
- Broader harness window accessor if more tests need identity lookups
- Doc comments for the remaining harness getters in `src/fake_niri.rs` (only some carry one)
- Benchmark CI job (nightly or manual) with a loose regression threshold
- Save-path benchmark (the ignored `restore_burst` covers the other direction)
- Suite-repeat helper (`scripts/`, loops the suite N times for the 5x rule)
- Suite diet: injectable tick durations (debounce, poll) so integration tests stop sleeping in real time
- Golden-table test for `scripts/md-table-realign.py`: fixed input and expected-output tables captured from dprint's markdown plugin, so the parity proven on 2026-12-13 (both orders, every Markdown file plus 400 random tables per run) stays true without adding a Python test stack to the repo

## Open Questions

Resolved on 2026-09-03/04 during the Pareto execution (kept here for the
record; rationale in the linked code):

1. **Release policy — RESOLVED.** 0.4.1 was cut and pushed immediately so
   SystemNix's flake pin received the 0.4.0 behavior fixes. Standing policy:
   ship accumulated fixes as patch releases instead of batching them behind
   feature work.
2. **Idempotent restore semantics — RESOLVED.** Workspace-first matching
   (name, then index) with a per-app count cap of `saved − running`;
   single-instance apps keep the stronger "skip if any instance runs" rule.
   Implemented in `plan_spawns` (`src/restore.rs`) with 8 unit tests plus an
   end-to-end re-restore test against the fake IPC server.
3. **Terminal ground truth** — narrowed 2026-09-16: ghostty (daily driver),
   kitty, foot, and alacritty all have live carrier-restore coverage
   (`CARRIER=… scripts/soak-test.sh c`, 12/12 each); wezterm is not installed
   on the daily driver. Still open: which of these run daily for the
   maintainer — those become must-not-regress, the rest stay doc-verified.
4. **`SESSION_FORMAT_VERSION` 3 → 4 — RESOLVED.** Bumped to 4. The version is
   descriptive, not enforced: files from versions 1–3 still load via
   `#[serde(alias)]`; the bump marks the key-name change honestly.
   See `docs/example-session.json` for the current shape.
   _Superseded 2026-09-15: format v5 added per-window layout capture; the
   version is still descriptive and pre-v5 files keep loading._
5. **Terminal-restore UX — open (2026-09-16).** Restored terminals wrap the
   captured command as `sh -c '<command>; exec $SHELL'`, so the terminal stays
   open on an interactive shell after the command exits (documented in
   README). Keep as-is, close after the command, or make it configurable?
   Awaiting maintainer decision; current behavior is the safe default
   (preserves scrollback, lets the user re-run).
6. **Push and release cadence — open (2026-12-06, updated 2026-12-12).**
   Repairs keep landing locally and are pushed only by the auto-commit
   daemon, so the Checks workflow goes unobserved for days: it was red for a
   month (2026-11-06 to 2026-12-05) and red again from 2026-12-07, each time
   for a defect a watched run would have caught the same day. Open: should
   `main` be pushed after every verified change, and should `0.6.3` be cut
   and tagged once Checks is green?
7. **Focus tie-break policy — open (2026-12-12).** `focus_timestamp` (niri-ipc
   25.11+, present in the pinned crate) could break ties when several saved
   windows claim focus, or pick the most recently focused one. Decide whether
   restore should use it; today the saved `is_focused` window wins outright.
8. **Commit and push policy — open (2026-12-12).** Work lands through
   heuristic auto-commits and is pushed by a daemon or on explicit request;
   nothing else is protected. Decide: labeled commits per change (or let the
   daemon stand), who may push `main`, and whether the fork's `main` gets
   branch protection. Question 6 is the immediate instance.
9. **Quality-tooling policy — open (2026-12-12).** Several detect-only tools
   are configured but gate nothing (jscpd, lychee), and some checks run both
   in CI and in BuildFlow, or only locally. Decide per tool: CI gate,
   BuildFlow gate, advisory, or drop. Includes third-party CI actions, a
   docs-freshness job (the docs-gates battery) in CI, and a pre-commit clippy
   gate.
10. **License intent — open (2026-09-06).** The crate declares
    `GPL-3.0-only` (a conservative first declaration; `LICENSE.md` ships the
    plain v3 text) while `niri-ipc` is `GPL-3.0-or-later`. Switching to
    `-or-later` changes a published manifest field and is an owner call.

## Non-goals

Things we are deliberately NOT pursuing and why:

- **Rewriting published git history** (e.g. squashing unlabeled auto-commits):
  SystemNix pins this flake; history rewrites break downstream pins.
- **Building features niri already provides**: before implementing any
  restore-adjacent feature, evaluate niri's native session support to avoid
  duplicating upstream work. **Re-verified 2026-09-04** against niri releases
  through v26.04: no native session save/restore exists — only static
  `spawn-at-startup`, manual `window-rule` placement, and the IPC surface this
  tool builds on. We are complementary, not duplicative. Re-check on major
  niri releases.
- **Window size capture ahead of upstream**: blocked by niri IPC (no layout
  geometry exposed); revisit when upstream exposes it.
  _Superseded 2026-09-06: upstream exposed layout geometry (niri-ipc
  `WindowLayout`, since v25.08) and the pinned crate already carries it — the
  capture feature moved back to Ideas pending a session-format v5 design._
- **Library-ification with structured error types** (`thiserror` at module
  boundaries): premature while the crate is a binary consumed via flake.
- **Reactive saves before the event-stream foundation exists**: hot-reload and
  backoff ideas stay raw until the subscription model lands.
  _Superseded 2026-09-04: the event-stream foundation shipped (M12)._
- **Publishing to crates.io** (evaluated 2026-09-04): the crate is a flake
  binary with no library API, a `#[cfg(test)]` IPC fake, and Nix as the only
  supported install path. Publishing adds maintenance (version discipline,
  README packaging) for no consumer — defer until there is one.
- **DMS (DankMaterialShell) integration** (spiked 2026-09-04): a session-state
  display belongs behind a stable health/status surface (`--health-check`
  today, an IPC endpoint eventually). Defer until DMS expresses interest.
- **`docs/DOMAIN_LANGUAGE.md`** (deferred 2026-09-04): the domain vocabulary
  (saved/running/matched/deficit, boot gate, restore outcome) is small and is
  documented inline in `plan_spawns` and the README Behavior Notes. Revisit
  when the vocabulary outgrows a page.

---

_Reconstructed 2026-09-03 from the archived status reports in `docs/status/archived/`; raw ideas from the 2026-09 to 2026-12 status reports were merged in on 2026-12-12._
