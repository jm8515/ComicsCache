package app.comiccollect.android.ui.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.sp
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.Block
import app.comiccollect.core.reading.TextPages
import app.comiccollect.core.reading.TurnStyle
import coil.ImageLoader
import coil.compose.AsyncImage
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** One laid-out piece of a chapter, sized for the page width. [block] is the block it came from. */
private sealed interface PageItem {
    val block: Int
    val height: Float

    /** One line of a heading or paragraph, as the text wrapped it. */
    data class Line(override val block: Int, val line: Int, override val height: Float, val heading: Boolean) : PageItem

    /** A picture gets a page of its own. */
    data class Picture(override val block: Int, val src: String, override val height: Float) : PageItem
    data class Rule(override val block: Int, override val height: Float) : PageItem

    /** Space between blocks; dropped at the top of a page. */
    data class Gap(override val block: Int, override val height: Float) : PageItem
}

private class Laid(val texts: Map<Int, TextLayoutResult>, val items: List<PageItem>, val pages: List<IntRange>)

/**
 * A text chapter as book pages: split into pages you turn with a swipe or a tap on the left or right
 * third, two side by side (a left and a right page) when [landscape], one at a time otherwise. Turning
 * past the last page opens the next chapter, and turning back from the first page opens the end of the
 * previous one. A tap in the middle shows or hides the menus.
 */
@Composable
internal fun BookPagesView(
    blocks: List<Block>,
    chapter: Int,
    chapters: Int,
    textScale: Float,
    content: Content.Text,
    loader: ImageLoader,
    landscape: Boolean,
    restore: Float,
    turn: TurnStyle,
    lowRam: Boolean,
    onSpot: (progression: Float, atEnd: Boolean) -> Unit,
    onPrevChapter: () -> Unit,
    onNextChapter: () -> Unit,
    onTap: () -> Unit,
    end: @Composable (Modifier) -> Unit,
) {
    val dex = LocalComiDex.current
    val typo = MaterialTheme.typography
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer()
    fun TextStyle.scaled(): TextStyle {
        val size = if (fontSize.isSpecified) fontSize * textScale else 16.sp * textScale
        val line = if (lineHeight.isSpecified) lineHeight * textScale else size * 1.5f
        return copy(fontSize = size, lineHeight = line, color = dex.readerText)
    }
    val bigHeading = typo.headlineSmall.scaled()
    val heading = typo.titleLarge.scaled()
    val body = typo.bodyLarge.copy(fontFamily = FontFamily.Serif).scaled()
    val spotNow by rememberUpdatedState(onSpot)
    val prevNow by rememberUpdatedState(onPrevChapter)
    val nextNow by rememberUpdatedState(onNextChapter)
    // How far through the chapter the reader is, kept when the screen turns or the text size changes.
    var share by remember { mutableFloatStateOf(restore) }

    BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout)) {
        val two = landscape && maxWidth >= 560.dp
        val margin = if (two) 32.dp else 24.dp
        val spine = 48.dp
        val footer = 36.dp
        val pageW = if (two) ((maxWidth - margin * 2 - spine) / 2).coerceAtMost(620.dp) else (maxWidth - margin * 2).coerceAtMost(680.dp)
        val pageH = (maxHeight - 40.dp - footer).coerceAtLeast(120.dp)
        val wPx = with(density) { pageW.roundToPx() }
        val hPx = with(density) { pageH.toPx() }
        val laid = remember(blocks, wPx, hPx, textScale, bigHeading, heading, body) {
            val gap = with(density) { 10.dp.toPx() }
            val headingTop = with(density) { 12.dp.toPx() }
            val rule = with(density) { 25.dp.toPx() }
            val texts = HashMap<Int, TextLayoutResult>()
            val items = ArrayList<PageItem>()
            val keep = ArrayList<Boolean>()
            fun add(item: PageItem, keepWithNext: Boolean = false) {
                items += item
                keep += keepWithNext
            }
            blocks.forEachIndexed { b, block ->
                if (b > 0) add(PageItem.Gap(b, gap + if (block is Block.Heading) headingTop else 0f))
                when (block) {
                    is Block.Heading, is Block.Paragraph -> {
                        val isHeading = block is Block.Heading
                        val text = if (block is Block.Heading) block.text else (block as Block.Paragraph).text
                        val style = when {
                            block is Block.Heading && block.level <= 1 -> bigHeading
                            block is Block.Heading -> heading
                            else -> body
                        }
                        val layout = measurer.measure(text, style, constraints = Constraints(maxWidth = wPx), skipCache = true)
                        texts[b] = layout
                        for (line in 0 until layout.lineCount) {
                            add(PageItem.Line(b, line, layout.getLineBottom(line) - layout.getLineTop(line), isHeading), keepWithNext = isHeading)
                        }
                    }
                    is Block.Image -> add(PageItem.Picture(b, block.src, hPx))
                    Block.Rule -> add(PageItem.Rule(b, rule))
                }
            }
            val pages = TextPages.paginate(items.map { it.height }, items.map { it is PageItem.Gap }, keep, hPx)
            Laid(texts, items, pages)
        }
        val per = if (two) 2 else 1
        val spreads = (laid.pages.size + per - 1) / per
        val lead = if (chapter > 0) 1 else 0

        fun pageOfShare(s: Float): Int {
            if (s >= 0.999f) return laid.pages.size - 1
            val target = (s * blocks.size).toInt()
            val p = laid.pages.indexOfFirst { r -> !r.isEmpty() && laid.items[r.last].block >= target }
            return if (p < 0) 0 else p
        }

        key(laid, per) {
            val startSpread = TextPages.spreadStart(pageOfShare(share), per) / per
            val pager = rememberPagerState(initialPage = lead + startSpread) { lead + spreads + 1 }
            val scope = rememberCoroutineScope()
            LaunchedEffect(pager) {
                snapshotFlow { pager.settledPage }.collect { i ->
                    val s = i - lead
                    when {
                        s < 0 -> prevNow()
                        s >= spreads -> if (chapter < chapters - 1) nextNow() else spotNow(1f, true)
                        else -> {
                            val range = laid.pages.getOrNull(s * per)
                            val first = if (range == null || range.isEmpty()) 0 else laid.items[range.first].block
                            share = if (s == spreads - 1 && s > 0) 1f else first.toFloat() / blocks.size.coerceAtLeast(1)
                            spotNow(share, false)
                        }
                    }
                }
            }
            val look = TurnLook(turn, false, if (lowRam) 6 else 14, dex.readerText, dex.shadow)
            val grab = remember { TurnGrab() }
            HorizontalPager(state = pager, beyondViewportPageCount = 1, modifier = Modifier.fillMaxSize().trackGrab(grab)) { i ->
                val s = i - lead
                // Each page draws itself turning like paper (or flipping) as the pager moves.
                Box(Modifier.fillMaxSize().pageTurn(pager, i, look, grab) { per == 2 && it - lead in 0 until spreads }) {
                    if (s < 0 || (s >= spreads && chapter < chapters - 1)) {
                        // Opening the previous or next chapter.
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = dex.readerTextMuted) }
                    } else if (s >= spreads) {
                        end(Modifier.fillMaxSize())
                    } else {
                        Row(
                            Modifier
                                .fillMaxSize()
                                .padding(top = 40.dp)
                                .pointerInput(i) {
                                    detectTapGestures { p ->
                                        val third = size.width / 3f
                                        when {
                                            p.x < third -> scope.launch { pager.animateScrollToPage((i - 1).coerceAtLeast(0)) }
                                            p.x > size.width - third -> scope.launch { pager.animateScrollToPage(i + 1) }
                                            else -> onTap()
                                        }
                                    }
                                },
                            horizontalArrangement = Arrangement.Center,
                        ) {
                            for (k in 0 until per) {
                                if (k > 0) {
                                    Box(Modifier.width(spine).height(pageH)) {
                                        Box(
                                            Modifier.align(Alignment.Center).padding(vertical = 8.dp).width(1.dp).fillMaxHeight()
                                                .background(dex.readerTextMuted.copy(alpha = 0.25f)),
                                        )
                                    }
                                }
                                val p = s * per + k
                                Column(Modifier.width(pageW)) {
                                    val range = laid.pages.getOrNull(p)
                                    if (range != null) BookPage(laid, range, pageW, pageH, content, loader)
                                    Box(Modifier.width(pageW).height(footer), contentAlignment = Alignment.Center) {
                                        if (range != null) Text("${p + 1}", style = MaterialTheme.typography.bodySmall, color = dex.readerTextMuted)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** One page: its lines drawn from the measured text, rules as lines, and pictures fitted to the page. */
@Composable
private fun BookPage(laid: Laid, range: IntRange, pageW: Dp, pageH: Dp, content: Content.Text, loader: ImageLoader) {
    val dex = LocalComiDex.current
    val items = laid.items.subList(range.first, range.last + 1)
    Box(Modifier.width(pageW).height(pageH)) {
        Canvas(Modifier.width(pageW).height(pageH)) {
            var y = 0f
            var i = 0
            while (i < items.size) {
                when (val item = items[i]) {
                    is PageItem.Line -> {
                        // Draw this run of lines from one block in one go, clipped to them.
                        var j = i
                        var h = 0f
                        while (j < items.size && items[j].let { it is PageItem.Line && it.block == item.block }) {
                            h += items[j].height
                            j++
                        }
                        val text = laid.texts[item.block]
                        if (text != null) {
                            val top = text.getLineTop(item.line)
                            clipRect(0f, y, size.width, y + h) {
                                drawText(text, topLeft = Offset(0f, y - top))
                            }
                        }
                        y += h
                        i = j
                        continue
                    }
                    is PageItem.Rule -> {
                        val mid = y + item.height / 2f
                        drawLine(dex.readerTextMuted, Offset(size.width * 0.3f, mid), Offset(size.width * 0.7f, mid), strokeWidth = 1.dp.toPx())
                        y += item.height
                    }
                    else -> y += item.height
                }
                i++
            }
        }
        // Pictures are composables of their own, placed where the page puts them.
        var y = 0f
        for (item in items) {
            if (item is PageItem.Picture) {
                val top = y
                val model by produceState<Any?>(null, item.src) { value = runCatching { content.image(item.src) }.getOrNull() }
                if (model != null) {
                    AsyncImage(
                        model = model,
                        contentDescription = null,
                        imageLoader = loader,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.offset { IntOffset(0, top.roundToInt()) }.width(pageW).height(pageH),
                    )
                }
            }
            y += item.height
        }
    }
}
