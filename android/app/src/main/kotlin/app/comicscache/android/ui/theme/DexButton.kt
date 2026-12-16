package app.comicscache.android.ui.theme

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/**
 * ComiDex button variants, the same five as the design system's `Button`
 * (src/design-system/components/src/actions/Button.jsx) and the desktop window's `DexButton`.
 * Use one [Primary] per screen.
 */
enum class DexVariant { Primary, Secondary, Outline, Ink, Ghost }

/** The ComiDex tokens a variant paints with: (fill token, text token). Ghost has no fill. */
fun dexButtonTokens(variant: DexVariant): Pair<String?, String?> = when (variant) {
    DexVariant.Primary -> "accent-primary" to "text-on-accent"
    DexVariant.Secondary -> "accent-secondary" to "text-on-yellow"
    DexVariant.Outline -> "surface-card" to "text-primary"
    DexVariant.Ink -> "surface-inverse" to "text-inverse"
    DexVariant.Ghost -> null to null
}

/** Shadow offset of a ComiDex button: `shadow-pop` (4) or `shadow-pop-sm` (2), 1 while pressed. */
fun dexButtonShadow(small: Boolean, pressed: Boolean, flat: Boolean): Dp = when {
    flat -> 0.dp
    pressed -> 1.dp
    small -> 2.dp
    else -> 4.dp
}

/**
 * A ComiDex button: chunky ink border, `radius-sm` corners, a hard ink shadow, uppercase display
 * text. Pressing slams it into the page (the shadow drops to 1dp and the button moves into it).
 * Replaces Material's `TextButton`, which draws a bare word with no button around it.
 */
@Composable
fun DexButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: DexVariant = DexVariant.Outline,
    small: Boolean = false,
    enabled: Boolean = true,
    textColor: Color? = null,
) {
    val dex = LocalComiDex.current
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val flat = variant == DexVariant.Ghost || !enabled
    val (fillToken, textToken) = dexButtonTokens(variant)
    val fill = fillToken?.let { dex.color(it) } ?: Color.Transparent
    val fg = textColor ?: textToken?.let { dex.color(it) } ?: LocalContentColor.current
    val shadow = dexButtonShadow(small, enabled && pressed, flat)
    val shift = if (enabled && pressed && !flat) (if (small) 1.dp else 3.dp) else 0.dp
    val shape = RoundedCornerShape(dex.radius("radius-sm", 3.dp))
    val chrome = if (variant == DexVariant.Ghost) Modifier else Modifier.pop(dex, offset = shadow, border = if (small) dex.borderThin else dex.borderBase)
    Box(
        modifier
            .offset(shift, shift)
            .then(chrome)
            .background(fill, shape)
            .clickable(interactionSource = interaction, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .defaultMinSize(minHeight = if (small) 40.dp else 48.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .padding(horizontal = if (small) 12.dp else 18.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = fg,
            style = if (small) {
                // Small labels use the lighter label face; heavy display text is hard to read this small.
                MaterialTheme.typography.labelLarge.copy(fontFamily = LabelFace, fontWeight = FontWeight.SemiBold, fontSize = 12.sp, letterSpacing = 0.08.em)
            } else {
                MaterialTheme.typography.labelLarge.copy(fontSize = 15.sp)
            },
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
