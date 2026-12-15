// ComiDex theme helper. Plain JS, no dependencies; works in any framework.
//   import { setTheme, getTheme, initTheme, THEMES } from './design-system/theme.js';
//   initTheme();            // call once at startup: restores the saved theme
//   setTheme('knight');     // switch and remember
export const THEMES = [
  { id: 'light',    name: 'Light',    mode: 'light' },
  { id: 'dark',     name: 'Noir',     mode: 'dark'  },
  { id: 'steel',    name: 'Steel',    mode: 'light' },
  { id: 'bolt',     name: 'Bolt',     mode: 'light' },
  { id: 'knight',   name: 'Knight',   mode: 'dark'  },
  { id: 'wildcard', name: 'Wildcard', mode: 'dark'  },
  { id: 'tycoon',   name: 'Tycoon',   mode: 'dark'  },
  { id: 'carnival', name: 'Carnival', mode: 'light' },
  { id: 'sovereign', name: 'Sovereign', mode: 'dark'  },
  { id: 'quartet',   name: 'Quartet',   mode: 'light' },
  { id: 'webslinger',name: 'Webslinger',mode: 'light' },
  { id: 'snikt',     name: 'Snikt',     mode: 'dark'  },
  { id: 'devourer',  name: 'Devourer',  mode: 'dark'  },
  { id: 'sentinel',  name: 'Sentinel',  mode: 'dark'  },
];
const KEY = 'comidex-theme';
export function getTheme() {
  try { return localStorage.getItem(KEY) || 'light'; } catch { return 'light'; }
}
export function setTheme(id) {
  if (!THEMES.some(t => t.id === id)) id = 'light';
  document.documentElement.setAttribute('data-theme', id);
  try { localStorage.setItem(KEY, id); } catch {}
  return id;
}
export function initTheme() { return setTheme(getTheme()); }
