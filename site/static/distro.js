// Turns each ":::distro" block (see site/build.py) into tabs: Debian-based, RHEL-based, Arch-based.
// Picking a tab switches every block on the page and is remembered for the next page.
// Without JavaScript the three versions simply show one after another.
(() => {
  const KEY = 'comicscache-distro';
  const groups = [...document.querySelectorAll('.distros')];
  if (!groups.length) return;
  const keys = [...groups[0].querySelectorAll('[role=tab]')].map(t => t.dataset.distro);
  let saved = null;
  try { saved = localStorage.getItem(KEY); } catch (e) {}

  function pick(key, remember) {
    if (!keys.includes(key)) key = keys[0];
    for (const g of groups) {
      for (const t of g.querySelectorAll('[role=tab]')) {
        const on = t.dataset.distro === key;
        t.setAttribute('aria-selected', on);
        t.tabIndex = on ? 0 : -1;
      }
      for (const p of g.querySelectorAll('[role=tabpanel]')) p.hidden = p.dataset.distro !== key;
    }
    if (remember) try { localStorage.setItem(KEY, key); } catch (e) {}
  }

  for (const g of groups) {
    g.classList.add('tabbed');
    const list = g.querySelector('[role=tablist]');
    list.hidden = false;
    list.addEventListener('click', e => {
      const t = e.target.closest('[role=tab]');
      if (t) pick(t.dataset.distro, true);
    });
    list.addEventListener('keydown', e => {
      const tabs = [...list.querySelectorAll('[role=tab]')];
      const i = tabs.indexOf(document.activeElement);
      if (i < 0) return;
      const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
      const to = step ? tabs[(i + step + tabs.length) % tabs.length]
        : e.key === 'Home' ? tabs[0] : e.key === 'End' ? tabs[tabs.length - 1] : null;
      if (!to) return;
      e.preventDefault();
      pick(to.dataset.distro, true);
      to.focus();
    });
  }
  pick(saved, false);
})();
