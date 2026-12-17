package app.comicscache.android.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.comicscache.android.R
import app.comicscache.core.api.ComicsCacheApi
import app.comicscache.core.theme.ComiDexTheme
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * The ComiDex semantic colours the Material roles don't cover (reader background, ink borders,
 * hard shadows, status colours). Read from tokens.json like everything else.
 */
@Immutable
class ComiDex(val theme: ComiDexTheme, val radii: Map<String, Dp>) {
    private fun c(token: String) = Color(theme.color(token).toInt())

    val readerBg = c("reader-bg")
    val readerSurface = c("reader-surface")
    val readerText = c("reader-text")
    val readerTextMuted = c("reader-text-muted")
    val surfaceCard = c("surface-card")
    val surfaceSunken = c("surface-sunken")
    val surfaceChrome = c("surface-chrome")
    val textPrimary = c("text-primary")
    val textSecondary = c("text-secondary")
    val textMuted = c("text-muted")
    val textOnAccent = c("text-on-accent")
    val borderInk = c("border-ink")
    val borderSoft = c("border-soft")
    val shadow = c("shadow-color")
    val accentPrimary = c("accent-primary")
    val accentSecondary = c("accent-secondary")
    val accentTertiary = c("accent-tertiary")
    val success = c("success")
    val warning = c("warning")
    val danger = c("danger")
    val info = c("info")

    /** ComiDex border widths: thin 2px (chips, rows), base 3px (covers, cards), heavy 4px (dialogs). */
    val borderThin = 2.dp
    val borderBase = 3.dp

    fun radius(name: String, fallback: Dp): Dp = radii[name] ?: fallback

    fun color(token: String) = c(token)
}

val LocalComiDex = staticCompositionLocalOf<ComiDex> { error("No ComiDex theme") }

/** Corner radii from tokens.json (`md-sys-shape-corner-*`, `radius-*`), in dp. */
fun parseRadii(tokensJson: String): Map<String, Dp> = runCatching {
    val root = ComicsCacheApi.JSON.parseToJsonElement(tokensJson).jsonObject
    root["radius"]!!.jsonObject["tokens"]!!.jsonArray.associate { t ->
        val o = t.jsonObject
        val v = o["value"]!!.jsonPrimitive.content.removeSuffix("px").toFloatOrNull() ?: 0f
        o["name"]!!.jsonPrimitive.content to v.coerceAtMost(999f).dp
    }
}.getOrDefault(emptyMap())

private fun scheme(t: ComiDexTheme): ColorScheme {
    fun c(name: String) = Color(t.color("md-sys-color-$name").toInt())
    val page = Color(t.color("surface-page").toInt())
    val text = Color(t.color("text-primary").toInt())
    val base = if (t.isDark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = c("primary"), onPrimary = c("on-primary"),
        primaryContainer = c("primary-container"), onPrimaryContainer = c("on-primary-container"),
        inversePrimary = c("inverse-primary"),
        secondary = c("secondary"), onSecondary = c("on-secondary"),
        secondaryContainer = c("secondary-container"), onSecondaryContainer = c("on-secondary-container"),
        tertiary = c("tertiary"), onTertiary = c("on-tertiary"),
        tertiaryContainer = c("tertiary-container"), onTertiaryContainer = c("on-tertiary-container"),
        background = page, onBackground = text,
        surface = c("surface"), onSurface = c("on-surface"),
        surfaceVariant = c("surface-variant"), onSurfaceVariant = c("on-surface-variant"),
        surfaceTint = c("surface-tint"), inverseSurface = c("inverse-surface"), inverseOnSurface = c("inverse-on-surface"),
        error = c("error"), onError = c("on-error"), errorContainer = c("error-container"), onErrorContainer = c("on-error-container"),
        outline = c("outline"), outlineVariant = c("outline-variant"), scrim = c("scrim"),
        surfaceBright = c("surface-bright"), surfaceDim = c("surface-dim"),
        surfaceContainer = c("surface-container"), surfaceContainerHigh = c("surface-container-high"),
        surfaceContainerHighest = c("surface-container-highest"), surfaceContainerLow = c("surface-container-low"),
        surfaceContainerLowest = c("surface-container-lowest"),
    )
}

/**
 * ComiDex type: display text is heavy, uppercase-friendly and tracked (Bangers on the web),
 * body text is plain sans (Archivo), and numbers and paths are monospaced (Space Mono). The app
 * uses the phone's own fonts in those roles, except small button labels: those use Archivo SemiBold, built
 * into the app (res/font, SIL Open Font License), the same face as the desktop app's small buttons. It is
 * ComiDex's label role and reads more easily at small sizes than heavy display text.
 */
private val Display = FontFamily.SansSerif
internal val LabelFace = FontFamily(Font(R.font.archivo_semibold, FontWeight.SemiBold))
private val Mono = FontFamily.Monospace

private val ComiDexType = Typography(
    displaySmall = TextStyle(fontFamily = Display, fontWeight = FontWeight.Black, fontSize = 36.sp, lineHeight = 38.sp, letterSpacing = 0.03.em),
    headlineMedium = TextStyle(fontFamily = Display, fontWeight = FontWeight.Black, fontSize = 28.sp, lineHeight = 32.sp, letterSpacing = 0.03.em),
    headlineSmall = TextStyle(fontFamily = Display, fontWeight = FontWeight.Black, fontSize = 22.sp, lineHeight = 26.sp, letterSpacing = 0.03.em),
    titleLarge = TextStyle(fontFamily = Display, fontWeight = FontWeight.ExtraBold, fontSize = 22.sp, lineHeight = 26.sp, letterSpacing = 0.02.em),
    titleMedium = TextStyle(fontWeight = FontWeight.Bold, fontSize = 18.sp, lineHeight = 22.sp),
    titleSmall = TextStyle(fontWeight = FontWeight.Bold, fontSize = 14.sp, lineHeight = 18.sp),
    bodyLarge = TextStyle(fontSize = 16.sp, lineHeight = 24.sp),
    bodyMedium = TextStyle(fontSize = 14.sp, lineHeight = 20.sp),
    bodySmall = TextStyle(fontSize = 12.sp, lineHeight = 16.sp),
    labelLarge = TextStyle(fontFamily = Display, fontWeight = FontWeight.Black, fontSize = 14.sp, letterSpacing = 0.03.em),
    labelMedium = TextStyle(fontFamily = Mono, fontWeight = FontWeight.Bold, fontSize = 12.sp, letterSpacing = 0.08.em),
    labelSmall = TextStyle(fontFamily = Mono, fontSize = 11.sp, letterSpacing = 0.04.em),
)

@Composable
fun ComicsCacheTheme(theme: ComiDexTheme, radii: Map<String, Dp>, content: @Composable () -> Unit) {
    val dex = remember(theme, radii) { ComiDex(theme, radii) }
    val shapes = remember(radii) {
        Shapes(
            extraSmall = RoundedCornerShape(radii["md-sys-shape-corner-extra-small"] ?: 2.dp),
            small = RoundedCornerShape(radii["md-sys-shape-corner-small"] ?: 3.dp),
            medium = RoundedCornerShape(radii["md-sys-shape-corner-medium"] ?: 3.dp),
            large = RoundedCornerShape(radii["md-sys-shape-corner-large"] ?: 6.dp),
            extraLarge = RoundedCornerShape(radii["md-sys-shape-corner-extra-large"] ?: 12.dp),
        )
    }
    CompositionLocalProvider(LocalComiDex provides dex) {
        MaterialTheme(colorScheme = remember(theme) { scheme(theme) }, typography = ComiDexType, shapes = shapes, content = content)
    }
}

/** The ComiDex "pop" look: a thick ink border with a hard, unblurred offset shadow. */
fun Modifier.pop(dex: ComiDex, offset: Dp = 4.dp, border: Dp = dex.borderBase): Modifier = this
    .drawBehind {
        val o = offset.toPx()
        drawRect(dex.shadow, topLeft = Offset(o, o), size = Size(size.width, size.height))
    }
    .border(BorderStroke(border, dex.borderInk))
