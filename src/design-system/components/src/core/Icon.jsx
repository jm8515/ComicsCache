import React from 'react';
export function Icon({ name, size = 20, color = 'currentColor', style, ...rest }) {
  return <i className={'icon-' + name} aria-hidden="true" style={{ fontSize: size, width: size, height: size, lineHeight: 1, color, display: 'inline-flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, fontStyle: 'normal', ...style }} {...rest} />;
}
