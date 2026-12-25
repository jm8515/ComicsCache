// ComicsCache web app: collections and read lists, each shown as a mosaic of its covers. An imported ComicRack (.cbl) list shows every issue it names, in order:
// owned issues are marked and open in the reader; missing ones have Find, which searches the indexers, and
// a Download button for each result. Loaded after admin.js; uses its helpers (send, flash) and the
// reader script's ($, app, api, esc, header, me, bookCard).

let LIST_MSG = null; // shown once the page has been drawn again
const fmtSize = b => !b || b <= 0 ? '' : b >= 1e9 ? (b / 1e9).toFixed(1) + ' GB' : Math.max(1, Math.round(b / 1e6)) + ' MB';

// Four covers, two by two, or the first cover alone when there are fewer than four.
function mosaic(urls) {
  const four = urls.length >= 4;
  return `<span class="mos${four ? ' four' : ''}">${urls.slice(0, four ? 4 : 1).map(u => `<img loading=lazy alt="" src="${u}" onerror="this.style.visibility='hidden'">`).join('')}</span>`;
}
const bookCovers = l => mosaic(l.cover_books.map(b => `/api/v2/books/${b}/thumbnail`));
const seriesCovers = c => mosaic(c.cover_series.map(s => `/api/v2/series/${s}/thumbnail`));
const mosaicCard = (href, covers, name, sub) => `<a class=card href="${href}">${covers}<div class=t title="${esc(name)}">${esc(name)}</div><div class=s>${esc(sub)}</div></a>`;
const listCount = l => l.entry_count ? `${l.book_count} of ${l.entry_count} issues` : `${l.book_count} books`;

async function collectionsPage(id) {
  const all = await api('/api/v2/collections');
  const c = all.find(x => x.id == id);
  if (!c) {
    app.innerHTML = header() + `<main><h2>Collections</h2>${all.length ? `<div class=grid>${all.map(x => mosaicCard('#/collections/' + x.id, seriesCovers(x), x.name, x.series_count + ' series')).join('')}</div>` : '<p class=muted>No collections yet.</p>'}</main>`;
    return;
  }
  const r = await api(`/api/v2/collections/${c.id}/series`);
  app.innerHTML = header() + `<main><div class=chips><a href="#/collections">← All collections</a></div><div class=lhead>${seriesCovers(c)}<div><h2>${esc(c.name)}</h2><p class=muted>${c.series_count} series</p></div></div><h2>Series</h2><div class=grid>${r.items.map(seriesCard).join('')}</div></main>`;
}

async function readlistsPage(id, qs) {
  const lists = await api('/api/v2/readlists');
  const show = qs.get('show') || 'all';
  const l = lists.find(x => x.id == id);
  let h = header() + '<main>';
  if (!l) {
    h += '<h2>Read lists</h2><div id=msg class=msg style="display:none"></div>';
    if (me && me.is_admin) h += `<div class=acts><label class=btn>Import .cbl file<input type=file accept=".cbl" hidden onchange="importCbl(this)"></label></div>`;
    app.innerHTML = h + (lists.length ? `<div class=grid>${lists.map(x => mosaicCard('#/lists/' + x.id, bookCovers(x), x.name, listCount(x))).join('')}</div>` : '<p class=muted>No read lists yet. Import a ComicRack .cbl list to see every issue it names.</p>') + '</main>';
    listMsg();
    return;
  }
  h += `<div class=chips><a href="#/lists">← All read lists</a></div><div id=msg class=msg style="display:none"></div><div class=lhead>${bookCovers(l)}<div><h2>${esc(l.name)}</h2>${l.summary ? `<p class=muted>${esc(l.summary)}</p>` : ''}${l.entry_count ? '' : `<p>${listCount(l)}</p>`}</div></div>`;
  if (!l.entry_count) {
    const b = await api(`/api/v2/readlists/${l.id}/books`);
    app.innerHTML = h + `<div class=grid>${b.items.map(bookCard).join('')}</div></main>`;
    listMsg();
    return;
  }
  const r = await api(`/api/v2/readlists/${l.id}/entries`);
  const shown = r.items.filter(x => show == 'all' || (show == 'owned') == x.owned);
  h += `<div class=chips><span><b>${r.owned} / ${r.total}</b> issues in your library</span>${[['all', 'All'], ['missing', 'Missing'], ['owned', 'Owned']].map(([v, t]) => `<a ${v == show ? 'class=on' : ''} href="#/lists/${l.id}?show=${v}">${t}</a>`).join('')}</div>`;
  h += `<table class=rl><thead><tr><th>#</th><th>Cover</th><th>Status</th><th>Issue</th><th class=yr>Year</th><th></th></tr></thead><tbody>`;
  h += shown.map(x => {
    const e = x.entry;
    const mark = x.owned ? '<span class="tag own">✔ Owned</span>' : `<span class="tag miss">Missing</span>${e.status ? ` <span class=muted>${esc(e.status)}</span>` : ''}`;
    const act = x.owned ? `<a class=btn href="#/read/${e.book_id}">Read</a>` : (me && me.is_admin ? `<button onclick="findEntry(${l.id},${e.id},this)">Find</button>` : '');
    const img = `<span class=rc>${x.cover ? `<img loading=lazy alt="" src="${x.cover}" onerror="this.remove()">` : ''}</span>`;
    const cover = x.owned ? `<a href="#/read/${e.book_id}" title="Read ${esc(x.label)}">${img}</a>` : img;
    return `<tr id=e${e.id}><td class=muted>${e.position}</td><td>${cover}</td><td>${mark}</td><td>${esc(x.label)}</td><td class="muted yr">${esc(e.year)}</td><td>${act}</td></tr>`;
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
  const out = document.createElement('tr'); out.id = 'f' + eid; out.innerHTML = '<td></td><td colspan=5 class=muted>Searching your indexers…</td>';
  row.after(out);
  try {
    const r = await send('POST', `/api/v2/readlists/${rid}/entries/${eid}/search`, {});
    const res = r.results.slice(0, 15);
    out.innerHTML = `<td></td><td colspan=5>${!res.length ? '<span class=muted>Your indexers found nothing for this issue.</span>' :
      (res.some(x => x.matched) ? '' : '<p class=muted>No result names this exact issue; the closest are below.</p>') +
      `<table class=found>${res.map(x => `<tr><td class="${x.matched ? '' : 'muted'}">${esc(x.title)}</td><td class=muted>${fmtSize(x.size)}</td><td class=muted>${esc(x.indexer)} · ${esc(x.kind)}${x.seeders != null ? ' · ' + x.seeders + ' seeders' : ''}</td><td><button onclick="downloadEntry(${rid},${eid},${x.index},this)">⬇ Download</button></td></tr>`).join('')}</table>`}</td>`;
  } catch (e) { if (e != 'auth') out.innerHTML = `<td></td><td colspan=5 class=danger>${esc(e)}</td>`; }
  btn.disabled = false; btn.textContent = 'Find';
}

async function downloadEntry(rid, eid, index, btn) {
  btn.disabled = true;
  try { const r = await send('POST', `/api/v2/readlists/${rid}/entries/${eid}/download`, { index }); LIST_MSG = [r.message]; await route(); }
  catch (e) { if (e != 'auth') flash(String(e), true); btn.disabled = false; }
}
