import React from 'react';
export function Switch({ checked, onChange, label, disabled, style }) {
  return (
    <label style={{ display: 'inline-flex', alignItems: 'center', gap: 10, cursor: disabled ? 'not-allowed' : 'pointer', opacity: disabled ? 0.5 : 1, font: 'var(--type-body)', fontWeight: 500, color: 'var(--text-primary)', ...style }}>
      <input type="checkbox" role="switch" checked={!!checked} disabled={disabled} onChange={(e) => onChange && onChange(e.target.checked)} style={{ position: 'absolute', opacity: 0, width: 1, height: 1 }} />
      <span style={{ position: 'relative', width: 46, height: 26, flexShrink: 0, background: checked ? 'var(--accent-primary)' : 'var(--surface-sunken)', border: 'var(--border-base) solid var(--border-ink)', borderRadius: 'var(--radius-pill)', transition: 'background var(--duration-base)' }}>
        <span style={{ position: 'absolute', top: 1, left: checked ? 21 : 1, width: 18, height: 18, background: 'var(--paper-50)', border: 'var(--border-thin) solid var(--border-ink)', borderRadius: '50%', transition: 'left var(--duration-base) var(--ease-pop)' }} />
      </span>
      {label}
    </label>
  );
}
