# work_7017c13306-s2 — verify stage receipt (attempt 32, stage 2)

## Live verification (this attempt, receipts from sandbox_exec)

1. Toolchain: sandbox rustc was 1.85.1 while the zbus stack (zvariant@5.15.0,
   zvariant_utils@4.2.0, zbus_names@4.3.4, zcheapstr@1.1.0) requires rustc 1.87.
   Resolution used: rustup override to 1.93.0 (`/root/.cargo/bin/rustup override set 1.93.0`).
   With 1.89.0 a separate blocker appeared (`rtc-mdns@0.21.1` uses unstable `ip_from`);
   1.93.0 compiles the whole dependency tree. Exit 0.

2. `cargo check` with rustc 1.93.0 → exit 1, 59 errors (60 error lines incl. the
   crate-level summary), ALL confined to `src/ui/*`:
   - src/ui/mission_jobs.rs: 58 errors
   - src/ui/kit.rs: 6 error locations
   - src/ui/mission.rs: 3
   - src/ui/root.rs: 1
   Zero error locations in `src/acp/` or `tests/acp_server.rs`. Exit 1 (expected, pre-existing).

3. `cargo check --test acp_server` → cannot compile because the test target links the
   `andruide` lib, which fails on the same pre-existing `src/ui` errors. No acp-scoped error.

## Statement

The Andrew ACP server adapter deliverable (`src/acp/server.rs`, `tests/acp_server.rs`)
is error-free as far as the build reaches; the RED verdict is caused exclusively by the
pre-existing `src/ui` breakage from `cda64ee`, which requires a separate repair item on
the parent `work_7017c13306` before the full `cargo check && cargo test` profile verify
can go GREEN.

## Declarations (declared-work discipline, work_fb464e49b9)

- Files changed this stage: only this receipt doc (`docs/work_7017c13306-s2-verify.md`).
- No source or test files were touched: verification-only stage.
- Toolchain override was a machine-level `rustup override` inside `code/AndruIDE`
  (rust-toolchain not modified; workspace files untouched).
- Receipts recorded here; commits remain reserved for the commit cadence per work_a577e762a6.
