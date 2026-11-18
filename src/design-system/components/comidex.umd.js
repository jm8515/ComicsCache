/* @ds-bundle: {"format":4,"namespace":"ComiDexDesignSystem_31e905","components":[{"name":"Button","sourcePath":"components/actions/Button.jsx"},{"name":"IconButton","sourcePath":"components/actions/IconButton.jsx"},{"name":"Icon","sourcePath":"components/core/Icon.jsx"},{"name":"Badge","sourcePath":"components/display/Badge.jsx"},{"name":"ComicCover","sourcePath":"components/display/ComicCover.jsx"},{"name":"ProgressBar","sourcePath":"components/display/ProgressBar.jsx"},{"name":"SpeechBubble","sourcePath":"components/display/SpeechBubble.jsx"},{"name":"Tag","sourcePath":"components/display/Tag.jsx"},{"name":"Dialog","sourcePath":"components/feedback/Dialog.jsx"},{"name":"Toast","sourcePath":"components/feedback/Toast.jsx"},{"name":"Tooltip","sourcePath":"components/feedback/Tooltip.jsx"},{"name":"Checkbox","sourcePath":"components/forms/Checkbox.jsx"},{"name":"Input","sourcePath":"components/forms/Input.jsx"},{"name":"Select","sourcePath":"components/forms/Select.jsx"},{"name":"Switch","sourcePath":"components/forms/Switch.jsx"},{"name":"Tabs","sourcePath":"components/navigation/Tabs.jsx"}],"sourceHashes":{"components/actions/Button.jsx":"f482126645dc","components/actions/IconButton.jsx":"9b566bd67072","components/core/Icon.jsx":"063e1d1dc479","components/display/Badge.jsx":"6802756ac8b6","components/display/ComicCover.jsx":"ba84ec4de3d2","components/display/ProgressBar.jsx":"79926c7c87e7","components/display/SpeechBubble.jsx":"28eef0d9464a","components/display/Tag.jsx":"5cd480520760","components/feedback/Dialog.jsx":"7d5a6a1d3a86","components/feedback/Toast.jsx":"d8d99cb96538","components/feedback/Tooltip.jsx":"a9362050528b","components/forms/Checkbox.jsx":"ad83b8a5fa5c","components/forms/Input.jsx":"02130e4c71a9","components/forms/Select.jsx":"fabb2c2692ac","components/forms/Switch.jsx":"b8acb6c0a212","components/navigation/Tabs.jsx":"c7dc6380c469","ui_kits/web-app/LibraryScreen.jsx":"c80b1b25e555","ui_kits/web-app/ReaderScreen.jsx":"fdbd4cb89969","ui_kits/web-app/SeriesScreen.jsx":"c32de5b246cb","ui_kits/web-app/SettingsScreen.jsx":"1c53700958d3","ui_kits/web-app/Sidebar.jsx":"d335aeec4a56","ui_kits/web-app/TopBar.jsx":"17cf61a709b8","ui_kits/web-app/data.js":"ff0e988bc7d3"},"inlinedExternals":[],"unexposedExports":[]} */

(() => {

const __ds_ns = (window.ComiDexDesignSystem_31e905 = window.ComiDexDesignSystem_31e905 || {});

const __ds_scope = {};

(__ds_ns.__errors = __ds_ns.__errors || []);

// components/core/Icon.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
function Icon({
  name,
  size = 20,
  color = 'currentColor',
  style,
  ...rest
}) {
  return /*#__PURE__*/React.createElement("i", _extends({
    className: 'icon-' + name,
    "aria-hidden": "true",
    style: {
      fontSize: size,
      width: size,
      height: size,
      lineHeight: 1,
      color,
      display: 'inline-flex',
      alignItems: 'center',
      justifyContent: 'center',
      flexShrink: 0,
      fontStyle: 'normal',
      ...style
    }
  }, rest));
}
Object.assign(__ds_scope, { Icon });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/core/Icon.jsx", error: String((e && e.message) || e) }); }

// components/actions/Button.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const {
  useState
} = React;
const VARIANTS = {
  primary: {
    bg: 'var(--accent-primary)',
    fg: 'var(--text-on-accent)'
  },
  secondary: {
    bg: 'var(--accent-secondary)',
    fg: 'var(--text-on-yellow)'
  },
  outline: {
    bg: 'var(--surface-card)',
    fg: 'var(--text-primary)'
  },
  ink: {
    bg: 'var(--surface-inverse)',
    fg: 'var(--text-inverse)'
  },
  ghost: {
    bg: 'transparent',
    fg: 'currentColor',
    flat: true
  }
};
const SIZES = {
  sm: {
    h: 32,
    px: 12,
    fs: 16,
    ic: 16
  },
  md: {
    h: 40,
    px: 18,
    fs: 20,
    ic: 18
  },
  lg: {
    h: 52,
    px: 26,
    fs: 26,
    ic: 22
  }
};
function Button({
  variant = 'primary',
  size = 'md',
  icon,
  iconRight,
  disabled,
  fullWidth,
  children,
  style,
  ...rest
}) {
  const [hover, setHover] = useState(false);
  const [press, setPress] = useState(false);
  const v = VARIANTS[variant] || VARIANTS.primary;
  const s = SIZES[size] || SIZES.md;
  const off = disabled || v.flat ? 0 : press ? 1 : hover ? 6 : 4;
  const shift = disabled || v.flat ? 0 : press ? 3 : hover ? -2 : 0;
  return /*#__PURE__*/React.createElement("button", _extends({
    disabled: disabled,
    onMouseEnter: () => setHover(true),
    onMouseLeave: () => {
      setHover(false);
      setPress(false);
    },
    onMouseDown: () => setPress(true),
    onMouseUp: () => setPress(false),
    style: {
      display: fullWidth ? 'flex' : 'inline-flex',
      width: fullWidth ? '100%' : undefined,
      alignItems: 'center',
      justifyContent: 'center',
      gap: 8,
      height: s.h,
      padding: '0 ' + s.px + 'px',
      fontFamily: 'var(--font-display)',
      fontSize: s.fs,
      letterSpacing: 'var(--tracking-display)',
      lineHeight: 1,
      textTransform: 'uppercase',
      whiteSpace: 'nowrap',
      background: v.flat && hover && !disabled ? 'rgba(127,127,127,.18)' : v.bg,
      color: v.fg,
      border: v.flat ? 'var(--border-base) solid transparent' : 'var(--border-base) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      boxShadow: off ? off + 'px ' + off + 'px 0 var(--shadow-color)' : 'none',
      transform: 'translate(' + shift + 'px,' + shift + 'px)',
      transition: 'transform var(--duration-fast) var(--ease-pop), box-shadow var(--duration-fast) var(--ease-pop), background var(--duration-fast)',
      cursor: disabled ? 'not-allowed' : 'pointer',
      opacity: disabled ? 0.45 : 1,
      ...style
    }
  }, rest), icon && /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: icon,
    size: s.ic
  }), children, iconRight && /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: iconRight,
    size: s.ic
  }));
}
Object.assign(__ds_scope, { Button });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/actions/Button.jsx", error: String((e && e.message) || e) }); }

// components/actions/IconButton.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const {
  useState
} = React;
const VARIANTS = {
  primary: {
    bg: 'var(--accent-primary)',
    fg: 'var(--text-on-accent)'
  },
  secondary: {
    bg: 'var(--accent-secondary)',
    fg: 'var(--text-on-yellow)'
  },
  outline: {
    bg: 'var(--surface-card)',
    fg: 'var(--text-primary)'
  },
  ink: {
    bg: 'var(--surface-inverse)',
    fg: 'var(--text-inverse)'
  },
  ghost: {
    bg: 'transparent',
    fg: 'currentColor',
    flat: true
  }
};
const SIZES = {
  sm: {
    d: 32,
    ic: 16
  },
  md: {
    d: 40,
    ic: 20
  },
  lg: {
    d: 48,
    ic: 24
  }
};
function IconButton({
  icon,
  label,
  variant = 'outline',
  size = 'md',
  active,
  disabled,
  style,
  ...rest
}) {
  const [hover, setHover] = useState(false);
  const [press, setPress] = useState(false);
  const v = active ? VARIANTS.secondary : VARIANTS[variant] || VARIANTS.outline;
  const s = SIZES[size] || SIZES.md;
  const flat = v.flat || disabled;
  const off = flat ? 0 : press ? 1 : hover ? 4 : 3;
  const shift = flat ? 0 : press ? 2 : hover ? -1 : 0;
  return /*#__PURE__*/React.createElement("button", _extends({
    "aria-label": label,
    title: label,
    disabled: disabled,
    onMouseEnter: () => setHover(true),
    onMouseLeave: () => {
      setHover(false);
      setPress(false);
    },
    onMouseDown: () => setPress(true),
    onMouseUp: () => setPress(false),
    style: {
      width: s.d,
      height: s.d,
      display: 'inline-flex',
      alignItems: 'center',
      justifyContent: 'center',
      padding: 0,
      flexShrink: 0,
      background: v.flat && hover ? 'rgba(127,127,127,.18)' : v.bg,
      color: v.fg,
      border: v.flat ? 'var(--border-base) solid transparent' : 'var(--border-base) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      boxShadow: off ? off + 'px ' + off + 'px 0 var(--shadow-color)' : 'none',
      transform: 'translate(' + shift + 'px,' + shift + 'px)',
      transition: 'transform var(--duration-fast) var(--ease-pop), box-shadow var(--duration-fast) var(--ease-pop)',
      cursor: disabled ? 'not-allowed' : 'pointer',
      opacity: disabled ? 0.45 : 1,
      ...style
    }
  }, rest), /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: icon,
    size: s.ic
  }));
}
Object.assign(__ds_scope, { IconButton });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/actions/IconButton.jsx", error: String((e && e.message) || e) }); }

// components/display/Badge.jsx
try { (() => {
const TONES = {
  red: {
    bg: 'var(--accent-primary)',
    fg: '#fff'
  },
  yellow: {
    bg: 'var(--accent-secondary)',
    fg: 'var(--text-on-yellow)'
  },
  cyan: {
    bg: 'var(--accent-tertiary)',
    fg: '#fff'
  },
  ink: {
    bg: 'var(--surface-inverse)',
    fg: 'var(--text-inverse)'
  },
  paper: {
    bg: 'var(--surface-card)',
    fg: 'var(--text-primary)'
  },
  green: {
    bg: 'var(--success)',
    fg: '#fff'
  }
};
function burst(n) {
  const pts = [];
  for (let i = 0; i < n * 2; i++) {
    const a = Math.PI * i / n - Math.PI / 2;
    const r = i % 2 ? 38 : 50;
    pts.push((50 + r * Math.cos(a)).toFixed(1) + '% ' + (50 + r * Math.sin(a)).toFixed(1) + '%');
  }
  return 'polygon(' + pts.join(',') + ')';
}
const BURST = burst(12);
function Badge({
  tone = 'ink',
  shape = 'rect',
  size = 56,
  children,
  style
}) {
  const t = TONES[tone] || TONES.ink;
  if (shape === 'burst') {
    return /*#__PURE__*/React.createElement("span", {
      style: {
        width: size,
        height: size,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        background: t.bg,
        color: t.fg,
        clipPath: BURST,
        fontFamily: 'var(--font-display)',
        fontSize: Math.round(size * 0.3),
        letterSpacing: '.02em',
        lineHeight: 1,
        transform: 'rotate(-8deg)',
        ...style
      }
    }, children);
  }
  return /*#__PURE__*/React.createElement("span", {
    style: {
      display: 'inline-flex',
      alignItems: 'center',
      gap: 4,
      height: 22,
      padding: '0 8px',
      background: t.bg,
      color: t.fg,
      border: 'var(--border-thin) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      font: 'var(--type-label)',
      fontSize: 11,
      letterSpacing: 'var(--tracking-label)',
      textTransform: 'uppercase',
      whiteSpace: 'nowrap',
      ...style
    }
  }, children);
}
Object.assign(__ds_scope, { Badge });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/display/Badge.jsx", error: String((e && e.message) || e) }); }

// components/display/ComicCover.jsx
try { (() => {
const {
  useState
} = React;
function ComicCover({
  title,
  issue,
  subtitle,
  src,
  color = 'var(--process-cyan-500)',
  progress,
  status,
  width = 160,
  hideCaption,
  onClick,
  style
}) {
  const [hover, setHover] = useState(false);
  const ref = React.useRef(null);
  const [w, setW] = useState(typeof width === 'number' ? width : 160);
  React.useEffect(() => {
    if (!ref.current || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(es => {
      const cw = es[0].contentRect.width;
      if (cw) setW(cw);
    });
    ro.observe(ref.current);
    return () => ro.disconnect();
  }, []);
  return /*#__PURE__*/React.createElement("div", {
    onClick: onClick,
    onMouseEnter: () => setHover(true),
    onMouseLeave: () => setHover(false),
    style: {
      width,
      display: 'flex',
      flexDirection: 'column',
      gap: 10,
      cursor: onClick ? 'pointer' : 'default',
      ...style
    }
  }, /*#__PURE__*/React.createElement("div", {
    ref: ref,
    style: {
      position: 'relative',
      aspectRatio: '2 / 3',
      background: color,
      border: 'var(--border-base) solid var(--border-ink)',
      boxShadow: hover ? 'var(--shadow-pop-lg)' : 'var(--shadow-pop)',
      transform: hover ? 'translate(-2px,-2px) rotate(-1deg)' : 'none',
      transition: 'transform var(--duration-base) var(--ease-pop), box-shadow var(--duration-base) var(--ease-pop)',
      overflow: 'hidden'
    }
  }, src ? /*#__PURE__*/React.createElement("img", {
    src: src,
    alt: title,
    style: {
      width: '100%',
      height: '100%',
      objectFit: 'cover',
      display: 'block'
    }
  }) : /*#__PURE__*/React.createElement(React.Fragment, null, /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      inset: 0,
      backgroundImage: 'var(--halftone-paper)',
      backgroundSize: 'var(--halftone-size)'
    }
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      left: 0,
      right: 0,
      top: 0,
      padding: '10px 10px 0',
      fontFamily: 'var(--font-display)',
      fontSize: Math.round(w * 0.17),
      lineHeight: 0.9,
      color: 'var(--paper-50)',
      textShadow: '2px 2px 0 var(--ink-900)',
      textTransform: 'uppercase',
      letterSpacing: '.02em'
    }
  }, title)), issue != null && /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      left: 8,
      bottom: progress != null ? 14 : 8,
      minWidth: 30,
      height: 26,
      padding: '0 6px',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      background: 'var(--paper-50)',
      border: 'var(--border-thin) solid var(--border-ink)',
      fontFamily: 'var(--font-display)',
      fontSize: 17,
      color: 'var(--ink-900)'
    }
  }, "#", issue), status === 'new' && /*#__PURE__*/React.createElement(__ds_scope.Badge, {
    tone: "red",
    shape: "burst",
    size: Math.round(w * 0.34),
    style: {
      position: 'absolute',
      right: -4,
      top: -4
    }
  }, "NEW!"), status === 'read' && /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      right: 6,
      top: 6
    }
  }, /*#__PURE__*/React.createElement(__ds_scope.Badge, {
    tone: "green"
  }, "Read")), progress != null && /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      left: 0,
      right: 0,
      bottom: 0,
      height: 7,
      background: 'var(--ink-900)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      width: Math.round(progress * 100) + '%',
      height: '100%',
      background: 'var(--accent-secondary)'
    }
  }))), !hideCaption && (subtitle || title) && /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 2,
      minWidth: 0
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-title)',
      fontSize: 15,
      color: 'var(--text-primary)',
      whiteSpace: 'nowrap',
      overflow: 'hidden',
      textOverflow: 'ellipsis'
    }
  }, title, issue != null ? ' #' + issue : ''), subtitle && /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-meta)',
      color: 'var(--text-secondary)',
      whiteSpace: 'nowrap',
      overflow: 'hidden',
      textOverflow: 'ellipsis'
    }
  }, subtitle)));
}
Object.assign(__ds_scope, { ComicCover });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/display/ComicCover.jsx", error: String((e && e.message) || e) }); }

// components/display/ProgressBar.jsx
try { (() => {
const TONES = {
  yellow: 'var(--accent-secondary)',
  red: 'var(--accent-primary)',
  cyan: 'var(--accent-tertiary)',
  green: 'var(--success)'
};
function ProgressBar({
  value = 0,
  max = 100,
  tone = 'yellow',
  size = 'md',
  label,
  style
}) {
  const pct = Math.max(0, Math.min(100, value / max * 100));
  const h = size === 'sm' ? 8 : size === 'lg' ? 18 : 12;
  return /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 6,
      ...style
    }
  }, label && /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      justifyContent: 'space-between',
      font: 'var(--type-meta)',
      color: 'var(--text-secondary)'
    }
  }, /*#__PURE__*/React.createElement("span", null, label), /*#__PURE__*/React.createElement("span", null, Math.round(pct), "%")), /*#__PURE__*/React.createElement("div", {
    role: "progressbar",
    "aria-valuenow": value,
    "aria-valuemax": max,
    style: {
      height: h,
      background: 'var(--surface-sunken)',
      border: 'var(--border-thin) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      overflow: 'hidden'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      width: pct + '%',
      height: '100%',
      background: TONES[tone] || tone,
      backgroundImage: 'repeating-linear-gradient(-45deg, rgba(18,18,18,.14) 0 4px, transparent 4px 8px)',
      borderRight: pct > 0 && pct < 100 ? 'var(--border-thin) solid var(--border-ink)' : 0,
      transition: 'width var(--duration-slow) var(--ease-out)'
    }
  })));
}
Object.assign(__ds_scope, { ProgressBar });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/display/ProgressBar.jsx", error: String((e && e.message) || e) }); }

// components/display/SpeechBubble.jsx
try { (() => {
function SpeechBubble({
  variant = 'speech',
  tail = 'left',
  children,
  style
}) {
  if (variant === 'caption') {
    return /*#__PURE__*/React.createElement("div", {
      style: {
        display: 'inline-block',
        padding: '8px 14px',
        background: 'var(--accent-secondary)',
        color: 'var(--ink-900)',
        border: 'var(--border-base) solid var(--border-ink)',
        boxShadow: 'var(--shadow-pop-sm)',
        font: 'var(--type-letter)',
        textTransform: 'uppercase',
        letterSpacing: '.02em',
        ...style
      }
    }, children);
  }
  const thought = variant === 'thought';
  const side = tail === 'right' ? {
    right: 36
  } : {
    left: 36
  };
  return /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'relative',
      display: 'inline-block',
      marginBottom: tail === 'none' ? 0 : 22,
      ...style
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'relative',
      zIndex: 1,
      padding: thought ? '16px 24px' : '14px 22px',
      background: 'var(--paper-50)',
      color: 'var(--ink-900)',
      border: 'var(--border-base) solid var(--ink-900)',
      borderRadius: thought ? 'var(--radius-pill)' : 'var(--radius-bubble)',
      font: 'var(--type-letter)',
      textTransform: 'uppercase',
      textAlign: 'center'
    }
  }, children), tail !== 'none' && !thought && /*#__PURE__*/React.createElement(React.Fragment, null, /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      bottom: -20,
      ...side,
      width: 0,
      height: 0,
      borderLeft: '12px solid transparent',
      borderRight: '12px solid transparent',
      borderTop: '22px solid var(--ink-900)',
      transform: tail === 'right' ? 'skewX(-25deg)' : 'skewX(25deg)'
    }
  }), /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      bottom: -14,
      ...(tail === 'right' ? {
        right: 40
      } : {
        left: 40
      }),
      zIndex: 2,
      width: 0,
      height: 0,
      borderLeft: '8px solid transparent',
      borderRight: '8px solid transparent',
      borderTop: '16px solid var(--paper-50)',
      transform: tail === 'right' ? 'skewX(-25deg)' : 'skewX(25deg)'
    }
  })), tail !== 'none' && thought && /*#__PURE__*/React.createElement(React.Fragment, null, /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      bottom: -12,
      ...side,
      width: 14,
      height: 14,
      background: 'var(--paper-50)',
      border: 'var(--border-base) solid var(--ink-900)',
      borderRadius: '50%'
    }
  }), /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      bottom: -24,
      ...(tail === 'right' ? {
        right: 26
      } : {
        left: 26
      }),
      width: 8,
      height: 8,
      background: 'var(--paper-50)',
      border: 'var(--border-thin) solid var(--ink-900)',
      borderRadius: '50%'
    }
  })));
}
Object.assign(__ds_scope, { SpeechBubble });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/display/SpeechBubble.jsx", error: String((e && e.message) || e) }); }

// components/display/Tag.jsx
try { (() => {
function Tag({
  selected,
  onClick,
  onRemove,
  icon,
  children,
  style
}) {
  return /*#__PURE__*/React.createElement("span", {
    onClick: onClick,
    style: {
      display: 'inline-flex',
      alignItems: 'center',
      gap: 6,
      height: 30,
      padding: onRemove ? '0 6px 0 12px' : '0 12px',
      background: selected ? 'var(--surface-inverse)' : 'var(--surface-card)',
      color: selected ? 'var(--text-inverse)' : 'var(--text-primary)',
      border: 'var(--border-thin) solid var(--border-ink)',
      borderRadius: 'var(--radius-pill)',
      font: 'var(--type-small)',
      fontWeight: 600,
      cursor: onClick ? 'pointer' : 'default',
      whiteSpace: 'nowrap',
      userSelect: 'none',
      ...style
    }
  }, icon && /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: icon,
    size: 14
  }), children, onRemove && /*#__PURE__*/React.createElement("span", {
    role: "button",
    "aria-label": "Remove",
    onClick: e => {
      e.stopPropagation();
      onRemove();
    },
    style: {
      display: 'inline-flex',
      width: 20,
      height: 20,
      alignItems: 'center',
      justifyContent: 'center',
      borderRadius: '50%',
      cursor: 'pointer'
    }
  }, /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: "x",
    size: 14
  })));
}
Object.assign(__ds_scope, { Tag });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/display/Tag.jsx", error: String((e && e.message) || e) }); }

// components/feedback/Dialog.jsx
try { (() => {
function Dialog({
  open = true,
  title,
  children,
  actions,
  onClose,
  width = 480,
  inline,
  style
}) {
  if (!open) return null;
  const panel = /*#__PURE__*/React.createElement("div", {
    role: "dialog",
    "aria-label": title,
    style: {
      width,
      maxWidth: '100%',
      background: 'var(--surface-card)',
      border: 'var(--border-heavy) solid var(--border-ink)',
      boxShadow: 'var(--shadow-pop-xl)',
      ...style
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      gap: 12,
      padding: '10px 10px 10px 18px',
      background: 'var(--accent-secondary)',
      borderBottom: 'var(--border-base) solid var(--border-ink)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-h3)',
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase',
      color: 'var(--ink-900)'
    }
  }, title), onClose && /*#__PURE__*/React.createElement(__ds_scope.IconButton, {
    icon: "x",
    label: "Close",
    size: "sm",
    variant: "ghost",
    onClick: onClose
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      padding: 20,
      font: 'var(--type-body)',
      color: 'var(--text-primary)'
    }
  }, children), actions && /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      justifyContent: 'flex-end',
      gap: 12,
      padding: '0 20px 20px'
    }
  }, actions));
  if (inline) return panel;
  return /*#__PURE__*/React.createElement("div", {
    onClick: onClose,
    style: {
      position: 'fixed',
      inset: 0,
      zIndex: 100,
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      padding: 24,
      background: 'var(--surface-overlay)',
      backgroundImage: 'var(--halftone-ink)',
      backgroundSize: 'var(--halftone-size)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    onClick: e => e.stopPropagation()
  }, panel));
}
Object.assign(__ds_scope, { Dialog });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/feedback/Dialog.jsx", error: String((e && e.message) || e) }); }

// components/feedback/Toast.jsx
try { (() => {
const TONES = {
  success: {
    bg: 'var(--success)',
    icon: 'check',
    fg: '#fff'
  },
  info: {
    bg: 'var(--info)',
    icon: 'info',
    fg: '#fff'
  },
  warning: {
    bg: 'var(--accent-secondary)',
    icon: 'triangle-alert',
    fg: 'var(--text-on-yellow)'
  },
  danger: {
    bg: 'var(--danger)',
    icon: 'octagon-x',
    fg: '#fff'
  }
};
function Toast({
  tone = 'success',
  title,
  message,
  onClose,
  style
}) {
  const t = TONES[tone] || TONES.success;
  return /*#__PURE__*/React.createElement("div", {
    role: "status",
    style: {
      display: 'flex',
      alignItems: 'stretch',
      width: 360,
      maxWidth: '100%',
      background: 'var(--surface-card)',
      border: 'var(--border-base) solid var(--border-ink)',
      boxShadow: 'var(--shadow-pop)',
      ...style
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      width: 44,
      flexShrink: 0,
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      background: t.bg,
      color: t.fg,
      borderRight: 'var(--border-base) solid var(--border-ink)'
    }
  }, /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: t.icon,
    size: 22
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      flex: 1,
      minWidth: 0,
      padding: '10px 12px',
      display: 'flex',
      flexDirection: 'column',
      gap: 2
    }
  }, title && /*#__PURE__*/React.createElement("div", {
    style: {
      fontFamily: 'var(--font-display)',
      fontSize: 20,
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase',
      lineHeight: 1.05,
      color: 'var(--text-primary)'
    }
  }, title), message && /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-small)',
      color: 'var(--text-secondary)'
    }
  }, message)), onClose && /*#__PURE__*/React.createElement("button", {
    "aria-label": "Dismiss",
    onClick: onClose,
    style: {
      border: 0,
      background: 'transparent',
      padding: '8px 10px',
      cursor: 'pointer',
      color: 'var(--text-primary)',
      alignSelf: 'flex-start'
    }
  }, /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: "x",
    size: 16
  })));
}
Object.assign(__ds_scope, { Toast });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/feedback/Toast.jsx", error: String((e && e.message) || e) }); }

// components/feedback/Tooltip.jsx
try { (() => {
const {
  useState
} = React;
function Tooltip({
  label,
  placement = 'top',
  open,
  children,
  style
}) {
  const [hover, setHover] = useState(false);
  const show = open != null ? open : hover;
  const top = placement === 'top';
  return /*#__PURE__*/React.createElement("span", {
    onMouseEnter: () => setHover(true),
    onMouseLeave: () => setHover(false),
    style: {
      position: 'relative',
      display: 'inline-flex',
      ...style
    }
  }, children, show && /*#__PURE__*/React.createElement("span", {
    role: "tooltip",
    style: {
      position: 'absolute',
      left: '50%',
      [top ? 'bottom' : 'top']: 'calc(100% + 10px)',
      transform: 'translateX(-50%)',
      zIndex: 50,
      whiteSpace: 'nowrap',
      padding: '6px 10px',
      background: 'var(--surface-inverse)',
      color: 'var(--text-inverse)',
      borderRadius: 'var(--radius-sm)',
      font: 'var(--type-letter)',
      fontSize: 13,
      textTransform: 'uppercase',
      pointerEvents: 'none'
    }
  }, label, /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      left: '50%',
      [top ? 'top' : 'bottom']: '100%',
      marginLeft: -6,
      width: 0,
      height: 0,
      borderLeft: '6px solid transparent',
      borderRight: '6px solid transparent',
      [top ? 'borderTop' : 'borderBottom']: '7px solid var(--surface-inverse)'
    }
  })));
}
Object.assign(__ds_scope, { Tooltip });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/feedback/Tooltip.jsx", error: String((e && e.message) || e) }); }

// components/forms/Checkbox.jsx
try { (() => {
function Checkbox({
  checked,
  onChange,
  label,
  disabled,
  style
}) {
  return /*#__PURE__*/React.createElement("label", {
    style: {
      display: 'inline-flex',
      alignItems: 'center',
      gap: 10,
      cursor: disabled ? 'not-allowed' : 'pointer',
      opacity: disabled ? 0.5 : 1,
      font: 'var(--type-body)',
      fontWeight: 500,
      color: 'var(--text-primary)',
      ...style
    }
  }, /*#__PURE__*/React.createElement("input", {
    type: "checkbox",
    checked: !!checked,
    disabled: disabled,
    onChange: e => onChange && onChange(e.target.checked),
    style: {
      position: 'absolute',
      opacity: 0,
      width: 1,
      height: 1
    }
  }), /*#__PURE__*/React.createElement("span", {
    style: {
      width: 22,
      height: 22,
      flexShrink: 0,
      display: 'inline-flex',
      alignItems: 'center',
      justifyContent: 'center',
      background: checked ? 'var(--accent-secondary)' : 'var(--surface-card)',
      border: 'var(--border-base) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      boxShadow: checked ? 'var(--shadow-pop-sm)' : 'none',
      transition: 'all var(--duration-fast) var(--ease-pop)'
    }
  }, checked && /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: "check",
    size: 16,
    color: "var(--text-on-yellow)",
    style: {
      fontWeight: 900
    }
  })), label);
}
Object.assign(__ds_scope, { Checkbox });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Checkbox.jsx", error: String((e && e.message) || e) }); }

// components/forms/Input.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const {
  useState
} = React;
function Input({
  label,
  hint,
  error,
  icon,
  size = 'md',
  disabled,
  style,
  inputStyle,
  onFocus,
  onBlur,
  ...rest
}) {
  const [focus, setFocus] = useState(false);
  return /*#__PURE__*/React.createElement("label", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 6,
      minWidth: 0,
      ...style
    }
  }, label && /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-label)',
      textTransform: 'uppercase',
      letterSpacing: 'var(--tracking-label)',
      color: 'var(--text-primary)'
    }
  }, label), /*#__PURE__*/React.createElement("span", {
    style: {
      display: 'flex',
      alignItems: 'center',
      gap: 8,
      height: size === 'sm' ? 34 : 42,
      padding: '0 12px',
      background: disabled ? 'var(--surface-sunken)' : focus ? 'var(--zap-yellow-100)' : 'var(--surface-card)',
      color: 'var(--text-primary)',
      border: 'var(--border-base) solid ' + (error ? 'var(--danger)' : 'var(--border-ink)'),
      borderRadius: 'var(--radius-sm)',
      boxShadow: focus ? 'var(--shadow-pop-sm)' : 'none',
      transition: 'background var(--duration-fast), box-shadow var(--duration-fast)',
      opacity: disabled ? 0.6 : 1
    }
  }, icon && /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: icon,
    size: 18,
    color: "var(--text-secondary)"
  }), /*#__PURE__*/React.createElement("input", _extends({
    disabled: disabled,
    onFocus: e => {
      setFocus(true);
      onFocus && onFocus(e);
    },
    onBlur: e => {
      setFocus(false);
      onBlur && onBlur(e);
    },
    style: {
      flex: 1,
      minWidth: 0,
      border: 0,
      outline: 0,
      background: 'transparent',
      font: 'var(--type-body)',
      fontWeight: 500,
      color: 'inherit',
      ...inputStyle
    }
  }, rest))), (error || hint) && /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-small)',
      fontSize: 13,
      color: error ? 'var(--danger)' : 'var(--text-secondary)',
      fontWeight: error ? 700 : 400
    }
  }, error || hint));
}
Object.assign(__ds_scope, { Input });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Input.jsx", error: String((e && e.message) || e) }); }

// components/forms/Select.jsx
try { (() => {
function _extends() { return _extends = Object.assign ? Object.assign.bind() : function (n) { for (var e = 1; e < arguments.length; e++) { var t = arguments[e]; for (var r in t) ({}).hasOwnProperty.call(t, r) && (n[r] = t[r]); } return n; }, _extends.apply(null, arguments); }
const {
  useState
} = React;
function Select({
  label,
  options = [],
  size = 'md',
  disabled,
  style,
  ...rest
}) {
  const [focus, setFocus] = useState(false);
  return /*#__PURE__*/React.createElement("label", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 6,
      minWidth: 0,
      ...style
    }
  }, label && /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-label)',
      textTransform: 'uppercase',
      letterSpacing: 'var(--tracking-label)',
      color: 'var(--text-primary)'
    }
  }, label), /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'relative',
      display: 'flex'
    }
  }, /*#__PURE__*/React.createElement("select", _extends({
    disabled: disabled,
    onFocus: () => setFocus(true),
    onBlur: () => setFocus(false),
    style: {
      appearance: 'none',
      WebkitAppearance: 'none',
      width: '100%',
      height: size === 'sm' ? 34 : 42,
      padding: '0 38px 0 12px',
      font: 'var(--type-body)',
      fontWeight: 600,
      color: 'var(--text-primary)',
      background: focus ? 'var(--zap-yellow-100)' : 'var(--surface-card)',
      border: 'var(--border-base) solid var(--border-ink)',
      borderRadius: 'var(--radius-sm)',
      boxShadow: focus ? 'var(--shadow-pop-sm)' : 'none',
      outline: 0,
      cursor: 'pointer',
      opacity: disabled ? 0.6 : 1
    }
  }, rest), options.map(o => {
    const v = typeof o === 'string' ? {
      value: o,
      label: o
    } : o;
    return /*#__PURE__*/React.createElement("option", {
      key: v.value,
      value: v.value
    }, v.label);
  })), /*#__PURE__*/React.createElement(__ds_scope.Icon, {
    name: "chevron-down",
    size: 18,
    style: {
      position: 'absolute',
      right: 12,
      top: '50%',
      transform: 'translateY(-50%)',
      pointerEvents: 'none'
    }
  })));
}
Object.assign(__ds_scope, { Select });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Select.jsx", error: String((e && e.message) || e) }); }

// components/forms/Switch.jsx
try { (() => {
function Switch({
  checked,
  onChange,
  label,
  disabled,
  style
}) {
  return /*#__PURE__*/React.createElement("label", {
    style: {
      display: 'inline-flex',
      alignItems: 'center',
      gap: 10,
      cursor: disabled ? 'not-allowed' : 'pointer',
      opacity: disabled ? 0.5 : 1,
      font: 'var(--type-body)',
      fontWeight: 500,
      color: 'var(--text-primary)',
      ...style
    }
  }, /*#__PURE__*/React.createElement("input", {
    type: "checkbox",
    role: "switch",
    checked: !!checked,
    disabled: disabled,
    onChange: e => onChange && onChange(e.target.checked),
    style: {
      position: 'absolute',
      opacity: 0,
      width: 1,
      height: 1
    }
  }), /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'relative',
      width: 46,
      height: 26,
      flexShrink: 0,
      background: checked ? 'var(--accent-primary)' : 'var(--surface-sunken)',
      border: 'var(--border-base) solid var(--border-ink)',
      borderRadius: 'var(--radius-pill)',
      transition: 'background var(--duration-base)'
    }
  }, /*#__PURE__*/React.createElement("span", {
    style: {
      position: 'absolute',
      top: 1,
      left: checked ? 21 : 1,
      width: 18,
      height: 18,
      background: 'var(--paper-50)',
      border: 'var(--border-thin) solid var(--border-ink)',
      borderRadius: '50%',
      transition: 'left var(--duration-base) var(--ease-pop)'
    }
  })), label);
}
Object.assign(__ds_scope, { Switch });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/forms/Switch.jsx", error: String((e && e.message) || e) }); }

// components/navigation/Tabs.jsx
try { (() => {
function Tabs({
  items = [],
  value,
  onChange,
  variant = 'folder',
  style
}) {
  if (variant === 'pills') {
    return /*#__PURE__*/React.createElement("div", {
      role: "tablist",
      style: {
        display: 'inline-flex',
        gap: 0,
        border: 'var(--border-base) solid var(--border-ink)',
        borderRadius: 'var(--radius-sm)',
        boxShadow: 'var(--shadow-pop-sm)',
        overflow: 'hidden',
        ...style
      }
    }, items.map((it, i) => {
      const on = it.id === value;
      return /*#__PURE__*/React.createElement("button", {
        key: it.id,
        role: "tab",
        "aria-selected": on,
        onClick: () => onChange && onChange(it.id),
        style: {
          height: 34,
          padding: '0 14px',
          border: 0,
          borderLeft: i ? 'var(--border-thin) solid var(--border-ink)' : 0,
          background: on ? 'var(--surface-inverse)' : 'var(--surface-card)',
          color: on ? 'var(--text-inverse)' : 'var(--text-primary)',
          font: 'var(--type-small)',
          fontWeight: 700,
          cursor: 'pointer'
        }
      }, it.label);
    }));
  }
  return /*#__PURE__*/React.createElement("div", {
    role: "tablist",
    style: {
      display: 'flex',
      gap: 6,
      borderBottom: 'var(--border-base) solid var(--border-ink)',
      paddingLeft: 4,
      ...style
    }
  }, items.map(it => {
    const on = it.id === value;
    return /*#__PURE__*/React.createElement("button", {
      key: it.id,
      role: "tab",
      "aria-selected": on,
      onClick: () => onChange && onChange(it.id),
      style: {
        position: 'relative',
        top: 3,
        display: 'inline-flex',
        alignItems: 'center',
        gap: 8,
        height: on ? 42 : 38,
        marginTop: on ? 0 : 4,
        padding: '0 16px',
        background: on ? 'var(--accent-secondary)' : 'var(--surface-sunken)',
        color: on ? 'var(--text-on-yellow)' : 'var(--text-primary)',
        border: 'var(--border-base) solid var(--border-ink)',
        borderBottom: on ? '3px solid var(--accent-secondary)' : 'var(--border-base) solid var(--border-ink)',
        borderRadius: 'var(--radius-md) var(--radius-md) 0 0',
        fontFamily: 'var(--font-display)',
        fontSize: 19,
        letterSpacing: 'var(--tracking-display)',
        textTransform: 'uppercase',
        cursor: 'pointer'
      }
    }, it.label, it.count != null && /*#__PURE__*/React.createElement("span", {
      style: {
        font: 'var(--type-meta)',
        fontWeight: 700,
        padding: '1px 5px',
        background: on ? 'var(--ink-900)' : 'var(--paper-50)',
        color: on ? 'var(--paper-50)' : 'var(--ink-900)',
        border: 'var(--border-thin) solid var(--border-ink)'
      }
    }, it.count));
  }));
}
Object.assign(__ds_scope, { Tabs });
})(); } catch (e) { __ds_ns.__errors.push({ path: "components/navigation/Tabs.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/LibraryScreen.jsx
try { (() => {
function LibraryScreen({
  openSeries,
  openReader
}) {
  const {
    ComicCover,
    Tabs,
    Select,
    IconButton,
    Button,
    ProgressBar,
    Tag
  } = window.ComiDexDesignSystem_31e905;
  const {
    series,
    stats
  } = window.CDX_DATA;
  const [tab, setTab] = React.useState('all');
  const [view, setView] = React.useState('grid');
  const [genre, setGenre] = React.useState(null);
  const reading = series.filter(s => s.current);
  let list = series.filter(s => tab === 'all' || tab === 'reading' && s.current || tab === 'unread' && s.read === 0 || tab === 'done' && s.read === s.issues);
  if (genre) list = list.filter(s => s.genres.includes(genre));
  const sub = s => s.publisher + ' · ' + s.year;
  return /*#__PURE__*/React.createElement("div", {
    style: {
      padding: '28px 28px 48px',
      display: 'flex',
      flexDirection: 'column',
      gap: 32
    }
  }, /*#__PURE__*/React.createElement("section", {
    style: {
      position: 'relative',
      padding: '22px 24px',
      background: 'var(--accent-secondary)',
      color: 'var(--text-on-yellow)',
      backgroundImage: 'radial-gradient(circle,rgba(18,18,18,.16) 1.2px,transparent 1.6px)',
      backgroundSize: 'var(--halftone-size)',
      border: 'var(--border-base) solid var(--border-ink)',
      boxShadow: 'var(--shadow-pop)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      alignItems: 'flex-end',
      justifyContent: 'space-between',
      gap: 24,
      marginBottom: 18
    }
  }, /*#__PURE__*/React.createElement("h1", {
    style: {
      margin: 0,
      font: 'var(--type-h1)',
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase'
    }
  }, "Continue reading"), /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      fontWeight: 700
    }
  }, reading.length, " in progress")), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 20,
      flexWrap: 'wrap'
    }
  }, reading.map(s => /*#__PURE__*/React.createElement("div", {
    key: s.id,
    style: {
      display: 'flex',
      gap: 14,
      padding: 12,
      background: 'var(--surface-card)',
      color: 'var(--text-primary)',
      border: 'var(--border-base) solid var(--border-ink)',
      width: 330,
      maxWidth: '100%'
    }
  }, /*#__PURE__*/React.createElement(ComicCover, {
    title: s.title,
    color: s.color,
    width: 84,
    hideCaption: true,
    progress: s.page / 22,
    onClick: () => openReader(s)
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      flex: 1,
      minWidth: 0,
      display: 'flex',
      flexDirection: 'column',
      gap: 6
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-title)'
    }
  }, s.title, " #", s.current), /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-meta)',
      color: 'var(--text-secondary)'
    }
  }, sub(s)), /*#__PURE__*/React.createElement(ProgressBar, {
    value: s.page,
    max: 22,
    size: "sm",
    label: 'Page ' + s.page + ' of 22',
    style: {
      marginTop: 'auto'
    }
  }), /*#__PURE__*/React.createElement(Button, {
    size: "sm",
    icon: "book-open",
    onClick: () => openReader(s)
  }, "Resume")))))), /*#__PURE__*/React.createElement("section", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 20
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      alignItems: 'flex-end',
      gap: 16,
      flexWrap: 'wrap'
    }
  }, /*#__PURE__*/React.createElement(Tabs, {
    style: {
      flex: '1 1 420px',
      minWidth: 0,
      flexWrap: 'wrap'
    },
    value: tab,
    onChange: setTab,
    items: [{
      id: 'all',
      label: 'All series',
      count: stats.series
    }, {
      id: 'reading',
      label: 'Reading',
      count: reading.length
    }, {
      id: 'unread',
      label: 'Unread'
    }, {
      id: 'done',
      label: 'Finished'
    }]
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 10,
      alignItems: 'center',
      paddingBottom: 8
    }
  }, /*#__PURE__*/React.createElement(Select, {
    size: "sm",
    options: ['Recently added', 'Title A–Z', 'Release year', 'Publisher'],
    style: {
      width: 180
    }
  }), /*#__PURE__*/React.createElement(IconButton, {
    icon: "layout-grid",
    label: "Grid view",
    size: "sm",
    active: view === 'grid',
    onClick: () => setView('grid')
  }), /*#__PURE__*/React.createElement(IconButton, {
    icon: "list",
    label: "List view",
    size: "sm",
    active: view === 'list',
    onClick: () => setView('list')
  }))), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 8,
      flexWrap: 'wrap'
    }
  }, ['Noir', 'Sci-Fi', 'Superhero', 'Horror', 'Western', 'Comedy'].map(g => /*#__PURE__*/React.createElement(Tag, {
    key: g,
    selected: genre === g,
    onClick: () => setGenre(genre === g ? null : g)
  }, g))), view === 'grid' ? /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'grid',
      gridTemplateColumns: 'repeat(auto-fill, minmax(160px, 1fr))',
      gap: '28px 24px'
    }
  }, list.map(s => /*#__PURE__*/React.createElement(ComicCover, {
    key: s.id,
    title: s.title,
    subtitle: s.issues + ' issues · ' + s.publisher,
    color: s.color,
    width: "100%",
    status: s.isNew ? 'new' : s.read === s.issues ? 'read' : undefined,
    progress: s.read && s.read < s.issues ? s.read / s.issues : undefined,
    onClick: () => openSeries(s)
  }))) : /*#__PURE__*/React.createElement("div", {
    style: {
      border: 'var(--border-base) solid var(--border-ink)',
      background: 'var(--surface-card)'
    }
  }, list.map((s, i) => /*#__PURE__*/React.createElement("div", {
    key: s.id,
    onClick: () => openSeries(s),
    style: {
      display: 'grid',
      gridTemplateColumns: '44px 1fr 160px 120px 160px',
      alignItems: 'center',
      gap: 16,
      padding: '8px 14px',
      borderTop: i ? '2px solid var(--border-soft)' : 0,
      cursor: 'pointer'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      width: 36,
      height: 54,
      background: s.color,
      border: '2px solid var(--border-ink)'
    }
  }), /*#__PURE__*/React.createElement("div", null, /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-title)',
      fontSize: 15
    }
  }, s.title), /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-meta)',
      color: 'var(--text-secondary)'
    }
  }, s.writer, " \xB7 ", s.artist)), /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-small)'
    }
  }, s.publisher), /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-meta)'
    }
  }, s.issues, " issues"), /*#__PURE__*/React.createElement(ProgressBar, {
    value: s.read,
    max: s.issues,
    size: "sm",
    tone: s.read === s.issues ? 'green' : 'yellow'
  }))))));
}
window.LibraryScreen = LibraryScreen;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/LibraryScreen.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/ReaderScreen.jsx
try { (() => {
function ReaderPage({
  n,
  color
}) {
  const layouts = [[2, 1, 1, 2], [1, 1, 2, 1, 1], [3, 1, 1, 1]];
  const L = layouts[n % layouts.length];
  return /*#__PURE__*/React.createElement("div", {
    style: {
      height: '100%',
      aspectRatio: '2 / 3',
      background: 'var(--paper-50)',
      padding: 14,
      display: 'grid',
      gridTemplateColumns: '1fr 1fr',
      gridAutoRows: '1fr',
      gap: 8,
      boxShadow: 'var(--shadow-reader)'
    }
  }, L.map((span, i) => /*#__PURE__*/React.createElement("div", {
    key: i,
    style: {
      gridColumn: span === 2 || span === 3 ? 'span 2' : undefined,
      gridRow: span === 3 ? 'span 2' : undefined,
      background: i % 2 ? 'var(--paper-200)' : color,
      backgroundImage: 'var(--halftone-ink)',
      backgroundSize: 'var(--halftone-size)',
      border: '3px solid var(--ink-900)'
    }
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      display: 'none'
    }
  }, n));
}
function ReaderScreen({
  series: s,
  issue,
  close
}) {
  const {
    IconButton,
    Tabs,
    Tooltip,
    Toast
  } = window.ComiDexDesignSystem_31e905;
  const total = 22;
  const [page, setPage] = React.useState(s.current === issue ? s.page : 1);
  const [mode, setMode] = React.useState('spread');
  const [chrome, setChrome] = React.useState(true);
  const [done, setDone] = React.useState(false);
  const step = mode === 'spread' ? 2 : 1;
  const go = d => {
    const p = Math.max(1, Math.min(total, page + d));
    setPage(p);
    if (p === total) setDone(true);
  };
  React.useEffect(() => {
    const k = e => {
      if (e.key === 'ArrowRight') go(step);
      if (e.key === 'ArrowLeft') go(-step);
      if (e.key === 'Escape') close();
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  });
  const bar = {
    position: 'absolute',
    left: 0,
    right: 0,
    display: 'flex',
    alignItems: 'center',
    gap: 14,
    padding: '0 20px',
    background: 'rgba(14,14,16,.92)',
    color: 'var(--reader-text)',
    transition: 'opacity var(--duration-base)',
    opacity: chrome ? 1 : 0,
    zIndex: 5
  };
  return /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'fixed',
      inset: 0,
      zIndex: 50,
      background: 'var(--reader-bg)',
      color: 'var(--reader-text)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      ...bar,
      top: 0,
      height: 60,
      borderBottom: '2px solid var(--reader-surface-2)'
    }
  }, /*#__PURE__*/React.createElement(IconButton, {
    icon: "arrow-left",
    label: "Back to series",
    variant: "ghost",
    onClick: close,
    style: {
      color: 'var(--reader-text)'
    }
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      flexDirection: 'column'
    }
  }, /*#__PURE__*/React.createElement("span", {
    style: {
      fontFamily: 'var(--font-display)',
      fontSize: 24,
      letterSpacing: '.03em',
      textTransform: 'uppercase',
      lineHeight: 1
    }
  }, s.title, " #", issue), /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      color: 'var(--reader-text-muted)'
    }
  }, s.publisher, " \xB7 ", s.year)), /*#__PURE__*/React.createElement("div", {
    style: {
      marginLeft: 'auto',
      display: 'flex',
      gap: 10,
      alignItems: 'center'
    }
  }, /*#__PURE__*/React.createElement(Tabs, {
    variant: "pills",
    value: mode,
    onChange: setMode,
    items: [{
      id: 'single',
      label: 'Single'
    }, {
      id: 'spread',
      label: 'Spread'
    }, {
      id: 'fit',
      label: 'Fit width'
    }]
  }), /*#__PURE__*/React.createElement(Tooltip, {
    label: "Bookmark page",
    placement: "bottom"
  }, /*#__PURE__*/React.createElement(IconButton, {
    icon: "bookmark",
    label: "Bookmark",
    variant: "ghost",
    style: {
      color: 'var(--reader-text)'
    }
  })), /*#__PURE__*/React.createElement(IconButton, {
    icon: "maximize",
    label: "Fullscreen",
    variant: "ghost",
    style: {
      color: 'var(--reader-text)'
    }
  }))), /*#__PURE__*/React.createElement("div", {
    onClick: () => setChrome(!chrome),
    style: {
      position: 'absolute',
      inset: '76px 80px 92px',
      display: 'flex',
      justifyContent: 'center',
      alignItems: 'center',
      gap: 4
    }
  }, /*#__PURE__*/React.createElement(ReaderPage, {
    n: page,
    color: s.color
  }), mode === 'spread' && page < total && /*#__PURE__*/React.createElement(ReaderPage, {
    n: page + 1,
    color: s.color
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      left: 16,
      top: '50%',
      transform: 'translateY(-50%)',
      zIndex: 6
    }
  }, /*#__PURE__*/React.createElement(IconButton, {
    icon: "chevron-left",
    label: "Previous",
    variant: "ink",
    size: "lg",
    onClick: () => go(-step),
    style: {
      boxShadow: 'none',
      border: '3px solid var(--reader-surface-2)'
    }
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      right: 16,
      top: '50%',
      transform: 'translateY(-50%)',
      zIndex: 6
    }
  }, /*#__PURE__*/React.createElement(IconButton, {
    icon: "chevron-right",
    label: "Next",
    variant: "ink",
    size: "lg",
    onClick: () => go(step),
    style: {
      boxShadow: 'none',
      border: '3px solid var(--reader-surface-2)'
    }
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      ...bar,
      bottom: 0,
      height: 72,
      borderTop: '2px solid var(--reader-surface-2)'
    }
  }, /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      fontSize: 13,
      width: 90
    }
  }, "Page ", page, mode === 'spread' && page < total ? '–' + (page + 1) : '', " / ", total), /*#__PURE__*/React.createElement("div", {
    style: {
      flex: 1,
      display: 'flex',
      gap: 3
    }
  }, Array.from({
    length: total
  }, (_, i) => /*#__PURE__*/React.createElement("button", {
    key: i,
    "aria-label": 'Page ' + (i + 1),
    onClick: () => {
      setPage(i + 1);
      if (i + 1 === total) setDone(true);
    },
    style: {
      flex: 1,
      height: 18,
      padding: 0,
      border: 0,
      cursor: 'pointer',
      background: i + 1 <= page ? 'var(--accent-secondary)' : 'var(--reader-surface-2)',
      outline: i + 1 === page ? '2px solid var(--paper-50)' : 0
    }
  }))), /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      color: 'var(--reader-text-muted)'
    }
  }, "\u2190 \u2192 to turn \xB7 Esc to close")), done && /*#__PURE__*/React.createElement("div", {
    style: {
      position: 'absolute',
      right: 24,
      bottom: 92,
      zIndex: 7
    }
  }, /*#__PURE__*/React.createElement(Toast, {
    tone: "success",
    title: 'Issue #' + issue + ' finished!',
    message: 'Up next: ' + s.title + ' #' + (issue + 1),
    onClose: () => setDone(false)
  })));
}
window.ReaderScreen = ReaderScreen;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/ReaderScreen.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/SeriesScreen.jsx
try { (() => {
function SeriesScreen({
  series: s,
  back,
  openReader
}) {
  const {
    ComicCover,
    Button,
    IconButton,
    Badge,
    Tag,
    ProgressBar,
    Tooltip
  } = window.ComiDexDesignSystem_31e905;
  const issues = Array.from({
    length: s.issues
  }, (_, i) => i + 1);
  const next = s.current || (s.read < s.issues ? s.read + 1 : 1);
  return /*#__PURE__*/React.createElement("div", {
    style: {
      padding: '24px 28px 48px',
      display: 'flex',
      flexDirection: 'column',
      gap: 28
    }
  }, /*#__PURE__*/React.createElement("div", null, /*#__PURE__*/React.createElement(Button, {
    variant: "ghost",
    size: "sm",
    icon: "arrow-left",
    onClick: back
  }, "Library")), /*#__PURE__*/React.createElement("section", {
    style: {
      display: 'flex',
      gap: 36,
      alignItems: 'flex-start'
    }
  }, /*#__PURE__*/React.createElement(ComicCover, {
    title: s.title,
    issue: next,
    color: s.color,
    width: 240
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      flex: 1,
      minWidth: 0,
      display: 'flex',
      flexDirection: 'column',
      gap: 14
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 8
    }
  }, s.isNew && /*#__PURE__*/React.createElement(Badge, {
    tone: "red"
  }, "New"), /*#__PURE__*/React.createElement(Badge, {
    tone: "paper"
  }, s.publisher), /*#__PURE__*/React.createElement(Badge, {
    tone: "paper"
  }, s.year), /*#__PURE__*/React.createElement(Badge, {
    tone: "cyan"
  }, "CBZ")), /*#__PURE__*/React.createElement("h1", {
    style: {
      margin: 0,
      font: 'var(--type-h1)',
      fontSize: 72,
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase'
    }
  }, s.title), /*#__PURE__*/React.createElement("div", {
    style: {
      font: 'var(--type-small)',
      color: 'var(--text-secondary)'
    }
  }, "Writer ", /*#__PURE__*/React.createElement("b", {
    style: {
      color: 'var(--text-primary)'
    }
  }, s.writer), " \xB7 Art ", /*#__PURE__*/React.createElement("b", {
    style: {
      color: 'var(--text-primary)'
    }
  }, s.artist)), /*#__PURE__*/React.createElement("p", {
    style: {
      margin: 0,
      font: 'var(--type-body)',
      maxWidth: 620,
      textWrap: 'pretty'
    }
  }, s.desc), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 8
    }
  }, s.genres.map(g => /*#__PURE__*/React.createElement(Tag, {
    key: g
  }, g))), /*#__PURE__*/React.createElement(ProgressBar, {
    value: s.read,
    max: s.issues,
    label: s.read + ' of ' + s.issues + ' issues read',
    style: {
      maxWidth: 420
    }
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 12,
      marginTop: 6
    }
  }, /*#__PURE__*/React.createElement(Button, {
    size: "lg",
    icon: "book-open",
    onClick: () => openReader(s, next)
  }, s.current ? 'Resume #' + next : 'Read #' + next), /*#__PURE__*/React.createElement(Button, {
    size: "lg",
    variant: "outline",
    icon: "check-check"
  }, "Mark all read"), /*#__PURE__*/React.createElement(Tooltip, {
    label: "Edit metadata"
  }, /*#__PURE__*/React.createElement(IconButton, {
    icon: "pencil",
    label: "Edit metadata",
    size: "lg"
  }))))), /*#__PURE__*/React.createElement("section", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 16
    }
  }, /*#__PURE__*/React.createElement("h2", {
    style: {
      margin: 0,
      font: 'var(--type-h2)',
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase',
      paddingBottom: 8,
      borderBottom: 'var(--border-base) solid var(--border-ink)'
    }
  }, "Issues ", /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      fontSize: 14
    }
  }, "(", s.issues, ")")), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'grid',
      gridTemplateColumns: 'repeat(auto-fill, minmax(130px, 1fr))',
      gap: '24px 20px'
    }
  }, issues.map(n => /*#__PURE__*/React.createElement(ComicCover, {
    key: n,
    title: s.title,
    issue: n,
    color: s.color,
    width: "100%",
    subtitle: '22pp · ' + (s.year + Math.floor(n / 12)),
    status: n <= s.read ? 'read' : s.isNew && n === s.issues ? 'new' : undefined,
    progress: n === s.current ? s.page / 22 : undefined,
    onClick: () => openReader(s, n)
  })))));
}
window.SeriesScreen = SeriesScreen;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/SeriesScreen.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/SettingsScreen.jsx
try { (() => {
function SettingsScreen({
  toast
}) {
  const {
    Input,
    Select,
    Switch,
    Checkbox,
    Button,
    Dialog,
    ProgressBar,
    IconButton,
    Badge
  } = window.ComiDexDesignSystem_31e905;
  const [watch, setWatch] = React.useState(true);
  const [rtl, setRtl] = React.useState(false);
  const [fmt, setFmt] = React.useState({
    cbz: true,
    cbr: true,
    pdf: false,
    epub: false
  });
  const [confirm, setConfirm] = React.useState(false);
  const panel = {
    background: 'var(--surface-card)',
    border: 'var(--border-base) solid var(--border-ink)',
    boxShadow: 'var(--shadow-pop)',
    padding: 22,
    display: 'flex',
    flexDirection: 'column',
    gap: 18
  };
  const h2 = {
    margin: 0,
    font: 'var(--type-h3)',
    letterSpacing: 'var(--tracking-display)',
    textTransform: 'uppercase'
  };
  return /*#__PURE__*/React.createElement("div", {
    style: {
      padding: '28px 28px 48px',
      display: 'flex',
      flexDirection: 'column',
      gap: 24,
      maxWidth: 880
    }
  }, /*#__PURE__*/React.createElement("h1", {
    style: {
      margin: 0,
      font: 'var(--type-h1)',
      letterSpacing: 'var(--tracking-display)',
      textTransform: 'uppercase'
    }
  }, "Settings"), /*#__PURE__*/React.createElement("section", {
    style: panel
  }, /*#__PURE__*/React.createElement("h2", {
    style: h2
  }, "Library folders"), ['/comics', '/comics-import'].map((p, i) => /*#__PURE__*/React.createElement("div", {
    key: p,
    style: {
      display: 'flex',
      alignItems: 'center',
      gap: 12,
      padding: '10px 12px',
      background: 'var(--surface-page)',
      border: '2px solid var(--border-ink)'
    }
  }, /*#__PURE__*/React.createElement("i", {
    className: "icon-folder-open",
    style: {
      fontSize: 20
    }
  }), /*#__PURE__*/React.createElement("span", {
    style: {
      font: 'var(--type-meta)',
      fontSize: 14,
      flex: 1
    }
  }, p), /*#__PURE__*/React.createElement(Badge, {
    tone: i ? 'yellow' : 'green'
  }, i ? 'Import only' : '1,204 issues'), /*#__PURE__*/React.createElement(IconButton, {
    icon: "trash-2",
    label: "Remove folder",
    size: "sm",
    variant: "ghost"
  }))), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 12,
      alignItems: 'flex-end'
    }
  }, /*#__PURE__*/React.createElement(Input, {
    label: "Add folder",
    placeholder: "/path/inside/container",
    hint: "Mount it as a Docker volume first, e.g. -v ~/Comics:/comics",
    style: {
      flex: 1
    }
  }), /*#__PURE__*/React.createElement(Button, {
    variant: "outline",
    icon: "plus",
    style: {
      marginBottom: 26
    }
  }, "Add"))), /*#__PURE__*/React.createElement("section", {
    style: panel
  }, /*#__PURE__*/React.createElement("h2", {
    style: h2
  }, "Scanning"), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'grid',
      gridTemplateColumns: '1fr 1fr',
      gap: 18
    }
  }, /*#__PURE__*/React.createElement(Select, {
    label: "Scan schedule",
    options: ['Every hour', 'Every 6 hours', 'Daily at 03:00', 'Manual only']
  }), /*#__PURE__*/React.createElement(Select, {
    label: "Metadata source",
    options: ['ComicInfo.xml', 'Filename only']
  })), /*#__PURE__*/React.createElement(Switch, {
    checked: watch,
    onChange: setWatch,
    label: "Watch folders for new files"
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 24
    }
  }, Object.keys(fmt).map(k => /*#__PURE__*/React.createElement(Checkbox, {
    key: k,
    checked: fmt[k],
    onChange: v => setFmt({
      ...fmt,
      [k]: v
    }),
    label: k.toUpperCase()
  }))), /*#__PURE__*/React.createElement(ProgressBar, {
    value: 100,
    tone: "green",
    label: 'Last scan ' + window.CDX_DATA.stats.lastScan + ' · 1,204 files'
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 12
    }
  }, /*#__PURE__*/React.createElement(Button, {
    variant: "secondary",
    icon: "refresh-cw",
    onClick: () => setConfirm(true)
  }, "Full rescan"))), /*#__PURE__*/React.createElement("section", {
    style: panel
  }, /*#__PURE__*/React.createElement("h2", {
    style: h2
  }, "Reader"), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'grid',
      gridTemplateColumns: '1fr 1fr',
      gap: 18
    }
  }, /*#__PURE__*/React.createElement(Select, {
    label: "Default page mode",
    options: ['Two-page spread', 'Single page', 'Fit width (vertical)']
  }), /*#__PURE__*/React.createElement(Select, {
    label: "Background",
    options: ['Ink black', 'Dim gray', 'Paper']
  })), /*#__PURE__*/React.createElement(Switch, {
    checked: rtl,
    onChange: setRtl,
    label: "Right-to-left reading (manga)"
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      gap: 12
    }
  }, /*#__PURE__*/React.createElement(Button, {
    icon: "save",
    onClick: () => toast({
      tone: 'success',
      title: 'Saved!',
      message: 'Settings apply on the next scan.'
    })
  }, "Save changes"), /*#__PURE__*/React.createElement(Button, {
    variant: "ghost"
  }, "Reset")), /*#__PURE__*/React.createElement(Dialog, {
    open: confirm,
    title: "Rescan library?",
    onClose: () => setConfirm(false),
    actions: /*#__PURE__*/React.createElement(React.Fragment, null, /*#__PURE__*/React.createElement(Button, {
      variant: "outline",
      onClick: () => setConfirm(false)
    }, "Cancel"), /*#__PURE__*/React.createElement(Button, {
      icon: "refresh-cw",
      onClick: () => {
        setConfirm(false);
        toast({
          tone: 'info',
          title: 'Rescan started',
          message: 'This can take a few minutes for big libraries.'
        });
      }
    }, "Rescan"))
  }, "ComicCollect will re-read every file in your library folders. Reading progress and bookmarks are kept."));
}
window.SettingsScreen = SettingsScreen;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/SettingsScreen.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/Sidebar.jsx
try { (() => {
function Sidebar({
  route,
  go
}) {
  const {
    Icon
  } = window.ComiDexDesignSystem_31e905;
  const items = [{
    id: 'library',
    icon: 'library',
    label: 'Library'
  }, {
    id: 'continue',
    icon: 'book-marked',
    label: 'Continue reading'
  }, {
    id: 'collections',
    icon: 'layers',
    label: 'Collections'
  }, {
    id: 'wanted',
    icon: 'bookmark',
    label: 'Want list'
  }, {
    id: 'settings',
    icon: 'settings',
    label: 'Settings'
  }];
  return /*#__PURE__*/React.createElement("aside", {
    style: {
      width: 'var(--sidebar-width)',
      flexShrink: 0,
      background: 'var(--surface-chrome)',
      color: 'var(--paper-50)',
      display: 'flex',
      flexDirection: 'column',
      borderRight: 'var(--border-base) solid var(--ink-900)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      height: 'var(--topbar-height)',
      display: 'flex',
      alignItems: 'center',
      padding: '0 20px'
    }
  }, /*#__PURE__*/React.createElement("span", {
    style: {
      fontFamily: 'var(--font-display)',
      fontSize: 30,
      color: 'var(--accent-secondary)',
      letterSpacing: '.03em',
      textShadow: '3px 3px 0 var(--accent-primary)'
    }
  }, "COMICCOLLECT")), /*#__PURE__*/React.createElement("nav", {
    style: {
      display: 'flex',
      flexDirection: 'column',
      gap: 4,
      padding: '12px 12px'
    }
  }, items.map(it => {
    const on = route === it.id || it.id === 'library' && route === 'series';
    return /*#__PURE__*/React.createElement("button", {
      key: it.id,
      onClick: () => go(it.id === 'continue' || it.id === 'collections' || it.id === 'wanted' ? 'library' : it.id),
      style: {
        display: 'flex',
        alignItems: 'center',
        gap: 12,
        height: 42,
        padding: '0 12px',
        border: on ? 'var(--border-base) solid var(--paper-50)' : 'var(--border-base) solid transparent',
        borderRadius: 'var(--radius-sm)',
        background: on ? 'var(--accent-secondary)' : 'transparent',
        color: on ? 'var(--ink-900)' : 'var(--paper-200)',
        boxShadow: on ? '3px 3px 0 var(--accent-primary)' : 'none',
        font: 'var(--type-body)',
        fontWeight: 700,
        cursor: 'pointer',
        textAlign: 'left'
      }
    }, /*#__PURE__*/React.createElement(Icon, {
      name: it.icon,
      size: 20
    }), it.label);
  })), /*#__PURE__*/React.createElement("div", {
    style: {
      marginTop: 'auto',
      padding: 16,
      borderTop: '2px solid var(--ink-700)',
      display: 'flex',
      flexDirection: 'column',
      gap: 6,
      font: 'var(--type-meta)',
      color: 'var(--ink-400)'
    }
  }, /*#__PURE__*/React.createElement("div", {
    style: {
      display: 'flex',
      alignItems: 'center',
      gap: 8
    }
  }, /*#__PURE__*/React.createElement("span", {
    style: {
      width: 8,
      height: 8,
      borderRadius: '50%',
      background: 'var(--panel-green-500)'
    }
  }), "Container healthy"), /*#__PURE__*/React.createElement("div", null, "/comics \xB7 ", window.CDX_DATA.stats.size), /*#__PURE__*/React.createElement("div", null, "v1.4.2")));
}
window.Sidebar = Sidebar;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/Sidebar.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/TopBar.jsx
try { (() => {
function TopBar({
  title,
  onScan,
  scanning,
  right
}) {
  const {
    Input,
    Button
  } = window.ComiDexDesignSystem_31e905;
  return /*#__PURE__*/React.createElement("header", {
    style: {
      height: 'var(--topbar-height)',
      flexShrink: 0,
      display: 'flex',
      alignItems: 'center',
      gap: 16,
      padding: '0 28px',
      background: 'var(--surface-card)',
      borderBottom: 'var(--border-base) solid var(--border-ink)'
    }
  }, /*#__PURE__*/React.createElement(Input, {
    icon: "search",
    placeholder: "Search series, creators, issues\u2026",
    size: "sm",
    style: {
      flex: 1,
      maxWidth: 440
    }
  }), /*#__PURE__*/React.createElement("div", {
    style: {
      marginLeft: 'auto',
      display: 'flex',
      alignItems: 'center',
      gap: 12
    }
  }, right, /*#__PURE__*/React.createElement(Button, {
    variant: "secondary",
    size: "sm",
    icon: scanning ? 'loader' : 'scan-line',
    onClick: onScan,
    disabled: scanning
  }, scanning ? 'Scanning…' : 'Scan library')));
}
window.TopBar = TopBar;
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/TopBar.jsx", error: String((e && e.message) || e) }); }

// ui_kits/web-app/data.js
try { (() => {
window.CDX_DATA = {
  series: [{
    id: 'night-courier',
    title: 'Night Courier',
    publisher: 'Halftone Press',
    year: 2024,
    color: 'var(--process-cyan-500)',
    issues: 12,
    read: 3,
    current: 4,
    page: 14,
    writer: 'R. Okafor',
    artist: 'M. Lindqvist',
    genres: ['Noir', 'Thriller'],
    desc: 'A bike messenger in a city that never sleeps carries one package she was told never to open.'
  }, {
    id: 'mothwing',
    title: 'Mothwing',
    publisher: 'Foxglove Comics',
    year: 2025,
    color: 'var(--process-magenta-500)',
    issues: 3,
    read: 0,
    isNew: true,
    writer: 'J. Abara',
    artist: 'S. Petrov',
    genres: ['Superhero'],
    desc: 'A night-shift nurse discovers she can hear the city\'s moths — and they have been keeping secrets.'
  }, {
    id: 'starbound-six',
    title: 'Starbound Six',
    publisher: 'Panel Works',
    year: 2022,
    color: 'var(--pow-red-500)',
    issues: 24,
    read: 24,
    writer: 'L. Moreau',
    artist: 'K. Tanaka',
    genres: ['Sci-Fi', 'Team'],
    desc: 'Six washed-up pilots, one stolen freighter, and a galaxy that wants them grounded.'
  }, {
    id: 'copper-kid',
    title: 'The Copper Kid',
    publisher: 'Halftone Press',
    year: 2023,
    color: 'var(--zap-yellow-500)',
    issues: 8,
    read: 5,
    current: 6,
    page: 3,
    writer: 'D. Haines',
    artist: 'D. Haines',
    genres: ['Western'],
    desc: 'A clockwork gunslinger rides the last rail line west.'
  }, {
    id: 'deep-tide',
    title: 'Deep Tide',
    publisher: 'Foxglove Comics',
    year: 2021,
    color: 'var(--process-cyan-700)',
    issues: 18,
    read: 0,
    writer: 'A. Nwosu',
    artist: 'P. Rhee',
    genres: ['Horror'],
    desc: 'Something under the harbor is calling the fishermen home.'
  }, {
    id: 'atomic-annie',
    title: 'Atomic Annie',
    publisher: 'Panel Works',
    year: 2020,
    color: 'var(--panel-green-500)',
    issues: 6,
    read: 2,
    current: 3,
    page: 1,
    writer: 'C. Ruiz',
    artist: 'B. Okoye',
    genres: ['Comedy', 'Superhero'],
    desc: 'Annie got powers from a microwave accident. She would like a refund.'
  }, {
    id: 'glass-city',
    title: 'Glass City',
    publisher: 'Halftone Press',
    year: 2019,
    color: 'var(--ink-700)',
    issues: 10,
    read: 10,
    writer: 'R. Okafor',
    artist: 'T. Varga',
    genres: ['Noir'],
    desc: 'Every window in the city sees everything. One detective wants them shut.'
  }, {
    id: 'rust-rivets',
    title: 'Rust & Rivets',
    publisher: 'Panel Works',
    year: 2025,
    color: 'var(--pow-red-700)',
    issues: 2,
    read: 0,
    isNew: true,
    writer: 'E. Lund',
    artist: 'H. Sato',
    genres: ['Sci-Fi'],
    desc: 'Two scrapyard robots try to build a third.'
  }],
  stats: {
    issues: 1204,
    series: 86,
    size: '212 GB',
    lastScan: '2 hours ago'
  }
};
})(); } catch (e) { __ds_ns.__errors.push({ path: "ui_kits/web-app/data.js", error: String((e && e.message) || e) }); }

__ds_ns.Button = __ds_scope.Button;

__ds_ns.IconButton = __ds_scope.IconButton;

__ds_ns.Icon = __ds_scope.Icon;

__ds_ns.Badge = __ds_scope.Badge;

__ds_ns.ComicCover = __ds_scope.ComicCover;

__ds_ns.ProgressBar = __ds_scope.ProgressBar;

__ds_ns.SpeechBubble = __ds_scope.SpeechBubble;

__ds_ns.Tag = __ds_scope.Tag;

__ds_ns.Dialog = __ds_scope.Dialog;

__ds_ns.Toast = __ds_scope.Toast;

__ds_ns.Tooltip = __ds_scope.Tooltip;

__ds_ns.Checkbox = __ds_scope.Checkbox;

__ds_ns.Input = __ds_scope.Input;

__ds_ns.Select = __ds_scope.Select;

__ds_ns.Switch = __ds_scope.Switch;

__ds_ns.Tabs = __ds_scope.Tabs;

})();
