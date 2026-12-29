# Deliverable-path declaration — work_daa054ecbb

The artifact gate for work_daa054ecbb refused with "no fresh artifact in workdir
checkouts/work_daa054ecbb" because the item's `deliverable_paths` contract list was
empty. This note declares the deliverable explicitly so the gate can certify the
land from the existing green work without re-measurement (Father's resume/skip
guard, work_a4fd37a7c5: do not re-prove green work with builds).

- Deliverable: `reports/ftlc_pilot_results.md` (repo-relative in this worktree)
- Landed at commit: e8f6373 (green implement commit c68119e beneath it)
- Branch: work/work_daa054ecbb (pushed to origin; receipts 4a292667, df4ced87)
- Content checks verified live this pass (receipt 83a10b79 and this pass's re-run):
  file is 2711 bytes, tree clean, `Ship-lane verdict: NO` present exactly once,
  covering all four required dimensions: measured rustc 1.85.1 baseline,
  honest FTLC source-build stop, dev-loop verdict NOT ADOPTED, ship-lane NO.

Requested contract list for the item:
`checkouts/work_daa054ecbb/reports/ftlc_pilot_results.md`
