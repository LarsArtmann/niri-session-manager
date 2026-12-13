# Status Report: TODO Sweep + Reactive Save-Loop Hardening

> **Live remainder:** archived 2026-12-13 by the cadence ritual. All open rows were verified
> harvested/routed at archive time (freshness --audit-all + routing +
> annotate green over the corpus); owning sections live in the living
> docs (TODO_LIST.md, ROADMAP.md).

**Point-in-time:** 2026-09-06 06:59 CEST · HEAD `24c164b` (auto-commit daemon active; a
second session is committing in parallel — see "Environment notes")
**Scope of this report:** the session that executed the previous TODO_LIST's
actionable items (reactive save loop, event-stream shutdown/backoff, harness
tests, CI cache, upstream watch, living-docs sync). Historical evidence only —
not current truth.

**Verification snapshot at report time:** `cargo build` clean · `cargo test`
114 passed + 1 ignored benchmark (was 108) · `cargo clippy --all-features`
clean · `cargo fmt --all -- --check` clean · `bash scripts/docs-citations.sh`
all resolve · `cargo run -- --version` OK · `nix flake check` all checks passed.

---

## a) FULLY DONE

| Work                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Evidence                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ~~Graceful shutdown for the event-stream reader — root cause turned out to be worse than "sloppy": on an idle desktop, SIGTERM left the `spawn_blocking` reader blocked on the socket, and tokio's runtime drop waits for blocking tasks, so exit could hang until systemd SIGKILL. Fixed at the root: `EventConnection` owns the socket plus a shutdown handle obtained with `try_clone`; the drive loop shuts the socket down on exit; shutdown flows through a `watch` channel with a 5s grace and abort as deadline fallback~~ done — EventConnection socket shutdown in src/save.rs; test in src/fake_niri.rs (reader unblocked) | ~~`EventConnection`, `drive_event_driven_saves`, `shutdown_with_final_save` in `src/main.rs`; test `shutdown_signal_unblocks_the_parked_event_reader`~~                                                                 |
| ~~Capped exponential reconnect backoff: 1s doubling to a 30s cap; a stream alive ≥5s resets it (one niri restart cannot poison later reconnects)~~ done — reconnect constants and `next_reconnect_delay` in src/save.rs; test in src/tests.rs                                                                                                                                                                                                                                                                                                                                                                                         | ~~`RECONNECT_*` consts + `next_reconnect_delay`; unit test `reconnect_backoff_doubles_and_caps`~~                                                                                                                       |
| ~~Polling-fallback branch made testable: injectable interval via `run_reactive_save_session` (prod wrapper keeps the 60s-min `save_interval` math); the fallback's accepted probe subscription is now _used_ instead of discarded~~ done — `run_reactive_save_session` with an injectable fallback interval; `polling_fallback_saves_when_event_stream_refused_then_recovers`                                                                                                                                                                                                                                                         | ~~`run_reactive_save_session`; test `polling_fallback_saves_when_event_stream_refused_then_recovers` (refusal injection → fallback saves → recovery onto the same stream, asserted `event_stream_connections() == 1`)~~ |
| ~~Fake niri server upgraded: `refuse_event_streams(n)` failure injection, per-app in-flight concurrency metering, accepted-stream counter~~ done — `refuse_event_streams` plus connection counters in src/fake_niri.rs                                                                                                                                                                                                                                                                                                                                                                                                                | ~~`src/fake_niri.rs` (`refuse_event_streams`, `max_concurrent_spawns_per_app`, `event_stream_connections`)~~                                                                                                            |
| ~~Same-app spawn sequencing test: editors strictly sequential (per-app max in-flight == 1) while different apps genuinely overlap (global max ≥ 2, proving the assertion non-vacuous)~~ done — `same_app_spawns_are_strictly_sequential_while_apps_overlap`                                                                                                                                                                                                                                                                                                                                                                           | ~~`same_app_spawns_are_strictly_sequential_while_apps_overlap`~~                                                                                                                                                        |
| ~~Window-closed-between-restores test: closing one of two same-app windows respawns exactly the deficit, placed back on its saved workspace~~ done — `window_closed_between_restores_respawns_exactly_it_on_its_workspace`                                                                                                                                                                                                                                                                                                                                                                                                            | ~~`window_closed_between_restores_respawns_exactly_it_on_its_workspace`~~                                                                                                                                               |
| ~~`--save-only` end-to-end test: `run_service_loop` extracted from `main` with an injectable shutdown signal; asserts no restore spawns, no marker write, final save snapshots the live desktop~~ done — `run_service_loop` in src/main.rs; `save_only_skips_boot_restore_and_runs_the_save_loop`                                                                                                                                                                                                                                                                                                                                     | ~~`run_service_loop` + `save_only_skips_boot_restore_and_runs_the_save_loop`~~                                                                                                                                          |
| ~~CI cargo caching: `Swatinem/rust-cache` pinned by commit SHA (v2.9.2, `6323deb102c322ba6fcbdcafc7e3dddab59af2b6`), placed after the nightly install so the cache key includes rustc version~~ done — rust-cache is SHA-pinned in both CI jobs (checks.yml)                                                                                                                                                                                                                                                                                                                                                                          | ~~`.github/workflows/checks.yml`~~                                                                                                                                                                                      |
| ~~niri upstream watch RESOLVED: window geometry IPC **landed upstream** — `niri_ipc::Window.layout` (`WindowLayout`: tile/window size, scroll-layout position) since v25.08; verified against the resolved 25.11 crate source on disk, not just release notes~~ done — niri-ipc 26.4.0 pinned; layout capture shipped (ROADMAP Theme 1)                                                                                                                                                                                                                                                                                               | ~~ROADMAP idea + non-goal updated with evidence; TODO_LIST now carries the follow-up feature~~                                                                                                                          |
| ~~Living docs synced: TODO_LIST rewritten (8 items resolved this round), CHANGELOG `[Unreleased]` extended, ROADMAP (2 ideas shipped, 1 non-goal superseded), FEATURES (fallback row → FULLY_FUNCTIONAL, 2 new rows, footer), AGENTS.md (counts, architecture flow, 4 new testing gotchas, known-issues refresh)~~ done — FEATURES.md fallback row is FULLY_FUNCTIONAL; ROADMAP superseded note                                                                                                                                                                                                                                       | ~~the five docs; `docs-citations.sh` green after the edits~~                                                                                                                                                            |
| ~~Full verification battery at session end~~ done — the snapshot is in this report's header (114 tests, clippy, fmt and citations green)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | ~~see snapshot above~~                                                                                                                                                                                                  |

## b) PARTIALLY DONE

- **Graceful-shutdown path is the norm, but the abort deadline path still leaks
  the parked reader** if the save task wedges >5s (abort skips the socket-shutdown
  cleanup). Documented in AGENTS Known Issues; acceptable last-resort, not fixed.
- **Reconnect/backoff testing is shallow by design of the fake**: the fake server
  cannot kill a live event stream (no EOF/restart injection), so the
  _stream-death_ half of the loop (backoff after healthy-stream death, reset
  logic in situ) has no integration test — only the pure `next_reconnect_delay`
  function is unit-tested. The fallback+refusal path is well covered; the death
  path is not.
- **Docs phasing**: the shutdown-hang fix is logged under CHANGELOG `Added`;
  arguably belongs in `Fixed`. Cosmetic.
- **README** not updated: graceful shutdown (no more 90s SIGKILL waits on idle
  desktops) is user-visible under systemd and worth a line.
- **main.rs split**: deliberate call made (yes — but as a dedicated
  behavior-frozen changeset). Decided, not executed; documented in TODO_LIST.
- **Parallel session's leftovers absorbed**: jscpd annotations, license
  metadata (`GPL-3.0-only`, `meta.license`), lychee/markdownlint config landed
  mid-session from a concurrent session; combined tree verified green. Not my
  work, not fully reviewed line-by-line.

## c) NOT STARTED (remains open, verified against code today)

- ~~**Cut release 0.5.0** — BLOCKED on maintainer go-ahead (tag/push).~~ done (v0.5.0 tagged + pushed 2026-09-15; v0.6.0 and v0.6.2 have followed)
- ~~**Real-hardware soak test** of reactive saves + idempotent restore — needs
  the daily driver; the fake cannot prove niri-event timing.~~ done 2026-09-16 (soak green end-to-end via scripts/soak-test.sh)
- **Terminal ground truth (ROADMAP Q3)** — needs maintainer input on daily
  drivers.
- ~~**`spawn_single_window` blocking IPC on the async runtime** — new finding this
  session (it serializes all spawns on current-thread runtimes; fine on the
  production multi-thread runtime). Logged, not fixed.~~ done (v0.6.0 — spawn_single_window and apply_window_placement route through niri_send/spawn_blocking)
- ~~**WindowLayout capture (session-format v5)** — unblocked upstream, needs
  design. Not started.~~ done (v0.6.0 — session-format v5 layout capture; applying it at restore remains a ROADMAP idea)
- ~~**Spawn-timeout exponential backoff** in the restore retry loop (ROADMAP).~~ done (v0.6.0 — next_retry_delay, capped exponential)
- ~~**Benchmark re-run**: `restore_burst` was not re-executed this session
  (restore path untouched, but the claim "no perf regression" is asserted from
  reasoning, not measurement).~~ done (re-run twice since — 100.4 ms/window unchanged, latest 2026-09-16)

## d) TOTALLY FUCKED UP

Nothing shipped broken — final tree is green across all seven gates — but three
design/implementation flaws were introduced and caught **this close** to
shipping, which is too close:

1. **Backoff reset logic was self-defeating**: the first version reset
   `reconnect_delay` to the initial value after every successful subscribe,
   which erased the doubling before it was ever read — behaviorally identical
   to the old fixed 1s. Caught only by a rustc `unused_assignments` _warning_,
   which nothing denies. If I hadn't manually grepped warnings, a silent no-op
   "feature" would have shipped with a green test suite.
2. **`JoinHandle` double-poll panic**: `timeout(grace, &mut handle)` followed by
   `save_task.await` panics ("JoinHandle polled after completion"). Caught by
   the existing shutdown test — the safety net worked, but I wrote it wrong
   first.
3. **Discarded-probe event race**: the initial fallback design dropped the
   accepted probe subscription and reconnected, which would let the fake's
   push-loop swallow queued events and flake the new test. Caught in
   self-review _before_ running tests.

Plus honest friction: 6 clippy errors introduced (all fixed same session) and
2 rejected edit batches from racing the auto-commit daemon (the edit tool's
freshness tracker does not count bash reads as "reading the file"; one rejection
was actually my own `cargo fmt` touching the file mid-edit). No data lost, but
the write discipline cost round trips.

## e) WHAT WE SHOULD IMPROVE

### Process

- Run `cargo clippy --all-features` after every behavioral edit batch, not just
  at the end — 6 pedantic violations accumulated before the first clippy run.
- Gate on rustc warnings locally (`cargo build 2>&1 | rg '^warning'` or
  `RUSTFLAGS=-Dwarnings` on a pinned toolchain). Warning-only flaws (see d1)
  survive otherwise. CI does not fail on warnings today.
- When a "simple" refactor touches async shutdown semantics, write the
  regression test _first_ — the double-poll bug existed only between edit and
  test run.
- Remember the edit-tool freshness rule in this repo: the daemon (and `cargo
  fmt`) rewrite files under you; always `view` immediately before `edit`, and
  grep-assert markers after batched edits (this session's AGENTS rule held up).

#### Code/test architecture

- The fake server needs a **stream-death injection** (`kill_event_streams()` /
  EOF) — the reconnect half of the save loop is the least-tested code we ship.
- Test code is **lint-dark in CI** (`cargo clippy --all-features` without
  `--tests`). Add a `clippy.toml` (`allow-unwrap-in-tests`,
  `allow-expect-in-tests`, `allow-panic-in-tests`) and a
  `cargo clippy --all-features --tests` CI step so harness code gets linted.
- The hand-rolled JSON-line framing (`request_reply`/`event_reader`) duplicates
  niri-ipc internals because `Socket` never exposes its fd. Cleanest long-term
  fix is upstream (expose fd or accept a stream), not a growing local fork.
- `watch<bool>` works as a shutdown token, but a dedicated type
  (`CancellationToken` via tokio-util, or a small newtype) would make shutdown
  signatures self-documenting. Low priority.
- The healthy-stream threshold (5s) and grace (5s) are magic consts with no
  end-to-end test pinning their behavior.

#### Docs

- Add README line for the shutdown improvement; move the CHANGELOG entry to
  `Fixed` when the release notes are tidied.
- Prose line-counts in AGENTS (`~3600 lines`) drift immediately; consider
  dropping counts or letting the citations script own them.

## f) UP TO 50 THINGS TO GET DONE NEXT

Prioritized; grouped; each is bounded.

### Release & validation (P0)

~~1. Get maintainer go-ahead, then cut **release 0.5.0** (tag + push; SystemNix pins it).~~ done — tag v0.5.0 (00424ca) is on origin; v0.6.0 and v0.6.2 followed
~~2. Tidy `[Unreleased]` before cutting: move shutdown-hang entry to `Fixed`; update `Cargo.toml` version.~~ done — CHANGELOG [0.5.0] and [0.6.0] carry the shutdown entries under Fixed; Cargo.toml is at 0.6.2
~~3. Verify the **CI run with rust-cache** goes green (first real run proves the new step + SHA pin).~~ done — rust-cache is SHA-pinned in checks.yml; first green run 34990898129 (2026-09-15)
~~4. Add `actionlint` (or `nix run nixpkgs#actionlint`) for `checks.yml` syntax/lint.~~ done — actionlint step in checks.yml; CHANGELOG [Unreleased]
~~5. Re-run `restore_burst` benchmark; refresh `docs/benchmarks/restore-burst.md` numbers post-changes.~~ done — docs/benchmarks/restore-burst.md records the 2026-09-15 and 2026-09-16 re-runs
6. ~~Real-hardware **soak test**: reactive saves + idempotent restore as the daily driver for a week (user-run; provide a checklist).~~ **→ routed to TODO_LIST, the live-desktop proof row (week-long daily-driver soak)**
~~7. Smoke the systemd stop path on hardware: SIGTERM on an idle desktop must exit < ~6s (proves the graceful shutdown fix where it matters).~~ done — 36-minute live run on 2026-09-16: clean SIGTERM, final save, exit within 3s

**Test coverage gaps found this session (P1)**
~~8. Fake server: **stream-death injection** (drop/EOF the event connection on demand).~~ done — `close_next_event_stream_after` and `kill_next_event_streams` in src/fake_niri.rs
~~9. Test: reconnect after stream death — backoff doubles across consecutive quick deaths (8).~~ done — `reconnect_backoff_doubles_and_caps` (src/tests.rs) and `rapid_stream_deaths_engage_periodic_fallback_saves`
~~10. Test: healthy stream (≥5s) resets backoff to 1s (8).~~ done — `reconnect_backoff_resets_after_a_healthy_stream`; seam `reconnect_delay_after` in src/save.rs
11. ~~Test: shutdown via **sender drop** (no explicit send) still stops the loop.~~ **→ routed to TODO_LIST, the save-loop test gaps row**
12. ~~Test: event burst during debounce produces exactly one save (coalescing assertion via backup count).~~ **→ routed to TODO_LIST, the save-loop test gaps row**
~~13. Test: `reactive_save_session` wrapper rejects/uses `save_interval` math (wrapper ↔ core contract).~~ done — `fallback_interval` in src/save.rs is unit-tested (minutes, zero clamped)
14. ~~Test: shutdown **grace expiry** path — task wedged → abort → final save still runs.~~ **→ routed to TODO_LIST, the save-loop test gaps row**
~~15. Test: refused stream _never_ writes garbage (fallback saves stay valid JSON).~~ done — `polling_fallback_saves_when_event_stream_refused_then_recovers` now parses the fallback save as a session
~~16. Enable `clippy.toml` test allowances + run `cargo clippy --all-features --tests` in CI (kills lint-dark test code).~~ done — scoped `#![allow(...)]` in the three test modules; CI lints `--all-targets` on both legs
~~17. CI: `-D warnings` for rustc on the pinned nightly (catches unused-assignment class flaws).~~ **Superseded — `[lints.clippy]` in Cargo.toml.**
18. ~~Consider a stress/property test: N concurrent restores against the fake → idempotency invariants hold.~~ **→ routed to TODO_LIST, the save-loop test gaps row**

**Code quality (P1–P2)**
~~19. Move `spawn_single_window`'s blocking niri I/O to `spawn_blocking` (or async client).~~ done — `niri_send` runs the socket round-trip on `spawn_blocking` (src/ipc.rs); CHANGELOG [0.6.0]
~~20. File upstream niri-ipc issue/PR: expose fd / accept a `UnixStream` / return a shutdown handle (follows verify-before-filing; removes our protocol fork).~~ **Superseded — the raw `UnixStream` IPC client with its own framing and timeouts (src/ipc.rs).**
~~21. Deduplicate the fallback-loop warn/fallback config formatting (two warn! sites share the "…min" message).~~ done — the fallback minutes are computed once per loop pass (`fallback_min` in src/save.rs); both warnings use it
22. ~~Introduce a named shutdown-token type (newtype over `watch::Receiver<bool>` or tokio-util `CancellationToken`).~~ **→ routed to TODO_LIST, the typed shutdown token row**
~~23. Review `SAVE_TASK_SHUTDOWN_GRACE` vs systemd `TimeoutStopSec` interaction; document expected stop latency in module.nix comments.~~ done — module.nix documents the stop budget against systemd's default TimeoutStopSec; README "On systemctl stop"
~~24. Consider exposing health-check info about the save loop (last save age already there; add "event stream state" if cheap).~~ **Superseded — `--protocol-probe` for live stream state; `--health-check` gained layout coverage and staleness.**
~~25. main.rs module split (dedicated changeset, per the deliberate call): types / restore / save / cli.~~ done — module split shipped in 0.6.0: src/{config,ipc,session,terminal,restore,save}.rs
~~26. After split: move the corresponding in-file unit tests with their modules; keep `cargo test` count green.~~ done — unit tests live in src/tests.rs; CI's floor comes from scripts/expected-test-count.sh

**Upstream watch / features (P2)**
27. ~~Evaluate `focus_timestamp` (niri-ipc v25.11, already in our pinned crate) for smarter focus restoration (tie-break most recent).~~ **→ routed to ROADMAP Open Questions Q7 (focus tie-break policy)**
~~28. Design **session-format v5**: capture `WindowLayout` (size/scroll position) with serde aliases + property tests (extend the round-trip/legacy-alias suite).~~ done — `SESSION_FORMAT_VERSION = 5`, `SavedWindowLayout`, round-trip proptests (src/tests.rs)
29. ~~Investigate restore-time use of geometry: `Action::SetWindowWidth/Height` (does restore want sizes at all in a scrolling layout? write the analysis down either way).~~ **→ routed to TODO_LIST, the layout-geometry row**
30. ~~Evaluate niri overview-state IPC (v25.05) for anything session-relevant.~~ **→ routed to ROADMAP Theme 1 (overview-state IPC idea)**
31. ~~Re-verify the "no native niri session support" non-goal on the next major niri release (v26.04 checked last).~~ **→ routed to ROADMAP Non-goals (re-check on major niri releases)**
32. ~~Duplicate-window dedup on save (ROADMAP idea).~~ **→ routed to ROADMAP Theme 1 (duplicate-window dedup on save)**
~~33. Spawn-timeout exponential backoff in restore retry (ROADMAP idea).~~ done — `next_retry_delay` in src/restore.rs; `retry_backoff_starts_at_the_base_and_caps`
34. ~~Config hot-reload via inotify (ROADMAP idea).~~ **→ routed to ROADMAP Theme 1 (config hot-reload via file watching)**
35. ~~Per-app restore delay tuning / `--migrate` command (ROADMAP ideas).~~ **→ routed to ROADMAP Theme 1 (per-app restore delay, `--migrate`)**

**Ops / Nix / CI (P2–P3)**
36. ~~Soak-test gating: add a `--save-once`-based cron/timer dry-run check for the soak week (cheap signal while user drives).~~ **→ routed to ROADMAP Theme 3 (soak gating idea)**
37. ~~`nix flake check --all-systems` (aarch64) (ROADMAP).~~ **→ routed to ROADMAP Theme 4 (`nix flake check --all-systems` in CI)**
38. ~~Cross-platform CI job: macOS build-only (proc module is linux-gated) (ROADMAP).~~ **→ routed to ROADMAP Theme 1 (cross-platform CI job)**
39. ~~Review journald log volume: per-window restore info lines (ROADMAP).~~ **→ routed to ROADMAP Theme 1 (journald log-volume review)**
40. ~~Decide third-party-CI-action policy (rust-cache vs Nix-native caching only) — see questions.~~ **→ routed to ROADMAP Open Questions Q9 (quality-tooling policy)**
~~41. Consider cargo-audit/cargo-deny freshness: the parallel session added both to shell.nix — confirm CI's cargo-deny invocation covers the same deny.toml (it does today; re-check after their changes settle).~~ done — checks.yml runs `cargo-deny -- check advisories licenses bans sources` against the repo's deny.toml
42. ~~Add `.markdownlint`/lychee runs from the parallel session into CI if they're meant to be enforced (they're configured but CI doesn't call them).~~ **→ routed to ROADMAP Theme 4 (lychee link checking in CI)**

**Docs (P3)**
~~43. README: graceful-shutdown line + expected stop latency.~~ done — README documents the SIGTERM stop sequence and its time budget
~~44. CHANGELOG: reclassify shutdown-hang fix under `Fixed` during release tidy.~~ done — both shutdown-hang fixes sit under Fixed in CHANGELOG [0.4.0] and [0.6.0]
~~45. AGENTS: drop drift-prone line-count prose; keep citations-script-owned refs.~~ done — AGENTS.md no longer carries per-module line counts
~~46. FEATURES: add row for per-app spawn metering invariant test (evidence trail for `SpawnLimiter`).~~ done — FEATURES.md rows for rate-limited spawning and per-app serialization
~~47. Consider `docs/DOMAIN_LANGUAGE.md` sketch while terms are fresh (deferred 2026-09-04; revisit only if vocab confusion recurs).~~ **Won't implement — ROADMAP Non-goals defers a domain-language glossary until the vocabulary outgrows a page.**
~~48. Record this session's three near-misses in AGENTS "session rules" (already partially done) — add the warning-gating rule.~~ done — AGENTS session rules gained the warning-gating rule ("A warning is a finding", 2026-12-12)

**Park / explicitly not now**
49. ~~tokio-util dependency for cancellation tokens — only if #22's newtype feels insufficient.~~ **→ routed to TODO_LIST, the typed shutdown token row**
~~50. Publishing to crates.io / DMS integration — stay parked per ROADMAP non-goals.~~ **Won't implement — ROADMAP Non-goals parks crates.io publishing and DMS integration.**

## g) QUESTIONS I CANNOT ANSWER MYSELF

1. **Release go-ahead**: May I tag and push **0.5.0** now (tag on the current
   green state, including graceful shutdown + backoff), or do you want a soak
   period between this session's behavioral changes and the release SystemNix
   will pin?
2. **Hardware**: For the soak test and ROADMAP Q3 — will you run the
   daily-driver soak yourself this week, and which terminals are your daily
   drivers (so those flag profiles get must-not-regress soak coverage)?
3. **CI policy**: Is a SHA-pinned third-party action (`Swatinem/rust-cache`)
   acceptable in this repo's supply-chain posture, or should cargo caching be
   Nix-native only (magic-nix-cache) even if the ~2-min rebuild stays?

---

_Environment notes: an auto-commit daemon committed continuously (9+ commits
this session), and a second concurrent session landed jscpd annotations,
GPL licensing metadata, lychee/markdownlint config, and devshell tooling
mid-session; the combined tree passed the full verification battery at report
time. Uncommitted small deltas in `shell.nix`/docs at report time belong to
that session, not this one._
