import React, { useState } from 'react';
import { Icon } from '../core/Icon.jsx';
export function Input({ label, hint, error, icon, size = 'md', disabled, style, inputStyle, onFocus, onBlur, ...rest }) {
  const [focus, setFocus] = useState(false);
  return (
    <label style={{ display: 'flex', flexDirection: 'column', gap: 6, minWidth: 0, ...style }}>
      {label && <span style={{ font: 'var(--type-label)', textTransform: 'uppercase', letterSpacing: 'var(--tracking-label)', color: 'var(--text-primary)' }}>{label}</span>}
      <span style={{ display: 'flex', alignItems: 'center', gap: 8, height: size === 'sm' ? 34 : 42, padding: '0 12px',
        background: disabled ? 'var(--surface-sunken)' : focus ? 'var(--zap-yellow-100)' : 'var(--surface-card)', color: 'var(--text-primary)',
        border: 'var(--border-base) solid ' + (error ? 'var(--danger)' : 'var(--border-ink)'), borderRadius: 'var(--radius-sm)',
        boxShadow: focus ? 'var(--shadow-pop-sm)' : 'none', transition: 'background var(--duration-fast), box-shadow var(--duration-fast)', opacity: disabled ? 0.6 : 1 }}>
        {icon && <Icon name={icon} size={18} color="var(--text-secondary)" />}
        <input disabled={disabled} onFocus={(e) => { setFocus(true); onFocus && onFocus(e); }} onBlur={(e) => { setFocus(false); onBlur && onBlur(e); }}
          style={{ flex: 1, minWidth: 0, border: 0, outline: 0, background: 'transparent', font: 'var(--type-body)', fontWeight: 500, color: 'inherit', ...inputStyle }} {...rest} />
      </span>
      {(error || hint) && <span style={{ font: 'var(--type-small)', fontSize: 13, color: error ? 'var(--danger)' : 'var(--text-secondary)', fontWeight: error ? 700 : 400 }}>{error || hint}</span>}
    </label>
  );
}
