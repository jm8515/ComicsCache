package app.comiccollect.android.ui.reader

import android.app.ActivityManager
import android.content.Context
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.changedToDown
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import app.comiccollect.core.reading.Fold
import app.comiccollect.core.reading.PageTurn
import app.comiccollect.core.reading.Piece
import app.comiccollect.core.reading.Pt
import app.comiccollect.core.reading.TurnStyle
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin

/*
 * Page turns that look like paper. The pager still moves the pages (so swipes, taps and flings work as
 * before); each page cancels the pager's slide and draws itself curled (or flipped) by how far the turn
 * has gone. The maths is shared with the desktop reader, in core's PageTurn.
 *
 * Two pages take part in a turn: the one being turned over ("upper") and the one it uncovers ("lower").
 * For a single page, the upper page is drawn on top: its own flat part, the bend, and its back (the page
 * seen through the paper, washed out), with a shadow over the page below. In a two-page spread only the
 * leading page turns, and the back of it is the facing page of the next spread, so the lower spread is
 * drawn on top: the page it uncovers, and its facing page laid on the back of the turning sheet. Spreads
 * curl straight down the page; a single page curls from the corner nearest the finger.
 */

/** Where the last finger came down, as a share of the pager's height, so the page curls from that corner. */
class TurnGrab {
    var share by mutableFloatStateOf(0.92f)
}

/** How turns look: the style, the reading direction, how finely the bend is drawn and the colours. */
class TurnLook(val style: TurnStyle, val rtl: Boolean, val bands: Int, val wash: Color, val shadow: Color)

/** Whether the phone says it's short of memory (Android Go and the like), where turns slide by default. */
fun Context.lowRam(): Boolean = (getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager)?.isLowRamDevice == true

/** Notes where each touch on the pager starts, without taking it from the pager. */
fun Modifier.trackGrab(g: TurnGrab): Modifier = pointerInput(g) {
    awaitPointerEventScope {
        while (true) {
            val e = awaitPointerEvent(PointerEventPass.Initial)
            val down = e.changes.firstOrNull { it.changedToDown() }
            if (down != null && size.height > 0) g.share = down.position.y / size.height
        }
    }
}

/**
 * Draws pager page [page] turning like paper. [spread] says whether a pager page shows two pages side by
 * side (meeting in the middle). Does nothing for [TurnStyle.Slide].
 */
fun Modifier.pageTurn(pager: PagerState, page: Int, look: TurnLook, grab: TurnGrab, spread: (Int) -> Boolean): Modifier {
    if (look.style == TurnStyle.Slide) return this
    val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    val matrix = Matrix()
    val path = Path()

    // How many pages this page is from where it rests: 0 < o < 1 while it's being turned over, -1 < o < 0
    // while it's being uncovered.
    fun offset(): Float = (pager.currentPage - page) + pager.currentPageOffsetFraction

    fun inTurn(o: Float) = o != 0f && abs(o) < 1f

    fun pairIsSpread(o: Float): Boolean = if (o > 0f) spread(page) && spread(page + 1) else spread(page - 1) && spread(page)

    // Which of the two pages draws on top.
    fun onTop(o: Float): Boolean {
        val upper = o > 0f
        if (!pairIsSpread(o)) return upper
        return when (look.style) {
            TurnStyle.Flip -> if (PageTurn.progressAt(o) < 0.5f) upper else !upper
            else -> !upper
        }
    }

    return this
        .layout { measurable, constraints ->
            val placeable = measurable.measure(constraints)
            layout(placeable.width, placeable.height) {
                val o = offset()
                placeable.place(0, 0, zIndex = if (inTurn(o) && onTop(o)) 1f else 0f)
            }
        }
        .graphicsLayer {
            val o = offset()
            // Cancel the pager's slide: both pages stay put while the paper moves.
            translationX = if (inTurn(o)) (if (look.rtl) -o else o) * size.width else 0f
        }
        .drawWithContent {
            val o = offset()
            if (!inTurn(o)) {
                drawContent()
                return@drawWithContent
            }
            val spreadPair = pairIsSpread(o)
            val w = size.width
            val h = size.height
            val dir = if (look.rtl) -1f else 1f
            val spine = if (spreadPair) w / 2f else if (look.rtl) w else 0f
            val sheetW = if (spreadPair) w / 2f else w
            val turn = Turn(this, spine, dir, sheetW, h, paint, matrix, path)
            val p = PageTurn.progressAt(o)
            val upper = o > 0f
            when (look.style) {
                TurnStyle.Flip -> turn.flip(p, upper, spreadPair, look)
                else -> turn.curl(p, upper, spreadPair, if (spreadPair) h / 2f else grab.share * h, look)
            }
        }
}

/** One frame of a turn, in a page's own coordinates; the sheet's frame has the spine at x = 0. */
private class Turn(
    val scope: ContentDrawScope,
    val spine: Float,
    val dir: Float,
    val w: Float,
    val h: Float,
    val paint: Paint,
    val matrix: Matrix,
    val path: Path,
) {
    /** Where a point of the turning sheet shows on the page. */
    fun screen(p: Pt) = Offset(spine + dir * p.x, p.y)

    /** Where the same point is on the facing page across the spine (the back of the sheet, in a spread). */
    fun facing(p: Pt) = Offset(spine - dir * p.x, p.y)

    fun polygon(points: List<Offset>) {
        path.reset()
        points.forEachIndexed { i, q -> if (i == 0) path.moveTo(q.x, q.y) else path.lineTo(q.x, q.y) }
        path.close()
    }

    /** The page's own content, clipped to a polygon of the page. */
    fun plain(points: List<Offset>, overlay: Color? = null) = scope.drawIntoCanvas { c ->
        val n = c.nativeCanvas
        n.save()
        polygon(points)
        n.clipPath(path)
        scope.drawContent()
        if (overlay != null) fill(n, overlay)
        n.restore()
    }

    /** The half of a spread that isn't turning. */
    fun otherHalf() = plain(
        if (dir > 0) listOf(Offset(0f, 0f), Offset(spine, 0f), Offset(spine, h), Offset(0f, h))
        else listOf(Offset(spine, 0f), Offset(scope.size.width, 0f), Offset(scope.size.width, h), Offset(spine, h)),
    )

    /** The turning half (or the whole of a single page). */
    fun sheet(): List<Offset> = listOf(Pt(0f, 0f), Pt(w, 0f), Pt(w, h), Pt(0f, h)).map { screen(it) }

    /** One piece of the turning sheet, showing the content at [content] of each sheet point. */
    fun drawPiece(piece: Piece, content: (Pt) -> Offset, overlay: Color?) = scope.drawIntoCanvas { c ->
        val n = c.nativeCanvas
        val src = piece.from.flatMap { content(it).let { q -> listOf(q.x, q.y) } }.toFloatArray()
        val dst = piece.to.flatMap { screen(it).let { q -> listOf(q.x, q.y) } }.toFloatArray()
        if (!matrix.setPolyToPoly(src, 0, dst, 0, piece.from.size)) return@drawIntoCanvas
        n.save()
        n.concat(matrix)
        polygon(piece.clip.map(content))
        n.clipPath(path)
        scope.drawContent()
        if (overlay != null) fill(n, overlay)
        n.restore()
    }

    fun fill(n: android.graphics.Canvas, color: Color) {
        paint.shader = null
        paint.color = color.toArgb()
        n.drawPath(path, paint)
    }

    fun shade(light: Float): Color? = if (light >= 0.995f) null else Color.Black.copy(alpha = (1f - light) * 0.9f)

    /** A soft shadow on the uncovered page, starting at the bend. */
    fun shadow(f: Fold, look: TurnLook) = scope.drawIntoCanvas { c ->
        val open = PageTurn.uncovered(f, w, h)
        if (open.size < 3) return@drawIntoCanvas
        val n = c.nativeCanvas
        val a = screen(Pt(f.px + f.dx * f.r, f.py + f.dy * f.r))
        val reach = w * 0.12f
        val b = screen(Pt(f.px + f.dx * (f.r + reach), f.py + f.dy * (f.r + reach)))
        n.save()
        polygon(open.map { screen(it) })
        n.clipPath(path)
        paint.shader = LinearGradient(
            a.x, a.y, b.x, b.y,
            look.shadow.copy(alpha = 0.45f).toArgb(), look.shadow.copy(alpha = 0f).toArgb(), Shader.TileMode.CLAMP,
        )
        n.drawPath(path, paint)
        paint.shader = null
        n.restore()
    }

    fun curl(p: Float, upper: Boolean, spreadPair: Boolean, grab: Float, look: TurnLook) {
        val f = PageTurn.fold(p, w, h, grab)
        val pieces = PageTurn.curlPieces(p, w, h, grab, look.bands, seam = 0.75f)
        if (f == null || pieces == null) {
            if (upper) scope.drawContent()
            return
        }
        if (!spreadPair) {
            if (!upper) {
                scope.drawContent()
                return
            }
            shadow(f, look)
            for (piece in pieces) {
                val overlay = if (piece.back) look.wash.copy(alpha = 0.82f * piece.light) else shade(piece.light)
                drawPiece(piece, { screen(it) }, overlay)
            }
            return
        }
        if (upper) {
            // Underneath: the facing page, and the turning page as far as the bend.
            otherHalf()
            for (piece in pieces) if (!piece.back) drawPiece(piece, { screen(it) }, shade(piece.light))
        } else {
            // On top: the page uncovered past the bend, and the facing page laid on the back of the sheet.
            plain(PageTurn.uncovered(f, w, h).map { screen(it) })
            shadow(f, look)
            for (piece in pieces) if (piece.back) drawPiece(piece, { facing(it) }, shade(piece.light))
        }
    }

    fun flip(p: Float, upper: Boolean, spreadPair: Boolean, look: TurnLook) {
        val piece = PageTurn.flipPiece(p, w, h)
        val dim = look.shadow.copy(alpha = 0.35f * sin(PI.toFloat() * p))
        if (!spreadPair) {
            if (!upper) {
                scope.drawContent()
                return
            }
            // The page below darkens while the card swings over it.
            scope.drawIntoCanvas { c ->
                polygon(sheet())
                fill(c.nativeCanvas, dim)
            }
            if (piece != null) {
                drawPiece(piece, { screen(it) }, if (piece.back) look.wash.copy(alpha = 0.82f * piece.light) else shade(piece.light))
            }
            return
        }
        if (upper) {
            otherHalf()
            if (piece != null && !piece.back) drawPiece(piece, { screen(it) }, shade(piece.light))
        } else {
            plain(sheet(), dim)
            if (piece != null && piece.back) drawPiece(piece, { facing(it) }, shade(piece.light))
        }
    }
}
