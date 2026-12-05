// Small helpers for the ComicsCache website. Everything here is optional: without JavaScript the pages
// still show every command, just without the Copy buttons and the distro tabs.

// A Copy button on every code block, so a command can be copied in one click.
(() => {
  for (const pre of document.querySelectorAll('pre')) {
    const code = pre.querySelector('code') || pre;
    const wrap = document.createElement('div');
    wrap.className = 'code';
    pre.replaceWith(wrap);
    wrap.append(pre);
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'copy';
    btn.textContent = 'Copy';
    btn.setAttribute('aria-label', 'Copy this command');
    wrap.append(btn);
    let timer;
    btn.addEventListener('click', async () => {
      const text = code.textContent.replace(/\n$/, '');
      let ok = false;
      try { await navigator.clipboard.writeText(text); ok = true; } catch (e) {
        // Older browsers, or a page opened from disk: copy through a hidden text box instead.
        const t = document.createElement('textarea');
        t.value = text; t.setAttribute('readonly', ''); t.style.position = 'fixed'; t.style.opacity = '0';
        document.body.append(t); t.select();
        try { ok = document.execCommand('copy'); } catch (e2) {}
        t.remove();
      }
      btn.textContent = ok ? 'Copied' : 'Select and copy';
      btn.classList.toggle('done', ok);
      clearTimeout(timer);
      timer = setTimeout(() => { btn.textContent = 'Copy'; btn.classList.remove('done'); }, 2000);
    });
  }
})();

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
