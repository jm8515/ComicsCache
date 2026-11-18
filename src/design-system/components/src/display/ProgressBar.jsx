import React from 'react';
const TONES = { yellow: 'var(--accent-secondary)', red: 'var(--accent-primary)', cyan: 'var(--accent-tertiary)', green: 'var(--success)' };
export function ProgressBar({ value = 0, max = 100, tone = 'yellow', size = 'md', label, style }) {
  const pct = Math.max(0, Math.min(100, (value / max) * 100));
  const h = size === 'sm' ? 8 : size === 'lg' ? 18 : 12;
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6, ...style }}>
      {label && <div style={{ display: 'flex', justifyContent: 'space-between', font: 'var(--type-meta)', color: 'var(--text-secondary)' }}><span>{label}</span><span>{Math.round(pct)}%</span></div>}
      <div role="progressbar" aria-valuenow={value} aria-valuemax={max} style={{ height: h, background: 'var(--surface-sunken)', border: 'var(--border-thin) solid var(--border-ink)', borderRadius: 'var(--radius-sm)', overflow: 'hidden' }}>
        <div style={{ width: pct + '%', height: '100%', background: TONES[tone] || tone, backgroundImage: 'repeating-linear-gradient(-45deg, rgba(18,18,18,.14) 0 4px, transparent 4px 8px)', borderRight: pct > 0 && pct < 100 ? 'var(--border-thin) solid var(--border-ink)' : 0, transition: 'width var(--duration-slow) var(--ease-out)' }} />
      </div>
    </div>
  );
}
