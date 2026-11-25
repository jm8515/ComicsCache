package app.comiccollect.core.reading

/**
 * Two-page spreads for comics, as in a printed book: the cover is shown alone, then the pages go in
 * pairs. A wide page (a double-page spread scanned as one picture) and the last page left over are
 * shown alone too. The same rules as the desktop and web readers.
 */
object Spreads {
    /** The spreads of a book with [count] pages; with [two] off, every page is its own spread. */
    fun build(count: Int, two: Boolean, wide: (Int) -> Boolean = { false }): List<List<Int>> {
        val out = ArrayList<List<Int>>()
        var p = 0
        while (p < count) {
            val pair = two && p > 0 && p + 1 < count && !wide(p) && !wide(p + 1)
            out += if (pair) listOf(p, p + 1) else listOf(p)
            p += if (pair) 2 else 1
        }
        return out
    }

    /** Which spread shows [page] (0 when there are none). */
    fun indexOf(spreads: List<List<Int>>, page: Int): Int {
        val i = spreads.indexOfFirst { page in it }
        return if (i >= 0) i else if (spreads.isEmpty()) 0 else if (page < 0) 0 else spreads.size - 1
    }
}

/** Whether a page picture is wider than it is tall (a double-page spread). */
fun isWide(width: Int, height: Int): Boolean = height > 0 && width > height

/**
 * Splits a chapter into pages for "book" reading. The chapter is a list of laid-out items (one per line
 * of text, picture, rule or gap) with their heights; each page holds as many as fit in [pageHeight].
 * Gaps aren't carried to the top of a page, an item marked keep (a heading's line) moves to the next
 * page rather than end a page alone, and an item taller than a page gets a page of its own.
 */
object TextPages {
    fun paginate(heights: List<Float>, gap: List<Boolean>, keep: List<Boolean>, pageHeight: Float): List<IntRange> {
        require(heights.size == gap.size && heights.size == keep.size)
        if (heights.isEmpty()) return listOf(IntRange(0, -1))
        val pages = ArrayList<IntRange>()
        var start = 0
        var used = 0f
        var i = 0
        while (i < heights.size) {
            if (i == start && gap[i]) {
                // Nothing above a gap at the top of a page: skip it.
                start = i + 1
                i++
                continue
            }
            val h = heights[i]
            if (used + h > pageHeight && i > start) {
                // Move a trailing heading line along with what follows it.
                var cut = i
                while (cut - 1 > start && keep[cut - 1]) cut--
                pages += start until cut
                start = cut
                used = 0f
                i = cut
                continue
            }
            used += h
            i++
        }
        if (start < heights.size || pages.isEmpty()) pages += start until heights.size
        return pages.filter { !it.isEmpty() }.ifEmpty { listOf(IntRange(0, -1)) }
    }

    /** The first page of the spread showing [page], when spreads hold [perSpread] pages. */
    fun spreadStart(page: Int, perSpread: Int): Int = if (perSpread <= 1) page else page - page % perSpread
}

/**
 * Tablet mode: "on", "off", or "auto", which follows the device (on when its shortest side is at least
 * 600 dp, Android's line between phones and tablets).
 */
fun tabletMode(setting: String, smallestWidthDp: Int): Boolean = when (setting) {
    "on" -> true
    "off" -> false
    else -> smallestWidthDp >= 600
}
