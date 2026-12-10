#!/bin/bash
# WHY (declared-work discipline, work_fb464e49b9): this script verifies the ACP
# adapter slice (work_8afdefdc75-s2) live, never from memory. Splits cargo test
# into two ~90s windows so no single command can eat the stage watchdog budget
# (lesson 4affac35, work_b5e5e9b0cf). Fixed this attempt: the WHY-comment block
# sat ABOVE the shebang AND used '//' (Rust) comment markers, so bash died with
# "syntax error near unexpected token '('" (exit 2). Shebang is now line 1 and
# markers are '#'.
set -u
export PATH=$PATH:/root/.cargo/bin
cd /data/workspace/code/AndruIDE
case "${1:-}" in
  unit)
    cargo test --bin andruide 2>&1 | tail -8
    ;;
  integ)
    cargo test --test acp_server 2>&1 | tail -8
    ;;
  *) echo "usage: verify.sh unit|integ"; exit 1;;
esac
