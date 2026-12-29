// Small helpers for the ComicsCache website. Everything here is optional: without JavaScript the pages
// still show every command, just without the Copy buttons and the distro tabs, and the home page shows one picture.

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

// The home page's slideshow: a new picture every few seconds, with buttons, arrow keys and swipes to move by hand.
// Each picture is fetched only when it's about to show, and the old one stays until the new one is ready. It waits
// while the pointer or keyboard focus is on it, or while it can't be seen; moving by hand or pressing pause stops it.
// Devices that ask for less motion get a still picture until the visitor presses play or moves by hand.
(() => {
  const box = document.querySelector('.slides');
  if (!box) return;
  const SECONDS = 6;
  const shot = box.querySelector('.shot');
  const pics = [...shot.querySelectorAll('img')];
  const texts = [...box.querySelectorAll('.slides-text span')];
  const text = box.querySelector('.slides-text');
  const btns = box.querySelector('.slides-btns');
  const play = btns.querySelector('[data-play]');
  const calm = matchMedia('(prefers-reduced-motion:reduce)');
  let at = 0, asked = 0, playing = false, timer;
  const away = { hover: false, focus: false, hidden: document.hidden, offscreen: false };

  function wait() {
    clearTimeout(timer);
    if (playing && !Object.values(away).some(Boolean)) timer = setTimeout(() => show(asked + 1), SECONDS * 1000);
  }

  function setPlaying(on) {
    playing = on;
    play.setAttribute('aria-label', on ? 'Stop the slideshow' : 'Play the slideshow');
    play.firstElementChild.className = on ? 'icon-pause' : 'icon-play';
    // Read a new caption out when the visitor moves by hand, not every few seconds.
    text.setAttribute('aria-live', on ? 'off' : 'polite');
    wait();
  }

  async function show(to) {
    clearTimeout(timer);
    const back = to < asked;
    to = asked = (to + pics.length) % pics.length;
    const pic = pics[to];
    pic.loading = 'eager';
    try { await pic.decode(); } catch (e) {
      // It couldn't be fetched: keep the picture that's there, and try the next one when it's time.
      if (asked === to && !pic.naturalWidth) return wait();
    }
    if (asked !== to) return; // moved on while it was loading
    if (to !== at) {
      const old = pics[at];
      at = to;
      for (const p of pics) { p.classList.remove('in'); p.hidden = p !== pic && p !== old; }
      shot.style.setProperty('--slide-left', back ? '0' : '100%');
      shot.style.setProperty('--slide-right', back ? '100%' : '0');
      pic.classList.add('in');
      texts.forEach((t, i) => t.classList.toggle('on', i === to));
      Promise.all(pic.getAnimations().map(a => a.finished)).catch(() => {}).then(() => { if (at === to) old.hidden = true; });
    }
    wait();
  }

  function move(by) { setPlaying(false); show(asked + by); }

  btns.addEventListener('click', e => {
    const b = e.target.closest('button');
    if (!b) return;
    if (b === play) {
      away.hover = away.focus = false; // pressing play means play, though the pointer and focus are on the button
      setPlaying(!playing);
    } else move(Number(b.dataset.go));
  });
  box.addEventListener('keydown', e => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!by || e.altKey || e.ctrlKey || e.metaKey) return;
    e.preventDefault();
    move(by);
  });

  // Swipe sideways on the picture (up and down still scrolls the page).
  let from = null;
  shot.addEventListener('pointerdown', e => { from = e.pointerType === 'mouse' ? null : e.clientX; });
  shot.addEventListener('pointerup', e => {
    if (from !== null && Math.abs(e.clientX - from) > 40) move(e.clientX < from ? 1 : -1);
    from = null;
  });
  shot.addEventListener('pointercancel', () => { from = null; });

  const set = (why, on) => { away[why] = on; wait(); };
  box.addEventListener('pointerenter', e => { if (e.pointerType === 'mouse') set('hover', true); });
  box.addEventListener('pointerleave', () => set('hover', false));
  box.addEventListener('focusin', e => { if (e.target.matches(':focus-visible')) set('focus', true); });
  box.addEventListener('focusout', () => set('focus', false));
  document.addEventListener('visibilitychange', () => set('hidden', document.hidden));
  if ('IntersectionObserver' in window) new IntersectionObserver(([e]) => set('offscreen', !e.isIntersecting)).observe(shot);
  calm.addEventListener('change', () => { if (calm.matches) setPlaying(false); });

  btns.hidden = false;
  setPlaying(!calm.matches);
})();
