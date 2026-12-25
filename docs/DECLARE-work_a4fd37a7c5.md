# DECLARE — work_a4fd37a7c5 (AndruIDE queue-controls correction, Father 25 Dec)

Directive: docs/declared-work-discipline.md (Father, 19 Sep 2026, work_fb464e49b9).

Declared changes, in order of execution:

1. `src/ui/filters.rs` — DELETE `is_pausable_lane` (hard-coded two-lane coverage),
   its use inside `all_paused`, and the enshrining test `lane_names_are_the_valleys`.
   Reason: Father asked every project queue; the backend (main.py:3306
   set_paused) accepts any lane as measured 25 Dec.
2. `src/ui/andrew_controls.rs` — DELETE the oversized per-lane card block
   (valley_lane_cards, min_w 200px cards); REPLACE with a compact single-row
   strip; pause handler and stepper guard check lanes against the live list
   (mission.lanes) instead of is_pausable_lane.
3. `src/ui/kit.rs` — toggle call sites pass explicit state words on the control
   ("Paused"/"Running"); lit meaning no longer left unlabelled.
4. `src/ui/valley.rs` — remove the mount site that pushed the board down; fold
   compact controls into the filter/chip row section.
5. Unit tests rewritten to assert coverage of every live lane; no hard-coded
   lane list remains.
