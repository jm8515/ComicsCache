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
<link rel="stylesheet" href="/design-system/css/index.css">
<style>
/* All styling uses ComiDex tokens (src/design-system). No raw colours, fonts, radii or shadows. */
*{box-sizing:border-box}body{margin:0;background:var(--md-sys-color-surface);color:var(--md-sys-color-on-surface);font:var(--type-body)}
a{color:inherit;text-decoration:none}
header{position:sticky;top:0;z-index:5;display:flex;gap:var(--space-4);align-items:center;flex-wrap:wrap;padding:var(--space-4) var(--space-5);background:var(--surface-chrome);color:var(--text-inverse);border-bottom:var(--border-base) solid var(--border-ink)}
header b{font-family:var(--font-display);letter-spacing:var(--tracking-display);font-size:var(--text-2xl);font-weight:400;color:var(--accent-secondary);text-transform:uppercase}
header input,header select{flex:1;min-width:0;padding:var(--space-3) var(--space-4);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-card);color:var(--text-primary);font:var(--type-body)}
header select{flex:0 0 auto}
button,.btn{background:var(--surface-card);color:var(--text-primary);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-sm);padding:var(--space-2) var(--space-5);cursor:pointer;font-family:var(--font-display);letter-spacing:var(--tracking-display);font-size:var(--text-lg);text-transform:uppercase;box-shadow:var(--shadow-pop-sm);transition:transform var(--duration-fast) var(--ease-out),box-shadow var(--duration-fast) var(--ease-out)}
button:hover,.btn:hover{transform:translate(-2px,-2px);box-shadow:var(--shadow-pop)}
button.primary{background:var(--md-sys-color-primary);color:var(--md-sys-color-on-primary)}
main{padding:var(--space-7);max-width:var(--content-max);margin:auto}
h2{font:var(--type-h3);letter-spacing:var(--tracking-display);text-transform:uppercase;margin:var(--space-7) 0 var(--space-4)}
.row{display:flex;gap:var(--space-7);overflow-x:auto;padding:var(--space-2) var(--space-3) var(--space-5) var(--space-1)}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(var(--cover-w-sm),1fr));gap:var(--space-7)}
.card{display:block;min-width:var(--cover-w-sm);max-width:var(--cover-w-md)}.grid .card{max-width:none}
.card img{width:100%;aspect-ratio:var(--cover-ratio);object-fit:cover;border-radius:var(--radius-0);border:var(--border-base) solid var(--border-ink);box-shadow:var(--shadow-pop);background:var(--md-sys-color-tertiary-container);background-image:var(--halftone-ink);background-size:var(--halftone-size);display:block;transition:transform var(--duration-fast) var(--ease-out),box-shadow var(--duration-fast) var(--ease-out)}
.card:hover img{transform:translate(-2px,-2px) rotate(-1deg);box-shadow:var(--shadow-pop-lg)}
.card .t{font:var(--type-title);font-size:var(--text-sm);margin-top:var(--space-3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.card .s{font:var(--type-meta);color:var(--text-muted)}
.bar{height:var(--space-3);background:var(--surface-card);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-pill);margin-top:var(--space-2);overflow:hidden}.bar i{display:block;height:100%;background:var(--accent-secondary)}
.chips{display:flex;gap:var(--space-3);flex-wrap:wrap;margin:var(--space-3) 0}.chips a{padding:var(--space-2) var(--space-4);border-radius:var(--radius-pill);background:var(--surface-card);border:var(--border-thin) solid var(--border-ink);font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.chips a.on{background:var(--accent-secondary);color:var(--text-on-yellow)}.chips a:hover{background:var(--md-sys-color-secondary-container);color:var(--md-sys-color-on-secondary-container)}
.hero{display:flex;gap:var(--space-7);flex-wrap:wrap}.hero img{width:var(--cover-w-md);border:var(--border-base) solid var(--border-ink);box-shadow:var(--shadow-pop)}.muted{color:var(--text-muted)}
.login{max-width:360px;margin:12vh auto;background:var(--surface-card);padding:var(--space-7);border:var(--border-heavy) solid var(--border-ink);border-radius:var(--radius-sm);box-shadow:var(--shadow-pop-lg);display:flex;flex-direction:column;gap:var(--space-4)}
.login input{padding:var(--space-4);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-page);color:var(--text-primary);font:var(--type-body)}
#reader{position:fixed;inset:0;background:var(--reader-bg);color:var(--reader-text);z-index:10;display:flex;flex-direction:column}
#stage{flex:1;overflow:auto;display:flex;justify-content:center;align-items:flex-start;touch-action:pan-y}
#stage img{max-width:100%;max-height:100%;object-fit:contain;margin:auto;box-shadow:var(--shadow-reader)}#stage.webtoon{flex-direction:column;align-items:center}
#stage.webtoon img{max-height:none;width:min(100%,800px)}
#rtools{display:flex;gap:var(--space-3);align-items:center;padding:var(--space-3);background:var(--reader-surface);color:var(--reader-text);flex-wrap:wrap;font:var(--type-meta)}
#rtools button{background:var(--reader-surface-2);color:var(--reader-text);border-color:var(--reader-surface-2);box-shadow:none}
#rtools input[type=range]{flex:1;min-width:120px;accent-color:var(--accent-secondary)}
.epub{max-width:720px;margin:auto;padding:var(--space-6);font:var(--type-body);font-size:var(--text-lg);line-height:1.7;color:var(--reader-text);background:var(--reader-surface);min-height:100%}
.epub img{max-width:100%}.pager{display:flex;gap:var(--space-3);justify-content:center;margin:var(--space-5)}
header nav{display:flex;gap:var(--space-2);flex-wrap:wrap}header nav a{padding:var(--space-3) var(--space-4);border-radius:var(--radius-sm);font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
header nav a:hover{background:var(--md-sys-color-inverse-primary);color:var(--md-sys-color-inverse-on-surface)}
header nav a.on{background:var(--accent-secondary);color:var(--text-on-yellow)}
.tabs{display:flex;gap:var(--space-2);flex-wrap:wrap;margin:var(--space-3) 0 var(--space-5);border-bottom:var(--border-base) solid var(--border-ink)}
.tabs a{padding:var(--space-3) var(--space-5);border:var(--border-base) solid var(--border-ink);border-bottom:0;border-radius:var(--radius-md) var(--radius-md) 0 0;background:var(--surface-sunken);font-family:var(--font-display);letter-spacing:var(--tracking-display);font-size:var(--text-lg);text-transform:uppercase}
.tabs a.on{background:var(--accent-secondary);color:var(--text-on-yellow)}
.panel{background:var(--surface-card);border:var(--border-base) solid var(--border-ink);border-radius:var(--radius-sm);box-shadow:var(--shadow-pop);padding:var(--space-5);margin:var(--space-5) 0}
.frow{display:grid;grid-template-columns:minmax(140px,240px) 1fr;gap:var(--space-2) var(--space-5);align-items:start;padding:var(--space-3) 0;border-bottom:1px solid var(--border-soft)}
.frow label{padding-top:var(--space-3);font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.frow input:not([type=checkbox]),.frow select,.panel input:not([type=checkbox]),.panel select{width:100%;max-width:440px;padding:var(--space-3);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-page);color:var(--text-primary);font:var(--type-body)}
.frow input:focus,.panel input:focus,.panel select:focus{outline:var(--border-thin) solid var(--focus-ring);background:var(--md-sys-color-secondary-container)}
.frow input[type=number]{max-width:140px}.chk{display:flex;gap:var(--space-3);align-items:center;padding-top:var(--space-3)}
input[type=checkbox]{accent-color:var(--md-sys-color-primary)}
.item{display:flex;gap:var(--space-4);align-items:center;flex-wrap:wrap;padding:var(--space-4) 0;border-bottom:1px solid var(--border-soft)}.item .grow{flex:1;min-width:200px}
.acts{display:flex;gap:var(--space-3);flex-wrap:wrap;margin-top:var(--space-4)}
.helpbtn{color:var(--md-sys-color-on-tertiary-container);border:var(--border-thin) solid var(--border-ink);background:var(--md-sys-color-tertiary-container);border-radius:var(--radius-sm);padding:var(--space-3) var(--space-4);display:inline-block;font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.danger{color:var(--danger)}.ok{color:var(--success)}
.msg{margin:var(--space-3) 0;padding:var(--space-3) var(--space-4);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-sm);background:var(--md-sys-color-tertiary-container);color:var(--md-sys-color-on-tertiary-container)}
.msg.err{background:var(--md-sys-color-error-container);color:var(--md-sys-color-on-error-container)}
.help{display:grid;grid-template-columns:var(--sidebar-width) 1fr;gap:var(--space-6)}.help .toc a{display:block;padding:var(--space-3) var(--space-4);border-radius:var(--radius-sm)}
.help .toc a.on{background:var(--accent-secondary);color:var(--text-on-yellow)}.help .toc h4{margin:var(--space-5) 0 var(--space-2);color:var(--text-muted);font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.steps{counter-reset:s;list-style:none;padding:0}.steps li{counter-increment:s;position:relative;padding:0 0 var(--space-5) var(--space-9)}
.steps li:before{content:counter(s);position:absolute;left:0;top:0;width:28px;height:28px;border-radius:var(--radius-pill);background:var(--accent-secondary);color:var(--text-on-yellow);border:var(--border-thin) solid var(--border-ink);text-align:center;font-family:var(--font-display);line-height:24px}
.steps img{display:block;max-width:100%;margin-top:var(--space-3);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-sm)}
.cdx-theme{font:var(--type-label);color:var(--text-inverse);display:flex;gap:var(--space-2);align-items:center;text-transform:uppercase;letter-spacing:var(--tracking-label)}
@media(max-width:760px){.help{grid-template-columns:1fr}.frow{grid-template-columns:1fr}main{padding:var(--space-5)}}
</style>
<script type="module">
import {initTheme,setTheme,getTheme,THEMES} from '/design-system/theme.js';
initTheme();window.cdx={setTheme,getTheme,THEMES};window.dispatchEvent(new Event('cdx-ready'));
</script></head><body>
<div id="app"></div>
<script>
const $=s=>document.querySelector(s);const app=$('#app');let me=null;
async function api(p,o={}){const r=await fetch(p,Object.assign({credentials:'same-origin',headers:{'Content-Type':'application/json'}},o));if(r.status==401){location.hash='#/login';throw 'auth'}if(!r.ok){let e=await r.json().catch(()=>({error:r.statusText}));throw e.error}return r.status==204?null:r.json()}
const esc=s=>String(s??'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function header(q=''){const h=location.hash;const on=p=>h.startsWith(p)?'class=on':'';return `<header><a href="#/"><b>ComicCollect</b></a><input id=q placeholder="Search" value="${esc(q)}" onkeydown="if(event.key=='Enter')location.hash='#/browse?q='+encodeURIComponent(this.value)"><nav><a ${on('#/browse')} href="#/browse">Browse</a>${me&&me.is_admin?`<a ${on('#/settings')} href="#/settings">Settings</a>`:''}<a ${on('#/help')} href="#/help">Help</a><a href="javascript:logout()">Sign out</a></nav>${themePicker()}</header>`}
function themePicker(){const c=window.cdx;if(!c)return '';return `<label class=cdx-theme>Theme <select onchange="cdx.setTheme(this.value)">${c.THEMES.map(t=>`<option value="${t.id}" ${t.id==c.getTheme()?'selected':''}>${t.name}</option>`).join('')}</select></label>`}
window.addEventListener('cdx-ready',()=>{const h=document.querySelector('header');if(h&&!h.querySelector('.cdx-theme'))h.insertAdjacentHTML('beforeend',themePicker())});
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
 app.innerHTML=header(q)+`<main><div class=chips>${['','unread','in_progress','read'].map(v=>`<a href="${link({rs:v,page:0})}" ${v==rs?'class=on':''}>${v?v.replace('_',' '):'all'}</a>`).join('')}<span class=muted>${r.total} series</span></div>
 <div class=grid>${r.items.map(seriesCard).join('')}</div><div class=pager>${page>0?`<a class=btn href="${link({page:page-1})}">Previous</a>`:''}${page+1<r.pages?`<a class=btn href="${link({page:page+1})}">Next</a>`:''}</div></main>`}
async function series(id){const s=await api('/api/v2/series/'+id);const b=await api(`/api/v2/series/${id}/books`);
 app.innerHTML=header()+`<main><div class=hero><img src="/api/v2/series/${id}/thumbnail"><div style="flex:1;min-width:240px"><h2>${esc(s.name)} ${s.year?'('+s.year+')':''}</h2><div class=muted>${esc(s.publisher)} · ${s.book_count} books</div><p>${esc(s.summary)}</p>
 <div class=chips>${(s.genres||'').split(',').filter(x=>x.trim()).map(g=>`<a>${esc(g.trim())}</a>`).join('')}</div>
 <button onclick="api('/api/v2/series/${id}/read',{method:'POST'}).then(()=>route())">Mark read</button> <button onclick="api('/api/v2/series/${id}/unread',{method:'POST'}).then(()=>route())">Mark unread</button> <a class=btn href="/api/v2/series/${id}/download">Download</a></div></div>
 <h2>Books</h2><div class=grid>${b.items.map(bookCard).join('')}</div></main>`}
let R=null;
async function reader(id,qs){const c=await api('/api/v2/books/'+id);const b=c.book;
 if((b.format=='epub'||b.format=='mobi')&&b.is_text){return epub(c,+(qs.get('ch')||(c.progress?c.progress.page:0)))}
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

/// Serves the ComiDex design-system files the page loads (`/design-system/...`).
pub fn design_system(path: &str) -> Option<Reply> {
    let (ct, body) = match path {
        "css/index.css" => ("text/css; charset=utf-8", DS_INDEX_CSS),
        "css/tokens.css" => ("text/css; charset=utf-8", crate::design::TOKENS_CSS),
        "css/comidex.css" => ("text/css; charset=utf-8", DS_COMIDEX_CSS),
        "theme.js" => ("text/javascript; charset=utf-8", DS_THEME_JS),
        _ => return None,
    };
    Some(Reply::text(200, ct, body.to_string()).with_header("Cache-Control", "max-age=3600"))
}

const DS_INDEX_CSS: &str = include_str!("../design-system/css/index.css");
const DS_COMIDEX_CSS: &str = include_str!("../design-system/css/comidex.css");
const DS_THEME_JS: &str = include_str!("../design-system/theme.js");

#[cfg(test)]
mod tests {
    #[test]
    fn serves_the_design_system_and_no_raw_colours() {
        for f in ["css/index.css", "css/tokens.css", "css/comidex.css", "theme.js"] {
            assert!(super::design_system(f).is_some(), "{f}");
        }
        assert!(super::design_system("../Cargo.toml").is_none());
        let style = &super::PAGE[super::PAGE.find("<style>").unwrap()..super::PAGE.find("</style>").unwrap()];
        assert!(!style.contains('#') || !style.chars().collect::<Vec<_>>().windows(4).any(|w| w[0] == '#' && w[1..].iter().all(|c| c.is_ascii_hexdigit())), "raw hex colour in page CSS");
    }
}
