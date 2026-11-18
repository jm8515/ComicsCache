import React from 'react';
export function SpeechBubble({ variant = 'speech', tail = 'left', children, style }) {
  if (variant === 'caption') {
    return <div style={{ display: 'inline-block', padding: '8px 14px', background: 'var(--accent-secondary)', color: 'var(--ink-900)', border: 'var(--border-base) solid var(--border-ink)', boxShadow: 'var(--shadow-pop-sm)', font: 'var(--type-letter)', textTransform: 'uppercase', letterSpacing: '.02em', ...style }}>{children}</div>;
  }
  const thought = variant === 'thought';
  const side = tail === 'right' ? { right: 36 } : { left: 36 };
  return (
    <div style={{ position: 'relative', display: 'inline-block', marginBottom: tail === 'none' ? 0 : 22, ...style }}>
      <div style={{ position: 'relative', zIndex: 1, padding: thought ? '16px 24px' : '14px 22px', background: 'var(--paper-50)', color: 'var(--ink-900)', border: 'var(--border-base) solid var(--ink-900)', borderRadius: thought ? 'var(--radius-pill)' : 'var(--radius-bubble)', font: 'var(--type-letter)', textTransform: 'uppercase', textAlign: 'center' }}>{children}</div>
      {tail !== 'none' && !thought && <>
        <span style={{ position: 'absolute', bottom: -20, ...side, width: 0, height: 0, borderLeft: '12px solid transparent', borderRight: '12px solid transparent', borderTop: '22px solid var(--ink-900)', transform: tail === 'right' ? 'skewX(-25deg)' : 'skewX(25deg)' }} />
        <span style={{ position: 'absolute', bottom: -14, ...(tail === 'right' ? { right: 40 } : { left: 40 }), zIndex: 2, width: 0, height: 0, borderLeft: '8px solid transparent', borderRight: '8px solid transparent', borderTop: '16px solid var(--paper-50)', transform: tail === 'right' ? 'skewX(-25deg)' : 'skewX(25deg)' }} />
      </>}
      {tail !== 'none' && thought && <>
        <span style={{ position: 'absolute', bottom: -12, ...side, width: 14, height: 14, background: 'var(--paper-50)', border: 'var(--border-base) solid var(--ink-900)', borderRadius: '50%' }} />
        <span style={{ position: 'absolute', bottom: -24, ...(tail === 'right' ? { right: 26 } : { left: 26 }), width: 8, height: 8, background: 'var(--paper-50)', border: 'var(--border-thin) solid var(--ink-900)', borderRadius: '50%' }} />
      </>}
    </div>
  );
}
