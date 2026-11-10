//! A small, dependency-free responsive web app (served at `/`): reading on phones and tablets, plus
//! every setting and the Help & troubleshooting guide (in `admin.js`).

use super::Reply;

pub fn index() -> Reply {
    Reply::text(200, "text/html; charset=utf-8", PAGE.to_string()).with_header("Cache-Control", "no-cache")
}

pub fn admin_js() -> Reply {
    Reply::text(200, "text/javascript; charset=utf-8", ADMIN_JS.to_string()).with_header("Cache-Control", "no-cache")
}

const ADMIN_JS: &str = include_str!("web_admin.js");

const PAGE: &str = r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>ComicCollect</title>
<style>
:root{--bg:#14161c;--panel:#1d2029;--line:#2c303c;--text:#e9e9ef;--muted:#9aa0ad;--accent:#f0a33a}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--text);font:15px/1.4 system-ui,-apple-system,Segoe UI,Roboto,sans-serif}
a{color:inherit;text-decoration:none}header{position:sticky;top:0;z-index:5;display:flex;gap:10px;align-items:center;padding:10px 14px;background:#101218ee;border-bottom:1px solid var(--line)}
header b{color:var(--accent);font-size:18px}header input{flex:1;min-width:0;padding:8px 10px;border-radius:8px;border:1px solid var(--line);background:var(--panel);color:var(--text)}
button,.btn{background:var(--panel);color:var(--text);border:1px solid var(--line);border-radius:8px;padding:7px 12px;cursor:pointer;font:inherit}
button.primary{background:var(--accent);color:#1a1205;border:0;font-weight:600}
main{padding:14px;max-width:1400px;margin:auto}h2{font-size:17px;margin:18px 0 8px}
.row{display:flex;gap:12px;overflow-x:auto;padding-bottom:6px}.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(130px,1fr));gap:14px}
.card{display:block;min-width:120px;max-width:170px}.grid .card{max-width:none}
.card img{width:100%;aspect-ratio:2/3;object-fit:cover;border-radius:8px;background:var(--panel);display:block}
.card .t{font-size:13px;margin-top:5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.card .s{font-size:12px;color:var(--muted)}
.bar{height:4px;background:var(--line);border-radius:2px;margin-top:4px}.bar i{display:block;height:100%;background:var(--accent);border-radius:2px}
.chips{display:flex;gap:6px;flex-wrap:wrap;margin:8px 0}.chips a{padding:5px 10px;border-radius:14px;background:var(--panel);border:1px solid var(--line);font-size:13px}
.hero{display:flex;gap:16px;flex-wrap:wrap}.hero img{width:160px;border-radius:8px}.muted{color:var(--muted)}
.login{max-width:340px;margin:12vh auto;background:var(--panel);padding:22px;border-radius:12px;display:flex;flex-direction:column;gap:10px}
.login input{padding:10px;border-radius:8px;border:1px solid var(--line);background:var(--bg);color:var(--text)}
#reader{position:fixed;inset:0;background:#000;z-index:10;display:flex;flex-direction:column}
#stage{flex:1;overflow:auto;display:flex;justify-content:center;align-items:flex-start;touch-action:pan-y}
#stage img{max-width:100%;max-height:100%;object-fit:contain;margin:auto}#stage.webtoon{flex-direction:column;align-items:center}
#stage.webtoon img{max-height:none;width:min(100%,800px)}#rtools{display:flex;gap:8px;align-items:center;padding:8px;background:#111c;color:#fff;flex-wrap:wrap}
#rtools input[type=range]{flex:1;min-width:120px}.epub{max-width:720px;margin:auto;padding:20px;font-size:18px;line-height:1.7;color:#ddd;background:#16181d;min-height:100%}
.epub img{max-width:100%}.pager{display:flex;gap:8px;justify-content:center;margin:16px}
header nav{display:flex;gap:6px;flex-wrap:wrap}header nav a{padding:7px 10px;border-radius:8px}header nav a.on{background:var(--panel);color:var(--accent)}
.tabs{display:flex;gap:6px;flex-wrap:wrap;margin:6px 0 14px}.tabs a{padding:6px 12px;border-radius:14px;background:var(--panel);border:1px solid var(--line);font-size:14px}.tabs a.on{border-color:var(--accent);color:var(--accent)}
.panel{background:var(--panel);border:1px solid var(--line);border-radius:10px;padding:14px;margin:10px 0}
.frow{display:grid;grid-template-columns:minmax(140px,240px) 1fr;gap:6px 16px;align-items:start;padding:6px 0;border-bottom:1px solid #22252e}
.frow label{padding-top:7px}.frow input:not([type=checkbox]),.frow select,.panel input:not([type=checkbox]),.panel select{width:100%;max-width:440px;padding:8px;border-radius:8px;border:1px solid var(--line);background:var(--bg);color:var(--text);font:inherit}
.frow input[type=number]{max-width:140px}.chk{display:flex;gap:8px;align-items:center;padding-top:7px}
.item{display:flex;gap:10px;align-items:center;flex-wrap:wrap;padding:10px 0;border-bottom:1px solid #22252e}.item .grow{flex:1;min-width:200px}
.acts{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px}.helpbtn{color:var(--accent);border:1px solid var(--accent);background:#3a2a12;border-radius:8px;padding:7px 12px;display:inline-block;font-weight:600}
.danger{color:#e56b6b}.ok{color:#5cc98a}.msg{margin:8px 0;padding:8px 12px;border-radius:8px;background:#223a2c}.msg.err{background:#4a1f22}
.help{display:grid;grid-template-columns:240px 1fr;gap:20px}.help .toc a{display:block;padding:6px 10px;border-radius:8px}.help .toc a.on{background:#3a2a12;color:var(--accent)}.help .toc h4{margin:14px 0 4px;color:var(--muted);font-size:12px;text-transform:uppercase}
.steps{counter-reset:s;list-style:none;padding:0}.steps li{counter-increment:s;position:relative;padding:0 0 16px 40px}.steps li:before{content:counter(s);position:absolute;left:0;top:0;width:26px;height:26px;border-radius:13px;background:var(--accent);color:#000;text-align:center;font-weight:700;line-height:26px}
.steps img{display:block;max-width:100%;margin-top:8px;border:1px solid var(--line);border-radius:8px}
@media(max-width:760px){.help{grid-template-columns:1fr}.frow{grid-template-columns:1fr}}
</style></head><body>
<div id="app"></div>
<script>
const $=s=>document.querySelector(s);const app=$('#app');let me=null;
async function api(p,o={}){const r=await fetch(p,Object.assign({credentials:'same-origin',headers:{'Content-Type':'application/json'}},o));if(r.status==401){location.hash='#/login';throw 'auth'}if(!r.ok){let e=await r.json().catch(()=>({error:r.statusText}));throw e.error}return r.status==204?null:r.json()}
const esc=s=>String(s??'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function header(q=''){const h=location.hash;const on=p=>h.startsWith(p)?'class=on':'';return `<header><a href="#/"><b>ComicCollect</b></a><input id=q placeholder="Search" value="${esc(q)}" onkeydown="if(event.key=='Enter')location.hash='#/browse?q='+encodeURIComponent(this.value)"><nav><a ${on('#/browse')} href="#/browse">Browse</a>${me&&me.is_admin?`<a ${on('#/settings')} href="#/settings">Settings</a>`:''}<a ${on('#/help')} href="#/help">Help</a><a href="javascript:logout()">Sign out</a></nav></header>`}
function bookCard(c){const b=c.book,p=c.progress;const pct=p?(p.completed?100:Math.round(100*(p.page+1)/Math.max(1,b.page_count))):0;
 return `<a class=card href="#/read/${b.id}"><img loading=lazy src="/api/v2/books/${b.id}/thumbnail"><div class=t>${esc(c.series_name)}</div><div class=s>${esc(b.number?'#'+b.number:'')} ${esc(b.title)}</div>${p?`<div class=bar><i style="width:${pct}%"></i></div>`:''}</a>`}
function seriesCard(c){const s=c.series;return `<a class=card href="#/series/${s.id}"><img loading=lazy src="/api/v2/series/${s.id}/thumbnail"><div class=t>${esc(s.name)}</div><div class=s>${s.book_count} books${c.read_count? ' · '+c.read_count+' read':''}</div></a>`}
async function logout(){await fetch('/api/v2/logout',{method:'POST'});location.hash='#/login'}
function loginView(){app.innerHTML=`<form class=login onsubmit="doLogin(event)"><h2>Sign in to ComicCollect</h2><input id=u placeholder="Username" autocomplete=username><input id=p type=password placeholder="Password" autocomplete=current-password><label><input type=checkbox id=rm> Remember me</label><button class=primary>Sign in</button><a class=btn href="/auth/oidc/login" style="text-align:center">Single sign-on</a><div id=err class=muted></div></form>`}
async function doLogin(e){e.preventDefault();try{await api('/api/v2/login',{method:'POST',body:JSON.stringify({username:$('#u').value,password:$('#p').value,remember:$('#rm').checked})});location.hash='#/'}catch(x){$('#err').textContent=x}}
async function home(){const s=await api('/api/v2/shelves');const libs=await api('/api/v2/libraries');
 let h=header()+'<main>';const shelf=(t,items,f)=>items.length?`<h2>${t}</h2><div class=row>${items.map(f).join('')}</div>`:'';
 h+=`<div class=chips>${libs.map(l=>`<a href="#/browse?lib=${l.id}">${esc(l.name)}</a>`).join('')}</div>`;
 h+=shelf('Keep Reading',s.keep_reading,bookCard)+shelf('On Deck',s.on_deck,bookCard)+shelf('Recently Added Series',s.recently_added_series,seriesCard)+shelf('Recently Added Books',s.recently_added_books,bookCard);
 app.innerHTML=h+'</main>'}
async function browse(qs){const q=qs.get('q')||'',lib=qs.get('lib')||'',page=+(qs.get('page')||0),rs=qs.get('rs')||'';
 const r=await api(`/api/v2/series?q=${encodeURIComponent(q)}&library_id=${lib}&read_status=${rs}&page=${page}&size=60`);
 const link=(o)=>{const n=new URLSearchParams(qs);for(const k in o)n.set(k,o[k]);return '#/browse?'+n};
 app.innerHTML=header(q)+`<main><div class=chips>${['','unread','in_progress','read'].map(v=>`<a href="${link({rs:v,page:0})}" style="${v==rs?'border-color:var(--accent)':''}">${v?v.replace('_',' '):'all'}</a>`).join('')}<span class=muted>${r.total} series</span></div>
 <div class=grid>${r.items.map(seriesCard).join('')}</div><div class=pager>${page>0?`<a class=btn href="${link({page:page-1})}">Previous</a>`:''}${page+1<r.pages?`<a class=btn href="${link({page:page+1})}">Next</a>`:''}</div></main>`}
async function series(id){const s=await api('/api/v2/series/'+id);const b=await api(`/api/v2/series/${id}/books`);
 app.innerHTML=header()+`<main><div class=hero><img src="/api/v2/series/${id}/thumbnail"><div style="flex:1;min-width:240px"><h2>${esc(s.name)} ${s.year?'('+s.year+')':''}</h2><div class=muted>${esc(s.publisher)} · ${s.book_count} books</div><p>${esc(s.summary)}</p>
 <div class=chips>${(s.genres||'').split(',').filter(x=>x.trim()).map(g=>`<a>${esc(g.trim())}</a>`).join('')}</div>
 <button onclick="api('/api/v2/series/${id}/read',{method:'POST'}).then(()=>route())">Mark read</button> <button onclick="api('/api/v2/series/${id}/unread',{method:'POST'}).then(()=>route())">Mark unread</button> <a class=btn href="/api/v2/series/${id}/download">Download</a></div></div>
 <h2>Books</h2><div class=grid>${b.items.map(bookCard).join('')}</div></main>`}
let R=null;
async function reader(id,qs){const c=await api('/api/v2/books/'+id);const b=c.book;
 if(b.format=='epub'&&b.is_text){return epub(c,+(qs.get('ch')||(c.progress?c.progress.page:0)))}
 const dirKey='dir-'+b.series_id;R={b,page:Math.min(c.progress&&!c.progress.completed?c.progress.page:0,b.page_count-1),mode:localStorage.mode||'single',rtl:localStorage[dirKey]=='rtl'};
 app.innerHTML=`<div id=reader><div id=rtools><a class=btn href="#/series/${b.series_id}">✕</a><span>${esc(c.series_name)} ${esc(b.number?'#'+b.number:'')}</span>
 <input type=range id=slider min=0 max=${b.page_count-1} oninput="go(+this.value)"><span id=pn></span>
 <select id=mode onchange="localStorage.mode=this.value;R.mode=this.value;draw()"><option value=single>Single</option><option value=double>Double</option><option value=webtoon>Webtoon</option></select>
 <button onclick="R.rtl=!R.rtl;localStorage['${dirKey}']=R.rtl?'rtl':'ltr';draw()" id=dirb></button></div><div id=stage></div></div>`;
 $('#mode').value=R.mode;$('#stage').onclick=e=>{if(R.mode=='webtoon')return;const left=e.clientX<innerWidth/2;go(R.page+((left!=R.rtl)?-step():step()))};
 document.onkeydown=e=>{if(!R)return;if(e.key=='ArrowRight')go(R.page+(R.rtl?-step():step()));if(e.key=='ArrowLeft')go(R.page+(R.rtl?step():-step()));if(e.key=='Escape')location.hash='#/series/'+b.series_id};draw()}
const step=()=>R.mode=='double'?2:1;
function go(p){if(!R)return;p=Math.max(0,Math.min(R.b.page_count-1,p));R.page=p;draw();save()}
let saveT=null;function save(){clearTimeout(saveT);saveT=setTimeout(()=>api(`/api/v2/books/${R.b.id}/progress`,{method:'PUT',body:JSON.stringify({page:R.page,completed:R.page>=R.b.page_count-1,device:'web'})}),400)}
const img=n=>`<img src="/api/v2/books/${R.b.id}/pages/${n}">`;
function draw(){const st=$('#stage');$('#slider').value=R.page;$('#pn').textContent=(R.page+1)+' / '+R.b.page_count;$('#dirb').textContent=R.rtl?'Right to left':'Left to right';
 st.className=R.mode=='webtoon'?'webtoon':'';st.style.flexDirection=R.mode=='double'&&R.rtl?'row-reverse':'';
 if(R.mode=='webtoon'){if(!st.dataset.full){st.innerHTML=[...Array(R.b.page_count).keys()].map(n=>`<img loading=lazy data-n=${n} src="/api/v2/books/${R.b.id}/pages/${n}">`).join('');st.dataset.full=1;
   st.onscroll=()=>{const imgs=[...st.querySelectorAll('img')];const i=imgs.findIndex(x=>x.getBoundingClientRect().bottom>innerHeight/2);if(i>=0&&i!=R.page){R.page=i;$('#pn').textContent=(i+1)+' / '+R.b.page_count;save()}}}return}
 st.dataset.full='';st.onscroll=null;st.innerHTML=R.mode=='double'&&R.page>0&&R.page+1<R.b.page_count?img(R.page)+img(R.page+1):img(R.page);
 if(R.mode=='double')st.querySelectorAll('img').forEach(i=>i.style.maxWidth='50%')}
async function epub(c,ch){const b=c.book;const n=(await api(`/api/v2/books/${b.id}/epub/chapters`)).chapters;ch=Math.max(0,Math.min(n-1,ch));
 const blocks=await api(`/api/v2/books/${b.id}/epub/chapters/${ch}`);R=null;
 api(`/api/v2/books/${b.id}/progress`,{method:'PUT',body:JSON.stringify({page:ch,completed:ch>=n-1,device:'web'})});
 app.innerHTML=`<div id=rtools style="position:sticky;top:0"><a class=btn href="#/series/${b.series_id}">✕</a><span>${esc(b.title||b.file_name)} — chapter ${ch+1} of ${n}</span></div><div class=epub>${blocks.map(x=>x.type=='heading'?`<h${x.level}>${esc(x.text)}</h${x.level}>`:x.type=='paragraph'?`<p>${esc(x.text).replace(/\n/g,'<br>')}</p>`:x.type=='image'?`<img src="${x.src}">`:'<hr>').join('')}
 <div class=pager>${ch>0?`<a class=btn href="#/read/${b.id}?ch=${ch-1}">Previous chapter</a>`:''}${ch+1<n?`<a class="btn" href="#/read/${b.id}?ch=${ch+1}">Next chapter</a>`:''}</div></div>`;scrollTo(0,0)}
async function route(){const h=location.hash.slice(1)||'/';const [path,query]=h.split('?');const qs=new URLSearchParams(query||'');const parts=path.split('/').filter(Boolean);
 if(parts[0]!='read'){R=null;document.onkeydown=null}
 try{if(parts[0]=='login')return loginView();if(!me)me=await api('/api/v2/me');
  if(!parts.length)return home();if(parts[0]=='browse')return browse(qs);if(parts[0]=='series')return series(parts[1]);if(parts[0]=='read')return reader(parts[1],qs);if(parts[0]=='help')return helpPage(parts[1]);if(parts[0]=='settings')return settingsPage(parts[1]||'server',parts[2])}
 catch(e){if(e!='auth')app.innerHTML=header()+`<main><p>${esc(e)}</p></main>`}}
</script><script src="/admin.js"></script></body></html>"##;
