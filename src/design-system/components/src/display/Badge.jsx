import React from 'react';
const TONES = {
  red: { bg: 'var(--accent-primary)', fg: '#fff' }, yellow: { bg: 'var(--accent-secondary)', fg: 'var(--text-on-yellow)' },
  cyan: { bg: 'var(--accent-tertiary)', fg: '#fff' }, ink: { bg: 'var(--surface-inverse)', fg: 'var(--text-inverse)' },
  paper: { bg: 'var(--surface-card)', fg: 'var(--text-primary)' }, green: { bg: 'var(--success)', fg: '#fff' },
};
function burst(n) { const pts = []; for (let i = 0; i < n * 2; i++) { const a = (Math.PI * i) / n - Math.PI / 2; const r = i % 2 ? 38 : 50; pts.push((50 + r * Math.cos(a)).toFixed(1) + '% ' + (50 + r * Math.sin(a)).toFixed(1) + '%'); } return 'polygon(' + pts.join(',') + ')'; }
const BURST = burst(12);
export function Badge({ tone = 'ink', shape = 'rect', size = 56, children, style }) {
  const t = TONES[tone] || TONES.ink;
  if (shape === 'burst') {
    return <span style={{ width: size, height: size, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', background: t.bg, color: t.fg, clipPath: BURST, fontFamily: 'var(--font-display)', fontSize: Math.round(size * 0.3), letterSpacing: '.02em', lineHeight: 1, transform: 'rotate(-8deg)', ...style }}>{children}</span>;
  }
  return <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, height: 22, padding: '0 8px', background: t.bg, color: t.fg, border: 'var(--border-thin) solid var(--border-ink)', borderRadius: 'var(--radius-sm)', font: 'var(--type-label)', fontSize: 11, letterSpacing: 'var(--tracking-label)', textTransform: 'uppercase', whiteSpace: 'nowrap', ...style }}>{children}</span>;
}
