import React, { useState } from 'react';
export function Tooltip({ label, placement = 'top', open, children, style }) {
  const [hover, setHover] = useState(false);
  const show = open != null ? open : hover;
  const top = placement === 'top';
  return (
    <span onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)} style={{ position: 'relative', display: 'inline-flex', ...style }}>
      {children}
      {show && <span role="tooltip" style={{ position: 'absolute', left: '50%', [top ? 'bottom' : 'top']: 'calc(100% + 10px)', transform: 'translateX(-50%)', zIndex: 50, whiteSpace: 'nowrap', padding: '6px 10px', background: 'var(--surface-inverse)', color: 'var(--text-inverse)', borderRadius: 'var(--radius-sm)', font: 'var(--type-letter)', fontSize: 13, textTransform: 'uppercase', pointerEvents: 'none' }}>
        {label}
        <span style={{ position: 'absolute', left: '50%', [top ? 'top' : 'bottom']: '100%', marginLeft: -6, width: 0, height: 0, borderLeft: '6px solid transparent', borderRight: '6px solid transparent', [top ? 'borderTop' : 'borderBottom']: '7px solid var(--surface-inverse)' }} />
      </span>}
    </span>
  );
}
