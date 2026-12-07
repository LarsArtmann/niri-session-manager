# TODO List

> Short-term, actionable, bounded work items, verified against the actual code.
> For long-term vision and unrefined ideas, use ROADMAP.md.
> Items are ranked by impact. Status is verified, not assumed.

## Status legend

| Status           | Meaning                                                     |
| ---------------- | ----------------------------------------------------------- |
| 🔴 `TODO`        | Not started. Needs doing.                                   |
| 🟡 `IN_PROGRESS` | Actively being worked on.                                   |
| 🔵 `BLOCKED`     | Cannot proceed, external dependency or decision needed.     |
| 🟢 `DONE`        | Completed. Remove from this list and log in `CHANGELOG.md`. |

## High Impact

| Task                                                                                                                                                                                                       | Status       | Impact | Effort | Evidence                                                                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------ | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Push `main` and watch the Checks run (both jobs) go green on GitHub; record the run ID here and in CHANGELOG. The PPA removal, the stable leg, and the clippy repair are local-only until observed         | 🔵 `BLOCKED` | High   | S      | needs owner push approval; `main` is 27 commits ahead of `origin/main`; last run `47606542942` failed on clippy                                                                                  |
| Release `0.6.3`: fold `[Unreleased]`, bump `Cargo.toml` + `Cargo.lock`, tag, push, verify the tag's CI                                                                                                     | 🔵 `BLOCKED` | High   | S      | after the push; CONTRIBUTING "Releases"                                                                                                                                                          |

## Medium Impact

| Task                                                                                                                                                                                                       | Status       | Impact | Effort | Evidence                                                                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------ | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Update the deployed config so the new startup warning is silent: add `version = 2` and `"Alacritty"` to `terminal_app_ids` (repo: SystemNix; the file is a home-manager symlink into the nix store)        | 🔵 `BLOCKED` | Medium | S      | `~/.config/niri-session-manager/config.toml` lacks both (checked 2026-12-06); owned by the SystemNix config repo, not here                                                                       |
| Terminal ground truth (ROADMAP Q3): which terminals run daily? ghostty/kitty/foot/alacritty all have live carrier-restore coverage; wezterm blocked on install. Daily-driver picks become must-not-regress | 🔵 `BLOCKED` | Medium | Low    | `CARRIER=... scripts/soak-test.sh c` 2026-09-16: kitty 12/12, foot 12/12, alacritty 13/13 (after fixing the `Alacritty` app_id casing bug, see CHANGELOG [0.6.2]); maintainer input still needed |
| Run a real `scripts/soak-test.sh all` once CI is green, to confirm the exit trap on the live desktop                                                                                                       | 🔴 `TODO`    | Medium | S      | disrupts the desktop 4-6 min; the trap was only exercised against a fake `niri` (2026-12-06 report)                                                                                              |
| Apply captured layout geometry on restore (session v5 captures it, restore ignores it)                                                                                                                     | 🔴 `TODO`    | Medium | L      | `src/restore.rs` has no `layout` use; needs design plus a real-hardware soak                                                                                                                     |

## Low Impact

| Task                                                                                                                                                                        | Status       | Impact | Effort | Evidence                                                                            |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------ | ------ | -----------------------------------------------------------------------------       |
| File the PipeWire PPA removal upstream to `MTeaHead/niri-session-manager`                                                                                                   | 🔴 `TODO`    | Low    | S      | the install command 404s on `ubuntu-26.04`; verify-before-filing, then github-voice |
| Wezterm real-binary carrier soak                                                                                                                                            | 🔵 `BLOCKED` | Low    | S      | wezterm is not installed on the daily driver; ROADMAP Q3 decides whether it must be |
| Re-triage the accepted vulnix build-time advisories (quarterly; first due 2026-12-15): re-run the scan with a raised timeout and confirm the runtime closure is still clean | 🔵 `BLOCKED` | Low    | S      | not due yet; cadence and procedure in AGENTS.md Known Issues (set 2026-12-06)       |

---

_Verified 2026-12-06 against code at 147 passing tests (+1 ignored benchmark, green on stable Rust 1.99.1 over three consecutive runs; clippy clean on stable 1.99 and nightly 1.101). The 2026-09-27 backlog is closed and so is the 2026-12-06 report's code-level remainder: CI was repaired twice (the PipeWire PPA step inherited from the upstream fork, then Rust 1.100's clippy), CI now has a stable-Rust leg, `--locked`, all-targets clippy, actionlint, a concurrency group, toolchain logging, and a derived test-count floor; the unmaintained `chrono` dependency is gone and cargo-audit plus cargo-deny are clean. See `CHANGELOG.md`._

_Everything above is blocked on an owner action (push, release, edit to the SystemNix config, a desktop-disrupting run, maintainer input) or gated by a date. Open product questions live in ROADMAP Q3 (daily-driver terminals) and Q5 (terminal close-after-exit)._

_History: the 2026-09-16 repo-tail batch shipped in [0.6.2]; the 2026-09-15 rounds shipped [0.6.0] (final focus pass, marker pruning, layout capture v5, retry backoff, module split) and the first real CI run. See `CHANGELOG.md` for the full chain._
