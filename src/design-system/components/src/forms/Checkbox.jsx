import React from 'react';
import { Icon } from '../core/Icon.jsx';
export function Checkbox({ checked, onChange, label, disabled, style }) {
  return (
    <label style={{ display: 'inline-flex', alignItems: 'center', gap: 10, cursor: disabled ? 'not-allowed' : 'pointer', opacity: disabled ? 0.5 : 1, font: 'var(--type-body)', fontWeight: 500, color: 'var(--text-primary)', ...style }}>
      <input type="checkbox" checked={!!checked} disabled={disabled} onChange={(e) => onChange && onChange(e.target.checked)} style={{ position: 'absolute', opacity: 0, width: 1, height: 1 }} />
      <span style={{ width: 22, height: 22, flexShrink: 0, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', background: checked ? 'var(--accent-secondary)' : 'var(--surface-card)',
        border: 'var(--border-base) solid var(--border-ink)', borderRadius: 'var(--radius-sm)', boxShadow: checked ? 'var(--shadow-pop-sm)' : 'none', transition: 'all var(--duration-fast) var(--ease-pop)' }}>
        {checked && <Icon name="check" size={16} color="var(--text-on-yellow)" style={{ fontWeight: 900 }} />}
      </span>
      {label}
    </label>
  );
}
