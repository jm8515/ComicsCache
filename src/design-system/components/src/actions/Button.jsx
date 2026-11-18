import React, { useState } from 'react';
import { Icon } from '../core/Icon.jsx';
const VARIANTS = {
  primary: { bg: 'var(--accent-primary)', fg: 'var(--text-on-accent)' },
  secondary: { bg: 'var(--accent-secondary)', fg: 'var(--text-on-yellow)' },
  outline: { bg: 'var(--surface-card)', fg: 'var(--text-primary)' },
  ink: { bg: 'var(--surface-inverse)', fg: 'var(--text-inverse)' },
  ghost: { bg: 'transparent', fg: 'currentColor', flat: true },
};
const SIZES = { sm: { h: 32, px: 12, fs: 16, ic: 16 }, md: { h: 40, px: 18, fs: 20, ic: 18 }, lg: { h: 52, px: 26, fs: 26, ic: 22 } };
export function Button({ variant = 'primary', size = 'md', icon, iconRight, disabled, fullWidth, children, style, ...rest }) {
  const [hover, setHover] = useState(false);
  const [press, setPress] = useState(false);
  const v = VARIANTS[variant] || VARIANTS.primary;
  const s = SIZES[size] || SIZES.md;
  const off = disabled || v.flat ? 0 : press ? 1 : hover ? 6 : 4;
  const shift = disabled || v.flat ? 0 : press ? 3 : hover ? -2 : 0;
  return (
    <button disabled={disabled}
      onMouseEnter={() => setHover(true)} onMouseLeave={() => { setHover(false); setPress(false); }}
      onMouseDown={() => setPress(true)} onMouseUp={() => setPress(false)}
      style={{ display: fullWidth ? 'flex' : 'inline-flex', width: fullWidth ? '100%' : undefined, alignItems: 'center', justifyContent: 'center', gap: 8,
        height: s.h, padding: '0 ' + s.px + 'px', fontFamily: 'var(--font-display)', fontSize: s.fs, letterSpacing: 'var(--tracking-display)', lineHeight: 1, textTransform: 'uppercase', whiteSpace: 'nowrap',
        background: v.flat && hover && !disabled ? 'rgba(127,127,127,.18)' : v.bg, color: v.fg,
        border: v.flat ? 'var(--border-base) solid transparent' : 'var(--border-base) solid var(--border-ink)', borderRadius: 'var(--radius-sm)',
        boxShadow: off ? off + 'px ' + off + 'px 0 var(--shadow-color)' : 'none', transform: 'translate(' + shift + 'px,' + shift + 'px)',
        transition: 'transform var(--duration-fast) var(--ease-pop), box-shadow var(--duration-fast) var(--ease-pop), background var(--duration-fast)',
        cursor: disabled ? 'not-allowed' : 'pointer', opacity: disabled ? 0.45 : 1, ...style }} {...rest}>
      {icon && <Icon name={icon} size={s.ic} />}
      {children}
      {iconRight && <Icon name={iconRight} size={s.ic} />}
    </button>
  );
}
