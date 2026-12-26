// WHY (work_088ca0cd4f, declared-work discipline): the stacked drillable
// tool-activity renderer extracted from chat.html (landed for work_bc9b713714)
// so chat.html and work.html share one implementation, no fork. The drill
// gesture is the named handler toggleActivityEntry(id) — a painted chevron
// that does not toggle is not done (Lesson 23). One line collapsed; click
// expands the full output; click again collapses.
(function () {
  const css = [
    '.activity-stack { display: flex; flex-direction: column; gap: 4px; max-width: 720px; }',
    '.activity { border-left: 3px solid #356; padding: 4px 8px; cursor: pointer; background: #1a1a1a; }',
    '.activity:hover { background: #222; }',
    '.activity .head { display: flex; justify-content: space-between; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }',
    '.activity .chevron { display: inline-block; transition: transform .15s; }',
    '.activity.open .chevron { transform: rotate(90deg); }',
    '.activity .detail { display: none; max-height: 320px; overflow: auto; margin-top: 6px; white-space: pre-wrap; color: #bbb; background: #0d0d0d; padding: 6px; }',
    '.activity.open .detail { display: block; }',
    '.panel { margin: 0 0 24px; } .panel h3 { margin: 8px 0; }'
  ].join('\n');
  const style = document.createElement('style');
  style.textContent = css;
  document.head.appendChild(style);
})();

function addActivity(id, head, detail) {
  const stack = document.getElementById('activity-stack');
  const el = document.createElement('div');
  el.className = 'activity';
  el.id = 'activity-' + id;
  el.dataset.open = 'false';
  el.innerHTML =
    '<div class="head"><span>' + head + '</span><span class="chevron">▸</span></div>' +
    '<div class="detail" hidden></div>';
  el.querySelector('.detail').textContent = detail;
  el.addEventListener('click', function () { toggleActivityEntry(id); });
  stack.appendChild(el);
}

function toggleActivityEntry(id) {
  const el = document.getElementById('activity-' + id);
  if (!el) return;
  const open = el.dataset.open === 'true';
  el.dataset.open = open ? 'false' : 'true';
  el.classList.toggle('open', !open);
  el.querySelector('.detail').hidden = open; // hidden collapses; shown expands
}
