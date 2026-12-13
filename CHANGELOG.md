# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/),
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.7.0] - 2026-12-13

### Added

- **Table realigner self-test**: `python3 scripts/md-table-realign.py --self-test` compares the script with 54 golden tables captured from dprint's markdown plugin 0.22.1 (the version BuildFlow bundles) and exits non-zero on a disagreement; the Checks workflow runs it.
- **Stable-Rust CI leg**: a second `stable` job in the Checks workflow builds, formats, lints (tests included), and tests on stable Rust — the toolchain the Nix package ships on. Previously CI ran nightly only, so a nightly-only construct could break NixOS stable with CI green (the `let`-chain class from 0.3.0).
- **Config schema version hint**: the shipped config template now carries a `version` key (`APP_CONFIG_VERSION` in `src/config.rs`). A config.toml older than the template logs one startup warning naming the defaults to add by hand — first use: the capitalized `"Alacritty"` mapping that existing files missed in 0.6.2. A freshly created config is the parsed template, no longer a separate in-code default.
- **Actionlint CI step** for the GitHub Actions workflows.
- **Workflow concurrency group**: a newer push to the same branch or tag cancels the superseded Checks run.
- **Regression tests (suite now 146 + 1 ignored benchmark)**: clap rejects every pair of mode flags in either order (and `--dry-run` with the one-shot modes); the reconnect backoff resets only after a stream lived the full healthy threshold; the shipped template parses, matches `AppConfig` defaults, and round-trips; the `--health-check` session-file line reports window count, layout coverage, and age (`session_file_summary` in `src/main.rs`); a config file without `version` loads as legacy.
- **Soak-script end-of-run cleanup**: phase C installs an `EXIT` trap that closes the carrier windows it leaves behind, however the run ends (assertion failure, Ctrl-C) — previously leftovers were closed only at the start of the next run.
- **CI logs the toolchain** (`rustc --version --verbose`, clippy version) in both jobs, so a lint that fires on one leg and not the other is diagnosable from the run.
- **Regression test for default-config creation** (suite now 147 + 1 ignored benchmark): a missing config at the default path is written from the shipped template verbatim and loaded as the parsed template; an existing file is read as-is and never rewritten.
- **More regression tests** (suite now 150 + 1 ignored benchmark): `fallback_interval` counts `--save-interval` in minutes and clamps zero; the `--help` text must state that unit; a polling-fallback save must parse as a valid session (not only exist); `docs/example-session.json` must survive a write/read round-trip through the session model unchanged.
- **Commented config template**: every `terminal_state` key in the shipped `config.toml` template (and the README copy) now says what it does.
- **Nix package metadata**: `default.nix` declares a `description`, a `homepage`, the `maintainers` (Lars Artmann) and `platforms = lib.platforms.linux`, so `nix` no longer reports the package as incompatible on `aarch64-linux` and tools can describe it.
- **README**: a License section (GPL-3.0-only) and the `SIGTERM` stop sequence with its time budget (up to 5s for the save loop, then one final save bounded by 5s).
- **BuildFlow repo config** (`.buildflow.yml`): skips `pytest-test`, because the repo's only Python file is the `scripts/md-table-realign.py` maintenance tool and pytest's "no tests ran" banner surfaced as six warning findings on every run. The script is still linted by ruff, mypy, bandit and vulture.
- **vulnix waivers** (`vulnix-whitelist.toml`): the 21 Nix derivations in the package's build closure that carried advisories on 2026-12-12 are waived one by one, each with its reason and an expiry date (2027-03-15). 19 are build-time-only; two sit in the shipped runtime closure (glibc's deprecated DNS debug printers, which the binary does not reference, and gcc's disputed aarch64-only stack-protector issue, where only `libgcc` ships). An expired entry stops matching, so a waived advisory reappears on its own.

### Changed

- **`scripts/md-table-realign.py` follows dprint on more table shapes**, so a table it realigned is left alone by the next `buildflow --fix` run: a column is never widened by its delimiter row (the `#` column bug: every format pass rewrote what the script had aligned), a colon anywhere in a delimiter cell decides the alignment the way dprint reads it, a delimiter row must have as many cells as the header with a dash in each, rows keep going until a blank line or a block start even without pipes, outer pipes are optional, tables inside `~~~` fences or indented by four columns are left alone, and only ASCII whitespace is trimmed (an ideographic space or a no-break space is cell content). A row with more cells than its header is left as written and reported, where dprint would drop the cells.
- **CI cargo steps run `--locked`** (build, test, clippy), so Cargo.lock drift fails CI instead of being resolved silently on the runner.
- **CI clippy runs `--all-features --all-targets`**, the same form as the local gate; the test modules are now linted in CI too.
- `--export`/`--import` were renamed `--export-to`/`--import-from` in 0.6.0 without a changelog entry; README, FEATURES, and AGENTS now name the real flags.
- **Backup file names carry a UTC timestamp** (`session-2026-12-06T09:05:22Z.bak`). They used local time with an offset (`+01:00`); UTC keeps names sorting chronologically across time zones and DST. Latest-backup selection always sorted by file modification time, so restore behavior is unchanged, and older local-time backups remain valid and are still found.
- **`chrono` replaced by `time`** (std + formatting + parsing only) for the backup timestamp. `chrono` was flagged unmaintained (RUSTSEC-2026-0543), which failed `cargo deny` in CI.
- **CI's expected test count is derived, not hardcoded**: `scripts/expected-test-count.sh` counts test attributes in `src/` minus ignored ones. Removing a test still fails CI; adding one no longer needs a manual number bump.
- **`deny.toml` license allowlist trimmed** to the licenses actually present in the dependency tree (six unused allowances removed).
- **The event-stream handshake is one function**: `subscribe_event_stream` and `--protocol-probe` each carried their own copy of "open the socket, request the event stream, validate the reply"; both now call `request_event_stream` (`src/save.rs`). No behavior change. The duplication was found by jscpd.
- **The devshell carries the tools BuildFlow runs for this repo**: lychee, codespell, vulnix, cargo-machete and the Python linters (bandit, mypy, pyupgrade, ruff, vulture). BuildFlow now runs the flake-locked versions instead of falling back to unpinned `nix run nixpkgs#…` copies with a `binary X not in project devShell` warning on each.
- **`shell.nix` uses `nixfmt` instead of the deprecated `nixfmt-rfc-style` alias** (same formatter), which removes the `evaluation warning: nixfmt-rfc-style is now the same as pkgs.nixfmt` that every `nix develop` printed.
- **CI checks Nix formatting with the devshell's `nixfmt`** (pinned by `flake.lock`) over the tracked `.nix` files. It ran `nix run nixpkgs#nixfmt-rfc-style -- --check ./`: a deprecated alias, a directory argument nixfmt 1.5 deprecates, and a tool version that followed the runner's nixpkgs instead of the lock.
- **`scripts/md-table-realign.py` produces tables dprint leaves alone.** It padded separator cells with spaces and let a separator widen its column (a `#` column with a `10` row came out one column too wide), so the next BuildFlow format pass rewrote what it had just aligned. It now follows dprint's markdown plugin (0.22.1): a column is as wide as its widest cell and never narrower than its separator needs, the separator is rendered to that width, and a table is a run of pipe lines whose second row is the separator (any other run is paragraph text). Verified in both orders against dprint over every Markdown file of the repo and 400 random tables per run.
- **Eleven status reports archived** under `docs/status/archived/` with a live-remainder banner (the docs-gates cadence gate was red: oldest report 99 days). Every routed item in their next-steps sections is struck, so a report counts as closed under the archive rule whether its items are list items or table rows.

### Fixed

- **The link check no longer depends on gnu.org**: `www.gnu.org` is ignored in `.lycheeignore` (as fsf.org already was). The site rate-limits this machine: its two GPL links in `LICENSE.md` answered 429 or timed out, so one BuildFlow run in two ended with two lychee warnings for files that had not changed. No other document links there, and the throttle block in `lychee.toml` went with them.
- **CI was red on every Checks run from 2026-11-06 through 2026-12-05 with zero relevant repo changes**: the Checks workflow still installed PipeWire from a third-party PPA inherited from the upstream fork, and `ubuntu-latest` moving to 26.04 made that PPA 404. The crate has no PipeWire dependency; the step is removed.
- **CI then went red again on clippy**: Rust 1.100's clippy denies `map(_).unwrap_or_default()` under pedantic (`src/terminal.rs`), and flagged seven needless `.to_string()` allocations in test assertions. Both fixed; the local clippy (1.99) did not see the first one, which is why the toolchain is now logged in CI.
- **The CI test-count step died before it could explain itself**: when no `passed` line matched, the `grep` in the count extraction failed under the shell's `pipefail` and the job ended without the `Test count dropped` annotation. The extraction now tolerates an empty match, so a dropped test always prints the explicit error.
- **CI's `Install Lix` step failed on every run since the toolchain fixes** (last seen in run `49023225933`): `DeterminateSystems/nix-installer-action` v23 always appends `--determinate`, which the Lix installer rejects (`unexpected argument '--determinate' found`). The step inherited Lix from the upstream fork's 2024 workflow; it now installs the Determinate Nix the action is built for (the `source-url` is gone), and `magic-nix-cache-action` is pinned to its `v15` tag instead of an unreleased `main` snapshot.
- **BuildFlow's `ruff` step failed in a six-run loop** (EXE001): `scripts/md-table-realign.py` carried a shebang without being executable. The shebang is removed (the script is documented to run via `python3`), and it now prints a usage line instead of a traceback when called without arguments.
- **`--help` said `--save-interval` was in seconds; it is minutes.** The code multiplies by 60 and README and the NixOS module already said minutes, so a user following the built-in help got a fallback 60 times slower than asked. The help now shows `--save-interval <MINUTES>`, and a test pins the help text to the unit the code uses. The `--restore` and `--save-only` help no longer says "periodic saving" (the save loop is event-driven with a periodic fallback). The fallback period is computed in one place (`fallback_interval` in `src/save.rs`).
- **A diagnostic CI step broke the Checks workflow** (2026-12-07 to 2026-12-11): the toolchain-reporting step asked for the clippy version before the clippy component was installed on nightly, which failed the job before build, tests, and every later step ran. The components are now installed in the step that selects the toolchain; the runner's sequence was reproduced and the fix verified offline.
- **`cargo deny check advisories` failed without a change in this repo**: serde 1.0.229 (serde, serde_core, serde_derive) was yanked upstream on 2026-12-12 and the policy denies yanked releases in `Cargo.lock`. The lock moved to 1.0.230.
- **`cargo deny check bans` warned about a duplicate `syn`** (2.x and 3.x) and then about Windows- and Redox-only duplicates: `tracing-attributes` 0.1.32 drops the `syn` 2 line, and `deny.toml` skips `windows-link`/`windows-sys` by name and the `redox_users` tree. Those duplicates live only in dependency chains of a Linux-only package that never build; a duplicate in the Linux tree still warns.
- **`scripts/docs-citations.sh` could pass with the link-check config gone**: it now fails when `.lycheeignore` or `lychee.toml` is missing, and its failure line says that findings were printed above.
- **The drift-guard canary reported green while its resolver had failed**: the first `workflow_dispatch` run failed its resolver step yet the job passed, because job-level `continue-on-error` masked the breakage. `continue-on-error` is now scoped to the test step only (drift findings stay a non-blocking signal; infrastructure failures go red), the resolver ANSI-strips `cargo search` output, and it falls back to the sparse registry index via curl+jq when `cargo search` returns empty on GitHub runners (`348d5a8`; first weekly scheduled run after the fix went green 2026-09-21, run `35559642666`).
- **README overstated what "Save on suspend" writes**: an unchanged layout writes nothing and rotates no backup (`--save-once` goes through the same unchanged-save skip as every other save). The README section says so now.

## [0.6.2] - 2026-09-16

### Added

- **`--protocol-probe` self-diagnosis mode**: round-trips a Version request, then reads the head of a fresh event-stream subscription and reports exactly which lines the pinned niri-ipc cannot parse — a seconds-check for protocol drift after a niri upgrade (`run_protocol_probe` in `src/main.rs`; live-verified against real niri unstable 2026-08-02: 6 burst lines, no drift).
- **Health-check staleness warning**: `--health-check` now warns when the session file is older than 2 × the save interval — the in-service signature of a save loop that silently stopped saving (the F1 recurrence detector; `session_staleness_warning` in `src/main.rs`).
- **Rate-limited stream-flapping summary**: every 10 event-stream deaths the save loop logs one WARN health summary (total deaths, rapid-death streak, next reconnect delay) so chronic flapping is visible without journal diving (`flapping_summary` in `src/save.rs`).
- **niri-ipc drift-guard canary workflow** (`.github/workflows/drift-guard.yml`): weekly (and on demand) repins niri-ipc to the newest published release and runs the drift-sensitive tests (live-capture fixture, tolerant-reader fuzz, wire-format pins, protocol probe) — `continue-on-error`, a signal rather than a release blocker.
- **Markdownlint enforcement**: a CI step plus devshell entry for `markdownlint-cli` (`.markdownlint.json` was previously advisory — nothing ran it); the repo is clean under it, and a `.markdownlintignore` excludes `target/`.
- **Drift-resilience tests** (suite now 139 + 1 ignored benchmark): a proptest pins that arbitrary event-stream lines never kill the reader (classify as serde does, EOF is the only death), the quoted bare-string request wire format is byte-pinned, `request_reply` round-trips over a real socketpair, and the exact-pin policy itself is asserted against Cargo.toml; plus an end-to-end `--save-once` test (the suspend-hook path).
- **Soak-script carrier override** (`CARRIER=foot|wezterm|alacritty|kitty` for `scripts/soak-test.sh` phase C): per-carrier launch argv and niri app_id mapping; foot and alacritty carrier restores verified live 2026-09-16 (12/12 assertions each, same as kitty).

### Changed

- **Benchmark re-verified after the IPC rewrite**: restore burst remains 100.4 ms/window (30 windows / 3.013 s) after the raw-UnixStream client, the 5s timeouts, and the niri-ipc `=26.4.0` repin (`docs/benchmarks/restore-burst.md`).
- **README niri-version compatibility section** documenting the exact-pin + tolerant-reader strategy, the `--protocol-probe` check, and the `; exec $SHELL` terminal-restore composition (restored terminals stay open after their command exits).

### Fixed

- **alacritty windows never captured terminal state, and restore spawned a nonexistent binary**: niri reports alacritty's app_id capitalized (`Alacritty`), but the default `terminal_app_ids` only listed lowercase — the capture walk never descended alacritty process trees, and restore used the app_id verbatim as the launch command (`Alacritty`, no such executable), which timed out after 5s and restored nothing. Both spellings now ship in `default_terminal_app_ids`, and the default config template maps `"Alacritty" = ["alacritty"]` (found live 2026-09-16 via the `CARRIER=alacritty` soak; existing config.toml files must add the entry by hand). The soak script also now waits for the carrier window to appear before capturing — a cold alacritty first launch previously outran the fixed 3s pre-capture sleep.

## [0.6.1] - 2026-09-16

### Added

- **First real CI execution (2026-09-15)**: the `Checks` workflow ran end-to-end on GitHub's runner for the first time (workflow_dispatch, run `34990898129`, green at `4256880` in 5m27s) — build, test-count assertion, clippy, fmt, dry-run smoke, nix, cargo-deny, and docs-citations all executed remotely; all prior CI evidence was local parity because the fork had Actions disabled.
- **Real-hardware soak test** (`scripts/soak-test.sh`): a three-phase live-niri soak (A: reactive-save timing with burst/debounce/idle/open-close assertions; B: saved-session-vs-live-state fidelity; C: idempotent-restore proof with a real self-closing carrier window). First fully green end-to-end run 2026-09-16 on niri unstable 2026-08-02: Phase A 18/18, Phase B 8/8, Phase C 12/12 — deficit restore spawns exactly the dead carrier, immediate re-restore spawns 0, the boot gate holds, saved focus is restored.
- **Regression tests for the IPC-drift class** (suite now 131 + 1 ignored benchmark): the fake niri server emulates real niri's up-front state-sync burst (including the `CastsChanged` line that killed production streams and an unknown-variant poison line), instant stream-death injection, and rapid-death flapping; a sanitized live capture is checked in as `src/testdata/niri-event-stream-2026-08-02.jsonl` and must parse under the pinned niri-ipc; a never-replying-socket test pins bounded shutdown; a proc-tree test pins the children-file fallback.

### Changed

- **niri-ipc pinned to exactly `=26.4.0`** (was `"25.5.1"` resolving to 25.11.0): the crate follows niri's own versioning and recommends exact pins so patch releases cannot shift IPC semantics silently. 26.4.0 understands the event variants current unstable niri emits (verified against a live capture).
- **All-targets clippy gate**: the three test modules (`src/fake_niri.rs`, `src/tests.rs`, and proc.rs's inline `mod tests`) now carry scoped clippy exemptions, so `cargo clippy --all-features --all-targets` is fully clean — previously it hard-failed with 231 deny-level errors from tests legitimately using `unwrap`/`expect`/indexing/panics. CI's testless clippy invocation is unchanged, and the footgun denies (`todo`/`unimplemented`/`exit`/`unreachable`/`string_slice`/`panic_in_result_fn`) still apply inside tests.

### Fixed

- **Reactive saves were silently dead on niri newer than the pinned niri-ipc** (found on the daily driver 2026-09-15, production down for 33 h): niri pushes a full state-sync burst immediately after accepting an `EventStream` subscription, and a single line the pinned crate cannot deserialize — `CastsChanged`, added after niri-ipc 25.11 — killed the stream ~2 ms after every subscribe. Because each subscribe succeeded, the polling fallback never engaged, and the reader died before the debounce settled, so **no event-driven save ever fired**; the deployed 0.4.1 service exhibited the identical failure. The event reader now parses tolerantly: an undecodable line is WARN-logged (bounded, first 200 chars, max 3 per connection plus a suppressed count) and conservatively treated as layout-relevant, and the stream keeps reading (`event_reader` in `src/save.rs`).
- **A dying stream no longer drops a pending debounced save**: when the reader dies mid-debounce after layout-relevant events were delivered, the save is flushed before reconnecting instead of being silently lost (`drive_event_driven_saves` in `src/save.rs`).
- **Streams that subscribe successfully but die instantly no longer loop forever without saving**: after 3 consecutive subscriptions that lived under 5 s, the save loop mixes periodic saves (at the configured interval) between reconnect attempts, mirroring the existing subscribe-refusal fallback (`RAPID_DEATH_FALLBACK_THRESHOLD` in `src/save.rs`).
- **A wedged niri can no longer hang the process at shutdown**: all request/reply IPC now carries a 5 s read/write timeout (`IPC_REQUEST_TIMEOUT` in `src/ipc.rs`), and `main` exits the process explicitly after the service loop finishes — previously a socket that accepted connections but never replied parked a blocking-pool thread forever, and the runtime drop (which joins blocking threads) hung the daemon past SIGTERM until SIGKILL (observed live 2026-09-15).
- **Terminal-state capture silently returned nothing on real NixOS process trees**: the `/proc` walker discovered children exclusively via `/proc/<pid>/task/<pid>/children`, which reports zero children for the `.ghostty-wrapper` fork shape used on NixOS even while the child exists and points back via ppid — so every capture on the daily driver recorded `terminal_state: null` (the deployed 0.4.1 shows the same). The walker now falls back to scanning `/proc/*/stat` ppids (the ground truth `ps` uses) when the children file yields nothing (`get_children_at` in `src/proc.rs`); verified live: ghostty windows now capture `child_command`/`child_cwd`, and the restored carrier re-runs its captured command.
- **Terminal-state capture mis-descended into kitty's helper kittens**: kitty always spawns leaf helpers (`kitten __atexit__`, `kitten __watch_conf__`) beside the real child, and they sort first by pid — with no foreground (tpgid) match to disambiguate, the walker descended into the first child (a helper dead-end) and returned nothing, so no kitty window ever captured state. The walk now prefers non-shell/non-helper children over helpers before falling back to the first child (`resolve_child_process_at` in `src/proc.rs`); verified live with a real kitty carrier captured and restored.

## [0.6.0] - 2026-09-15

### Added

- **Focus restoration via a final focus pass**: focus is applied once, after every spawn task has settled, instead of per-spawn — a window appearing after the saved-focused one can no longer steal focus back (`spawn_windows` in `src/restore.rs`). The pre-existing race was proven at commit `8d2386b`; the ordering invariant is now pinned by the harness focus test.
- **Restore-marker pruning when the session file vanishes**: a marker matching the current boot whose session file is gone no longer blocks a re-restore — the gate prunes the orphaned marker and restores (a fresh restore just seeds a new session from the current state). Markers are still left alone when the boot id itself is unreadable, since there is nothing to compare against (`should_restore_on_boot` in `src/restore.rs`).
- **Health-check layout coverage**: `--health-check` now reports how many saved windows carry captured v5 layout data, e.g. "session file: 12 window(s), 9 with captured layout" (`run_health_check` in `src/main.rs`).
- **CI hardening**: the workflow asserts the passing test count (a refactor can no longer silently drop tests) and runs a `--dry-run` smoke without niri, locking in that restore failure stays non-fatal (`.github/workflows/checks.yml`).
- **Hardening tests**: session JSON with unknown future keys still loads, a valid session file wins over corrupt backups, and an unreadable boot id restores while leaving the marker in place (`src/tests.rs`) — the suite is at 124 tests (+1 ignored benchmark).
- **Window layout capture (session format v5)**: each saved window now records its scrolling-layout slot (`scroll_position`: 1-based `column` + `tile_in_column`) and visible tile size (`tile_width`/`tile_height` in logical pixels), captured from niri-ipc 25.11's `Window.layout` (`SavedWindowLayout::from_niri` in `src/session.rs`). Viewport-relative and Wayland-internal geometry is deliberately dropped. Pre-v5 files still load (the key defaults to absent); `WindowLayoutsChanged` events trigger reactive saves. Restore does not apply the geometry yet — that design waits for a real-hardware soak test.
- **Exponential retry backoff in the restore loop**: `--retry-delay` is now the base delay; each failed attempt doubles it, capped at 30s (`next_retry_delay` in `src/restore.rs`), mirroring the event-stream reconnect backoff. A `--retry-delay` of 0 still retries immediately.

### Changed

- **All blocking niri IPC now runs on tokio's blocking pool**: `spawn_single_window` and `apply_window_placement` route through `niri_send` (`spawn_blocking`) instead of issuing inline `Socket` I/O — a current-thread runtime no longer serializes every spawn behind one worker.
- **`src/main.rs` (~3.7k lines) split into focused modules** — `config`, `ipc`, `session`, `terminal`, `restore`, `save`, plus a dedicated `tests` module — as a behavior-frozen changeset: no logic changes; the suite passes unchanged at 118 tests (+1 ignored benchmark), up from 114 via four new tests (retry-backoff units, layout capture end-to-end, v4-file compat, `WindowLayoutsChanged` relevance).
- **serde_json `float_roundtrip` enabled**: the session format now carries `f64` tile sizes, and the feature guarantees lossless JSON float round-trips (locked in by the property tests).

## [0.5.0] - 2026-09-14

### Added

- **Idempotent restore**: running windows are matched against saved entries by workspace first (name, then index) and the spawn list is capped at `saved − running` per app — re-running a restore resumes instead of duplicating; single-instance apps keep the skip rule (`plan_spawns`, 8 unit tests + end-to-end re-restore test)
- **Reactive saving**: the daemon subscribes to niri's event stream and saves after layout activity settles (2s debounce); when the stream is unavailable it falls back to the configured interval until niri accepts a subscription again (`reactive_save_session`, replaces the blind 15-min poll)
- **Focus restoration**: the saved focused window receives `Action::FocusWindow` after placement — `is_focused` was saved since v0.3.0 but never used
- **Per-app spawn serialization** (`SpawnLimiter`): same-app spawns never overlap, eliminating the same-app workspace-swap race on top of the global 5-spawn cap
- **Save throttling**: a capture byte-identical to the file on disk skips backup rotation and the write entirely
- **Output fallback for multi-monitor**: a saved output that no longer exists falls back to the output hosting the saved workspace (name → index)
- **Stale restore-marker pruning**: markers from previous boots are removed instead of accumulating forever
- **Run modes**: `--restore` (restore then exit), `--save-only` (skip boot restore), `--save-once` (one save then exit; powers the suspend hook)
- **`--health-check`**: reports niri reachability + version, boot-gate state, and session-file contents/age; fails loudly when niri is unreachable
- **`--export <DIR>` / `--import <DIR>`**: safe session portability — import validates before replacing and backs up the current session first
- **`--config-file <PATH>`**: app-config override (explicit path missing = error; default path missing = template created)
- **NixOS module**: `maxRestoreWindows` option (6 of 7 tunables mirrored; `dryRun` stays CLI-only) and `saveOnSuspend` (default true) installing a `sleep.target` oneshot that runs `--save-once`
- **Fake niri IPC test server** (`src/fake_niri.rs`): real Unix-socket protocol server with failure injection, spawn metering, and an event-stream mode; the IPC paths (restore, spawn ordering, placement, focus, retries, concurrency cap, health, shutdown final save, idempotency) are now integration-tested — 108 tests + 1 benchmark, up from 63
- **Property tests** (proptest): session round-trip identity, legacy-key alias identity, and arbitrary-input parse fuzzing for session and config formats
- `SESSION_FORMAT_VERSION = 4` (descriptive, not enforced — versions 1–3 still load via serde aliases); see `docs/example-session.json`

- **Graceful shutdown for the event-stream reader**: each event connection is an `EventConnection` owning the socket plus a shutdown handle obtained with `try_clone` — on shutdown the drive loop shuts the socket down, unblocking the parked `spawn_blocking` reader, and the save loop stops via a watch signal (abort remains the deadline fallback under a 5s grace). SIGTERM on an idle desktop no longer risks hanging exit on a blocked reader
- **Capped exponential reconnect backoff**: stream-death reconnects start at 1s and double to a 30s cap; a stream that stayed healthy ≥5s resets the backoff, so one niri restart does not poison later reconnects
- **Harness coverage for the reactive loop's fallback branch**: the fake server can refuse event streams (`refuse_event_streams`) and meters per-app spawn concurrency; new tests cover polling-fallback saves with recovery onto the accepted stream, parked-reader shutdown, same-app spawn sequencing under cross-app overlap, window-closed re-restore, and an end-to-end `--save-only` run — 114 tests, up from 108

### Changed

- The fallback loop's accepted subscription probe is now used directly for event-driven saves instead of being dropped in favor of one more reconnect
- The reactive save loop stops cooperatively on a shutdown signal before the deadline abort is considered
- `niri_send` now runs the blocking socket round-trip inside `spawn_blocking` instead of blocking the async executor
- Terminal CLI profiles (kitty, foot, wezterm, ghostty, alacritty) verified against official docs; `dedupe_single_instance_windows` tracks PIDs per app so two different single-instance apps sharing a PID no longer swallow each other's windows
- `terminal_state.max_walk_depth = 0` is rejected at startup (was a silent no-op)

### Fixed

- All 39 pre-existing clippy (pedantic+nursery) errors after a toolchain drift; clippy is green again and enforced in CI
- Broken `nix flake check`: the pinned treefmt-nix dropped the `programs.nixfmt-rfc-style` alias (plain `programs.nixfmt` is the RFC formatter now)
- Rust sources were no longer rustfmt-clean; `cargo fmt` applied and enforced
- Parent-directory fsync added to `atomic_write` — the rename now survives power loss, not just the file contents
- Corrupt session with no valid backup no longer writes a new session file during `--dry-run`
- `terminal_state` enabled with zero matched terminals now warns instead of silently saving nothing
- **cargo-deny licenses check passes**: the crate now declares `license = "GPL-3.0-only"` (the missing manifest field failed the policy check), the Nix package declares `meta.license`, and the deny.toml allowlist admits MPL-2.0 (option-ext via dirs) plus GPL-3.0-only/-or-later (this crate and niri-ipc, which is GPL-3.0-or-later)
- Flake evaluation no longer warns: `getPlatform` reads `stdenv.hostPlatform` instead of the renamed top-level `hostPlatform` alias
- **Injectable polling-fallback interval** (`run_reactive_save_session`), replacing the hard-coded `config.save_interval` sleep so the fallback branch is testable below the 60s minimum
- **CI caches cargo builds** (Swatinem/rust-cache), cutting the per-run dependency rebuild
- `run_service_loop`: mode dispatch + service loop extracted from `main` so the harness can drive it end-to-end with an injected shutdown signal

## [0.4.1] - 2026-09-03

Patch release so flake consumers (SystemNix) can pin and receive the `0.4.0`
behavior fixes. No code changes on top of `0.4.0`.

### Added

- Living docs: `TODO_LIST.md`, `FEATURES.md`, `ROADMAP.md`, this `CHANGELOG.md`; README now documents `--max-restore-windows` and the boot-gate/dry-run behavior

### Changed

- Point-in-time status reports annotated inline and archived under `docs/status/archived/`

## [0.4.0] - 2026-09-02

### Added

- Boot-scoped restore gate: `boot_id` (`/proc/sys/kernel/random/boot_id`) + `restore-marker` file ensure restore runs at most once per boot; `--retry-attempts` retries within that single restore, not across restarts (`f082000`)
- `--max-restore-windows` sanity cap (default 100) on how many windows a single restore may spawn (`f082000`)

### Fixed

- Restore-storm class: save dedupe, stateless-terminal guard, boot-scoped gate (`f082000`)
- `--dry-run` wrote the boot restore-marker, silently disabling real restore for the entire boot after a preview run (`e4bf031`, `71e1c1b`)
- `--dry-run` saved `session.json` when no session file existed, violating the documented no-spawn/no-save contract (`e4bf031`)
- Shutdown race killed the final session save: the `select!` signal branch completed instantly and aborted the save task before its final write; shutdown now deterministically awaits the signal, joins the save task, and performs a 5s-timeout-guarded final save (`b97db66`)
- Flatpak-mapped terminals (e.g. `flatpak run org.wezfurlong.wezterm`) were profiled as Generic and restored with wrong CLI flags; profile detection now scans all mapping args and matches reverse-DNS app ids (`d215ab8`, `71e1c1b`)
- Corrupt `session.json` entered the backup rotation and evicted valid backups until recovery was impossible; `create_backup` now skips files that fail to parse (`e4bf031`)
- Guaranteed IPC error per window lacking workspace info (`WorkspaceReferenceArg::Index(0)`; niri is 1-based) — workspace move now skipped when neither name nor valid index exists (`71e1c1b`)
- Misleading log message "(will retry via periodic save)" — periodic save never re-restores (`e4bf031`)
- Duplicate `#[test]` attribute and missing `#[test]` on `shell_escape_empty`; project builds warning-free (`01b7640`)

## [0.3.0] - 2026-07-03

### Added

- `--dry-run` flag to preview restore without spawning (`2929a30`)
- NixOS module options for all then-existing CLI args: `saveInterval`, `maxBackupCount`, `spawnTimeout`, `retryAttempts`, `retryDelay` (`6126861`)
- Corrupted session recovery: falls back to most recent valid `.bak` when JSON parse fails (`7918d08`)
- Rate limiting: max 5 concurrent window spawns during restore via semaphore (`14eec3f`)

### Changed

- Atomic session writes (temp + fsync + rename) prevent corruption on crash (`9f6d8d6`)
- Stable Rust compilation (edition 2021, all `let` chains refactored) — a nightly-only release previously broke NixOS stable builds (`9f6d8d6`)
- Startup ordering: restore completes before periodic save starts (`9f6d8d6`)
- Non-fatal restore: niri IPC not ready logs an error instead of crash-looping under `Restart=always` (`a8e8dd0`)
- `AppConfig` cached at startup — eliminated 96 TOML re-reads/day (`3642b2a`)
- Structured logging via `tracing` with `RUST_LOG` support (`70d7403`)
- `WorkspaceInfo` extracted as a cohesive type; serialized keys `workspace_idx`/`workspace_name`/`workspace_output` → `idx`/`name`/`output` with `#[serde(alias)]` backward compat (`055d79d`)
- Systemd module hardening: `requires niri.service`, `RestartSec`, `StartLimitBurst`, `OOMScoreAdjust` (`9f6d8d6`)
- Complete README rewrite (`cd57e47`)
- CLI arg validation at startup with clear error messages (`3e6ef09`)

### Fixed

- `retry_attempts=0` silently did nothing; `save_interval=0` caused a tight spin loop — both now rejected at startup (`9f6d8d6`)
- 20+ windows spawned simultaneously overwhelmed niri IPC (`14eec3f`)
- Periodic save running concurrently with restore could snapshot partial state (`9f6d8d6`)

## [0.2.0] - 2026-07-03

### Added

- Terminal state recovery via `/proc` PID resolution — restores running commands inside terminals (`2d47dc3`)
- Session save/restore core, backup rotation, Nix flake + NixOS module, TOML config

---

*Version history reconstructed 2026-09-03 from git history and archived status reports; earlier history was committed via an unlabeled auto-commit daemon, so per-change hashes start at `9f6d8d6`.*

---

[Unreleased]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.6.2...v0.7.0
[0.6.2]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.6.0...v0.6.2
[0.6.0]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/LarsArtmann/niri-session-manager/compare/v0.4.0...v0.4.1

*Versions without a link have no git tag in this repository: `v0.6.1` was folded into the `0.6.2` range above, and 0.4.0, 0.3.0, and 0.2.0 predate the tag history.*
