How ComiDex maps onto Material Design 3: every M3 colour role, shape step, elevation level, state layer and type role, filled with brand values.

Load `tokens.css` and `components/bundle.css` and the `--md-sys-*` custom properties are set, in Light and Noir, under the exact names Material Web (`@material/web`) and other M3 libraries read. A stock `<md-filled-button>` comes out Pow Red with a Bangers label; `<md-elevated-card>` comes out as a square paper card with a hard ink shadow.

**Use in your own CSS:** prefer the M3 role (`var(--md-sys-color-secondary-container)`) over the brand primitive (`var(--zap-yellow-400)`) for anything that should theme.

**Deliberate deviations from stock M3**
- Cards are `surface-container-low`, and in Light that is lighter than `surface` (fresh paper on aged paper).
- Elevation is a hard offset shadow, never a soft blur or a surface tint.
- Shapes are near-square (3 / 6 / 12px); cards and dialogs override to 0.
- Display and label roles use Bangers, uppercase; display sizes are larger than stock.
- `error` and `primary` share Pow Red: always pair errors with an icon or a word.
- Noir keeps red as the only hue: secondary goes bone white, tertiary goes grey.

```css
.chip[aria-selected="true"]{
  background: var(--md-sys-color-secondary-container);
  color: var(--md-sys-color-on-secondary-container);
  border-radius: var(--md-sys-shape-corner-small);
  box-shadow: var(--md-sys-elevation-level1);
}
```
