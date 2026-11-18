import React from 'react';
import { Icon } from '../core/Icon.jsx';
const TONES = { success: { bg: 'var(--success)', icon: 'check', fg: '#fff' }, info: { bg: 'var(--info)', icon: 'info', fg: '#fff' }, warning: { bg: 'var(--accent-secondary)', icon: 'triangle-alert', fg: 'var(--text-on-yellow)' }, danger: { bg: 'var(--danger)', icon: 'octagon-x', fg: '#fff' } };
export function Toast({ tone = 'success', title, message, onClose, style }) {
  const t = TONES[tone] || TONES.success;
  return (
    <div role="status" style={{ display: 'flex', alignItems: 'stretch', width: 360, maxWidth: '100%', background: 'var(--surface-card)', border: 'var(--border-base) solid var(--border-ink)', boxShadow: 'var(--shadow-pop)', ...style }}>
      <div style={{ width: 44, flexShrink: 0, display: 'flex', alignItems: 'center', justifyContent: 'center', background: t.bg, color: t.fg, borderRight: 'var(--border-base) solid var(--border-ink)' }}><Icon name={t.icon} size={22} /></div>
      <div style={{ flex: 1, minWidth: 0, padding: '10px 12px', display: 'flex', flexDirection: 'column', gap: 2 }}>
        {title && <div style={{ fontFamily: 'var(--font-display)', fontSize: 20, letterSpacing: 'var(--tracking-display)', textTransform: 'uppercase', lineHeight: 1.05, color: 'var(--text-primary)' }}>{title}</div>}
        {message && <div style={{ font: 'var(--type-small)', color: 'var(--text-secondary)' }}>{message}</div>}
      </div>
      {onClose && <button aria-label="Dismiss" onClick={onClose} style={{ border: 0, background: 'transparent', padding: '8px 10px', cursor: 'pointer', color: 'var(--text-primary)', alignSelf: 'flex-start' }}><Icon name="x" size={16} /></button>}
    </div>
  );
}
