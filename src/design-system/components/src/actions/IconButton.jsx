import React, { useState } from 'react';
import { Icon } from '../core/Icon.jsx';
const VARIANTS = {
  primary: { bg: 'var(--accent-primary)', fg: 'var(--text-on-accent)' },
  secondary: { bg: 'var(--accent-secondary)', fg: 'var(--text-on-yellow)' },
  outline: { bg: 'var(--surface-card)', fg: 'var(--text-primary)' },
  ink: { bg: 'var(--surface-inverse)', fg: 'var(--text-inverse)' },
  ghost: { bg: 'transparent', fg: 'currentColor', flat: true },
};
const SIZES = { sm: { d: 32, ic: 16 }, md: { d: 40, ic: 20 }, lg: { d: 48, ic: 24 } };
export function IconButton({ icon, label, variant = 'outline', size = 'md', active, disabled, style, ...rest }) {
  const [hover, setHover] = useState(false);
  const [press, setPress] = useState(false);
  const v = active ? VARIANTS.secondary : (VARIANTS[variant] || VARIANTS.outline);
  const s = SIZES[size] || SIZES.md;
  const flat = v.flat || disabled;
  const off = flat ? 0 : press ? 1 : hover ? 4 : 3;
  const shift = flat ? 0 : press ? 2 : hover ? -1 : 0;
  return (
    <button aria-label={label} title={label} disabled={disabled}
      onMouseEnter={() => setHover(true)} onMouseLeave={() => { setHover(false); setPress(false); }}
      onMouseDown={() => setPress(true)} onMouseUp={() => setPress(false)}
      style={{ width: s.d, height: s.d, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', padding: 0, flexShrink: 0,
        background: v.flat && hover ? 'rgba(127,127,127,.18)' : v.bg, color: v.fg,
        border: v.flat ? 'var(--border-base) solid transparent' : 'var(--border-base) solid var(--border-ink)', borderRadius: 'var(--radius-sm)',
        boxShadow: off ? off + 'px ' + off + 'px 0 var(--shadow-color)' : 'none', transform: 'translate(' + shift + 'px,' + shift + 'px)',
        transition: 'transform var(--duration-fast) var(--ease-pop), box-shadow var(--duration-fast) var(--ease-pop)',
        cursor: disabled ? 'not-allowed' : 'pointer', opacity: disabled ? 0.45 : 1, ...style }} {...rest}>
      <Icon name={icon} size={s.ic} />
    </button>
  );
}
