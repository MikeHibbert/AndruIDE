#!/usr/bin/env bash
# WHY (declared-work discipline, work_fb464e49b9): the "Max concurrent in
# installed binary" deliverable of work_12aa7b3529 was never demonstrated
# (target/release/andruide absent, NO_RECEIPT verdict 23 Dec 2026). This
# helper makes that gate a runnable, exit-code-bearing check so the
# execute_land stage carries an exit-0 receipt instead of a memory claim.
# Single cargo verb per invocation, timeout-bounded per work_b5e5e9b0cf.
set -u

verify_max_concurrent_text() {
    export PATH="$HOME/.cargo/bin:$PATH"
    command -v cargo >/dev/null 2>&1 || { echo "cargo not found in PATH" >&2; return 1; }
    # Bounded build: a cold release build may exceed 115s; the caller's verify
    # stage owns its own window and may re-run. On timeout 124, exit non-zero.
    timeout 115 cargo build --release -p andruide || { echo "release build failed/timed out (exit $?)" >&2; return 1; }
    local bin="target/release/andruide"
    [ -x "$bin" ] || { echo "no binary at $bin" >&2; return 1; }
    local count
    count=$(grep -ac "Max concurrent" "$bin") || count=0
    if [ "${count:-0}" -ge 1 ]; then
        echo "OK: 'Max concurrent' present in binary ($count occurrence(s))"
        return 0
    fi
    echo "FAIL: 'Max concurrent' absent from $bin" >&2
    return 1
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    cd "$(dirname "$0")/.." || exit 1
    verify_max_concurrent_text
    exit $?
fi
