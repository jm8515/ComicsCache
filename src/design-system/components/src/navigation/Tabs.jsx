import React from 'react';
export function Tabs({ items = [], value, onChange, variant = 'folder', style }) {
  if (variant === 'pills') {
    return <div role="tablist" style={{ display: 'inline-flex', gap: 0, border: 'var(--border-base) solid var(--border-ink)', borderRadius: 'var(--radius-sm)', boxShadow: 'var(--shadow-pop-sm)', overflow: 'hidden', ...style }}>
      {items.map((it, i) => { const on = it.id === value; return <button key={it.id} role="tab" aria-selected={on} onClick={() => onChange && onChange(it.id)} style={{ height: 34, padding: '0 14px', border: 0, borderLeft: i ? 'var(--border-thin) solid var(--border-ink)' : 0, background: on ? 'var(--surface-inverse)' : 'var(--surface-card)', color: on ? 'var(--text-inverse)' : 'var(--text-primary)', font: 'var(--type-small)', fontWeight: 700, cursor: 'pointer' }}>{it.label}</button>; })}
    </div>;
  }
  return (
    <div role="tablist" style={{ display: 'flex', gap: 6, borderBottom: 'var(--border-base) solid var(--border-ink)', paddingLeft: 4, ...style }}>
      {items.map((it) => { const on = it.id === value; return (
        <button key={it.id} role="tab" aria-selected={on} onClick={() => onChange && onChange(it.id)}
          style={{ position: 'relative', top: 3, display: 'inline-flex', alignItems: 'center', gap: 8, height: on ? 42 : 38, marginTop: on ? 0 : 4, padding: '0 16px',
            background: on ? 'var(--accent-secondary)' : 'var(--surface-sunken)', color: on ? 'var(--text-on-yellow)' : 'var(--text-primary)', border: 'var(--border-base) solid var(--border-ink)', borderBottom: on ? '3px solid var(--accent-secondary)' : 'var(--border-base) solid var(--border-ink)',
            borderRadius: 'var(--radius-md) var(--radius-md) 0 0', fontFamily: 'var(--font-display)', fontSize: 19, letterSpacing: 'var(--tracking-display)', textTransform: 'uppercase', cursor: 'pointer' }}>
          {it.label}
          {it.count != null && <span style={{ font: 'var(--type-meta)', fontWeight: 700, padding: '1px 5px', background: on ? 'var(--ink-900)' : 'var(--paper-50)', color: on ? 'var(--paper-50)' : 'var(--ink-900)', border: 'var(--border-thin) solid var(--border-ink)' }}>{it.count}</span>}
        </button>); })}
    </div>
  );
}
