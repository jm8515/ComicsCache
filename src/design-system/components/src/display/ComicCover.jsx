import React, { useState } from 'react';
import { Badge } from './Badge.jsx';
export function ComicCover({ title, issue, subtitle, src, color = 'var(--process-cyan-500)', progress, status, width = 160, hideCaption, onClick, style }) {
  const [hover, setHover] = useState(false);
  const ref = React.useRef(null);
  const [w, setW] = useState(typeof width === 'number' ? width : 160);
  React.useEffect(() => { if (!ref.current || typeof ResizeObserver === 'undefined') return; const ro = new ResizeObserver((es) => { const cw = es[0].contentRect.width; if (cw) setW(cw); }); ro.observe(ref.current); return () => ro.disconnect(); }, []);
  return (
    <div onClick={onClick} onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}
      style={{ width, display: 'flex', flexDirection: 'column', gap: 10, cursor: onClick ? 'pointer' : 'default', ...style }}>
      <div ref={ref} style={{ position: 'relative', aspectRatio: '2 / 3', background: color, border: 'var(--border-base) solid var(--border-ink)', boxShadow: hover ? 'var(--shadow-pop-lg)' : 'var(--shadow-pop)',
        transform: hover ? 'translate(-2px,-2px) rotate(-1deg)' : 'none', transition: 'transform var(--duration-base) var(--ease-pop), box-shadow var(--duration-base) var(--ease-pop)', overflow: 'hidden' }}>
        {src ? <img src={src} alt={title} style={{ width: '100%', height: '100%', objectFit: 'cover', display: 'block' }} /> : <>
          <div style={{ position: 'absolute', inset: 0, backgroundImage: 'var(--halftone-paper)', backgroundSize: 'var(--halftone-size)' }} />
          <div style={{ position: 'absolute', left: 0, right: 0, top: 0, padding: '10px 10px 0', fontFamily: 'var(--font-display)', fontSize: Math.round(w * 0.17), lineHeight: 0.9, color: 'var(--paper-50)', textShadow: '2px 2px 0 var(--ink-900)', textTransform: 'uppercase', letterSpacing: '.02em' }}>{title}</div>
        </>}
        {issue != null && <div style={{ position: 'absolute', left: 8, bottom: progress != null ? 14 : 8, minWidth: 30, height: 26, padding: '0 6px', display: 'flex', alignItems: 'center', justifyContent: 'center', background: 'var(--paper-50)', border: 'var(--border-thin) solid var(--border-ink)', fontFamily: 'var(--font-display)', fontSize: 17, color: 'var(--ink-900)' }}>#{issue}</div>}
        {status === 'new' && <Badge tone="red" shape="burst" size={Math.round(w * 0.34)} style={{ position: 'absolute', right: -4, top: -4 }}>NEW!</Badge>}
        {status === 'read' && <div style={{ position: 'absolute', right: 6, top: 6 }}><Badge tone="green">Read</Badge></div>}
        {progress != null && <div style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: 7, background: 'var(--ink-900)' }}><div style={{ width: Math.round(progress * 100) + '%', height: '100%', background: 'var(--accent-secondary)' }} /></div>}
      </div>
      {!hideCaption && (subtitle || title) && <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
        <div style={{ font: 'var(--type-title)', fontSize: 15, color: 'var(--text-primary)', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>{title}{issue != null ? ' #' + issue : ''}</div>
        {subtitle && <div style={{ font: 'var(--type-meta)', color: 'var(--text-secondary)', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>{subtitle}</div>}
      </div>}
    </div>
  );
}
