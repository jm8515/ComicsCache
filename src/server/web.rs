//! A small, dependency-free responsive web app (served at `/`): reading on phones and tablets, plus
//! every setting (in `admin.js`). Help links open the ComicsCache website (`crate::help`).

use super::Reply;

pub fn index() -> Reply {
    Reply::text(200, "text/html; charset=utf-8", PAGE.replace("__HELP_URL__", &crate::help::site_url()).replace("/*__MARKS__*/", &mark_colors()).replace("/*__THEME__*/", THEME_JS)).with_header("Cache-Control", "no-cache")
}

pub fn admin_js() -> Reply {
    Reply::text(200, "text/javascript; charset=utf-8", ADMIN_JS.to_string()).with_header("Cache-Control", "no-cache")
}

const ADMIN_JS: &str = include_str!("web_admin.js");

pub fn lists_js() -> Reply {
    Reply::text(200, "text/javascript; charset=utf-8", LISTS_JS.to_string()).with_header("Cache-Control", "no-cache")
}

const LISTS_JS: &str = include_str!("web_lists.js");

pub fn notes_js() -> Reply {
    Reply::text(200, "text/javascript; charset=utf-8", NOTES_JS.to_string()).with_header("Cache-Control", "no-cache")
}

const NOTES_JS: &str = include_str!("web_notes.js");

/// Goes into the page itself, so the page never shows in the wrong theme while a file loads.
const THEME_JS: &str = include_str!("web_theme.js");

/// Highlight colours as CSS variables, with the Light theme's values in every theme (see `annotations::COLORS`).
fn mark_colors() -> String {
    let vars: String = crate::annotations::color_values().iter().map(|(id, v)| format!("--mark-{id}:{v};")).collect();
    format!(":root{{{vars}}}")
}

const PAGE: &str = r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>ComicsCache</title>
<link rel="stylesheet" href="/design-system/css/index.css">
<style>
/* All styling uses ComiDex tokens (src/design-system). No raw colours, fonts, radii or shadows. */
/*__MARKS__*/
.c-yellow{--mark:var(--mark-yellow)}.c-blue{--mark:var(--mark-blue)}.c-pink{--mark:var(--mark-pink)}.c-green{--mark:var(--mark-green)}
mark{color:inherit;background:color-mix(in srgb,var(--mark) 30%,transparent);border-bottom:var(--border-thin) solid var(--mark);cursor:pointer}mark.noted{border-bottom-style:dashed}
.bmk{position:relative}.bmk::before{content:"";position:absolute;left:calc(var(--space-5) * -1);top:.3em;width:var(--space-3);height:1.2em;background:var(--accent-secondary);clip-path:polygon(0 0,100% 0,100% 100%,50% 70%,0 100%)}
#npop,#ntoast{position:fixed;z-index:20;background:var(--reader-surface-2);color:var(--reader-text);border:var(--border-thin) solid var(--reader-text-muted);border-radius:var(--radius-md);padding:var(--space-3);box-shadow:var(--shadow-pop);font:var(--type-body);max-width:min(340px,calc(100vw - var(--space-5)))}
#npop:has(textarea){width:320px}#npop .sw{display:flex;gap:var(--space-3);align-items:center;flex-wrap:wrap}#npop button.dot{width:var(--space-8);height:var(--space-8);padding:0;border-radius:var(--radius-pill);background:var(--mark);border-color:transparent;box-shadow:none}#npop button.dot.on{border-color:var(--reader-text)}
#npop textarea,#ndrawer textarea,.nitem textarea{display:block;width:100%;min-height:5em;margin:var(--space-3) 0;padding:var(--space-3);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-card);color:var(--text-primary);font:var(--type-body);resize:vertical}
#npop button:not(.dot),#ndrawer button{background:var(--reader-surface);color:var(--reader-text);border-color:var(--reader-text-muted);box-shadow:none;font-size:var(--text-base);padding:var(--space-1) var(--space-3)}
#ntoast{left:50%;bottom:var(--space-7);transform:translateX(-50%)}
#ndrawer{position:fixed;top:0;right:0;bottom:0;z-index:15;width:min(380px,100vw);overflow:auto;background:var(--reader-surface);color:var(--reader-text);border-left:var(--border-base) solid var(--reader-surface-2);padding:var(--space-5)}#ndrawer h3{margin:0;font:var(--type-title)}#ndrawer .muted{color:var(--reader-text-muted)}
.nhead{display:flex;justify-content:space-between;align-items:center;gap:var(--space-3)}.nitem{display:flex;gap:var(--space-4);padding:var(--space-4) 0;border-bottom:1px solid var(--border-soft)}.nitem .grow{flex:1;min-width:0;overflow-wrap:anywhere}#ndrawer .nitem{border-color:var(--reader-surface-2)}
.nitem blockquote{margin:var(--space-2) 0;padding-left:var(--space-4);border-left:var(--space-2) solid var(--mark,var(--border-soft));white-space:pre-line}.nitem p{margin:var(--space-2) 0;white-space:pre-line}.nitem .rc{flex:none}
.nsearch{padding:var(--space-3);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-card);color:var(--text-primary);font:var(--type-body);flex:1;min-width:220px;max-width:440px}
*{box-sizing:border-box}body{margin:0;background:var(--md-sys-color-surface);color:var(--md-sys-color-on-surface);font:var(--type-body)}
a{color:inherit;text-decoration:none}
header{position:sticky;top:0;z-index:5;display:flex;gap:var(--space-4);align-items:center;flex-wrap:wrap;padding:var(--space-4) var(--space-5);background:var(--surface-chrome);color:var(--paper-50);border-bottom:var(--border-base) solid var(--border-ink)}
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
.hero{font:var(--type-body);align-items:flex-start;display:flex;gap:var(--space-7);flex-wrap:wrap}.hero img{width:var(--cover-w-md);border:var(--border-base) solid var(--border-ink);box-shadow:var(--shadow-pop)}.muted{color:var(--text-muted)}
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
#reader.bare #rtools{display:none}#stage.two img{margin:auto 0}#stage.two img:first-child{margin-left:auto}#stage.two img:last-child{margin-right:auto}
#ebook{flex:1;position:relative;overflow:hidden;background:var(--reader-surface);touch-action:pan-y}
#ecols{position:absolute;top:var(--space-7);bottom:var(--space-7);left:var(--space-7);right:var(--space-7);column-gap:var(--space-9);column-fill:auto;font:var(--type-body);font-size:var(--text-lg);line-height:1.7;color:var(--reader-text);transition:transform var(--duration-fast) var(--ease-out)}
#ecols img{display:block;max-width:100%;max-height:var(--colh,80vh);object-fit:contain;margin:0 auto;break-inside:avoid}#ecols h1,#ecols h2,#ecols h3,#ecols h4{break-after:avoid}#ecols p{orphans:2;widows:2;margin-top:0}#eend{height:1px}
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
.secret{position:relative;display:block;max-width:440px}.frow .secret input:not([type=checkbox]),.panel .secret input:not([type=checkbox]){max-width:none;padding-right:calc(var(--space-3) * 2 + 1.25em)}
.secret .reveal{position:absolute;top:50%;right:var(--space-2);transform:translateY(-50%);display:flex;align-items:center;padding:var(--space-1);border:0;background:none;box-shadow:none;color:var(--text-muted);font-size:1.1em;cursor:pointer;border-radius:var(--radius-sm)}
.secret .reveal:hover,.secret .reveal[aria-pressed=true]{color:var(--text-primary);transform:translateY(-50%);box-shadow:none}.secret .reveal:focus-visible{outline:var(--border-thin) solid var(--focus-ring)}
.frow input[type=number]{max-width:140px}.chk{display:flex;gap:var(--space-3);align-items:center;padding-top:var(--space-3)}
input[type=checkbox]{accent-color:var(--md-sys-color-primary)}
.item{display:flex;gap:var(--space-4);align-items:center;flex-wrap:wrap;padding:var(--space-4) 0;border-bottom:1px solid var(--border-soft)}.item .grow{flex:1;min-width:200px}
.acts{display:flex;gap:var(--space-3);flex-wrap:wrap;margin-top:var(--space-4)}
.helpbtn{color:var(--md-sys-color-on-tertiary-container);border:var(--border-thin) solid var(--border-ink);background:var(--md-sys-color-tertiary-container);border-radius:var(--radius-sm);padding:var(--space-3) var(--space-4);display:inline-block;font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.danger{color:var(--danger)}.ok{color:var(--success)}
table.rl{width:100%;border-collapse:collapse;font:var(--type-body)}table.rl th{text-align:left;font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase;padding:var(--space-3);border-bottom:var(--border-base) solid var(--border-ink)}
table.rl td{padding:var(--space-3);border-bottom:1px solid var(--border-soft);vertical-align:middle}table.found{width:100%;border-collapse:collapse}table.found td{padding:var(--space-2) var(--space-3);border-bottom:1px solid var(--border-soft);word-break:break-word}
.mos{display:block;overflow:hidden;aspect-ratio:var(--cover-ratio);border:var(--border-base) solid var(--border-ink);box-shadow:var(--shadow-pop);background:var(--md-sys-color-tertiary-container);background-image:var(--halftone-ink);background-size:var(--halftone-size);transition:transform var(--duration-fast) var(--ease-out),box-shadow var(--duration-fast) var(--ease-out)}
.mos.four{display:grid;grid-template:repeat(2,minmax(0,1fr))/repeat(2,minmax(0,1fr));gap:var(--border-thin);background:var(--border-ink)}
.mos img,.card .mos img{display:block;width:100%;height:100%;min-height:0;object-fit:cover;border:0;box-shadow:none;aspect-ratio:auto;transform:none}
.card:hover .mos{transform:translate(-2px,-2px) rotate(-1deg);box-shadow:var(--shadow-pop-lg)}.lhead{display:flex;gap:var(--space-7);align-items:flex-start;margin:var(--space-5) 0}.lhead .mos{width:var(--cover-w-md);flex:none}.lhead h2{margin:0 0 var(--space-3)}.lhead p{margin:0 0 var(--space-3)}.acts+.grid{margin-top:var(--space-5)}
.rc{display:block;width:var(--space-11);aspect-ratio:var(--cover-ratio);border:var(--border-thin) solid var(--border-ink);background:var(--md-sys-color-tertiary-container);background-image:var(--halftone-ink);background-size:var(--halftone-size)}.rc img{display:block;width:100%;height:100%;object-fit:cover}
@media(max-width:600px){.lhead{gap:var(--space-5)}.lhead .mos{width:var(--cover-w-sm)}table.rl td,table.rl th{padding:var(--space-2)}table.rl .yr{display:none}}
.tag{display:inline-block;white-space:nowrap;padding:var(--space-1) var(--space-3);border-radius:var(--radius-pill);border:var(--border-thin) solid var(--border-ink);font:var(--type-label);letter-spacing:var(--tracking-label);text-transform:uppercase}
.tag{background:var(--surface-card)}.tag.own{color:var(--success)}.tag.miss{color:var(--danger)}
.msg{margin:var(--space-3) 0;padding:var(--space-3) var(--space-4);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-sm);background:var(--md-sys-color-tertiary-container);color:var(--md-sys-color-on-tertiary-container)}
.msg.err{background:var(--md-sys-color-error-container);color:var(--md-sys-color-on-error-container)}
.cdx-theme,.cdx-theme label{font:var(--type-label);color:var(--paper-50);display:flex;gap:var(--space-2);align-items:center;text-transform:uppercase;letter-spacing:var(--tracking-label)}
.cdx-theme select{padding:var(--space-2) var(--space-3);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-card);color:var(--text-primary);font:var(--type-body);text-transform:none;letter-spacing:normal}
.cdx-theme{position:relative}.cdx-auto summary{list-style:none;cursor:pointer;display:flex;padding:var(--space-2);border:var(--border-thin) solid transparent;border-radius:var(--radius-sm);font-size:var(--text-lg)}.cdx-auto summary::-webkit-details-marker{display:none}
.cdx-auto summary:hover,.cdx-auto[open] summary{background:var(--accent-secondary);color:var(--text-on-yellow)}
.cdx-auto div{position:absolute;left:0;right:0;top:calc(100% + var(--space-3));z-index:20;display:grid;gap:var(--space-3);padding:var(--space-4);background:var(--surface-card);border:var(--border-base) solid var(--border-ink);border-radius:var(--radius-sm);box-shadow:var(--shadow-pop)}
.cdx-auto div label{color:var(--text-primary);flex-direction:column;align-items:stretch;gap:var(--space-1)}
option{background:var(--surface-card);color:var(--text-primary)}option:checked{background:var(--accent-secondary);color:var(--text-on-yellow)}
.hhead{display:flex;gap:var(--space-4);align-items:center;flex-wrap:wrap;justify-content:space-between}.hhead h1{font:var(--type-h2);letter-spacing:var(--tracking-display);text-transform:uppercase;margin:var(--space-5) 0 0}
.hacts{display:flex;gap:var(--space-3);align-items:center;flex-wrap:wrap}.hacts select,.wtools select{padding:var(--space-2) var(--space-3);border-radius:var(--radius-sm);border:var(--border-thin) solid var(--border-ink);background:var(--surface-card);color:var(--text-primary);font:var(--type-meta)}
.hgrid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));grid-auto-rows:calc(var(--cover-w-sm) * 1.5 + var(--space-12) + var(--space-9));grid-auto-flow:dense;gap:var(--space-7);margin-top:var(--space-5)}
.w{background:var(--surface-card);border:var(--border-base) solid var(--border-ink);border-radius:var(--radius-sm);box-shadow:var(--shadow-pop);padding:var(--space-5);display:flex;flex-direction:column;min-width:0;min-height:0;overflow:hidden}
.w.small{grid-column:span 1}.w.medium{grid-column:span 2}.w.large{grid-column:span 2;grid-row:span 2}.w.wide{grid-column:1/-1}
.hgrid.editing .w{border-color:var(--md-sys-color-primary)}
.wh{display:flex;flex-direction:column;gap:var(--space-2);margin-bottom:var(--space-3)}.wh h3{font:var(--type-title);margin:0;max-width:100%;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;min-width:0}
.wtools{display:flex;gap:var(--space-2);align-items:center;flex-wrap:wrap}.wtools select{max-width:12em}.wtools button{padding:var(--space-1) var(--space-3);font-size:var(--text-base);box-shadow:none}
.wb{flex:1;min-height:0;overflow:auto}.wb .row{padding-bottom:var(--space-3)}.wb .card{min-width:var(--cover-w-sm);width:var(--cover-w-sm)}
.cgrid{display:grid;grid-template-columns:repeat(auto-fill,minmax(var(--cover-w-sm),1fr));gap:var(--space-5)}.cgrid .card{width:auto}
.big{font-family:var(--font-display);font-size:var(--text-4xl);color:var(--md-sys-color-primary);line-height:1.1}.bign{font-family:var(--font-display);font-size:var(--text-2xl);color:var(--md-sys-color-primary)}
.tiles{display:grid;grid-template-columns:repeat(3,1fr);gap:var(--space-4)}.tiles.wide{grid-template-columns:repeat(9,1fr)}
.lrow{display:flex;justify-content:space-between;gap:var(--space-3);padding:var(--space-2) var(--space-2);border-bottom:1px solid var(--border-soft);font:var(--type-body);font-size:var(--text-sm)}.lrow span:first-child{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.lrow[href]:hover{background:var(--surface-sunken)}
.lcols.wide{columns:3;column-gap:var(--space-7)}.lcols.wide .lrow{break-inside:avoid}
.prow{display:grid;grid-template-columns:minmax(0,8em) 1fr;gap:var(--space-2) var(--space-3);align-items:center;padding:var(--space-2) 0;font:var(--type-body);font-size:var(--text-sm)}.prow small{grid-column:2}.prow:hover{background:var(--surface-sunken)}
.pbar{display:flex;gap:var(--space-2);align-items:center}.pbar i,.pcol i{display:block;background:var(--md-sys-color-primary);border:var(--border-thin) solid var(--border-ink);border-radius:var(--radius-sm)}.pbar i{height:var(--space-5)}
.pcols{display:flex;gap:var(--space-3);align-items:stretch;height:100%}.pcol{flex:1;min-width:0;display:flex;flex-direction:column;align-items:center;justify-content:flex-end;text-align:center;font:var(--type-meta)}.pbw{flex:1;min-height:0;width:100%;display:flex;flex-direction:column;justify-content:flex-end;align-items:center}.pcol i{width:min(60%,var(--space-11));min-height:var(--space-1)}.pcol span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:100%}.pcol:hover i{background:var(--accent-secondary)}
@media(max-width:1100px){.hgrid{grid-template-columns:repeat(2,minmax(0,1fr))}.tiles.wide{grid-template-columns:repeat(3,1fr)}.lcols.wide{columns:2}}
@media(max-width:600px){.hgrid{grid-template-columns:1fr}.w.medium,.w.large{grid-column:span 1}.lcols.wide{columns:1}}
@media(max-width:760px){.frow{grid-template-columns:1fr}main{padding:var(--space-5)}}
</style>
<script type="module" blocking="render">
/*__THEME__*/
</script></head><body>
<div id="app"></div>
<script>
const $=s=>document.querySelector(s);const app=$('#app');let me=null;
async function api(p,o={}){const r=await fetch(p,Object.assign({credentials:'same-origin',headers:{'Content-Type':'application/json'}},o));if(r.status==401){location.hash='#/login';throw 'auth'}if(!r.ok){let e=await r.json().catch(()=>({error:r.statusText}));throw e.error}return r.status==204?null:r.json()}
const esc=s=>String(s??'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const HELP_URL='__HELP_URL__';function helpUrl(id){return HELP_URL+'/wiki/'+(id&&id!='overview'?id.replace(/_/g,'-')+'/':'')}
function header(q=''){const h=location.hash;const on=p=>h.startsWith(p)?'class=on':'';return `<header><a href="#/"><b>ComicsCache</b></a><input id=q placeholder="Search" value="${esc(q)}" onkeydown="if(event.key=='Enter')location.hash='#/browse?q='+encodeURIComponent(this.value)"><nav><a ${on('#/browse')} href="#/browse">Browse</a><a ${on('#/collections')} href="#/collections">Collections</a><a ${on('#/lists')} href="#/lists">Read lists</a><a ${on('#/notes')} href="#/notes">Bookmarks</a>${me&&me.is_admin?`<a ${on('#/settings')} href="#/settings">Settings</a>`:''}<a href="${helpUrl()}" target=_blank rel=noopener>Help ↗</a><a href="javascript:logout()">Sign out</a></nav>${themePicker()}</header>`}
function themePicker(){return window.cdx?cdx.picker():''}
window.addEventListener('cdx-ready',()=>{const h=document.querySelector('header');if(h&&!h.querySelector('.cdx-theme'))h.insertAdjacentHTML('beforeend',themePicker())});
function bookCard(c){const b=c.book,p=c.progress;const pct=p?(p.completed?100:Math.round(100*(p.page+1)/Math.max(1,b.page_count))):0;
 return `<a class=card href="#/read/${b.id}"><img loading=lazy src="/api/v2/books/${b.id}/thumbnail"><div class=t>${esc(c.series_name)}</div><div class=s>${esc(b.number?'#'+b.number:'')} ${esc(b.title)}</div>${p?`<div class=bar><i style="width:${pct}%"></i></div>`:''}</a>`}
function seriesCard(c){const s=c.series;return `<a class=card href="#/series/${s.id}"><img loading=lazy src="/api/v2/series/${s.id}/thumbnail"><div class=t>${esc(s.name)}</div><div class=s>${s.book_count} books${c.read_count? ' · '+c.read_count+' read':''}</div></a>`}
async function logout(){await fetch('/api/v2/logout',{method:'POST'});location.hash='#/login'}
function loginView(){app.innerHTML=`<form class=login onsubmit="doLogin(event)"><h2>Sign in to ComicsCache</h2><input id=u placeholder="Username" autocomplete=username><input id=p type=password placeholder="Password" autocomplete=current-password><label><input type=checkbox id=rm> Remember me</label><button class=primary>Sign in</button><a class=btn href="/auth/oidc/login" style="text-align:center">Single sign-on</a><div id=err class=muted></div></form>`}
async function doLogin(e){e.preventDefault();try{await api('/api/v2/login',{method:'POST',body:JSON.stringify({username:$('#u').value,password:$('#p').value,remember:$('#rm').checked})});location.hash='#/'}catch(x){$('#err').textContent=x}}
// Home: 2 to 12 widgets the user picks, sizes and orders (Customize). Layout and data come from /api/v2/home.
let HOME=null,HEDIT=false,HDATA={};
const T=(k)=>{const c=HOME&&HOME.catalog;if(!c)return k;const f=c.kinds.find(x=>x.id==k);return f?f.title:k};
async function home(){const [h,libs]=await Promise.all([api('/api/v2/home'),api('/api/v2/libraries')]);HOME=h;HDATA={};
 app.innerHTML=header()+`<main><div class=hhead><h1>Welcome back${me?', '+esc(me.username):''}</h1><div class=hacts id=hacts></div></div>
 <div class=chips>${libs.map(l=>`<a href="#/browse?lib=${l.id}">${esc(l.name)}</a>`).join('')}</div><div id=hgrid class=hgrid></div></main>`;drawHome()}
function drawHome(){const L=HOME.layout.widgets,c=HOME.catalog;
 $('#hacts').innerHTML=HEDIT?`<span class=muted>${L.length} / ${c.max} widgets (${c.min} to ${c.max})</span>
  <select id=hadd onchange="addWidget(this.value)" ${L.length>=c.max?'disabled':''}><option value="">+ Add widget</option>${c.kinds.map(k=>`<option value="${k.id}">${esc(k.title)}</option>`).join('')}</select>
  <a class=btn href="${helpUrl('home-page')}" target=_blank rel=noopener>Help ↗</a><button onclick="resetHome()">Reset to default</button><button class=primary onclick="HEDIT=false;drawHome()">Done</button>`:`<button onclick="HEDIT=true;drawHome()">✎ Customize</button>`;
 $('#hgrid').classList.toggle('editing',HEDIT);
 $('#hgrid').innerHTML=L.map((w,i)=>`<section class="w ${w.size}"><div class=wh><h3 id=wt${i}>${esc(T(w.kind))}</h3>${HEDIT?wtools(w,i,L.length):''}</div><div class=wb id=wb${i}><span class=muted>…</span></div></section>`).join('');
 L.forEach((w,i)=>fillWidget(w,i))}
function wtools(w,i,n){const c=HOME.catalog;
 return `<div class=wtools><button title="Move earlier" ${i?'':'disabled'} onclick="moveWidget(${i},-1)">◀</button><button title="Move later" ${i<n-1?'':'disabled'} onclick="moveWidget(${i},1)">▶</button>
 ${c.kinds.find(k=>k.id==w.kind).has_target?`<select id=wtg${i} onchange="setWidget(${i},'target',this.value?+this.value:null)"><option value="">All</option></select>`:''}
 <select onchange="setWidget(${i},'size',this.value)">${Object.entries(c.sizes).map(([k,v])=>`<option value="${k}" ${k==w.size?'selected':''}>${esc(v)}</option>`).join('')}</select>
 <button title="Remove" ${n>c.min?'':'disabled'} onclick="removeWidget(${i})">✕</button></div>`}
async function saveHome(){try{const r=await api('/api/v2/home',{method:'PUT',body:JSON.stringify(HOME.layout)});HOME.layout=r.layout}catch(e){HOME=await api("/api/v2/home");drawHome();$("#hacts").insertAdjacentHTML("afterbegin",`<span class="msg err">${esc(e)}</span>`);return}drawHome()}
function addWidget(k){if(!k)return;const d=HOME.catalog.kinds.find(x=>x.id==k);HOME.layout.widgets.push({kind:k,size:d.default_size});saveHome()}
function moveWidget(i,by){const L=HOME.layout.widgets,j=i+by;if(j<0||j>=L.length)return;[L[i],L[j]]=[L[j],L[i]];saveHome()}
function setWidget(i,k,v){const w=HOME.layout.widgets[i];if(v===null)delete w[k];else w[k]=v;saveHome()}
function removeWidget(i){HOME.layout.widgets.splice(i,1);saveHome()}
async function resetHome(){const r=await api('/api/v2/home',{method:'DELETE'});HOME.layout=r.layout;drawHome()}
async function fillWidget(w,i){const key=w.kind+':'+(w.target??'');
 if(!HDATA[key])HDATA[key]=api(`/api/v2/home/widgets/${w.kind}${w.target!=null?'?target='+w.target:''}`);
 let d;try{d=await HDATA[key]}catch(e){$('#wb'+i).innerHTML=`<span class=danger>${esc(e)}</span>`;return}
 const el=$('#wb'+i);if(!el)return;
 if(HEDIT&&$('#wtg'+i)){api(`/api/v2/home/widgets/${w.kind}/targets`).then(ts=>{const s=$('#wtg'+i);if(s)s.innerHTML=`<option value="">All</option>`+ts.map(t=>`<option value="${t.id}" ${t.id==w.target?'selected':''}>${esc(t.name)} (${t.count})</option>`).join('')})}
 if(d.name)$('#wt'+i).textContent=d.name;
 if(w.size=='small'&&(d.books||d.series))$('#wt'+i).textContent+=' · '+(d.total??(d.books||d.series).length)
 el.innerHTML=renderWidget(w,d)}
const big=(n,cap)=>`<div class=big>${esc(n)}</div><div class=muted>${esc(cap)}</div>`;
const lrow=(l,r,href,cls='')=>`<a class=lrow ${href?`href="${href}"`:''}><span>${esc(l)}</span><span class="muted ${cls}">${esc(r)}</span></a>`;
const nothing='<p class=muted>Nothing here yet</p>';
function covers(items,f,size){if(!items.length)return nothing;return `<div class="${size=='large'?'cgrid':'row'}">${items.map(f).join('')}</div>`}
function renderWidget(w,d){const s=w.size;if(d.admin_only)return '<p class=muted>Only admins can see this widget.</p>';
 switch(w.kind){
 case 'keep_reading':case 'on_deck':case 'recent_books':return covers(d.books,bookCard,s);
 case 'recent_series':return covers(d.series,seriesCard,s);
 case 'collections':case 'read_lists':{if(d.series)return covers(d.series,seriesCard,s);if(d.books)return covers(d.books,bookCard,s);
  const unit=w.kind=='collections'?'series':'books',href=x=>w.kind=='collections'?`#/collections/${x.id}`:`#/lists/${x.id}`;
  if(!d.lists.length)return nothing;const rows=d.lists.map(x=>lrow(x.name,`${x.series_count??x.book_count} ${unit}`,href(x)));
  return s=='small'?big(d.lists.length,T(w.kind).toLowerCase())+rows.slice(0,3).join(''):`<div class="lcols ${s}">${rows.join('')}</div>`}
 case 'library_stats':{const L=d.library,R=d.reading;const tiles=[[L.books,'books'],[L.series,'series'],[R.read,'read'],[R.in_progress,'in progress'],[L.wanted,'wanted'],[hsize(L.bytes),'on disk'],[L.pages,'pages'],[L.watched,'watched'],[L.libraries,'libraries']];
  if(s=='small')return big(L.books,`books · ${L.series} series`)+`<p class=muted>${R.read} read · ${R.in_progress} in progress</p>`;
  return `<div class="tiles ${s}">${tiles.slice(0,d.full?(s=='medium'?6:9):4).map(([v,c])=>`<div><div class=bign>${esc(v)}</div><div class=muted>${c}</div></div>`).join('')}</div>`}
 case 'publishers':{const P=d.publishers;if(!P.length)return nothing;const max=Math.max(1,...P.map(p=>p.series)),nm=p=>p.name||'Unknown',href=p=>`#/browse?pub=${encodeURIComponent(p.name)}`;
  const tip=p=>`${nm(p)}: ${p.series} series · ${p.books} issues · ${p.characters} characters`;
  if(s=='small')return big(P.length,'publishers')+`<p class=muted>Top: ${esc(nm(P[0]))} (${P[0].series} series)<br>${P[0].books} issues · ${P[0].characters} characters</p>`;
  if(s=='wide')return `<div class=pcols>${P.slice(0,12).map(p=>`<a class=pcol href="${href(p)}" title="${esc(tip(p))}"><div class=pbw><b>${p.series}</b><i style="height:calc((100% - 1.5em) * ${(p.series/max).toFixed(3)})"></i></div><span>${esc(nm(p))}</span><small class=muted>${p.books} issues<br>${p.characters} characters</small></a>`).join('')}</div>`;
  return P.slice(0,s=='large'?8:4).map(p=>`<a class=prow href="${href(p)}" title="${esc(tip(p))}"><span>${esc(nm(p))}</span><span class=pbar><i style="width:${Math.max(2,Math.round(100*p.series/max))}%"></i><b>${p.series}</b></span>${s=='large'?`<small class=muted>${p.series} series · ${p.books} issues · ${p.characters} characters</small>`:''}</a>`).join('')}
 case 'this_week':case 'next_week':{const R=d.releases;
  if(!R.length)return `<p class=muted>No releases fetched for the week of ${esc(d.week)} yet.</p>${me&&me.is_admin?`<button onclick="api('/api/v2/pull-list/refresh?week=${d.week}',{method:'POST'}).then(()=>this.textContent='Fetching…')">Fetch releases</button>`:''}`;
  const row=r=>lrow(`${r.series_name}${r.number?' #'+r.number:''}`,r.issue_status||r.store_date,r.series_id?`#/series/${r.series_id}`:'',r.issue_status=='Wanted'?'danger':'');
  if(s=='small')return big(R.length,'releases')+`<p class=muted>${d.on_watchlist} on your watchlist</p>`+R.filter(r=>r.series_id).slice(0,2).map(row).join('');
  return `<p class=muted>${R.length} releases · ${d.on_watchlist} on your watchlist · week of ${esc(d.week)}</p><div class="lcols ${s}">${R.map(row).join('')}</div>`}
 case 'wanted':{const I=d.issues;if(!I.length)return nothing;const row=x=>lrow(`${x.series_name} #${x.issue.number}`,x.issue.store_date||x.issue.cover_date,`#/series/${x.issue.series_id}`);
  if(s=='small')return big(d.total,'wanted')+I.slice(0,2).map(row).join('');return `<div class="lcols ${s}">${I.map(row).join('')}</div>`}
 }return ''}
function hsize(b){const u=['B','KB','MB','GB','TB'];let i=0;while(b>=1000&&i<4){b/=1000;i++}return (i?b.toFixed(1):b)+' '+u[i]}
async function browse(qs){const q=qs.get('q')||'',lib=qs.get('lib')||'',page=+(qs.get('page')||0),rs=qs.get('rs')||'',pub=qs.get('pub')||'',col=qs.get('col')||'';
 const r=await api(`/api/v2/series?q=${encodeURIComponent(q)}&library_id=${lib}&read_status=${rs}&publisher=${encodeURIComponent(pub)}&collection_id=${col}&page=${page}&size=60`);
 const link=(o)=>{const n=new URLSearchParams(qs);for(const k in o)n.set(k,o[k]);return '#/browse?'+n};
 app.innerHTML=header(q)+`<main><div class=chips>${['','unread','in_progress','read'].map(v=>`<a href="${link({rs:v,page:0})}" ${v==rs?'class=on':''}>${v?v.replace('_',' '):'all'}</a>`).join('')}<span class=muted>${r.total} series${pub?' · '+esc(pub):''}</span></div>
 <div class=grid>${r.items.map(seriesCard).join('')}</div><div class=pager>${page>0?`<a class=btn href="${link({page:page-1})}">Previous</a>`:''}${page+1<r.pages?`<a class=btn href="${link({page:page+1})}">Next</a>`:''}</div></main>`}
async function series(id){const s=await api('/api/v2/series/'+id);const b=await api(`/api/v2/series/${id}/books`);
 app.innerHTML=header()+`<main><div class=hero><img src="/api/v2/series/${id}/thumbnail"><div style="flex:1;min-width:240px"><h2>${esc(s.name)} ${s.year?'('+s.year+')':''}</h2><div class=muted>${esc(s.publisher)} · ${s.book_count} books</div><p>${esc(s.summary)}</p>
 <div class=chips>${(s.genres||'').split(',').filter(x=>x.trim()).map(g=>`<a>${esc(g.trim())}</a>`).join('')}</div>
 <button onclick="api('/api/v2/series/${id}/read',{method:'POST'}).then(()=>route())">Mark read</button> <button onclick="api('/api/v2/series/${id}/unread',{method:'POST'}).then(()=>route())">Mark unread</button> <a class=btn href="/api/v2/series/${id}/download">Download</a></div></div>
 <h2>Books</h2><div class=grid>${b.items.map(bookCard).join('')}</div></main>`}
let R=null,E=null,N=null,bareOn=false;
// Full screen and book layouts. "Book" shows two pages side by side when the screen is wider than tall.
const fsEl=document.documentElement,fsOK=!!(fsEl.requestFullscreen||fsEl.webkitRequestFullscreen);
const isFs=()=>!!(document.fullscreenElement||document.webkitFullscreenElement);
function fullscreen(on){if(!fsOK)return;on=on===undefined?!isFs():on;const p=on&&!isFs()?(fsEl.requestFullscreen||fsEl.webkitRequestFullscreen).call(fsEl):!on&&isFs()?(document.exitFullscreen||document.webkitExitFullscreen).call(document):null;if(p&&p.catch)p.catch(()=>{})}
const fsBtn=()=>fsOK?`<button class=fsb onclick="fullscreen()" title="Full screen (F)">${isFs()?'Exit full screen':'Full screen'}</button>`:'';
function fsLabel(){document.querySelectorAll('.fsb').forEach(b=>b.textContent=isFs()?'Exit full screen':'Full screen')}
document.addEventListener('fullscreenchange',fsLabel);document.addEventListener('webkitfullscreenchange',fsLabel);
const tablet=()=>matchMedia('(pointer:coarse)').matches&&Math.min(screen.width,screen.height)>=600;
const landscape=()=>innerWidth>innerHeight;
function bare(){bareOn=!bareOn;const r=$('#reader');if(r)r.classList.toggle('bare',bareOn);if(E)elayout(true)}
function swipe(el,turn){let x0=null,y0=0;el.addEventListener('touchstart',e=>{if(e.touches.length==1){x0=e.touches[0].clientX;y0=e.touches[0].clientY}else x0=null},{passive:true});
 el.addEventListener('touchend',e=>{if(x0===null)return;const t=e.changedTouches[0],dx=t.clientX-x0,dy=t.clientY-y0;x0=null;if(Math.abs(dx)>60&&Math.abs(dx)>Math.abs(dy)*1.5){el.dataset.swiped=Date.now();turn(dx<0)}},{passive:true})}
const swiped=el=>Date.now()-(+el.dataset.swiped||0)<400;
addEventListener('resize',()=>{if(R&&R.mode!='webtoon')draw();if(E)elayout(true)});
async function reader(id,qs){const c=await api('/api/v2/books/'+id);const b=c.book;closeNotes();
 if((b.format=='epub'||b.format=='mobi')&&b.is_text){return epub(c,+(qs.get('ch')||(c.progress?c.progress.page:0)),qs.get('at'),+qs.get('mark'))}
 E=null;await loadNotes(b);const dirKey='dir-'+b.series_id;R={b,page:Math.max(0,Math.min(qs.get('page')!=null?+qs.get('page')||0:c.progress&&!c.progress.completed?c.progress.page:0,b.page_count-1)),mode:localStorage.mode||(tablet()?'book':'single'),rtl:localStorage[dirKey]=='rtl',wide:{},seen:{}};
 app.innerHTML=`<div id=reader class="${bareOn?'bare':''}"><div id=rtools><a class=btn href="#/series/${b.series_id}">✕</a><span>${esc(c.series_name)} ${esc(b.number?'#'+b.number:'')}</span>
 <input type=range id=slider min=0 max=${b.page_count-1} oninput="go(+this.value)"><span id=pn></span>
 <select id=mode onchange="localStorage.mode=this.value;R.mode=this.value;draw()"><option value=single>Single</option><option value=double>Double</option><option value=book>Book (two pages in landscape)</option><option value=webtoon>Webtoon</option></select>
 <button onclick="R.rtl=!R.rtl;localStorage['${dirKey}']=R.rtl?'rtl':'ltr';draw()" id=dirb></button>${noteBtns()}${fsBtn()}</div><div id=stage></div></div>`;
 $('#mode').value=R.mode;const st=$('#stage');
 st.onclick=e=>{if(swiped(st))return;const x=e.clientX/innerWidth;if(R.mode=='webtoon'||(x>1/3&&x<2/3))return bare();turn((x>=2/3)!=R.rtl)};
 swipe(st,next=>{if(R.mode!='webtoon')turn(next!=R.rtl)});
 document.onkeydown=e=>{if(!R)return;if(e.key=='ArrowRight')turn(!R.rtl);if(e.key=='ArrowLeft')turn(R.rtl);if(e.key=='f'||e.key=='F')fullscreen();if(e.key=='Escape'&&!isFs())location.hash='#/series/'+b.series_id;if(e.key=='b'||e.key=='B')toggleBookmark()};draw();if(R.mode=='webtoon'&&qs.get('page')!=null)showPage(R.page)}
// Two pages side by side in Double mode, and in Book mode while the screen is landscape. The cover and
// wide (already double-page) pictures are shown alone, so left and right pages stay paired like a book.
const two=()=>R.mode=='double'||(R.mode=='book'&&landscape());
function spread(p){return R.mode!='webtoon'&&two()&&p>0&&p+1<R.b.page_count&&!R.wide[p]&&!R.wide[p+1]?[p,p+1]:[p]}
function turn(forward){if(!R||R.mode=='webtoon')return;if(forward){const n=R.page+spread(R.page).length;if(n<R.b.page_count)go(n)}
 else if(R.page>0){const prev=R.page-1;go(prev>1&&spread(prev-1).length==2?prev-1:prev)}}
function go(p){if(!R)return;p=Math.max(0,Math.min(R.b.page_count-1,p));R.page=p;draw();save()}
let saveT=null;function save(){clearTimeout(saveT);const id=R.b.id,page=R.page,done=R.page+spread(R.page).length>=R.b.page_count;saveT=setTimeout(()=>api(`/api/v2/books/${id}/progress`,{method:'PUT',body:JSON.stringify({page,completed:done,device:'web'})}),400)}
const pageUrl=n=>`/api/v2/books/${R.b.id}/pages/${n}`;
const img=n=>`<img data-n=${n} src="${pageUrl(n)}" onload="seen(this)">`;
// Remembers which pages are wide, and lays the spread out again when that changes what is shown.
function seen(i){if(!R)return;const n=+i.dataset.n,w=i.naturalWidth>i.naturalHeight;R.seen[n]=1;if(!!R.wide[n]!=w){const before=spread(R.page).join();R.wide[n]=w;if(spread(R.page).join()!=before)draw()}}
function prefetch(){for(let n=R.page+1;n<Math.min(R.b.page_count,R.page+5);n++){if(R.seen[n])continue;R.seen[n]=1;const im=new Image();im.dataset.n=n;im.onload=()=>seen(im);im.src=pageUrl(n)}}
function draw(){const st=$('#stage');if(!st)return;noteTools();const sh=spread(R.page);$('#slider').value=R.page;$('#pn').textContent=(sh.length==2?(R.page+1)+'-'+(R.page+2):(R.page+1))+' / '+R.b.page_count;$('#dirb').textContent=R.rtl?'Right to left':'Left to right';
 st.className=R.mode=='webtoon'?'webtoon':sh.length==2?'two':'';st.style.flexDirection='';
 if(R.mode=='webtoon'){if(!st.dataset.full){st.innerHTML=[...Array(R.b.page_count).keys()].map(n=>`<img loading=lazy data-n=${n} src="/api/v2/books/${R.b.id}/pages/${n}">`).join('');st.dataset.full=1;
   st.onscroll=()=>{const imgs=[...st.querySelectorAll('img')];const i=imgs.findIndex(x=>x.getBoundingClientRect().bottom>innerHeight/2);if(i>=0&&i!=R.page){R.page=i;$('#pn').textContent=(i+1)+' / '+R.b.page_count;noteTools();save()}}}return}
 st.dataset.full='';st.onscroll=null;st.innerHTML=(R.rtl?[...sh].reverse():sh).map(img).join('');prefetch()}
// data-b is the block's place in the chapter; bookmarks and highlights (notes.js) are kept by it.
const blockHtml=(x,i)=>x.type=='heading'?`<h${x.level} data-b=${i}>${esc(x.text)}</h${x.level}>`:x.type=='paragraph'?`<p data-b=${i}>${esc(x.text).replace(/\n/g,'<br>')}</p>`:x.type=='image'?`<img data-b=${i} src="${x.src}">`:`<hr data-b=${i}>`;
// Text EPUBs: a scrolling chapter, or "Book pages" you turn, two side by side when the screen is landscape.
async function epub(c,ch,at,mark){const b=c.book;const n=(await api(`/api/v2/books/${b.id}/epub/chapters`)).chapters;ch=Math.max(0,Math.min(n-1,ch));
 const blocks=await api(`/api/v2/books/${b.id}/epub/chapters/${ch}`);R=null;await loadNotes(b,ch,blocks);
 api(`/api/v2/books/${b.id}/progress`,{method:'PUT',body:JSON.stringify({page:ch,completed:ch>=n-1,device:'web'})});
 const layout=localStorage.elayout||(tablet()?'book':'scroll'),body=blocks.map(blockHtml).join('');
 const tools=`<div id=rtools style="position:sticky;top:0"><a class=btn href="#/series/${b.series_id}">✕</a><span>${esc(b.title||b.file_name)} — chapter ${ch+1} of ${n}</span><span id=epn></span>
 <select id=elayout onchange="localStorage.elayout=this.value;route()"><option value=scroll>Scroll</option><option value=book>Book pages</option></select>${noteBtns()}${fsBtn()}</div>`;
 if(layout!='book'){E=null;app.innerHTML=`${tools}<div class=epub>${body}
 <div class=pager>${ch>0?`<a class=btn href="#/read/${b.id}?ch=${ch-1}">Previous chapter</a>`:''}${ch+1<n?`<a class="btn" href="#/read/${b.id}?ch=${ch+1}">Next chapter</a>`:''}</div></div>`;$('#elayout').value='scroll';
  $('.epub').onclick=noteClick;document.onkeydown=e=>{if(e.key=='f'||e.key=='F')fullscreen();if(e.key=='b'||e.key=='B')toggleBookmark()};scrollTo(0,0);paintNotes();if(mark)showNote(mark);noteTools();return}
 E={b,ch,n,k:0,spreads:1,step:1,at,moved:false,place:null};
 app.innerHTML=`<div id=reader class="${bareOn?'bare':''}">${tools}<div id=ebook><div id=ecols>${body}${ch+1>=n?`<p class=muted style="text-align:center">The end</p>`:''}<div id=eend></div></div></div></div>`;
 $('#elayout').value='book';const box=$('#ebook');
 box.onclick=e=>{if(swiped(box)||noteClick(e))return;const x=e.clientX/innerWidth;if(x>1/3&&x<2/3)return bare();eturn(x>=2/3)};
 swipe(box,f=>{if(!textSelected())eturn(f)});box.querySelectorAll('img').forEach(i=>i.onload=()=>elayout(true));
 document.onkeydown=e=>{if(!E)return;if(e.key=='ArrowRight'||e.key=='PageDown'||e.key==' '){e.preventDefault();eturn(true)}if(e.key=='ArrowLeft'||e.key=='PageUp')eturn(false);if(e.key=='f'||e.key=='F')fullscreen();if(e.key=='Escape'&&!isFs())location.hash='#/series/'+b.series_id;if(e.key=='b'||e.key=='B')toggleBookmark()};
 paintNotes();elayout(false);if(mark)showNote(mark)}
// Splits the chapter into pages with CSS columns: one column in portrait, two (a left and a right page) in landscape.
function elayout(keep){const cols=$('#ecols');if(!E||!cols)return;const frac=keep&&E.spreads>1?E.k/E.spreads:0;
 const w=cols.clientWidth,gap=parseFloat(getComputedStyle(cols).columnGap)||32,n=landscape()&&w>=560?2:1;
 cols.style.columnCount=n;cols.style.columnWidth=Math.max(1,(w-(n-1)*gap)/n-1)+'px';cols.style.setProperty('--colh',cols.clientHeight+'px');
 E.step=w+gap;cols.style.transform='none';const end=$('#eend').getBoundingClientRect().left-cols.getBoundingClientRect().left;
 E.spreads=Math.max(1,Math.floor(end/E.step+0.01)+1);E.k=E.at=='end'&&!E.moved?E.spreads-1:Math.min(E.spreads-1,Math.round(frac*E.spreads));if(E.place&&!E.moved)E.k=Math.min(E.spreads-1,spotPage(E.place));epaint()}
function epaint(){const cols=$('#ecols');cols.style.transform=`translateX(${-E.k*E.step}px)`;$('#epn').textContent=`page ${E.k+1} of ${E.spreads}`;noteTools()}
function eturn(forward){if(!E)return;const k=E.k+(forward?1:-1);
 if(k<0){if(E.ch>0)location.hash=`#/read/${E.b.id}?ch=${E.ch-1}&at=end`;return}
 if(k>=E.spreads){if(E.ch+1<E.n)location.hash=`#/read/${E.b.id}?ch=${E.ch+1}`;return}
 E.k=k;E.moved=true;epaint()}
async function route(){const h=location.hash.slice(1)||'/';const [path,query]=h.split('?');const qs=new URLSearchParams(query||'');const parts=path.split('/').filter(Boolean);
 if(parts[0]!='read'){closeNotes();N=null;R=null;E=null;bareOn=false;document.onkeydown=null;fullscreen(false)}
 try{if(parts[0]=='login')return loginView();if(!me)me=await api('/api/v2/me');
  if(!parts.length)return home();if(parts[0]=='browse')return browse(qs);if(parts[0]=='series')return series(parts[1]);if(parts[0]=='read')return reader(parts[1],qs);if(parts[0]=='lists')return readlistsPage(parts[1],qs);if(parts[0]=='collections')return collectionsPage(parts[1]);if(parts[0]=='notes')return notesPage(qs);if(parts[0]=='help'){location.replace(helpUrl(parts[1]));return}if(parts[0]=='settings')return settingsPage(parts[1]||'server',parts[2])}
 catch(e){if(e!='auth')app.innerHTML=header()+`<main><p>${esc(e)}</p></main>`}}
</script><script src="/notes.js"></script><script src="/admin.js"></script><script src="/lists.js"></script></body></html>"##;

/// Serves the ComiDex design-system files the page loads (`/design-system/...`).
pub fn design_system(path: &str) -> Option<Reply> {
    let (ct, body) = match path {
        "css/index.css" => ("text/css; charset=utf-8", DS_INDEX_CSS),
        "css/tokens.css" => ("text/css; charset=utf-8", crate::design::TOKENS_CSS),
        "css/comidex.css" => return Some(Reply::text(200, "text/css; charset=utf-8", local_comidex_css()).with_header("Cache-Control", "max-age=3600")),
        "theme.js" => ("text/javascript; charset=utf-8", DS_THEME_JS),
        "fonts/fonts.css" => ("text/css; charset=utf-8", FONTS_CSS),
        "icons/lucide.css" => ("text/css; charset=utf-8", LUCIDE_CSS),
        _ => {
            // The font and icon files never change for a given name, so browsers may keep them for a year.
            let (_, bytes) = WEB_FONTS.iter().find(|(name, _)| *name == path)?;
            return Some(Reply::bytes(200, "font/woff2", bytes.to_vec()).with_header("Cache-Control", "max-age=31536000, immutable"));
        }
    };
    Some(Reply::text(200, ct, body.to_string()).with_header("Cache-Control", "max-age=3600"))
}

/// The design system's comidex.css loads its fonts from Google Fonts and its icons from unpkg. Ad and tracker
/// blockers (uBlock Origin, Brave Shields, Helium) and offline servers drop those, so the pages fell back to plain
/// system fonts. ComicsCache serves both itself: the two remote @imports point at the copies in `assets/`.
pub fn local_comidex_css() -> String {
    localise_comidex_css(DS_COMIDEX_CSS)
}

/// Swaps comidex.css's remote font and icon @imports for the local copies (shared with `site/build.py`).
pub fn localise_comidex_css(css: &str) -> String {
    css.lines()
        .map(|line| {
            let url = line.trim().strip_prefix(r#"@import url(""#).and_then(|l| l.strip_suffix(r#"");"#)).unwrap_or("");
            if url.starts_with("https://fonts.googleapis.com/") {
                r#"@import url("../fonts/fonts.css");"#
            } else if url.starts_with("https://unpkg.com/lucide-static@") {
                r#"@import url("../icons/lucide.css");"#
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const DS_INDEX_CSS: &str = include_str!("../design-system/css/index.css");
const DS_COMIDEX_CSS: &str = include_str!("../design-system/css/comidex.css");
const DS_THEME_JS: &str = include_str!("../design-system/theme.js");
const FONTS_CSS: &str = include_str!("../../assets/fonts/fonts.css");
const LUCIDE_CSS: &str = include_str!("../../assets/icons/lucide.css");

macro_rules! web_fonts {
    ($($dir:literal / $file:literal),* $(,)?) => {
        &[$((concat!($dir, "/", $file), include_bytes!(concat!("../../assets/", $dir, "/", $file)) as &[u8])),*]
    };
}

/// The woff2 files fonts.css and lucide.css name, served at `/design-system/<dir>/<file>`.
const WEB_FONTS: &[(&str, &[u8])] = web_fonts![
    "fonts" / "archivo-400-latin.woff2", "fonts" / "archivo-400-latin-ext.woff2", "fonts" / "archivo-400-vietnamese.woff2",
    "fonts" / "archivo-italic-400-latin.woff2", "fonts" / "archivo-italic-400-latin-ext.woff2", "fonts" / "archivo-italic-400-vietnamese.woff2",
    "fonts" / "bangers-400-latin.woff2", "fonts" / "bangers-400-latin-ext.woff2", "fonts" / "bangers-400-vietnamese.woff2",
    "fonts" / "comic-neue-400-latin.woff2", "fonts" / "comic-neue-700-latin.woff2",
    "fonts" / "space-mono-400-latin.woff2", "fonts" / "space-mono-400-latin-ext.woff2", "fonts" / "space-mono-400-vietnamese.woff2",
    "fonts" / "space-mono-700-latin.woff2", "fonts" / "space-mono-700-latin-ext.woff2", "fonts" / "space-mono-700-vietnamese.woff2",
    "icons" / "lucide.woff2",
];

#[cfg(test)]
mod tests {
    #[test]
    fn serves_the_design_system_and_no_raw_colours() {
        for f in ["css/index.css", "css/tokens.css", "css/comidex.css", "theme.js"] {
            assert!(super::design_system(f).is_some(), "{f}");
        }
        assert!(super::design_system("../Cargo.toml").is_none());
    }

    #[test]
    fn fonts_and_icons_are_served_locally() {
        // Blockers and offline servers drop Google Fonts and unpkg, so every font comes from ComicsCache itself.
        let css = super::local_comidex_css();
        assert!(!css.contains("fonts.googleapis.com") && !css.contains("unpkg.com"), "remote @import left in comidex.css");
        assert!(css.contains(r#"@import url("../fonts/fonts.css");"#) && css.contains(r#"@import url("../icons/lucide.css");"#));
        // Every file the two stylesheets name is served, and is a real woff2 file.
        for (dir, sheet) in [("fonts", super::FONTS_CSS), ("icons", super::LUCIDE_CSS)] {
            let names: Vec<&str> = sheet.split("url(").skip(1).map(|u| u.split(')').next().unwrap().trim_matches(['"', '\''])).collect();
            assert!(!names.is_empty(), "{dir}");
            for name in names {
                let r = super::design_system(&format!("{dir}/{name}")).unwrap_or_else(|| panic!("{dir}/{name} not served"));
                assert_eq!(r.content_type, "font/woff2");
            }
        }
        for (name, bytes) in super::WEB_FONTS {
            assert_eq!(&bytes[..4], b"wOF2", "{name}");
        }
        for f in ["fonts/fonts.css", "icons/lucide.css"] {
            assert!(super::design_system(f).is_some(), "{f}");
        }
        assert!(super::design_system("fonts/../../Cargo.toml").is_none());
        let style = &super::PAGE[super::PAGE.find("<style>").unwrap()..super::PAGE.find("</style>").unwrap()];
        assert!(!style.contains('#') || !style.chars().collect::<Vec<_>>().windows(4).any(|w| w[0] == '#' && w[1..].iter().all(|c| c.is_ascii_hexdigit())), "raw hex colour in page CSS");
    }

    #[test]
    fn the_theme_menu_groups_themes_and_keeps_automatic_apart_from_a_pick() {
        let js = super::THEME_JS;
        assert!(super::PAGE.contains("/*__THEME__*/") && super::PAGE.contains("cdx.picker()"));
        assert!(js.contains(r#"<optgroup label="Light themes">"#) && js.contains(r#"<optgroup label="Dark themes">"#));
        // The same start values as the desktop.
        let s = crate::settings::AppSettings::default();
        let defaults = format!("{{ day: '{}', night: '{}', from: {}, to: {} }}", s.ui_theme_day, s.ui_theme_night, s.ui_day_starts, s.ui_night_starts);
        assert!(js.contains(&defaults), "{defaults}");
        // theme.js of the design system remembers whatever setTheme() is given, so only a pick may call it.
        assert_eq!(js.matches("setTheme(").count(), 2, "one call, and the comment on why apply() doesn't");
        // The settings forms list themes under the same headings.
        assert!(super::ADMIN_JS.contains("<optgroup label="));
    }

    #[test]
    fn dropdown_options_name_their_colours() {
        // The header's theme picker inherited the chrome's light text, and the browser drew its open list and
        // chosen option in system colours: in Noir the chosen option was unreadable. Options now use the
        // card surface, and the chosen one the yellow highlight with its ink text.
        let style = &super::PAGE[super::PAGE.find("<style>").unwrap()..super::PAGE.find("</style>").unwrap()];
        let rule = |sel: &str| style.split(&format!("{sel}{{")).nth(1).map(|r| r.split('}').next().unwrap().to_string()).unwrap_or_default();
        assert!(rule(".cdx-theme select").contains("color:var(--text-primary)"), "{style}");
        assert!(rule(".cdx-theme select").contains("background:var(--surface-card)"));
        assert!(rule("option").contains("color:var(--text-primary)"));
        let checked = rule("option:checked");
        assert!(checked.contains("background:var(--accent-secondary)") && checked.contains("color:var(--text-on-yellow)"), "{checked}");
    }

    #[test]
    fn secret_fields_have_an_eye_button_and_never_block_paste() {
        let js = super::ADMIN_JS;
        let field_html = js.lines().find(|l| l.contains("f.kind == 'secret') input =")).unwrap();
        assert!(field_html.contains("class=secret") && field_html.contains("onclick=\"reveal(this)\"") && field_html.contains("icon-eye"), "{field_html}");
        assert!(js.contains("function reveal(b)") && js.contains("icon-eye-off"));
        for page in [js, super::PAGE] {
            assert!(!page.contains("onpaste") && !page.contains("'paste'") && !page.contains("\"paste\""), "something handles paste");
        }
    }

    #[test]
    fn header_text_reads_on_the_ink_chrome() {
        // ComiDex: text on the sidebar/top chrome is paper-50; text-inverse is near-black in the ink
        // themes (Noir, Knight, Wildcard, Tycoon) and vanished on the black header.
        let style = &super::PAGE[super::PAGE.find("<style>").unwrap()..super::PAGE.find("</style>").unwrap()];
        let header = style.split("header{").nth(1).unwrap().split('}').next().unwrap();
        assert!(header.contains(&format!("color:var(--{})", crate::design::CHROME_TEXT)), "{header}");
        assert!(!style.contains("color:var(--text-inverse)"), "text-inverse used on chrome");
    }

    #[test]
    fn the_reader_offers_full_screen_and_book_layouts() {
        // Full screen (with the Safari prefix), the comic "Book" mode, EPUB "Book pages" in columns,
        // tablet detection for the default, and the spread logic.
        for needle in ["requestFullscreen", "webkitRequestFullscreen", "value='book'", "Book (two pages in landscape)", "Book pages", "column-fill:auto", "(pointer:coarse)", "function spread(", "function elayout("] {
            assert!(super::PAGE.contains(needle), "{needle}");
        }
    }
}
