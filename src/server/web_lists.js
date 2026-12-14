// ComicsCache web app: read lists. An imported ComicRack (.cbl) list shows every issue it names, in order:
// owned issues are marked and open in the reader; missing ones have Find, which searches the indexers, and
// a Download button for each result. Loaded after admin.js; uses its helpers (send, flash) and the
// reader script's ($, app, api, esc, header, me, bookCard).

let LIST_MSG = null; // shown once the page has been drawn again
const fmtSize = b => !b || b <= 0 ? '' : b >= 1e9 ? (b / 1e9).toFixed(1) + ' GB' : Math.max(1, Math.round(b / 1e6)) + ' MB';

async function readlistsPage(id, qs) {
  const lists = await api('/api/v2/readlists');
  if (!id && lists.length) id = lists[0].id;
  const show = qs.get('show') || 'all';
  let h = header() + '<main><h2>Read lists</h2><div id=msg class=msg style="display:none"></div>';
  h += `<div class=chips>${lists.map(l => `<a ${l.id == id ? 'class=on' : ''} href="#/lists/${l.id}">${esc(l.name)} (${l.entry_count ? l.book_count + '/' + l.entry_count : l.book_count})</a>`).join('')}</div>`;
  if (me && me.is_admin) h += `<div class=acts><label class=btn>Import .cbl file<input type=file accept=".cbl" hidden onchange="importCbl(this)"></label></div>`;
  const l = lists.find(x => x.id == id);
  if (!l) { app.innerHTML = h + '<p class=muted>No read lists yet. Import a ComicRack .cbl list to see every issue it names.</p></main>'; listMsg(); return; }
  h += `<h2>${esc(l.name)}</h2>${l.summary ? `<p class=muted>${esc(l.summary)}</p>` : ''}`;
  if (!l.entry_count) {
    const b = await api(`/api/v2/readlists/${l.id}/books`);
    app.innerHTML = h + `<div class=grid>${b.items.map(bookCard).join('')}</div></main>`;
    listMsg();
    return;
  }
  const r = await api(`/api/v2/readlists/${l.id}/entries`);
  const shown = r.items.filter(x => show == 'all' || (show == 'owned') == x.owned);
  h += `<div class=chips><span><b>${r.owned} / ${r.total}</b> issues in your library</span>${[['all', 'All'], ['missing', 'Missing'], ['owned', 'Owned']].map(([v, t]) => `<a ${v == show ? 'class=on' : ''} href="#/lists/${l.id}?show=${v}">${t}</a>`).join('')}</div>`;
  h += `<table class=rl><thead><tr><th>#</th><th>Status</th><th>Issue</th><th>Year</th><th></th></tr></thead><tbody>`;
  h += shown.map(x => {
    const e = x.entry;
    const mark = x.owned ? '<span class="tag own">✔ Owned</span>' : `<span class="tag miss">Missing</span>${e.status ? ` <span class=muted>${esc(e.status)}</span>` : ''}`;
    const act = x.owned ? `<a class=btn href="#/read/${e.book_id}">Read</a>` : (me && me.is_admin ? `<button onclick="findEntry(${l.id},${e.id},this)">Find</button>` : '');
    return `<tr id=e${e.id}><td class=muted>${e.position}</td><td>${mark}</td><td>${esc(x.label)}</td><td class=muted>${esc(e.year)}</td><td>${act}</td></tr>`;
  }).join('');
  app.innerHTML = h + '</tbody></table></main>';
  listMsg();
}
function listMsg() { if (LIST_MSG) { flash(...LIST_MSG); LIST_MSG = null; } }

async function importCbl(input) {
  const f = input.files[0]; if (!f) return;
  try {
    const r = await fetch('/api/v2/readlists/import-cbl', { method: 'POST', credentials: 'same-origin', body: await f.arrayBuffer() });
    const j = await r.json();
    if (!r.ok) throw j.error || r.statusText;
    LIST_MSG = [j.message];
    if (location.hash == '#/lists/' + j.id) route(); else location.hash = '#/lists/' + j.id;
  } catch (e) { flash(String(e), true); }
}

// Searches the indexers for one missing issue and lists the results under its row, each with Download.
async function findEntry(rid, eid, btn) {
  const row = $('#e' + eid); const old = $('#f' + eid); if (old) old.remove();
  btn.disabled = true; btn.textContent = 'Searching…';
  const out = document.createElement('tr'); out.id = 'f' + eid; out.innerHTML = '<td></td><td colspan=4 class=muted>Searching your indexers…</td>';
  row.after(out);
  try {
    const r = await send('POST', `/api/v2/readlists/${rid}/entries/${eid}/search`, {});
    const res = r.results.slice(0, 15);
    out.innerHTML = `<td></td><td colspan=4>${!res.length ? '<span class=muted>Your indexers found nothing for this issue.</span>' :
      (res.some(x => x.matched) ? '' : '<p class=muted>No result names this exact issue; the closest are below.</p>') +
      `<table class=found>${res.map(x => `<tr><td class="${x.matched ? '' : 'muted'}">${esc(x.title)}</td><td class=muted>${fmtSize(x.size)}</td><td class=muted>${esc(x.indexer)} · ${esc(x.kind)}${x.seeders != null ? ' · ' + x.seeders + ' seeders' : ''}</td><td><button onclick="downloadEntry(${rid},${eid},${x.index},this)">⬇ Download</button></td></tr>`).join('')}</table>`}</td>`;
  } catch (e) { if (e != 'auth') out.innerHTML = `<td></td><td colspan=4 class=danger>${esc(e)}</td>`; }
  btn.disabled = false; btn.textContent = 'Find';
}

async function downloadEntry(rid, eid, index, btn) {
  btn.disabled = true;
  try { const r = await send('POST', `/api/v2/readlists/${rid}/entries/${eid}/download`, { index }); LIST_MSG = [r.message]; await route(); }
  catch (e) { if (e != 'auth') flash(String(e), true); btn.disabled = false; }
}
