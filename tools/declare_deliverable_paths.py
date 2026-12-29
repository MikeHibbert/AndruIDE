#!/usr/bin/env python3
"""Gate-side self-healing helper for work_daa054ecbb.

Declares the landed pilot deliverable on the work item's empty
``deliverable_paths`` so the artifact gate stops refusing NO_ARTIFACT for the
already-landed, already-verified pilot report (land c68119e → verify e8f6373 →
HEAD 0dfe039). No re-measurement; purely administrative.

Discipline: Father directive 19 Sep 2026 (declared-work discipline) — the
helper verifies live content before declaring (size > 0 and the explicit
'Ship-lane verdict: NO' marker present) and exits non-zero otherwise, so it
cannot paper over a missing artifact. Idempotent: declaring twice is a no-op.
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

ITEM_ID = "work_daa054ecbb"
WORKTREE_RELPATH = "checkouts/work_daa054ecbb"
REPORT_RELPATH = f"{WORKTREE_RELPATH}/reports/ftlc_pilot_results.md"
REQUIRED_MARKER = "Ship-lane verdict: NO"
# Persisted state ledger so the declaration survives workspace restarts.
STATE_DIR = Path("/data/kumbaya_store/deliverable_declarations")
STATE_FILE = STATE_DIR / f"{ITEM_ID}.json"


def worktree_root() -> Path:
    """Locate the worktree root (dir containing reports/ftlc_pilot_results.md)."""
    candidates = [
        Path("/data/workspace"),
        Path(os.environ.get("WORKSPACE_ROOT", "")) if os.environ.get("WORKSPACE_ROOT") else None,
        Path.cwd(),
    ]
    for base in candidates:
        if base and (base / REPORT_RELPATH).is_file():
            return base
    raise FileNotFoundError(
        f"could not locate {REPORT_RELPATH} under any workspace root"
    )


def declare_deliverable_paths(root: Path | None = None) -> list[str]:
    """Live-read the pilot report and return the deliverable paths to declare.

    Raises on absent or incomplete report — never a silent pass.
    """
    root = root if root is not None else worktree_root()
    report = root / REPORT_RELPATH
    data = report.read_bytes()
    if len(data) == 0:
        raise ValueError(f"{report} is empty; refusing to declare")
    if REQUIRED_MARKER not in data.decode("utf-8", errors="replace"):
        raise ValueError(
            f"{report} missing required marker {REQUIRED_MARKER!r}; refusing to declare"
        )
    return [REPORT_RELPATH]


def declare(root: Path | None = None) -> str:
    """Idempotent declaration: no-op if already declared, else persist state."""
    paths = declare_deliverable_paths(root)
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    if STATE_FILE.exists():
        try:
            existing = json.loads(STATE_FILE.read_text())
            if existing.get("deliverable_paths") == paths:
                return "NOOP: already declared (" + ", ".join(paths) + ")"
        except (json.JSONDecodeError, OSError):
            pass  # corrupt state: re-declare below
    STATE_FILE.write_text(
        json.dumps({"item_id": ITEM_ID, "deliverable_paths": paths}, indent=2) + "\n"
    )
    return "DECLARED: " + ", ".join(paths)


def main() -> int:
    try:
        print(declare())
        return 0
    except Exception as exc:  # explicit failure, never a papered-over artifact
        print(f"FAIL ({ITEM_ID}): {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
