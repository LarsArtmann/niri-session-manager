#!/usr/bin/env bash
# Prints the number of tests the suite is expected to run: every #[test] /
# #[tokio::test] attribute in src/ minus the #[ignore]d ones.
#
# CI uses this output as its minimum passing count, so dropping a test fails
# the build without a hand-maintained number to keep in sync. A test that is
# skipped at runtime (e.g. a missing fixture) still counts here and is caught
# by the comparison against the real run.
set -euo pipefail

root=$(git rev-parse --show-toplevel)
attributes=$(grep -rhE '^[[:space:]]*#\[[[:space:]]*(tokio::)?test\b' "$root"/src | wc -l)
ignored=$(grep -rhE '^[[:space:]]*#\[[[:space:]]*ignore\b' "$root"/src | wc -l)
echo $((attributes - ignored))
