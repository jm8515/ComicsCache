// ComicsCache web app: Settings (every setting the desktop window has). Help is on the website (helpUrl).
// Loaded after the reader script; uses its helpers ($, app, api, esc, header, me, route).

let SCHEMA = null;
async function schema(force) { if (!SCHEMA || force) SCHEMA = await api('/api/v2/settings/schema'); return SCHEMA; }
const send = (m, p, b) => api(p, { method: m, body: b === undefined ? undefined : JSON.stringify(b) });
function flash(text, err) { const m = $('#msg'); if (!m) return alert(text); m.className = 'msg' + (err ? ' err' : ''); m.textContent = text; m.style.display = 'block'; scrollTo(0, 0); }
async function act(fn, okText) { try { const r = await fn(); flash((r && (r.message || r.note)) || okText || 'Done'); return r; } catch (e) { if (e != 'auth') flash(String(e), true); } }
const helpBtn = (id, label) => `<a class=helpbtn href="${helpUrl(id)}" target=_blank rel=noopener>❓ ${esc(label)} ↗</a>`;

// ---------------------------------------------------------------- generic form fields
// Options are [value, label] or [value, label, heading]; neighbours with the same heading are listed under it.
function optionList(options, v) {
  let out = '', under;
  for (const [value, label, heading] of options) {
    if (heading !== under) { out += (under ? '</optgroup>' : '') + (heading ? `<optgroup label="${esc(heading)}">` : ''); under = heading; }
    out += `<option value="${esc(value)}" ${String(value) == String(v ?? '') ? 'selected' : ''}>${esc(label)}</option>`;
  }
  return out + (under ? '</optgroup>' : '');
}
function field(f, v, prefix = 'f_') {
  const id = prefix + f.key; let input;
  if (f.kind == 'bool') input = `<label class=chk><input type=checkbox id=${id} ${v ? 'checked' : ''}> <span class=muted>${esc(f.help || '')}</span></label>`;
  else if (f.kind == 'number') input = `<input type=number id=${id} value="${v ?? ''}" ${f.min != null ? 'min=' + f.min : ''} ${f.max != null ? 'max=' + f.max : ''}> <span class=muted>${esc(f.suffix || '')}</span>`;
  else if (f.kind == 'select') input = `<select id=${id}>${optionList(f.options, v)}</select>`;
  else if (f.kind == 'secret') input = `<span class=secret><input type=password id=${id} autocomplete=new-password spellcheck=false placeholder="${v ? 'Saved; leave empty to keep it (re-enter it if you change the address)' : ''}"><button type=button class=reveal onclick="reveal(this)" aria-controls=${id} aria-pressed=false aria-label="Show" title="Show"><i class="icon-eye" aria-hidden=true></i></button></span>`;
  else if (f.kind == 'list') input = `<input id=${id} value="${esc((v || []).join(', '))}">`;
  else input = `<input id=${id} value="${esc(v ?? '')}">`;
  const help = f.kind != 'bool' && f.help ? `<div class=muted>${esc(f.help)}</div>` : '';
  return `<div class=frow><label for=${id}>${esc(f.label)}</label><div>${input}${help}</div></div>`;
}
// The eye button inside a secret field shows or hides what was typed (or pasted).
function reveal(b) {
  const el = b.previousElementSibling, show = el.type == 'password';
  el.type = show ? 'text' : 'password';
  b.setAttribute('aria-pressed', show); b.title = show ? 'Hide' : 'Show'; b.setAttribute('aria-label', b.title);
  b.firstElementChild.className = show ? 'icon-eye-off' : 'icon-eye';
  el.focus();
}
function readFields(fields, prefix = 'f_') {
  const o = {};
  for (const f of fields) {
    const el = $('#' + prefix + f.key); if (!el) continue;
    if (f.kind == 'bool') o[f.key] = el.checked;
    else if (f.kind == 'number') { if (el.value !== '') o[f.key] = Number(el.value); }
    else if (f.kind == 'secret') { if (el.value) o[f.key] = el.value; }
    else if (f.kind == 'list') o[f.key] = el.value.split(',').map(s => s.trim()).filter(Boolean);
    else if (f.kind == 'select') o[f.key] = f.nullable && el.value === '' ? null : (f.numeric ? Number(el.value) : el.value);
    else o[f.key] = el.value;
  }
  return o;
}

// ---------------------------------------------------------------- settings page
const SPECIAL_TABS = [['libraries', 'Libraries'], ['users', 'Users'], ['indexers', 'Indexers'], ['clients', 'Download clients'], ['notifications', 'Notifications']];
async function settingsPage(tab, sub) {
  if (!me || !me.is_admin) { app.innerHTML = header() + '<main><p>Only admins can change settings.</p></main>'; return; }
  const sc = await schema();
  const groups = sc.groups.filter(g => g.id != 'prowlarr');
  const order = [['server', groups[0].title], ['libraries', 'Libraries'], ['users', 'Users'], ['access', 'Groups and hiding'], ...groups.slice(1).filter(g => g.id != 'maintenance').map(g => [g.id, g.title]), ['indexers', 'Indexers'], ['clients', 'Download clients'], ['notifications', 'Notifications'], ['maintenance', 'Maintenance']];
  const tabs = `<div class=tabs>${order.map(([id, t]) => `<a class="${id == tab ? 'on' : ''}" href="#/settings/${id}">${esc(t)}</a>`).join('')}</div>`;
  app.innerHTML = header() + `<main><h2>Settings</h2>${tabs}<div id=msg class=msg style="display:none"></div><div id=tab></div></main>`;
  const box = $('#tab');
  const renderers = { libraries: libTab, users: usersTab, access: accessTab, indexers: indexersTab, clients: clientsTab, notifications: notifTab, maintenance: maintTab };
  try { if (renderers[tab]) await renderers[tab](box, sc, sub); else await groupTab(box, sc, sc.groups.find(g => g.id == tab) || sc.groups[0]); }
  catch (e) { if (e != 'auth') flash(String(e), true); }
}

async function groupForm(box, g, values, title) {
  const div = document.createElement('div'); div.className = 'panel';
  div.innerHTML = `${title ? `<h3>${esc(title)}</h3>` : ''}${g.help ? helpBtn(g.help, 'Step-by-step guide') : ''}${g.fields.map(f => field(f, values[f.key], 'g_' + g.id + '_')).join('')}${g.note ? `<p class=muted>${esc(g.note)}</p>` : ''}<div class=acts><button class=primary>Save</button></div>`;
  div.querySelector('button.primary').onclick = () => act(() => send('PATCH', '/api/v2/settings', readFields(g.fields, 'g_' + g.id + '_')), 'Settings saved');
  box.appendChild(div);
}
async function groupTab(box, sc, g) { const values = await api('/api/v2/settings'); await groupForm(box, g, values); }

// ---------------------------------------------------------------- libraries
async function libTab(box, sc) {
  const libs = await api('/api/v2/libraries');
  box.innerHTML = `<div class=panel id=liblist>${libs.map(l => `<div class=item><div class=grow><b>${esc(l.name)}</b><div class=muted>${esc(l.root_path)} · last scan ${esc(l.last_scan || 'never')}</div></div>
    <button onclick="act(()=>send('POST','/api/v2/libraries/${l.id}/scan'),'Scan started')">Scan now</button>
    <button onclick="act(()=>send('POST','/api/v2/libraries/${l.id}/isbn'),'Reading barcodes')">Read barcodes</button>
    <button onclick="act(()=>send('POST','/api/v2/libraries/${l.id}/match?want_missing=true'),'Matching to ComicVine')">Match to ComicVine</button>
    <button onclick="libForm(${l.id})">Edit</button>
    <button class=danger onclick="if(confirm('Remove this library from ComicsCache? Your files stay where they are.'))act(()=>send('DELETE','/api/v2/libraries/${l.id}'),'Removed').then(()=>route())">Remove</button></div>`).join('') || '<p class=muted>No libraries yet.</p>'}
    <div class=acts><button class=primary onclick="libForm(0)">Add a library</button></div></div><div id=libform></div>`;
  window._libs = libs;
}
async function libForm(id) {
  const sc = await schema(); const l = (window._libs || []).find(x => x.id == id) || { name: '', root_path: '', settings: null };
  const defaults = { scan_on_startup: true, scan_interval_minutes: 60, exclude_patterns: ['#recycle', '@eaDir', '.*'], file_types: ['cbz', 'zip', 'cbr', 'rar', 'pdf', 'epub', 'mobi'], oneshots_folder: '_oneshots', import_comicinfo: true, import_epub_metadata: true, import_local_artwork: true, import_series_json: true, hash_files: true };
  const s = l.settings || defaults;
  const f = $('#libform');
  f.innerHTML = `<div class=panel><h3>${id ? 'Edit ' + esc(l.name) : 'Add a library'}</h3>${field({ key: 'name', label: 'Name', kind: 'text' }, l.name, 'l_')}${field({ key: 'root_path', label: 'Folder', kind: 'text', help: 'A folder path on the computer running ComicsCache' }, l.root_path, 'l_')}
    ${sc.library_fields.map(x => field(x, s[x.key], 'ls_')).join('')}<div class=acts><button class=primary>Save</button><button onclick="$('#libform').innerHTML=''">Cancel</button></div></div>`;
  f.querySelector('button.primary').onclick = async () => {
    const body = { name: $('#l_name').value, root_path: $('#l_root_path').value, settings: Object.assign({}, s, readFields(sc.library_fields, 'ls_')) };
    if (await act(() => send(id ? 'PATCH' : 'POST', id ? '/api/v2/libraries/' + id : '/api/v2/libraries', body), id ? 'Saved' : 'Library added; scanning now')) setTimeout(route, 600);
  };
  f.scrollIntoView();
}

// ---------------------------------------------------------------- users
async function usersTab(box) {
  const [users, libs, groups] = await Promise.all([api('/api/v2/users'), api('/api/v2/libraries'), api('/api/v2/groups')]);
  window._users = users; window._ulibs = libs; window._groups = groups;
  const gname = id => (groups.find(g => g.id == id) || {}).name || '';
  box.innerHTML = `<div class=panel>${users.map(u => `<div class=item><div class=grow><b>${esc(u.username)}</b> <span class=muted>${u.is_admin ? 'Admin' : 'Reader'}${u.all_libraries ? '' : ' · ' + u.library_ids.length + ' libraries'}${u.age_rating_max != null ? ' · up to ' + u.age_rating_max + '+' : ''}${u.group_ids.length ? ' · ' + esc(u.group_ids.map(gname).join(', ')) : ''}${!u.is_admin && u.rules.length ? ' · ' + u.rules.length + (u.rules.length == 1 ? ' hide/allow rule' : ' hide/allow rules') : ''}</span></div>
    <button onclick="userForm(${u.id})">Edit</button>${u.id != me.id ? `<button class=danger onclick="if(confirm('Delete this user?'))act(()=>send('DELETE','/api/v2/users/${u.id}'),'Deleted').then(()=>route())">Delete</button>` : ''}</div>`).join('')}</div>
    <div class=panel><h3>Add a user</h3>${field({ key: 'username', label: 'Username', kind: 'text' }, '', 'nu_')}${field({ key: 'password', label: 'Password', kind: 'secret' }, '', 'nu_')}${field({ key: 'is_admin', label: 'Admin', kind: 'bool', help: 'Admins manage downloads, indexers and settings' }, false, 'nu_')}
    <div class=acts><button class=primary id=adduser>Create</button></div></div><div id=userform></div>`;
  $('#adduser').onclick = async () => { if (await act(() => send('POST', '/api/v2/users', { username: $('#nu_username').value, password: $('#nu_password').value, is_admin: $('#nu_is_admin').checked }), 'User created')) setTimeout(route, 500); };
}
async function userForm(id) {
  const u = window._users.find(x => x.id == id), libs = window._ulibs, groups = window._groups || [];
  const ages = [['', 'No limit'], ['0', 'Everyone'], ['10', '10+'], ['13', 'Teen (13+)'], ['15', '15+'], ['17', 'Mature (17+)']];
  const keys = await api(`/api/v2/users/${id}/api-keys`);
  const f = $('#userform');
  f.innerHTML = `<div class=panel><h3>Edit ${esc(u.username)}</h3>
    ${field({ key: 'is_admin', label: 'Admin', kind: 'bool', help: 'Admins manage downloads, indexers and settings' }, u.is_admin, 'u_')}
    ${field({ key: 'email', label: 'E-mail', kind: 'text' }, u.email, 'u_')}
    ${field({ key: 'all_libraries', label: 'All libraries', kind: 'bool' }, u.all_libraries, 'u_')}
    <div class=frow><label>Libraries allowed</label><div>${libs.map(l => `<label class=chk><input type=checkbox class=ulib value=${l.id} ${u.library_ids.includes(l.id) ? 'checked' : ''}> ${esc(l.name)}</label>`).join('')}</div></div>
    ${field({ key: 'age_rating_max', label: 'Highest age rating', kind: 'select', options: ages }, u.age_rating_max ?? '', 'u_')}
    ${field({ key: 'labels_allow', label: 'Only show labels', kind: 'text' }, u.labels_allow, 'u_')}
    ${field({ key: 'labels_exclude', label: 'Hide labels', kind: 'text' }, u.labels_exclude, 'u_')}
    <div class=frow><label>Groups</label><div>${groups.map(g => `<label class=chk><input type=checkbox class=ugroup value=${g.id} ${u.group_ids.includes(g.id) ? 'checked' : ''}> ${esc(g.name)}</label>`).join('') || '<span class=muted>No groups yet. Make them under <a href="#/settings/access">Groups and hiding</a>.</span>'}</div></div>
    ${field({ key: 'password', label: 'New password', kind: 'secret' }, '', 'u_')}
    <div class=acts><button class=primary id=saveuser>Save</button></div>
    <h3>Hide or allow comics</h3><div id=urules></div>
    <h3>API keys</h3>${keys.map(k => `<div class=item><div class=grow>${esc(k.name)} <span class=muted>${esc(k.prefix)}… · ${k.last_used ? 'used ' + esc(k.last_used) : 'never used'}</span></div><button onclick="act(()=>send('DELETE','/api/v2/users/${id}/api-keys/${k.id}'),'Deleted').then(()=>userForm(${id}))">Delete</button></div>`).join('') || '<p class=muted>No API keys.</p>'}
    <div class=acts><input id=keyname placeholder="Key name (e.g. KOReader)" style="max-width:260px"><button id=newkey>Create API key</button></div><div id=shownkey></div></div>`;
  $('#saveuser').onclick = () => {
    const age = $('#u_age_rating_max').value;
    const body = { is_admin: $('#u_is_admin').checked, email: $('#u_email').value, all_libraries: $('#u_all_libraries').checked, library_ids: [...document.querySelectorAll('.ulib:checked')].map(x => Number(x.value)), age_rating_max: age === '' ? null : Number(age), labels_allow: $('#u_labels_allow').value, labels_exclude: $('#u_labels_exclude').value, group_ids: [...document.querySelectorAll('.ugroup:checked')].map(x => Number(x.value)) };
    if ($('#u_password').value) body.password = $('#u_password').value;
    act(() => send('PATCH', '/api/v2/users/' + id, body), 'Saved').then(r => { if (r !== undefined) refreshUserRules(id); });
  };
  $('#newkey').onclick = async () => { const r = await act(() => send('POST', `/api/v2/users/${id}/api-keys`, { name: $('#keyname').value || 'API key' })); if (r) $('#shownkey').innerHTML = `<p><code class=ok>${esc(r.key)}</code><br><span class=muted>Copy this key now: it won't be shown again.</span></p>`; };
  await ruleEditor($('#urules'), u.rules, `/api/v2/users/${id}`, () => refreshUserRules(id), u);
  f.scrollIntoView();
}
async function refreshUserRules(id) {
  window._users = await api('/api/v2/users');
  const u = window._users.find(x => x.id == id);
  if (u && $('#urules')) await ruleEditor($('#urules'), u.rules, `/api/v2/users/${id}`, () => refreshUserRules(id), u);
}

// ---------------------------------------------------------------- groups and hide/allow rules
let ACCESS = null;
async function accessOptions(force) { if (!ACCESS || force) ACCESS = await api('/api/v2/access/options'); return ACCESS; }
const RULE_HELP = 'Hide always wins. As soon as a user (or any group they are in) has an Allow rule, they only see what the Allow rules match. Rules from groups add to the user\'s own. Admins are never limited by rules.';

// Lists the rules that apply (own and from groups) and adds new ones. `owner` is /api/v2/users/{id} or /api/v2/groups/{id}.
async function ruleEditor(box, rules, owner, reload, user) {
  const opts = await accessOptions(true);
  const own = r => owner.includes('/users/') ? r.user_id != null : r.group_id != null;
  const row = r => `<div class=item><div class=grow><b class="${r.effect == 'hide' ? 'danger' : 'ok'}">${r.effect == 'hide' ? 'Hide' : 'Allow only'}</b> ${esc(r.label)}${!own(r) && r.group_name ? ` <span class=muted>· from group ${esc(r.group_name)}</span>` : ''}</div>
    ${own(r) ? `<button data-rule=${r.id}>Remove</button>` : ''}</div>`;
  let seen = '';
  if (user) {
    if (user.is_admin) seen = '<p class=muted>This user is an admin, so rules don\'t limit them.</p>';
    else { try { const v = await api(`/api/v2/users/${user.id}/visible`); seen = `<p class=muted>With these rules and the limits above, ${esc(user.username)} can see ${v.series} series and ${v.books} books.</p>`; } catch (e) { } }
  }
  box.innerHTML = `<p class=muted>${esc(RULE_HELP)}</p>${seen}${rules.map(row).join('') || '<p class=muted>No hide or allow rules yet.</p>'}
    <div class=frow><label>Add a rule</label><div class=acts style="justify-content:flex-start">
      <select class=r_effect><option value=hide>Hide</option><option value=allow>Allow only</option></select>
      <select class=r_field>${opts.fields.map(f => `<option value=${f.key}>${esc(f.label)}</option>`).join('')}</select>
      <span class=r_value></span><button class=primary data-add=1>Add</button></div></div>`;
  box.querySelectorAll('[data-rule]').forEach(b => b.onclick = () => act(() => send('DELETE', `${owner}/rules/${b.dataset.rule}`), 'Rule removed').then(reload));
  const eff = box.querySelector('.r_effect'), fld = box.querySelector('.r_field'), val = box.querySelector('.r_value');
  const drawValue = () => {
    const f = opts.fields.find(x => x.key == fld.value), c = opts.choices;
    eff.querySelector('[value=allow]').disabled = !f.can_allow; if (!f.can_allow) eff.value = 'hide';
    const sel = (pairs) => `<select class=r_v>${pairs.map(p => `<option value="${esc(p[0])}">${esc(p[1])}</option>`).join('')}</select>`;
    const free = (list, hint) => `<input class=r_v list=r_list placeholder="${esc(hint)}" style="max-width:220px"><datalist id=r_list>${list.map(x => `<option value="${esc(x)}">`).join('')}</datalist>`;
    const search = (kind) => `<input class=r_q placeholder="Search ${kind}" style="max-width:220px"><input type=hidden class=r_v><span class="r_picked muted"></span><div class=r_hits></div>`;
    val.innerHTML = {
      series: search('series'), book: search('books'),
      library: sel(c.libraries), collection: sel(c.collections), read_list: sel(c.read_lists),
      publisher: free(c.publishers, 'Publisher'), genre: free(c.genres, 'Genre'), tag: free(c.tags, 'Tag'), label: free(c.labels, 'Label'),
      author: free(c.authors, 'Writer or artist'), language: free(c.languages, 'Language code, e.g. en'),
      age_rating: sel(c.age_ratings.map(a => [a[0], 'Rated above ' + a[1]])), series_type: sel(c.series_types), format: free(c.formats, 'cbz, pdf, epub…'),
    }[f.key] || free([], '');
    const q = val.querySelector('.r_q');
    if (q) {
      let timer;
      q.oninput = () => { clearTimeout(timer); timer = setTimeout(async () => {
        const hits = val.querySelector('.r_hits');
        if (!q.value.trim()) { hits.innerHTML = ''; return; }
        const r = await api(`/api/v2/${f.key == 'series' ? 'series' : 'books'}?q=${encodeURIComponent(q.value)}&size=10`);
        const items = r.items.map(it => f.key == 'series' ? [it.series.id, it.series.name + (it.series.year ? ` (${it.series.year})` : '')] : [it.book.id, it.series_name + (it.book.number ? ' #' + it.book.number : '') + (it.book.title ? ' · ' + it.book.title : '')]);
        hits.innerHTML = items.map(([id, name]) => `<div class=item><div class=grow>${esc(name)}</div><button data-pick=${id} data-name="${esc(name)}">Pick</button></div>`).join('') || '<p class=muted>Nothing found.</p>';
        hits.querySelectorAll('[data-pick]').forEach(b => b.onclick = () => { val.querySelector('.r_v').value = b.dataset.pick; val.querySelector('.r_picked').textContent = ' ' + b.dataset.name; hits.innerHTML = ''; });
      }, 250); };
    }
  };
  fld.onchange = drawValue; drawValue();
  box.querySelector('[data-add]').onclick = () => {
    const v = (val.querySelector('.r_v') || {}).value || '';
    if (!v.trim()) return flash(fld.value == 'series' || fld.value == 'book' ? 'Search and pick one first' : 'Pick or type a value first', true);
    act(() => send('POST', `${owner}/rules`, { effect: eff.value, field: fld.value, value: v }), 'Rule added').then(r => { if (r) reload(); });
  };
}

async function accessTab(box) {
  const [groups, users] = await Promise.all([api('/api/v2/groups'), api('/api/v2/users')]);
  window._groups = groups; window._users = users;
  const uname = id => (users.find(u => u.id == id) || {}).username || '?';
  box.innerHTML = `<div class=panel><h3>Groups</h3><p class=muted>Put people in a group (for example "Kids") and give the group hide or allow rules. Everyone in it gets them, on top of their own rules and limits. ${esc(RULE_HELP)}</p>
    ${groups.map(g => `<div class=item><div class=grow><b>${esc(g.name)}</b> <span class=muted>${g.member_ids.length ? esc(g.member_ids.map(uname).join(', ')) : 'No members'} · ${g.rules.length} ${g.rules.length == 1 ? 'rule' : 'rules'}${g.description ? ' · ' + esc(g.description) : ''}</span></div>
      <button onclick="groupEdit(${g.id})">Edit</button><button class=danger onclick="if(confirm('Delete this group and its rules? Its members keep their own rules.'))act(()=>send('DELETE','/api/v2/groups/${g.id}'),'Deleted').then(()=>route())">Delete</button></div>`).join('') || '<p class=muted>No groups yet.</p>'}</div>
    <div class=panel><h3>Add a group</h3>${field({ key: 'name', label: 'Name', kind: 'text' }, '', 'ng_')}${field({ key: 'description', label: 'Description', kind: 'text' }, '', 'ng_')}
    <div class=acts><button class=primary id=addgroup>Create</button></div></div><div id=groupform></div>
    <p class=muted>To give one person their own rules, edit them under <a href="#/settings/users">Users</a>.</p>`;
  $('#addgroup').onclick = async () => { const r = await act(() => send('POST', '/api/v2/groups', { name: $('#ng_name').value, description: $('#ng_description').value }), 'Group created'); if (r) { await accessTab(box); groupEdit(r.id); } };
}
async function groupEdit(id) {
  const groups = await api('/api/v2/groups'); window._groups = groups;
  const g = groups.find(x => x.id == id), users = window._users || await api('/api/v2/users');
  if (!g) return;
  const f = $('#groupform');
  f.innerHTML = `<div class=panel><h3>Edit ${esc(g.name)}</h3>
    ${field({ key: 'name', label: 'Name', kind: 'text' }, g.name, 'g_')}${field({ key: 'description', label: 'Description', kind: 'text' }, g.description, 'g_')}
    <div class=frow><label>Members</label><div>${users.map(u => `<label class=chk><input type=checkbox class=gmember value=${u.id} ${g.member_ids.includes(u.id) ? 'checked' : ''}> ${esc(u.username)}${u.is_admin ? ' <span class=muted>(admin: not limited)</span>' : ''}</label>`).join('')}</div></div>
    <div class=acts><button class=primary id=savegroup>Save</button></div>
    <h3>Hide or allow comics for everyone in ${esc(g.name)}</h3><div id=grules></div></div>`;
  $('#savegroup').onclick = () => act(() => send('PATCH', '/api/v2/groups/' + id, { name: $('#g_name').value, description: $('#g_description').value, member_ids: [...document.querySelectorAll('.gmember:checked')].map(x => Number(x.value)) }), 'Saved');
  await ruleEditor($('#grules'), g.rules, `/api/v2/groups/${id}`, () => groupEdit(id));
  f.scrollIntoView();
}

// ---------------------------------------------------------------- indexers (+ Prowlarr)
async function indexersTab(box, sc) {
  const [list, values] = await Promise.all([api('/api/v2/indexers'), api('/api/v2/settings')]);
  window._ix = list;
  box.innerHTML = `<div class=acts>${helpBtn('indexers', 'How to add an indexer')} ${helpBtn('prowlarr', 'How to sync from Prowlarr')}</div>
    <div class=panel>${list.map(i => `<div class=item><span class="${i.enabled ? 'ok' : 'muted'}">${i.enabled ? '●' : '○'}</span><div class=grow><b>${esc(i.name)}</b><div class=muted>${esc(i.kind)} · ${esc(i.url)} · priority ${i.priority}${i.source == 'prowlarr' ? ' · from Prowlarr' : ''}</div></div>
      <button onclick="act(()=>send('POST','/api/v2/indexers/${i.id}/test'))">Test</button><button onclick="ixForm(${i.id})">Edit</button><button class=danger onclick="if(confirm('Delete this indexer?'))act(()=>send('DELETE','/api/v2/indexers/${i.id}'),'Deleted').then(()=>route())">Delete</button></div>`).join('') || '<p class=muted>No indexers yet.</p>'}
      <div class=acts><button class=primary onclick="ixForm(0)">Add an indexer</button></div></div><div id=ixform></div><div id=prowlarr></div>`;
  const g = sc.groups.find(x => x.id == 'prowlarr');
  await groupForm($('#prowlarr'), g, values, 'Prowlarr');
  const sync = document.createElement('button'); sync.textContent = 'Sync indexers from Prowlarr';
  sync.onclick = () => act(() => send('POST', '/api/v2/indexers/sync-prowlarr'), 'Sync started');
  $('#prowlarr .acts').appendChild(sync);
}
async function ixForm(id) {
  const sc = await schema(); const i = window._ix.find(x => x.id == id) || { name: '', kind: 'newznab', url: '', categories: '7030', priority: 0, enabled: true };
  const fields = [{ key: 'name', label: 'Name', kind: 'text' }, { key: 'kind', label: 'Type', kind: 'select', options: sc.indexer_kinds }, { key: 'url', label: 'Address', kind: 'text' }, { key: 'api_key', label: 'API key', kind: 'secret' }, { key: 'categories', label: 'Categories', kind: 'text' }, { key: 'priority', label: 'Priority', kind: 'number', min: -100, max: 100 }, { key: 'enabled', label: 'Enabled', kind: 'bool' }];
  const vals = Object.assign({}, i, { api_key: i.has_api_key });
  $('#ixform').innerHTML = `<div class=panel><h3>${id ? 'Edit ' + esc(i.name) : 'Add an indexer'}</h3>${helpBtn('indexers', 'Step-by-step guide')}${fields.map(f => field(f, vals[f.key], 'ix_')).join('')}<p class=muted>${esc(sc.indexer_help_note)}</p><div class=acts><button class=primary id=saveix>Save</button><button onclick="$('#ixform').innerHTML=''">Cancel</button></div></div>`;
  $('#saveix').onclick = async () => { if (await act(() => send(id ? 'PATCH' : 'POST', id ? '/api/v2/indexers/' + id : '/api/v2/indexers', readFields(fields, 'ix_')), 'Saved')) setTimeout(route, 500); };
  $('#ixform').scrollIntoView();
}

// ---------------------------------------------------------------- download clients
// ---------------------------------------------------------------- built-in torrent client
async function torrentPanel() {
  const el = $('#torrents'); if (!el) return;
  let t; try { t = await api('/api/v2/torrents'); } catch (e) { return; }
  if (!t.enabled) { el.innerHTML = `<h3>Built-in torrent client</h3><p class=muted>Switched off. Turn it on under Settings › Downloader.</p>`; return; }
  const row = x => {
    const tt = x.torrent; const pct = tt ? Math.round(tt.progress * 100) : 0;
    const paused = tt && tt.state == 'paused';
    return `<div class=item><div class=grow><b>${esc(x.title)}</b><div class=muted>${esc(x.status)}${x.progress_text ? ' · ' + esc(x.progress_text) : ''}${x.message ? ' · ' + esc(x.message) : ''}</div>${tt ? `<div class=bar><i style="width:${pct}%"></i></div>` : ''}</div>
      ${tt ? `<button onclick="act(()=>send('POST','/api/v2/torrents/${x.id}/${paused ? 'resume' : 'pause'}')).then(torrentPanel)">${paused ? 'Resume' : 'Pause'}</button>` : ''}
      <button class=danger onclick="if(confirm('Remove this torrent? Its copy in the torrent folder is deleted too; the library keeps its own.'))act(()=>send('POST','/api/v2/torrents/${x.id}/remove',{delete_files:true}),'Removed').then(torrentPanel)">Remove</button></div>`;
  };
  el.innerHTML = `<h3>Built-in torrent client</h3>
    <div class=frow><label for=tlink>Magnet link</label><div><input id=tlink placeholder="magnet:?xt=urn:btih:… or a .torrent web address"></div></div>
    <div class=frow><label for=tfile>.torrent file</label><div><input id=tfile type=file accept=".torrent,application/x-bittorrent"></div></div>
    <div class=acts><button class=primary id=tadd>Add torrent</button></div>
    ${t.torrents.map(row).join('') || '<p class=muted>No torrents yet.</p>'}
    <p class=muted>Downloads go to ${esc(t.folder)}${t.port ? ' (port ' + t.port + ')' : ''}. Finished comics and books are added to the library by themselves. Torrents seed only while ComicsCache is running.</p>`;
  $('#tadd').onclick = async () => {
    const f = $('#tfile').files[0]; const link = $('#tlink').value.trim();
    if (!f && !link) return flash('Paste a magnet link or pick a .torrent file', true);
    const r = f
      ? await act(async () => { const res = await fetch('/api/v2/torrents?name=' + encodeURIComponent(f.name), { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/x-bittorrent' }, body: await f.arrayBuffer() }); const j = await res.json().catch(() => ({})); if (!res.ok) throw j.error || res.statusText; return j; }, 'Added; it shows below once its details arrive')
      : await act(() => send('POST', '/api/v2/torrents', { link }), 'Added; it shows below once its details arrive');
    if (r) torrentPanel();
  };
}
// Live progress, without wiping a link being typed or a file just picked.
setInterval(() => { const l = $('#tlink'), f = $('#tfile'); if ($('#torrents') && !(l && (l.value || document.activeElement === l)) && !(f && f.files.length)) torrentPanel(); }, 3000);

async function clientsTab(box, sc) {
  const list = await api('/api/v2/clients');
  window._cl = list;
  box.innerHTML = `<div class=panel id=torrents></div><div class=panel><b>Setup guides:</b><div class=acts>${sc.client_kinds.map(k => helpBtn(k.kind, k.label)).join(' ')}</div></div>
    <div class=panel>${list.map(c => `<div class=item><span class="${c.enabled ? 'ok' : 'muted'}">${c.enabled ? '●' : '○'}</span><div class=grow><b>${esc(c.name)}</b><div class=muted>${esc((sc.client_kinds.find(k => k.kind == c.kind) || {}).label || c.kind)} · ${esc(((sc.client_kinds.find(k => k.kind == c.kind) || {}).url === false) ? c.directory : c.url)}</div></div>
      ${helpBtn(c.kind, 'Setup guide')}<button onclick="act(()=>send('POST','/api/v2/clients/${c.id}/test'))">Test</button><button onclick="clForm(${c.id})">Edit</button><button class=danger onclick="if(confirm('Delete this client?'))act(()=>send('DELETE','/api/v2/clients/${c.id}'),'Deleted').then(()=>route())">Delete</button></div>`).join('') || '<p class=muted>No download clients yet.</p>'}
    <div class=acts><button class=primary onclick="clForm(0)">Add a download client</button></div><p class=muted>${esc(sc.client_help_note)}</p></div><div id=clform></div>`;
  torrentPanel();
}
async function clForm(id, kindOverride) {
  const sc = await schema();
  const c = window._cl.find(x => x.id == id) || { name: '', kind: 'sabnzbd', url: '', username: '', category: 'comics', directory: '', priority: 0, enabled: true };
  const kind = kindOverride || c.kind; const k = sc.client_kinds.find(x => x.kind == kind);
  const fields = [{ key: 'name', label: 'Name', kind: 'text' }, { key: 'kind', label: 'Type', kind: 'select', options: sc.client_kinds.map(x => [x.kind, x.label]) }];
  if (k.url) fields.push({ key: 'url', label: 'Address', kind: 'text' });
  if (k.username) fields.push({ key: 'username', label: 'Username', kind: 'text' });
  if (k.password) fields.push({ key: 'password', label: 'Password', kind: 'secret' });
  if (k.api_key) fields.push({ key: 'api_key', label: 'API key', kind: 'secret', help: k.key_help });
  if (k.category) fields.push({ key: 'category', label: 'Category', kind: 'text' });
  fields.push({ key: 'directory', label: k.directory_label, kind: 'text', help: 'A folder path on the computer running ComicsCache' }, { key: 'priority', label: 'Priority', kind: 'number', min: -100, max: 100 }, { key: 'enabled', label: 'Enabled', kind: 'bool' });
  const vals = Object.assign({}, c, { kind, password: c.has_password, api_key: c.has_api_key });
  $('#clform').innerHTML = `<div class=panel><h3>${id ? 'Edit ' + esc(c.name) : 'Add a download client'}</h3><p>${helpBtn(kind, 'Step-by-step: how to set up ' + k.label)}</p>${fields.map(f => field(f, vals[f.key], 'cl_')).join('')}${k.note ? `<p class=muted>${esc(k.note)}</p>` : ''}
    <div class=acts><button class=primary id=savecl>Save</button>${id ? `<button onclick="act(()=>send('POST','/api/v2/clients/${id}/test'))">Test</button>` : ''}<button onclick="$('#clform').innerHTML=''">Cancel</button></div></div>`;
  $('#cl_kind').onchange = () => { const keep = readFields(fields, 'cl_'); Object.assign(c, keep); clForm(id, $('#cl_kind').value); };
  $('#savecl').onclick = async () => { if (await act(() => send(id ? 'PATCH' : 'POST', id ? '/api/v2/clients/' + id : '/api/v2/clients', readFields(fields, 'cl_')), 'Saved')) setTimeout(route, 500); };
  $('#clform').scrollIntoView();
}

// ---------------------------------------------------------------- notifications
async function notifTab(box, sc) {
  const list = await api('/api/v2/notifications'); window._nt = list;
  box.innerHTML = `<div class=panel>${list.map(n => `<div class=item><span class="${n.enabled ? 'ok' : 'muted'}">${n.enabled ? '●' : '○'}</span><div class=grow><b>${esc(n.name)}</b><div class=muted>${esc(n.kind)} · ${['snatches', 'downloads', 'failures'].filter((x, i) => [n.on_snatch, n.on_download, n.on_fail][i]).join(', ')}</div></div>
    <button onclick="act(()=>send('POST','/api/v2/notifications/${n.id}/test'),'Test sent')">Test</button><button onclick="ntForm(${n.id})">Edit</button><button class=danger onclick="if(confirm('Delete?'))act(()=>send('DELETE','/api/v2/notifications/${n.id}'),'Deleted').then(()=>route())">Delete</button></div>`).join('') || '<p class=muted>No notifications yet.</p>'}
    <div class=acts><button class=primary onclick="ntForm(0)">Add a notification</button></div></div><div id=ntform></div>`;
}
async function ntForm(id, kindOverride) {
  const sc = await schema(); const n = window._nt.find(x => x.id == id) || { name: 'Discord', kind: 'discord', config: {}, on_snatch: true, on_download: true, on_fail: true, enabled: true };
  const kind = kindOverride || n.kind; const k = sc.notification_kinds.find(x => x.kind == kind);
  const base = [{ key: 'name', label: 'Name', kind: 'text' }, { key: 'kind', label: 'Type', kind: 'select', options: sc.notification_kinds.map(x => [x.kind, x.label]) }];
  const cfg = k.fields.map(f => ({ key: f.key, label: f.label, kind: f.secret ? 'secret' : 'text' }));
  const flags = [{ key: 'on_snatch', label: 'On snatches', kind: 'bool' }, { key: 'on_download', label: 'On downloads', kind: 'bool' }, { key: 'on_fail', label: 'On failures', kind: 'bool' }, { key: 'enabled', label: 'Enabled', kind: 'bool' }];
  const cv = {}; for (const f of k.fields) cv[f.key] = f.secret ? (n.config[f.key] == '[set]') : n.config[f.key];
  $('#ntform').innerHTML = `<div class=panel><h3>${id ? 'Edit ' + esc(n.name) : 'Add a notification'}</h3>${base.map(f => field(f, f.key == 'kind' ? kind : n[f.key], 'nt_')).join('')}${cfg.map(f => field(f, cv[f.key], 'nc_')).join('')}${flags.map(f => field(f, n[f.key], 'nt_')).join('')}<div class=acts><button class=primary id=savent>Save</button><button onclick="$('#ntform').innerHTML=''">Cancel</button></div></div>`;
  $('#nt_kind').onchange = () => { n.name = $('#nt_name').value; ntForm(id, $('#nt_kind').value); };
  $('#savent').onclick = async () => {
    const body = Object.assign(readFields(base, 'nt_'), readFields(flags, 'nt_'), { config: readFields(cfg, 'nc_') });
    if (await act(() => send(id ? 'PATCH' : 'POST', id ? '/api/v2/notifications/' + id : '/api/v2/notifications', body), 'Saved')) setTimeout(route, 500);
  };
  $('#ntform').scrollIntoView();
}

// ---------------------------------------------------------------- maintenance
async function maintTab(box, sc) {
  const [values, trash, db] = await Promise.all([api('/api/v2/settings'), api('/api/v2/maintenance/trash'), api('/api/v2/database')]);
  await groupForm(box, sc.groups.find(g => g.id == 'maintenance'), values);
  const tools = document.createElement('div'); tools.className = 'panel';
  const run = (name, confirmText) => `act(()=>${confirmText ? `confirm('${confirmText}')&&` : ''}send('POST','/api/v2/maintenance/action/${name}${confirmText ? '?confirm=true' : ''}'))`;
  tools.innerHTML = `<h3>Tools</h3><div class=acts><a class=btn href="/api/v2/maintenance/backup">Download a backup</a><a class=btn href="/api/v2/maintenance/export">Export (JSON)</a><a class=btn href="/api/v2/maintenance/diagnostics">Diagnostic bundle</a>
    <button onclick="${run('update-check')}">Check for updates</button><button onclick="${run('reindex')}">Rebuild search index</button><button onclick="${run('thumbnails')}">Regenerate thumbnails</button><button onclick="${run('hash-pages')}">Hash pages</button>
    <button onclick="${run('convert-cbr', 'Rewrite every CBR book as CBZ? Originals go to the trash.')}">Convert all CBR to CBZ</button><button onclick="${run('fix-extensions', 'Rename files whose extension does not match their format?')}">Fix wrong extensions</button></div>
    <h3>Trash bin</h3>${trash.map(t => `<div class=item><div class=grow>${esc(t.original_path)}<div class=muted>${esc(t.deleted_at)}</div></div><button onclick="act(()=>send('POST','/api/v2/maintenance/trash/${t.id}/restore')).then(()=>route())">Restore</button></div>`).join('') || '<p class=muted>The trash is empty.</p>'}
    ${trash.length ? `<div class=acts><button class=danger onclick="if(confirm('Delete trashed files for good?'))act(()=>send('POST','/api/v2/maintenance/trash/empty?confirm=true')).then(()=>route())">Empty trash</button></div>` : ''}`;
  box.appendChild(tools);
  box.appendChild(databasePanel(db));
}

// Which database is in use, and switching between SQLite and PostgreSQL at the next start.
const DB_FIELDS = [
  { key: 'host', label: 'Server', kind: 'text', help: 'Name or address; localhost when left empty' },
  { key: 'port', label: 'Port', kind: 'number', min: 1, max: 65535 },
  { key: 'database', label: 'Database name', kind: 'text' },
  { key: 'user', label: 'User', kind: 'text' },
  { key: 'password', label: 'Password', kind: 'secret' },
  { key: 'sslmode', label: 'Encryption', kind: 'select', options: [['prefer', 'When the server offers it'], ['require', 'Always'], ['disable', 'Off']] },
  { key: 'certificate', label: 'Certificate file', kind: 'text', help: 'Only if the server signed its own: the path on the machine that runs ComicsCache' },
];
function databasePanel(db) {
  const name = e => e == 'postgresql' ? 'PostgreSQL' : 'SQLite';
  const p = document.createElement('div'); p.className = 'panel'; p.id = 'dbpanel';
  let h = `<h3>Database</h3><p>Stored in <b>${name(db.engine)}</b><br><span class=muted>${esc(db.location)}</span></p>`;
  if (db.set_by_environment) h += '<p class=muted>Set by COMICSCACHE_DATABASE_URL, so change it there.</p>';
  else if (db.next) h += `<p>After a restart: <b>${name(db.next)}</b></p><div class=acts><button onclick="dbAct('cancel')">Keep using the current one</button></div>`;
  else if (db.engine == 'postgresql') h += `<p class=muted>Going back copies your library into a SQLite file at the next start. The copy on the server stays as it is.</p><div class=acts><button onclick="dbAct('sqlite')">Go back to SQLite</button></div>`;
  else h += `<details><summary>Use PostgreSQL…</summary><p class=muted>Make an empty database on a PostgreSQL server (13 or newer) first. Your library is copied into it at the next start, and the SQLite file stays as it is.</p>
    ${DB_FIELDS.map(f => field(f, { port: 5432, database: 'comicscache', sslmode: 'prefer' }[f.key], 'db_')).join('')}
    <div class=acts><button onclick="dbAct('test', true)">Test connection</button><button class=primary onclick="dbAct('postgresql', true)">Copy my library and switch</button></div></details>`;
  p.innerHTML = h;
  return p;
}
async function dbAct(what, form) {
  const body = form ? readFields(DB_FIELDS, 'db_') : {};
  if (form) body.port = String(body.port || '');
  const buttons = document.querySelectorAll('#dbpanel button'); buttons.forEach(b => b.disabled = true);
  const r = await act(() => send('POST', '/api/v2/database/' + what, body));
  buttons.forEach(b => b.disabled = false);
  if (r && what != 'test') $('#dbpanel').replaceWith(databasePanel(await api('/api/v2/database')));
}

addEventListener('hashchange', route); route();
