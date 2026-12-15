package app.comicscache.core

import app.comicscache.core.theme.ComiDexTokens
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ThemeTest {
    private val themes = ComiDexTokens.parse(File(System.getProperty("comidex.tokens")).readText())

    @Test
    fun allThemesResolve() {
        assertEquals(listOf("light", "dark", "steel", "bolt", "knight", "wildcard", "tycoon",
            "sovereign", "quartet", "webslinger", "snikt", "devourer", "sentinel", "hardboiled"), themes.map { it.id })
        val light = themes.first { it.id == "light" }
        assertEquals(0xFFF7EFDCL, light.color("surface-page"), "follows {paper-100}")
        assertEquals(0xFFD92B24L, light.color("md-sys-color-primary"), "follows {pow-red-500}")
        assertFalse(light.isDark)
        assertTrue(themes.first { it.id == "dark" }.isDark)
        // Carnival was replaced by Hardboiled; a saved "carnival" opens a theme that exists.
        assertTrue(themes.any { it.id == ComiDexTokens.RENAMED["carnival"] })
        // Every theme has every colour the app's Material theme reads.
        val needed = listOf("md-sys-color-primary", "md-sys-color-on-primary", "md-sys-color-surface", "md-sys-color-on-surface", "md-sys-color-outline", "accent-secondary", "reader-bg", "border-ink", "shadow-color")
        for (t in themes) for (n in needed) t.color(n)
        // ...and every colour the ComiDex buttons (DexButton) paint with.
        val button = listOf("accent-primary", "text-on-accent", "text-on-yellow", "surface-card", "text-primary", "surface-inverse", "text-inverse")
        for (t in themes) for (n in button) t.color(n)
    }

    @Test
    fun coloursParse() {
        assertEquals(0xB8121212L, ComiDexTokens.parseColor("rgba(18,18,18,.72)"))
        assertEquals(0xFFFFFFFFL, ComiDexTokens.parseColor("#FFF"))
        assertEquals(0x80112233L, ComiDexTokens.parseColor("#11223380"))
    }
}
