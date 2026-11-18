import React from 'react';
import { IconButton } from '../actions/IconButton.jsx';
export function Dialog({ open = true, title, children, actions, onClose, width = 480, inline, style }) {
  if (!open) return null;
  const panel = (
    <div role="dialog" aria-label={title} style={{ width, maxWidth: '100%', background: 'var(--surface-card)', border: 'var(--border-heavy) solid var(--border-ink)', boxShadow: 'var(--shadow-pop-xl)', ...style }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, padding: '10px 10px 10px 18px', background: 'var(--accent-secondary)', borderBottom: 'var(--border-base) solid var(--border-ink)' }}>
        <div style={{ font: 'var(--type-h3)', letterSpacing: 'var(--tracking-display)', textTransform: 'uppercase', color: 'var(--ink-900)' }}>{title}</div>
        {onClose && <IconButton icon="x" label="Close" size="sm" variant="ghost" onClick={onClose} />}
      </div>
      <div style={{ padding: 20, font: 'var(--type-body)', color: 'var(--text-primary)' }}>{children}</div>
      {actions && <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 12, padding: '0 20px 20px' }}>{actions}</div>}
    </div>
  );
  if (inline) return panel;
  return <div onClick={onClose} style={{ position: 'fixed', inset: 0, zIndex: 100, display: 'flex', alignItems: 'center', justifyContent: 'center', padding: 24, background: 'var(--surface-overlay)', backgroundImage: 'var(--halftone-ink)', backgroundSize: 'var(--halftone-size)' }}><div onClick={(e) => e.stopPropagation()}>{panel}</div></div>;
}
