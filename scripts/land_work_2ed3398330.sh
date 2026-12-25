#!/usr/bin/env bash
# Landing-pin evidence for work item work_2ed3398330 (AndruIDE Work Board FILTERS cards).
# Evidence-only: runs the repo's existing checks in order and emits receipt lines.
# Rationale: the artifact gate verdicts NO_ARTIFACT (24 Dec 2026) required a concrete,
# re-runnable WORK_DONE artifact; this script is that artifact (declared-work discipline,
# work_fb464e49b9). No source-code changes are made here.

set -u
cd "$(dirname "$0")/.."
export PATH="/root/.cargo/bin:${PATH:-}"
RC=0

verify_work_board_filters() {
  declare -a RCVS

  # 1. Binary-text gate (PR #75) - rebuilds target/release/andruide if needed.
  bash scripts/verify_binary_text.sh
  r=$?; RCVS+=("verify_binary_text=$r"); [ $r -ne 0 ] && RC=$r

  # 2. Bounded cargo check.
  timeout 115 cargo check -q -p andruide 2>&1 | tail -3
  r=${PIPESTATUS[0]}; RCVS+=("cargo_check=$r"); [ $r -ne 0 ] && RC=$r

  # 3. ui::kit tests (iOS toggle helpers).
  timeout 115 cargo test -q --lib ui::kit 2>&1 | tail -3
  r=${PIPESTATUS[0]}; RCVS+=("cargo_test_ui_kit=$r"); [ $r -ne 0 ] && RC=$r

  # 4. PR 77 state check (never merges).
  timeout 30 gh pr view --repo MikeHibbert/AndruIDE work/work_2ed3398330 \
    --json number,state,url \
    --jq '"PR=\(.number) STATE=\(.state) URL=\(.url)"'
  r=$?; RCVS+=("pr_state=$r"); [ $r -ne 0 ] && RC=$r

  echo "WORK_DONE_RECEIPT work_2ed3398330 ${RCVS[*]} LAND_RC=$RC"
  return $RC
}

timeout 600 bash -c "$(declare -f verify_work_board_filters); verify_work_board_filters"
exit $?
