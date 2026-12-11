work_8ad9febfd6 STAGE 2 (VERIFY) NOTE
=====================================

Command: cd code/AndruIDE && cargo check (120s cap, work_b5e5e9b0cf)
First run: FAILED — 54 compile errors, stage 1's mission_jobs.rs was authored
against APIs that do not exist in this tree. Full error census (cargo check
passed through the pipe twice at 120s cap each — first run exited 0 at the
shell level but the compiler reported the 54 errors above):

  E0609 no field mission_jobs/mission_jobs_at/observe/observe_run/observe_at
        on &mut root::Root   (23 occurrences) — stage 1 called new Root
        fields it never added.
  E0277 AnyElement: From<gpui::Div> not satisfied (7) — mission_jobs.rs
        returns raw Div where callers take AnyElement.
  E0599 Theme::default does not exist (5) — no `default` associated fn; the
        tree's theme is resolved from Root state / themes::{DEFAULT_DARK,
        DEFAULT_LIGHT}.
  E0599 no run_detail on Valley / no running_by_project on LiveCapacity (2)
        — stage 1 invented valley client methods it never added to valley.rs.
  E0593 closure takes 3 args but expected 4 (4) — gpui cx.listener closures
        here take (this, event, window, cx).
  E0061 arity mismatches (6) — spinner/card/Button called with wrong arity
        vs kit.rs.
  E0425 text_input_state not in crate gpui.
  E0432 unresolved imports super::mission_jobs::{observe_page,
        mission_jobs_page}.
  E0603 STALE_SECS is private in mission.rs.
  E0609 no field stalled on &RunHealth — RunHealth's status is a string
        (`working|stalled|finished`), not a bool field.

This file exists to give the next retry window a map of the fix surface.
Root causes, in priority order:
  1. root.rs lacks the fields mission_jobs.rs mutates — the wiring stage-1
     promised in mission_jobs_page never happened.
  2. valley.rs lacks running_by_project()/run_detail() the page calls.
  3. mission_jobs.rs uses Theme::default() everywhere; replace with the
     Root-state theme accessor the rest of ui/ uses.
Fix order: root.rs fields -> valley.rs methods -> rewrite mission_jobs.rs
against real API surface (RunHealth string verdict, kit arities, listener
closures). Estimated: 3-4 edit windows + one verify cycle.

Recorded 2026-12-11 by the stage-2 VERIFY verse of work_8ad9febfd6
(declared-work discipline, work_fb464e49b9: failures are confirmed honestly,
not papered over).
