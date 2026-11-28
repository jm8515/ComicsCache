package app.comiccollect.core.reading

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Page-turn maths for the reader: a page curling around a cylinder like paper (Curl), or swinging on its
 * spine like a stiff card (Flip). The same maths as the desktop reader (`src/ui/reader/curl.rs`).
 *
 * Everything here works in the turning sheet's own frame: [w] × [h], the spine (where the page is bound)
 * along the left edge x = 0, and the page peeled from the right edge. The app mirrors it for
 * right-to-left books and draws each [Piece] of the sheet with its own transform.
 */
enum class TurnStyle(val setting: String) {
    Curl("curl"),
    Flip("flip"),

    /** The pages slide past, as before page turns were animated. */
    Slide("slide");

    companion object {
        /** The style for a saved setting; with none saved, phones short of memory slide rather than curl. */
        fun fromSetting(s: String?, lowRam: Boolean = false): TurnStyle = when (s) {
            "curl" -> Curl
            "flip" -> Flip
            "slide", "none" -> Slide
            else -> if (lowRam) Slide else Curl
        }
    }
}

data class Pt(val x: Float, val y: Float)

/**
 * The line the paper bends along (through [px], [py]), the direction it's peeled towards (a unit vector
 * pointing from the fold to the free edge) and the radius of the bend.
 */
data class Fold(val px: Float, val py: Float, val dx: Float, val dy: Float, val r: Float) {
    /** How far past the fold (x, y) is, along the direction the page is peeled. */
    fun along(x: Float, y: Float): Float = (x - px) * dx + (y - py) * dy
}

/**
 * A point of the turning page after the turn: where it shows, how far it's lifted off the page
 * underneath, whether the back of the paper faces the reader there, and how much light it catches.
 */
data class Turned(val x: Float, val y: Float, val z: Float, val back: Boolean, val light: Float)

/**
 * One part of the turning sheet, drawn in one go: [clip] is the part (in the sheet's frame), and the
 * points [from] land at [to] (three points for a flat move, four for a perspective one). [back] says
 * the back of the paper faces the reader, [light] how much light it catches (1 is a flat page).
 */
data class Piece(val clip: List<Pt>, val from: List<Pt>, val to: List<Pt>, val back: Boolean, val light: Float) {
    /** Where a point of the part lands (for the flat moves, made from three points). */
    fun place(p: Pt): Pt {
        val (a, b, c) = from
        val (a2, b2, c2) = to
        val det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)
        val u = ((p.x - a.x) * (c.y - a.y) - (c.x - a.x) * (p.y - a.y)) / det
        val v = ((b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y)) / det
        return Pt(a2.x + u * (b2.x - a2.x) + v * (c2.x - a2.x), a2.y + u * (b2.y - a2.y) + v * (c2.y - a2.y))
    }
}

object PageTurn {
    /**
     * Where the lifted corner is at [progress] (0 flat … 1 turned over) when the page is held at height
     * [grab] (0 top … [h] bottom): its resting point, then where it is now. Held near the middle the page
     * folds straight down; held low or high its nearest corner leads, rising towards the hand mid-turn.
     */
    fun dragPoint(progress: Float, w: Float, h: Float, grab: Float): Pair<Pt, Pt> {
        val p = progress.coerceIn(0f, 1f)
        val g = grab.coerceIn(0f, max(h, 0f))
        val middle = h <= 0f || abs(g / h - 0.5f) < 0.15f
        val cy = if (middle) g else if (g > h / 2f) h else 0f
        val lift = min(min(3f * p, 3f * (1f - p)), 1f)
        var x = w - 2f * w * p
        var y = cy + (g - cy) * lift
        // The page stays bound at the spine, so the corner never pulls further from it than the paper allows.
        for ((ax, ay, len) in listOf(
            Triple(0f, cy, w),
            Triple(0f, 0f, sqrt(w * w + cy * cy)),
            Triple(0f, h, sqrt(w * w + (h - cy) * (h - cy))),
        )) {
            val vx = x - ax
            val vy = y - ay
            val dist = sqrt(vx * vx + vy * vy)
            if (dist > len && dist > 0f) {
                x = ax + vx * len / dist
                y = ay + vy * len / dist
            }
        }
        return Pt(w, cy) to Pt(x, y)
    }

    /** The fold for a curl at [progress], or null while the page lies flat. */
    fun fold(progress: Float, w: Float, h: Float, grab: Float): Fold? {
        val (c, d) = dragPoint(progress, w, h, grab)
        val vx = c.x - d.x
        val vy = c.y - d.y
        val len = sqrt(vx * vx + vy * vy)
        if (len < 0.5f) return null
        val dx = vx / len
        val dy = vy / len
        // A small bend while the page starts to lift, up to about a twelfth of the page's width.
        val r = max(min(len / 6f, w * 0.085f), 0.01f)
        // Far enough back from the corner that, wrapped over the bend, the corner lands where it's held.
        val a = (len + PI.toFloat() * r) / 2f
        return Fold(c.x - dx * a, c.y - dy * a, dx, dy, r)
    }

    /**
     * Where (x, y) goes when the page is curled along [f]: the part before the fold stays flat, the next
     * stretch wraps round a cylinder, and the rest lies on top, face down.
     */
    fun curlPoint(f: Fold, x: Float, y: Float): Turned {
        val s = f.along(x, y)
        if (s <= 0f) return Turned(x, y, 0f, false, 1f)
        val pr = PI.toFloat() * f.r
        val s2: Float
        val z: Float
        val back: Boolean
        val light: Float
        if (s < pr) {
            val th = s / f.r
            s2 = f.r * sin(th)
            z = f.r * (1f - cos(th))
            back = th > PI.toFloat() / 2f
            light = 0.62f + 0.38f * abs(cos(th))
        } else {
            s2 = pr - s
            z = 2f * f.r
            back = true
            light = 1f
        }
        return Turned(x + f.dx * (s2 - s), y + f.dy * (s2 - s), z, back, light)
    }

    /** Where (x, y) goes when the page swings on its spine like a card, seen in perspective from in front. */
    fun flipPoint(progress: Float, w: Float, h: Float, x: Float, y: Float): Turned {
        val th = PI.toFloat() * progress.coerceIn(0f, 1f)
        val c = cos(th)
        val s = sin(th)
        val z = x * s
        val eye = 2.5f * max(w, h)
        val k = eye / (eye - z)
        return Turned(x * c * k, h / 2f + (y - h / 2f) * k, z, c < 0f, 0.6f + 0.4f * abs(c))
    }

    /**
     * The curled page in [bands] strips round the bend plus the flat parts either side, in the order to
     * draw them (lowest first). Each strip reaches [seam] into its neighbours so no hairline shows between
     * them. Null while the page lies flat.
     */
    fun curlPieces(progress: Float, w: Float, h: Float, grab: Float, bands: Int = 14, seam: Float = 0f): List<Piece>? {
        val f = fold(progress, w, h, grab) ?: return null
        val sheet = listOf(Pt(0f, 0f), Pt(w, 0f), Pt(w, h), Pt(0f, h))
        val out = ArrayList<Piece>()
        fun at(s: Float, side: Float) = Pt(f.px + f.dx * s - f.dy * side, f.py + f.dy * s + f.dx * side)
        fun moved(p: Pt) = curlPoint(f, p.x, p.y).let { Pt(it.x, it.y) }
        fun part(from: Float, to: Float?): List<Pt> {
            var poly = clip(sheet, -f.dx, -f.dy, -(from + f.dx * f.px + f.dy * f.py))
            if (to != null) poly = clip(poly, f.dx, f.dy, to + f.dx * f.px + f.dy * f.py)
            return poly
        }
        val ends = listOf(at(0f, 0f), at(0f, w), at(1f, 0f))
        // The flat part, still lying where it was.
        clip(sheet, f.dx, f.dy, f.dx * f.px + f.dy * f.py).takeIf { it.size >= 3 }?.let {
            out += Piece(it, ends, ends, back = false, light = 1f)
        }
        val pr = PI.toFloat() * f.r
        if (pr >= 1f) {
            for (k in 0 until bands) {
                val s0 = pr * k / bands
                val s1 = pr * (k + 1) / bands
                val poly = part(s0 - seam, s1 + seam)
                if (poly.size < 3) continue
                val from = listOf(at(s0, 0f), at(s0, w), at(s1, 0f))
                val mid = curlPoint(f, f.px + f.dx * (s0 + s1) / 2f, f.py + f.dy * (s0 + s1) / 2f)
                out += Piece(poly, from, from.map(::moved), mid.back, mid.light)
            }
        }
        // The part turned right over, lying face down on top.
        part(pr, null).takeIf { it.size >= 3 }?.let {
            val from = listOf(at(pr, 0f), at(pr, w), at(pr + w, 0f))
            out += Piece(it, from, from.map(::moved), back = true, light = 1f)
        }
        return out
    }

    /** The page swinging on its spine, in perspective; null while it's edge on (or flat). */
    fun flipPiece(progress: Float, w: Float, h: Float): Piece? {
        val c = cos(PI.toFloat() * progress.coerceIn(0f, 1f))
        if (progress <= 0f || abs(c) < 0.01f) return null
        val corners = listOf(Pt(0f, 0f), Pt(w, 0f), Pt(w, h), Pt(0f, h))
        val moved = corners.map { p -> flipPoint(progress, w, h, p.x, p.y).let { Pt(it.x, it.y) } }
        return Piece(corners, corners, moved, back = c < 0f, light = 0.6f + 0.4f * abs(c))
    }

    /**
     * The part of the page underneath that the curled page no longer covers: everything more than the
     * bend's radius past the fold. The shadow starts at its edge.
     */
    fun uncovered(f: Fold, w: Float, h: Float): List<Pt> =
        clip(listOf(Pt(0f, 0f), Pt(w, 0f), Pt(w, h), Pt(0f, h)), -f.dx, -f.dy, -(f.r + f.dx * f.px + f.dy * f.py))

    /** How far a page has turned for a pager page [offset] pages away from where it rests (0 … 1). */
    fun progressAt(offset: Float): Float = if (offset >= 0f) offset.coerceIn(0f, 1f) else (1f + offset).coerceIn(0f, 1f)

    /** The part of [poly] where nx·x + ny·y ≤ c. */
    fun clip(poly: List<Pt>, nx: Float, ny: Float, c: Float): List<Pt> {
        if (poly.isEmpty()) return poly
        val out = ArrayList<Pt>()
        for (i in poly.indices) {
            val a = poly[i]
            val b = poly[(i + 1) % poly.size]
            val da = nx * a.x + ny * a.y - c
            val db = nx * b.x + ny * b.y - c
            if (da <= 0f) out += a
            if ((da < 0f && db > 0f) || (da > 0f && db < 0f)) {
                val t = da / (da - db)
                out += Pt(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
            }
        }
        return out
    }
}
