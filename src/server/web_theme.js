// The web app's theme: light by day and dark in the evening and overnight, until you pick a theme by hand.
// Each browser keeps its own choice and goes by its own device's clock.
import { setTheme, getTheme, THEMES } from '/design-system/theme.js';

const PICKED = 'comidex-theme';            // theme.js keeps a theme picked by hand here; no entry means automatic
const AUTOMATIC = 'comicscache-auto-theme'; // what automatic uses: {day, night, from, to}
const DEFAULTS = { day: 'light', night: 'dark', from: 7, to: 19 };

const themesOf = mode => THEMES.filter(t => t.mode == mode);
const read = key => { try { return localStorage.getItem(key); } catch { return null; } };
const write = (key, value) => { try { if (value === null) localStorage.removeItem(key); else localStorage.setItem(key, value); } catch { /* private window: lasts until the tab closes */ } };

let picked, auto;
function load() {
  picked = read(PICKED) === null ? null : getTheme();
  let saved = {};
  try { saved = JSON.parse(read(AUTOMATIC)) || {}; } catch { /* unreadable: use the defaults */ }
  const hour = (v, d) => Number.isInteger(v) && v >= 0 && v < 24 ? v : d;
  const theme = (v, mode, d) => themesOf(mode).some(t => t.id == v) ? v : d;
  auto = { day: theme(saved.day, 'light', DEFAULTS.day), night: theme(saved.night, 'dark', DEFAULTS.night), from: hour(saved.from, DEFAULTS.from), to: hour(saved.to, DEFAULTS.to) };
}

// The same rule as the desktop's `design::is_daytime`: the day may run past midnight.
const isDaytime = (hour, { from, to }) => from < to ? hour >= from && hour < to : hour >= from || hour < to;

function apply() {
  const id = picked || (isDaytime(new Date().getHours(), auto) ? auto.day : auto.night);
  // Not setTheme(): that would remember the theme as picked by hand.
  if (document.documentElement.getAttribute('data-theme') != id) document.documentElement.setAttribute('data-theme', id);
}

const options = (themes, id) => themes.map(t => `<option value="${t.id}" ${t.id == id ? 'selected' : ''}>${t.name}</option>`).join('');
const hourName = h => new Date(2000, 0, 1, h).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
const hours = v => Array.from({ length: 24 }, (_, h) => `<option value="${h}" ${h == v ? 'selected' : ''}>${hourName(h)}</option>`).join('');

/** The header's theme menu, and beside it, on automatic, a button for what automatic uses. */
function picker() {
  return `<span class=cdx-theme><label>Theme <select onchange="cdx.choose(this.value)"><option value="" ${picked ? '' : 'selected'}>Automatic</option>
 <optgroup label="Light themes">${options(themesOf('light'), picked)}</optgroup><optgroup label="Dark themes">${options(themesOf('dark'), picked)}</optgroup></select></label>${picked ? '' : `
 <details class=cdx-auto><summary aria-label="Automatic theme settings" title="Automatic theme settings"><i class="icon-settings-2" aria-hidden=true></i></summary><div>
 <label>Day theme <select onchange="cdx.setAuto('day',this.value)">${options(themesOf('light'), auto.day)}</select></label>
 <label>Day starts at <select onchange="cdx.setAuto('from',+this.value)">${hours(auto.from)}</select></label>
 <label>Night theme <select onchange="cdx.setAuto('night',this.value)">${options(themesOf('dark'), auto.night)}</select></label>
 <label>Night starts at <select onchange="cdx.setAuto('to',+this.value)">${hours(auto.to)}</select></label></div></details>`}</span>`;
}
const redraw = () => { const el = document.querySelector('.cdx-theme'); if (el) el.outerHTML = picker(); };

/** A theme id picked by hand, which stays, or '' for automatic. */
function choose(id) {
  picked = id ? setTheme(id) : null;
  if (!id) write(PICKED, null);
  apply(); redraw();
}
function setAuto(key, value) { auto[key] = value; write(AUTOMATIC, JSON.stringify(auto)); apply(); }

load(); apply();
// Going by the clock each time, not a countdown, keeps it right after the device slept or its clock changed.
setInterval(apply, 30000);
for (const event of ['visibilitychange', 'pageshow', 'focus']) window.addEventListener(event, apply);
// The choice changed in another tab.
window.addEventListener('storage', e => { if (e.key === null || e.key == PICKED || e.key == AUTOMATIC) { load(); apply(); redraw(); } });
// Close the settings when you click elsewhere or press Escape.
const close = () => document.querySelector('.cdx-auto[open]')?.removeAttribute('open');
document.addEventListener('click', e => { if (!e.target.closest?.('.cdx-auto')) close(); });
document.addEventListener('keydown', e => { if (e.key == 'Escape') close(); });

window.cdx = { picker, choose, setAuto };
window.dispatchEvent(new Event('cdx-ready'));
