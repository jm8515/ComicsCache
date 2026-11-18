import React, { useState } from 'react';
import { Icon } from '../core/Icon.jsx';
export function Select({ label, options = [], size = 'md', disabled, style, ...rest }) {
  const [focus, setFocus] = useState(false);
  return (
    <label style={{ display: 'flex', flexDirection: 'column', gap: 6, minWidth: 0, ...style }}>
      {label && <span style={{ font: 'var(--type-label)', textTransform: 'uppercase', letterSpacing: 'var(--tracking-label)', color: 'var(--text-primary)' }}>{label}</span>}
      <span style={{ position: 'relative', display: 'flex' }}>
        <select disabled={disabled} onFocus={() => setFocus(true)} onBlur={() => setFocus(false)}
          style={{ appearance: 'none', WebkitAppearance: 'none', width: '100%', height: size === 'sm' ? 34 : 42, padding: '0 38px 0 12px', font: 'var(--type-body)', fontWeight: 600,
            color: 'var(--text-primary)', background: focus ? 'var(--zap-yellow-100)' : 'var(--surface-card)', border: 'var(--border-base) solid var(--border-ink)',
            borderRadius: 'var(--radius-sm)', boxShadow: focus ? 'var(--shadow-pop-sm)' : 'none', outline: 0, cursor: 'pointer', opacity: disabled ? 0.6 : 1 }} {...rest}>
          {options.map((o) => { const v = typeof o === 'string' ? { value: o, label: o } : o; return <option key={v.value} value={v.value}>{v.label}</option>; })}
        </select>
        <Icon name="chevron-down" size={18} style={{ position: 'absolute', right: 12, top: '50%', transform: 'translateY(-50%)', pointerEvents: 'none' }} />
      </span>
    </label>
  );
}
