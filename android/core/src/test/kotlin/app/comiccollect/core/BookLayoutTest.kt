package app.comiccollect.core

import app.comiccollect.core.reading.Spreads
import app.comiccollect.core.reading.TextPages
import app.comiccollect.core.reading.isWide
import app.comiccollect.core.reading.tabletMode
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class BookLayoutTest {
    @Test
    fun spreadsKeepTheCoverWidePagesAndTheLastPageAlone() {
        val spreads = Spreads.build(9, two = true, wide = { it == 5 })
        assertEquals(listOf(listOf(0), listOf(1, 2), listOf(3, 4), listOf(5), listOf(6, 7), listOf(8)), spreads)
        assertEquals(4, Spreads.indexOf(spreads, 7))
        assertEquals(0, Spreads.indexOf(spreads, 0))
        assertEquals(5, Spreads.indexOf(spreads, 99))
    }

    @Test
    fun onePageAtATimeWhenTwoPagesAreOff() {
        assertEquals(listOf(listOf(0), listOf(1), listOf(2)), Spreads.build(3, two = false))
        assertEquals(emptyList(), Spreads.build(0, two = true))
        assertEquals(0, Spreads.indexOf(emptyList(), 3))
    }

    @Test
    fun widePagesAreWiderThanTall() {
        assertTrue(isWide(2000, 1400))
        assertFalse(isWide(1000, 1500))
        assertFalse(isWide(10, 0))
    }

    @Test
    fun pagesFillUpAndDropGapsAtTheTop() {
        // Four 10-high lines, a gap, two lines; pages hold 40.
        val h = listOf(10f, 10f, 10f, 10f, 5f, 10f, 10f)
        val gap = listOf(false, false, false, false, true, false, false)
        val keep = List(7) { false }
        assertEquals(listOf(0..3, 5..6), TextPages.paginate(h, gap, keep, 40f))
    }

    @Test
    fun aHeadingMovesToTheNextPageWithItsFirstLine() {
        // Three lines, then a heading line (keep) and its paragraph; the heading would end page 1 alone.
        val h = listOf(10f, 10f, 10f, 10f, 10f, 10f)
        val gap = List(6) { false }
        val keep = listOf(false, false, false, true, false, false)
        assertEquals(listOf(0..2, 3..5), TextPages.paginate(h, gap, keep, 40f))
    }

    @Test
    fun tallItemsGetAPageOfTheirOwnAndEmptyChaptersOnePage() {
        assertEquals(listOf(0..0, 1..1, 2..2), TextPages.paginate(listOf(10f, 100f, 10f), List(3) { false }, List(3) { false }, 40f))
        assertEquals(1, TextPages.paginate(emptyList(), emptyList(), emptyList(), 40f).size)
    }

    @Test
    fun spreadsOfTextPagesStartOnALeftPage() {
        assertEquals(4, TextPages.spreadStart(5, 2))
        assertEquals(5, TextPages.spreadStart(5, 1))
    }

    @Test
    fun tabletModeFollowsTheDeviceUnlessSet() {
        assertTrue(tabletMode("auto", 800))
        assertFalse(tabletMode("auto", 411))
        assertTrue(tabletMode("on", 411))
        assertFalse(tabletMode("off", 800))
    }
}
