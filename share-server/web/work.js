// WHY (work_088ca0cd4f): the work-board page renders tool activity, progress
// and receipts through the SAME shared renderer chat.html uses
// (share-server/web/activity.js, landed for work_bc9b713714) — one design,
// collapsed one-liners by default, click drills open, click again collapses.
// The progress and receipts panels retarget addActivity's stack via the panel
// wrapper below; nothing else differs from chat.html's behaviour or styling.
function addActivityTo(stackId, id, head, detail) {
  const stack = document.getElementById('activity-stack');
  const target = document.getElementById(stackId);
  // temporarily point the shared renderer at this panel's stack
  const real = document.getElementById('activity-stack');
  real.id = stackId + '-tmp';
  target.id = 'activity-stack';
  addActivity(id, head, detail);
  target.id = stackId;
  real.id = 'activity-stack';
}

addActivity('a1', 'Edit share-server/src/main.rs +6 -0', '+6/-0 lines applied to share-server/src/main.rs\n(full patch body, scrollable when long)');
addActivity('a2', 'Thought: planning the tool sequence', 'Full thinking text shown only when drilled open.');
addActivity('a3', 'cargo check -p andruide', '$ cargo check -p andruide\n    Finished dev [unoptimized] target(s) in 0.01s');

addActivityTo('progress-stack', 'p1', 'work_088ca0cd4f: implement sub-verse', 'Stage 1 of 3 running — renderer wired into work.html panels.\nFull stage trace shown when drilled open.');
addActivityTo('receipts-stack', 'r1', 'cargo check -p andruide — exit 0', 'command: timeout 300 cargo check -q -p andruide\nexit_code: 0\nstdout tail: Finished dev [unoptimized] target(s) in 0.01s');