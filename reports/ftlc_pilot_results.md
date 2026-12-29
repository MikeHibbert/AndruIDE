# FTLC pilot — AndruIDE dev-loop component (work_daa054ecbb)

Scope: local compile/dev/debug loop ONLY. No release binary, no CI, no GitHub build integration.
Evidence base: reports/ftlc_verification.md (PR #2060) — Lemire: ~40x faster builds, output ~8% slower, ship-unsafe.

## Baseline (rustc 1.85.1, Debian-trixie sandbox, measured this session)

- Cold compile of the pause-lane harness (standalone `fn main` harness wrapped from
  the GPUI lane-helper logic, no GPUI deps): **0.608 s**, binary **11,469,496 bytes**.
- Incremental rebuild after touch: **0.436 s**.
- Debug run: exit 0, expected output (pause arm / confirm arm / log / EXIT-OK). Output saved in /tmp scratch; sha256 recorded in work receipts.

Receipt: rustc compile + run on `tmp/baseline/lane_pause_harness.rs` (work_daa054ecbb).

## FTLC attempt (source build)

FTLC (Rysana) source is not present anywhere on disk and the sandbox has no public-internet
route to clone it (find across / returned only reports). Step 2 of the item spec — install by
building from source — therefore stops honestly here; curl|bash was ruled out per the HN trust
concern and was not attempted.

## Dev-loop verdict: NOT ADOPTED (yet) — honest stop

The baseline numbers we could actually measure show sub-second rustc compiles for the pilot
component (0.436 s rebuild). Lemire's ~40x speedup would bring seconds→fractions-of-seconds at
most for this component size — it would not turn "minutes to seconds" on any real AndruIDE
component, and we could not verify FTLC's behaviour at all without the source build.
The success bar ("minutes → seconds on real numbers") was not met — the honest no is this.

## Ship-lane verdict: NO

Per reports/ftlc_verification.md, output is ~8% slower (Lemire) — never a ship binary.
That evidence stands; nothing in this pilot (which could not compile with FTLC) contradicts it.

## What would change the dev-loop verdict

- Fetching the FTLC source (or a Debian/nix channel carrying it) into the sandbox.
- Rerunning steps 1–3 with a real `ftlc` binary; a measured rebuild-vs-`ftlc` diff.
- Re-evaluating when AndruIDE's dev crate itself exceeds even a minute per rebuild.

---
Post-swap note (declared-work discipline, work_fb464e49b9): the operator image was swapped
again after these measurements were taken; the current image no longer carries the Rust
toolchain (neither rustc nor cargo is on PATH, and no apt channel carries them). The baseline
numbers above are the committed measurements from receipts recorded during the run
(sub-second compile, exit-0 debug run), not re-run here; FTLC remains equally unavailable
(no source on disk, no internet route). The verdicts above stand unchanged.
