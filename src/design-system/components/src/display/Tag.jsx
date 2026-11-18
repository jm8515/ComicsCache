import React from 'react';
import { Icon } from '../core/Icon.jsx';
export function Tag({ selected, onClick, onRemove, icon, children, style }) {
  return (
    <span onClick={onClick} style={{ display: 'inline-flex', alignItems: 'center', gap: 6, height: 30, padding: onRemove ? '0 6px 0 12px' : '0 12px',
      background: selected ? 'var(--surface-inverse)' : 'var(--surface-card)', color: selected ? 'var(--text-inverse)' : 'var(--text-primary)', border: 'var(--border-thin) solid var(--border-ink)',
      borderRadius: 'var(--radius-pill)', font: 'var(--type-small)', fontWeight: 600, cursor: onClick ? 'pointer' : 'default', whiteSpace: 'nowrap', userSelect: 'none', ...style }}>
      {icon && <Icon name={icon} size={14} />}
      {children}
      {onRemove && <span role="button" aria-label="Remove" onClick={(e) => { e.stopPropagation(); onRemove(); }} style={{ display: 'inline-flex', width: 20, height: 20, alignItems: 'center', justifyContent: 'center', borderRadius: '50%', cursor: 'pointer' }}><Icon name="x" size={14} /></span>}
    </span>
  );
}
