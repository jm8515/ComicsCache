package app.comiccollect.core

import app.comiccollect.core.reading.PageTurn
import app.comiccollect.core.reading.Piece
import app.comiccollect.core.reading.Pt
import app.comiccollect.core.reading.TurnStyle
import kotlin.math.abs
import kotlin.math.sqrt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PageTurnTest {
    private val w = 600f
    private val h = 900f

    private fun grid(each: (Float, Float) -> Unit) {
        for (i in 0..12) for (j in 0..18) each(w * i / 12f, h * j / 18f)
    }

    private fun inside(poly: List<Pt>, p: Pt): Boolean {
        var sign = 0
        for (i in poly.indices) {
            val a = poly[i]
            val b = poly[(i + 1) % poly.size]
            val cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
            if (abs(cross) < 1e-3f) continue
            val s = if (cross > 0) 1 else -1
            if (sign == 0) sign = s else if (s != sign) return false
        }
        return true
    }

    @Test
    fun aFlatPageDoesntMove() {
        assertNull(PageTurn.fold(0f, w, h, h * 0.92f))
        assertNull(PageTurn.curlPieces(0f, w, h, h * 0.92f))
        assertEquals(Pt(w, h) to Pt(w, h), PageTurn.dragPoint(0f, w, h, h * 0.92f))
    }

    @Test
    fun halfWayTheCornerIsOverAndTheSpineStaysPut() {
        val f = PageTurn.fold(0.5f, w, h, h * 0.92f)!!
        val corner = PageTurn.curlPoint(f, w, h)
        assertTrue(corner.back, "the corner shows the back of the paper")
        assertTrue(corner.x < w * 0.6f, "the corner has moved towards the spine: $corner")
        for (j in 0..18) {
            val y = h * j / 18f
            val p = PageTurn.curlPoint(f, 0f, y)
            assertEquals(Triple(0f, y, false), Triple(p.x, p.y, p.back), "the bound edge never moves")
        }
    }

    @Test
    fun turnedOverNothingIsLeftOnThePage() {
        for (grab in listOf(h * 0.92f, h * 0.5f, h * 0.05f)) {
            val f = PageTurn.fold(1f, w, h, grab)!!
            grid { x, y ->
                val p = PageTurn.curlPoint(f, x, y)
                assertTrue(p.x <= 0.5f, "($x, $y) still shows at $p (held at $grab)")
            }
        }
    }

    @Test
    fun theCornerMovesSteadilyTowardsTheSpine() {
        var last = w + 1f
        for (k in 1..20) {
            val f = PageTurn.fold(k / 20f, w, h, h * 0.92f)!!
            val c = PageTurn.curlPoint(f, w, h)
            assertTrue(c.x < last, "step $k: $last then ${c.x}")
            last = c.x
        }
    }

    @Test
    fun theCurlKeepsThePaperItsOwnLength() {
        val f = PageTurn.fold(0.4f, w, h, h / 2f)!!
        val y = h / 2f
        var x = 0f
        while (x + 2f <= w) {
            val a = PageTurn.curlPoint(f, x, y)
            val b = PageTurn.curlPoint(f, x + 2f, y)
            val dist = sqrt((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y) + (a.z - b.z) * (a.z - b.z))
            assertTrue(abs(dist - 2f) < 0.05f, "stretched at x = $x: $dist")
            x += 2f
        }
    }

    @Test
    fun theDrawnPiecesCoverThePageOnceAndLandWhereThePaperGoes() {
        for (progress in listOf(0.1f, 0.35f, 0.6f, 0.9f)) {
            for (grab in listOf(h * 0.92f, h / 2f, h * 0.1f)) {
                val pieces = PageTurn.curlPieces(progress, w, h, grab)!!
                val f = PageTurn.fold(progress, w, h, grab)!!
                for (i in 0 until 40) for (j in 0 until 60) {
                    val p = Pt(w * (i + 0.5f) / 40f, h * (j + 0.5f) / 60f)
                    val holding = pieces.filter { inside(it.clip, p) }
                    assertTrue(holding.isNotEmpty(), "$p isn't drawn at $progress, held at $grab")
                    val piece: Piece = holding.first()
                    val drawn = piece.place(p)
                    val real = PageTurn.curlPoint(f, p.x, p.y)
                    assertTrue(
                        abs(drawn.x - real.x) < 1f && abs(drawn.y - real.y) < 1f,
                        "$p is drawn at $drawn but the paper is at $real ($progress, held at $grab)",
                    )
                }
            }
        }
    }

    @Test
    fun heldAtTheMiddleThePageFoldsStraight() {
        val f = PageTurn.fold(0.4f, w, h, h / 2f)!!
        assertEquals(0f, f.dy)
        // Straight folds leave no gap: everything past the bend is uncovered, all the way down.
        val open = PageTurn.uncovered(f, w, h)
        assertEquals(0f, open.minOf { it.y })
        assertEquals(h, open.maxOf { it.y })
        assertEquals(f.px + f.r, open.minOf { it.x }, 1e-3f)
    }

    @Test
    fun flippingSwingsOnTheSpine() {
        val quarter = PageTurn.flipPoint(0.25f, w, h, w, h / 2f)
        assertTrue(!quarter.back && quarter.x < w && quarter.x > 0f)
        assertEquals(0f, PageTurn.flipPoint(0.25f, w, h, 0f, h / 2f).x)
        assertTrue(PageTurn.flipPoint(0.75f, w, h, w, h / 2f).back)
        val over = PageTurn.flipPoint(1f, w, h, w, 0f)
        assertTrue(abs(over.x + w) < 0.5f && abs(over.y) < 0.5f, "lies flat on the other side: $over")
        assertNull(PageTurn.flipPiece(0.5f, w, h), "edge on, there's nothing to draw")
        assertNotNull(PageTurn.flipPiece(0.3f, w, h)).let { assertTrue(!it.back) }
        assertNotNull(PageTurn.flipPiece(0.7f, w, h)).let { assertTrue(it.back) }
    }

    @Test
    fun pagerOffsetsBecomeProgress() {
        assertEquals(0.3f, PageTurn.progressAt(0.3f))
        assertEquals(0.3f, PageTurn.progressAt(-0.7f), 1e-6f)
        assertEquals(0f, PageTurn.progressAt(0f))
    }

    @Test
    fun styleSettings() {
        for (s in TurnStyle.entries) assertEquals(s, TurnStyle.fromSetting(s.setting))
        assertEquals(TurnStyle.Curl, TurnStyle.fromSetting(null))
        assertEquals(TurnStyle.Slide, TurnStyle.fromSetting(null, lowRam = true))
        assertEquals(TurnStyle.Curl, TurnStyle.fromSetting("curl", lowRam = true), "a phone short of memory still curls if asked to")
        assertEquals(TurnStyle.Slide, TurnStyle.fromSetting("none"))
    }
}
