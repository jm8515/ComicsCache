// ComicsCache web app: bookmarks and highlights. In the comic reader, a bookmark is a page. In text books, a
// bookmark is a spot and a highlight a passage, both kept as a block of the chapter (data-b) and a character in
// it, counted in Unicode characters with a line break as one. Uses the reader script's globals (R, E, api, esc, $).

const COLORS = ['yellow', 'blue', 'pink', 'green'];
let PENDING = null; // the selection the popup is about, kept while a note is being typed
let mouseDown = false;

const isTextBook = b => (b.format == 'epub' || b.format == 'mobi') && b.is_text;
const notesUrl = id => `/api/v2/books/${id}/annotations`;
const placeName = (text, page) => (text ? 'Chapter ' : 'Page ') + (page + 1);
const count = s => [...s].length;
const textSelected = () => { const s = getSelection(); return !!s && !s.isCollapsed && !!s.toString().trim(); };
const blockEl = i => document.querySelector(`[data-b="${i}"]`);

function toast(text) {
  $('#ntoast')?.remove();
  document.body.insertAdjacentHTML('beforeend', `<div id=ntoast role=status>${esc(text)}</div>`);
  setTimeout(() => $('#ntoast')?.remove(), 2500);
}
async function noteCall(url, method, body) {
  try { return await api(url, { method, body: body && JSON.stringify(body) }); }
  catch (e) { if (e != 'auth') toast(String(e)); throw e; }
}

// ---------------------------------------------------------------- the open book

// `items` are the whole book's; `here` are the open chapter's, put where their words are now.
async function loadNotes(b, ch, blocks) {
  const get = q => api(notesUrl(b.id) + q).then(r => r.items).catch(() => []);
  const [items, here] = await Promise.all([get(''), blocks ? get('?page=' + ch) : []]);
  N = { b, ch, blocks, items, here };
}
async function reloadNotes() {
  if (!N) return;
  const n = N;
  await loadNotes(n.b, n.ch, n.blocks);
  paintNotes(); noteTools();
  if ($('#ndrawer')) drawDrawer();
}
const noteBtns = () => `<button id=bkb onclick="toggleBookmark()" title="Bookmark (B)"></button><button onclick="toggleDrawer()">Notes <span id=ncount></span></button>`;

// The bookmark on what is showing now, if there is one.
function bookmarkHere() {
  if (!N) return null;
  if (!N.blocks) { const s = R ? spread(R.page) : []; return N.items.find(a => a.kind == 'bookmark' && s.includes(a.page)); }
  return N.here.find(a => a.kind == 'bookmark' && spotShown([a.start_block, a.start_char]));
}
function noteTools() {
  const b = $('#bkb'); if (!b || !N) return;
  const on = !!bookmarkHere();
  b.textContent = on ? '★ Bookmarked' : '☆ Bookmark';
  b.setAttribute('aria-pressed', on);
  $('#ncount').textContent = N.items.length || '';
}
async function toggleBookmark() {
  if (!N) return;
  const there = bookmarkHere();
  if (there) {
    // A bookmark with a note isn't thrown away by one key press.
    if (there.note) { toggleDrawer(true); return toast('This bookmark has a note. Delete it from the list.'); }
    await noteCall('/api/v2/annotations/' + there.id, 'DELETE');
    toast('Bookmark removed');
  } else {
    const at = N.blocks ? topSpot() : null;
    await noteCall(notesUrl(N.b.id), 'POST', at ? { kind: 'bookmark', page: N.ch, start_block: at[0], start_char: at[1] } : { kind: 'bookmark', page: R.page });
    toast('Bookmark added');
  }
  reloadNotes();
}

// ---------------------------------------------------------------- places in the text

// The DOM position of character `c` of a block, as a one-character range where there is one.
function locate(el, c) {
  const r = document.createRange();
  const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  let left = c, last = null;
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    if (n.nodeName == 'BR') { if (left == 0) { r.selectNode(n); return r; } left--; continue; }
    if (n.nodeType != 3) continue;
    const chars = [...n.data];
    if (left < chars.length) {
      const from = chars.slice(0, left).join('').length;
      r.setStart(n, from); r.setEnd(n, from + chars[left].length);
      return r;
    }
    left -= chars.length; last = n;
  }
  if (last) { r.setStart(last, Math.max(0, last.length - 1)); r.setEnd(last, last.length); } else r.selectNode(el);
  return r;
}
const spotRect = ([b, c]) => { const el = blockEl(b); return el ? locate(el, c).getBoundingClientRect() : null; };
const blockLength = b => count(N.blocks[b].text || '');
// The page of the chapter (book pages) a spot is on.
function spotPage(spot) {
  const r = spotRect(spot), cols = $('#ecols');
  return r && cols ? Math.max(0, Math.floor((r.left - cols.getBoundingClientRect().left) / E.step + 0.01)) : 0;
}
function spotShown(spot) {
  if (E) return spotPage(spot) == E.k;
  const r = spotRect(spot);
  return !!r && r.bottom > toolsBottom() && r.top < innerHeight;
}
const toolsBottom = () => $('#rtools') ? $('#rtools').getBoundingClientRect().bottom : 0;
// The first spot on the page or screen.
function topSpot() {
  const top = toolsBottom();
  const reached = spot => E ? spotPage(spot) >= E.k : spotRect(spot).bottom > top + 4;
  for (let b = 0; b < N.blocks.length; b++) {
    if (reached([b, 0])) return [b, 0];
    const len = blockLength(b);
    if (!len || !reached([b, len - 1])) continue;
    let lo = 0, hi = len - 1; // the paragraph began before this page: its first character on it
    while (lo < hi) { const mid = (lo + hi) >> 1; if (reached([b, mid])) hi = mid; else lo = mid + 1; }
    return [b, lo];
  }
  return [0, 0];
}
// How many characters of a block come before a DOM position.
function charsBefore(el, node, off) {
  const r = document.createRange();
  r.setStart(el, 0); r.setEnd(node, off);
  const part = r.cloneContents();
  return count(part.textContent) + part.querySelectorAll('br').length;
}
// The selected passage as [start, end], or null when no text of the chapter is selected.
function selectedRange() {
  const s = getSelection();
  if (!N || !N.blocks || !textSelected() || !s.rangeCount) return null;
  const r = s.getRangeAt(0);
  let start = null, end = null;
  for (const el of document.querySelectorAll('[data-b]')) {
    const b = +el.dataset.b, len = blockLength(b);
    if (!len || !r.intersectsNode(el)) continue;
    const from = el.contains(r.startContainer) ? charsBefore(el, r.startContainer, r.startOffset) : 0;
    const to = el.contains(r.endContainer) ? charsBefore(el, r.endContainer, r.endOffset) : len;
    if (from >= to) continue;
    start = start || [b, from]; end = [b, to];
  }
  return start && { start, end };
}

// ---------------------------------------------------------------- drawing highlights

function paintNotes() {
  if (!N || !N.blocks) return;
  N.blocks.forEach((x, b) => {
    const el = blockEl(b); if (!el) return;
    el.classList.toggle('bmk', N.here.some(a => a.kind == 'bookmark' && a.start_block == b));
    if (x.text == null) return;
    const chars = [...x.text], len = chars.length;
    const on = N.here.filter(a => a.kind == 'highlight' && a.start_block <= b && a.end_block >= b)
      .map(a => ({ a, from: a.start_block == b ? a.start_char : 0, to: a.end_block == b ? a.end_char : len }));
    if (!on.length && !el.querySelector('mark')) return;
    const cuts = [...new Set([0, len, ...on.flatMap(h => [h.from, h.to])])].sort((p, q) => p - q);
    el.innerHTML = cuts.slice(0, -1).map((from, i) => {
      const html = esc(chars.slice(from, cuts[i + 1]).join('')).replace(/\n/g, '<br>');
      const h = on.filter(h => h.from <= from && h.to >= cuts[i + 1]).pop(); // the newest one on top
      return h ? `<mark class="c-${h.a.color}${h.a.note ? ' noted' : ''}" data-id=${h.a.id} title="${esc(h.a.note)}">${html}</mark>` : html;
    }).join('');
  });
}
// Goes to a bookmark or highlight of the open chapter.
function showNote(id) {
  const a = N && N.here.find(x => x.id == id); if (!a) return;
  const spot = [a.start_block, a.start_char];
  if (E) { E.place = spot; E.moved = false; E.k = Math.min(E.spreads - 1, spotPage(spot)); epaint(); return; }
  const r = spotRect(spot);
  if (r) scrollTo(0, scrollY + r.top - toolsBottom() - innerHeight / 5);
}
// Webtoon: pages load as they come near, so keep the page in view until the ones above it have settled.
function showPage(p) {
  const img = document.querySelector(`#stage img[data-n="${p}"]`); if (!img) return;
  const until = Date.now() + 2500, st = $('#stage');
  let stop = false;
  for (const ev of ['wheel', 'touchstart', 'keydown']) addEventListener(ev, () => { stop = true; }, { once: true, passive: true });
  const step = () => { if (stop || Date.now() > until || !img.isConnected) return; st.scrollTop += img.getBoundingClientRect().top - st.getBoundingClientRect().top; setTimeout(step, 100); };
  step();
}
function openNote(id) {
  const a = N.items.find(x => x.id == id); if (!a) return;
  if (innerWidth < 800) $('#ndrawer')?.remove();
  if (!N.blocks) { go(a.page); if (R.mode == 'webtoon') showPage(a.page); }
  else if (a.page == N.ch) { if (N.here.some(x => x.id == id)) showNote(id); else toast('These words are no longer in the book.'); }
  else location.hash = `#/read/${N.b.id}?ch=${a.page}&mark=${id}`;
}

// ---------------------------------------------------------------- the popup on a selection or highlight

function closePopup() { $('#npop')?.remove(); PENDING = null; }
function closeNotes() { closePopup(); $('#ndrawer')?.remove(); }
function popup(rect, html) {
  $('#npop')?.remove();
  document.body.insertAdjacentHTML('beforeend', `<div id=npop role=dialog aria-label="Highlight" onkeydown="event.stopPropagation();if(event.key=='Escape')closePopup()">${html}</div>`);
  const p = $('#npop'), w = p.offsetWidth, h = p.offsetHeight;
  p.addEventListener('mousedown', e => { if (e.target.tagName != 'TEXTAREA') e.preventDefault(); }); // keeps the selection
  p.style.left = Math.max(8, Math.min(innerWidth - w - 8, rect.left + rect.width / 2 - w / 2)) + 'px';
  // Below the words, where a phone's own copy menu isn't; above them when there is no room.
  p.style.top = (rect.bottom + h + 16 < innerHeight ? rect.bottom + 12 : Math.max(8, rect.top - h - 12)) + 'px';
}
const dots = (on, call) => COLORS.map(c => `<button class="dot c-${c} ${c == on ? 'on' : ''}" title="${c}" aria-label="Highlight in ${c}" onclick="${call}'${c}')"></button>`).join('');
const noteForm = (text, save) => `<textarea id=ntext placeholder="Your note" maxlength=10000>${esc(text)}</textarea><button onclick="${save}">Save</button> <button onclick="closePopup()">Cancel</button>`;

function offerHighlight() {
  if (mouseDown || $('#ntext')) return;
  const at = selectedRange();
  if (!at) { if (PENDING) closePopup(); return; }
  const r = getSelection().getRangeAt(0).getBoundingClientRect();
  popup(r, `<div class=sw>${dots('', 'addHighlight(')}<button onclick="noteOnSelection()">Add note</button></div>`);
  PENDING = { ...at, rect: r };
}
async function addHighlight(color, note = '') {
  const p = PENDING; if (!p) return;
  await noteCall(notesUrl(N.b.id), 'POST', { kind: 'highlight', page: N.ch, start_block: p.start[0], start_char: p.start[1], end_block: p.end[0], end_char: p.end[1], color, note });
  localStorage.markColor = color;
  closePopup(); getSelection().removeAllRanges(); reloadNotes();
}
function noteOnSelection() {
  const p = PENDING;
  popup(p.rect, noteForm('', `addHighlight(COLORS.includes(localStorage.markColor)?localStorage.markColor:'yellow',$('#ntext').value)`));
  PENDING = p; $('#ntext').focus();
}
function editHighlight(id, rect, typing) {
  const a = N.items.find(x => x.id == id); if (!a) return;
  PENDING = null;
  popup(rect, typing ? noteForm(a.note, `changeNote(${id},{note:$('#ntext').value})`)
    : `${a.note ? `<p style="margin-top:0;white-space:pre-line">${esc(a.note)}</p>` : ''}<div class=sw>${dots(a.color, `recolor(${id},`)}<button id=nedit>${a.note ? 'Edit note' : 'Add note'}</button><button onclick="removeNote(${id})">Delete</button></div>`);
  if (typing) $('#ntext').focus(); else $('#nedit').onclick = () => editHighlight(id, rect, true);
}
const recolor = (id, color) => changeNote(id, { color });
async function changeNote(id, body) { await noteCall('/api/v2/annotations/' + id, 'PATCH', body); closePopup(); await refreshNotes(); }
async function removeNote(id) { await noteCall('/api/v2/annotations/' + id, 'DELETE'); closePopup(); toast('Deleted'); await refreshNotes(); }
const refreshNotes = () => N ? reloadNotes() : route();

// A click in the text: true when it was about a highlight or a selection, so it doesn't turn the page.
function noteClick(e) {
  if (textSelected()) return true;
  const m = e.target.closest('mark');
  if (m) { editHighlight(+m.dataset.id, m.getBoundingClientRect()); return true; }
  if ($('#npop')) { closePopup(); return true; }
  return false;
}
// Escape closes what is open here before it closes the book.
addEventListener('keydown', e => {
  if (e.key != 'Escape' || !($('#npop') || $('#ndrawer'))) return;
  e.stopPropagation();
  if ($('#npop')) { closePopup(); getSelection().removeAllRanges(); } else $('#ndrawer').remove();
}, true);
let selT = null;
const selLater = () => { clearTimeout(selT); selT = setTimeout(offerHighlight, 200); };
document.addEventListener('selectionchange', () => { if (N && N.blocks) selLater(); });
document.addEventListener('mousedown', () => { mouseDown = true; });
document.addEventListener('mouseup', () => { mouseDown = false; if (N && N.blocks) selLater(); });
addEventListener('scroll', () => { if (N && N.blocks && !E) noteTools(); }, { passive: true });

// ---------------------------------------------------------------- the lists

function noteItem(a, text, extra = '') {
  return `<div class="nitem ${a.color ? 'c-' + a.color : ''}" id=n${a.id}>${extra}<div class=grow>${a.book_title ? `<b>${esc(a.series_name)}${a.book_number ? ' #' + esc(a.book_number) : ''}</b> <span class=muted>${esc(a.book_title)}</span><br>` : ''}
    <span class=muted>${a.kind == 'bookmark' ? '★ Bookmark' : 'Highlight'} · ${placeName(text, a.page)} · ${new Date(a.created_at).toLocaleDateString()}</span>
    ${a.quote ? `<blockquote>${esc(a.quote)}</blockquote>` : ''}<div class=nnote>${a.note ? `<p>${esc(a.note)}</p>` : ''}</div>
    <div class=acts>${a.book_title ? `<a class=btn href="#/read/${a.book_id}?${text ? `ch=${a.page}&mark=${a.id}` : 'page=' + a.page}">Open</a>` : `<button onclick="openNote(${a.id})">Go to</button>`}
    <button onclick="typeNote(${a.id})">${a.note ? 'Edit note' : 'Add note'}</button><button onclick="removeNote(${a.id})">Delete</button></div></div></div>`;
}
let LISTED = [];
function typeNote(id) {
  const a = (N ? N.items : LISTED).find(x => x.id == id), box = document.querySelector(`#n${id} .nnote`); if (!a || !box) return;
  box.innerHTML = `<textarea maxlength=10000 placeholder="Your note" onkeydown="event.stopPropagation()">${esc(a.note)}</textarea><button>Save</button>`;
  const text = box.querySelector('textarea');
  box.querySelector('button').onclick = () => changeNote(id, { note: text.value });
  text.focus();
}
function toggleDrawer(open) {
  if ($('#ndrawer')) { if (open !== true) $('#ndrawer').remove(); return; }
  document.body.insertAdjacentHTML('beforeend', '<aside id=ndrawer aria-label="Bookmarks and highlights"></aside>');
  drawDrawer();
}
function drawDrawer() {
  const text = isTextBook(N.b);
  $('#ndrawer').innerHTML = `<div class=nhead><h3>Bookmarks and highlights</h3><button onclick="toggleDrawer()" aria-label="Close">✕</button></div>` +
    (N.items.map(a => noteItem(a, text)).join('') || `<p class=muted>Nothing marked in this book yet. Press B to bookmark ${text ? 'your place, or select words to highlight them' : 'the page'}.</p>`);
}
async function notesPage(qs) {
  const kind = qs.get('kind') || '', q = qs.get('q') || '', page = +(qs.get('page') || 0);
  const r = await api(`/api/v2/annotations?kind=${kind}&q=${encodeURIComponent(q)}&page=${page}&size=50`);
  if (!r.items.length && page > 0 && r.total) { location.hash = '#/notes?' + new URLSearchParams({ kind, q, page: r.pages - 1 }); return; }
  LISTED = r.items;
  const link = o => '#/notes?' + new URLSearchParams({ kind, q, page: 0, ...o });
  app.innerHTML = header() + `<main><h2>Bookmarks and highlights</h2><div class=chips>${[['', 'All'], ['bookmark', 'Bookmarks'], ['highlight', 'Highlights']].map(([k, l]) => `<a href="${link({ kind: k })}" ${k == kind ? 'class=on' : ''}>${l}</a>`).join('')}
    <input class=nsearch id=nq type=search placeholder="Search words, notes and books" value="${esc(q)}"></div>
    ${r.items.map(a => noteItem(a, a.is_text, `<a class=rc href="#/series/${a.series_id}"><img loading=lazy alt="" src="/api/v2/books/${a.book_id}/thumbnail" onerror="this.style.visibility='hidden'"></a>`)).join('') || `<p class=muted>${q || kind ? 'Nothing matches.' : 'Nothing marked yet. While reading, press B to bookmark your place. In text books, select words to highlight them.'}</p>`}
    <div class=pager>${page > 0 ? `<a class=btn href="${link({ page: page - 1 })}">Previous</a>` : ''}${page + 1 < r.pages ? `<a class=btn href="${link({ page: page + 1 })}">Next</a>` : ''}</div></main>`;
  $('#nq').onkeydown = e => { if (e.key == 'Enter') location.hash = link({ q: e.target.value }); };
}
