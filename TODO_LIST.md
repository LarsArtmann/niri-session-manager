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

## Medium Impact

| Task                                                                                                                                                                                                       | Status       | Impact | Effort | Evidence                                                                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------ | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Terminal ground truth (ROADMAP Q3): which terminals run daily? ghostty/kitty/foot/alacritty all have live carrier-restore coverage; wezterm blocked on install. Daily-driver picks become must-not-regress | 🔵 `BLOCKED` | Medium | Low    | `CARRIER=... scripts/soak-test.sh c` 2026-09-16: kitty 12/12, foot 12/12, alacritty 13/13 (after fixing the `Alacritty` app_id casing bug, see CHANGELOG [0.6.2]); maintainer input still needed |

## Low Impact

| Task                                                                                                                                                                        | Status       | Impact | Effort | Evidence                                                                                                                                      |
| -----------------------------------------------------------------------------------------------------------------------------------------------------------------           | ------------ | ------ | ------ | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Re-triage the accepted vulnix build-time advisories (quarterly; first due 2026-12-15): re-run the scan with a raised timeout and confirm the runtime closure is still clean | 🔵 `BLOCKED` | Low    | S      | not due yet; cadence and procedure in AGENTS.md Known Issues (set 2026-12-06)                                                                 |

---

_Verified 2026-12-06 against code at 146 passing tests (+1 ignored benchmark, full suite green on stable Rust 1.99.1). The 2026-09-27 backlog is closed: CI was repaired (the PipeWire PPA step inherited from the upstream fork 404s on ubuntu-26.04 and had every Checks run red since 2026-11-06), CI now has a stable-Rust leg, `--locked`, all-targets clippy, actionlint, and a concurrency group; all five bounded test gaps, the config-version hint, the soak cleanup trap, and the doc items shipped in `[Unreleased]`. See `CHANGELOG.md`._

_Next release: fold `[Unreleased]` into `0.6.3` (CONTRIBUTING "Releases"); the Node20 action pins were already upgraded to Node24 builds (verified against each action's `runs.using` on 2026-12-06). Remaining user-side questions live in ROADMAP Q3 (daily-driver terminals) and Q5 (terminal close-after-exit)._

_History: the 2026-09-16 repo-tail batch shipped in [0.6.2]; the 2026-09-15 rounds shipped [0.6.0] (final focus pass, marker pruning, layout capture v5, retry backoff, module split) and the first real CI run. See `CHANGELOG.md` for the full chain._
