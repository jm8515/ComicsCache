package app.comiccollect.android.ui.reader

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.graphics.Bitmap
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.comiccollect.android.Connection
import app.comiccollect.android.data.ReaderPrefs
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.common.AppIcons
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.Block
import app.comiccollect.core.reading.Spreads
import app.comiccollect.core.reading.TurnStyle
import app.comiccollect.core.reading.isWide
import app.comiccollect.core.reading.tabletMode
import coil.ImageLoader
import coil.compose.AsyncImage
import coil.compose.SubcomposeAsyncImage
import coil.imageLoader
import coil.request.ImageRequest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.roundToInt

private sealed interface ReaderState {
    data object Opening : ReaderState
    data class Failed(val message: String) : ReaderState
    class Ready(val opened: Opened) : ReaderState
}

/** Reads one book: server pages, a saved copy, or a file on the phone. */
@Composable
fun ReaderScreen(source: ReadSource, key: String, c: Connection?) {
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val context = LocalContext.current
    var downloaded by remember { mutableFloatStateOf(-1f) }

    val state by produceState<ReaderState>(ReaderState.Opening, source, key, c) {
        var opened: Opened? = null
        try {
            if (source != ReadSource.PHONE && c == null) throw OpenFailed("Sign in to read books from your server")
            opened = openBook(source, key, c, g, context) { downloaded = it }
            value = ReaderState.Ready(opened)
            awaitCancellation()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            value = ReaderState.Failed(if (e is OpenFailed) e.message.orEmpty() else g.explain(e))
        } finally {
            val o = opened
            if (o != null) withContext(NonCancellable + Dispatchers.IO) { runCatching { o.content.close() } }
        }
    }

    Box(Modifier.fillMaxSize().background(dex.readerBg)) {
        when (val s = state) {
            ReaderState.Opening -> Column(
                Modifier.align(Alignment.Center).padding(32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (downloaded >= 0f) {
                    Text("Downloading the PDF", color = dex.readerText)
                    LinearProgressIndicator(progress = { downloaded }, modifier = Modifier.width(220.dp), color = dex.accentPrimary)
                } else {
                    CircularProgressIndicator(color = dex.accentPrimary)
                }
            }
            is ReaderState.Failed -> Column(
                Modifier.align(Alignment.Center).padding(32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text("This book couldn't be opened", style = MaterialTheme.typography.titleLarge, color = dex.readerText)
                Text(s.message, color = dex.readerTextMuted, textAlign = TextAlign.Center)
                OutlinedButton(onClick = { nav.back() }) { Text("GO BACK") }
            }
            is ReaderState.Ready -> Reading(s.opened, c)
        }
        if (state !is ReaderState.Ready) {
            IconButton(onClick = { nav.back() }, modifier = Modifier.statusBarsPadding().padding(4.dp)) {
                Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = dex.readerText)
            }
        }
    }
}

private class Mark(var value: Triple<Int, Boolean, String>, var warned: Boolean = false)

private tailrec fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

@Composable
private fun Reading(o: Opened, c: Connection?) {
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    val window = LocalContext.current.activity()?.window
    val themeLightBars = MaterialTheme.colorScheme.background.luminance() > 0.5f
    val loader: ImageLoader = c?.images ?: LocalContext.current.imageLoader

    val prefsOrNull by g.session.reader.collectAsState(initial = null)
    var page by rememberSaveable { mutableIntStateOf(o.startPage) }
    var spot by remember { mutableStateOf(TextSpot.decode(o.startLocator, o.startPage)) }
    var atEnd by remember { mutableStateOf(false) }
    var chrome by rememberSaveable { mutableStateOf(true) }
    var settings by remember { mutableStateOf(false) }
    var jump by remember { mutableStateOf<Int?>(null) }
    var next by remember { mutableStateOf<NextBook?>(null) }
    val isText = o.content is Content.Text
    val count = o.content.count

    fun now(): Triple<Int, Boolean, String> {
        val done = atEnd || (!isText && page >= count - 1) || (isText && page >= count - 1 && spot.progression >= 0.98f)
        return Triple(page, done, if (isText) spot.encode() else "")
    }
    val mark = remember { Mark(now()) }

    suspend fun save(p: Triple<Int, Boolean, String>) {
        if (p == mark.value) return
        try {
            o.save(p.first, p.second, p.third)
            mark.value = p
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            if (!mark.warned) {
                mark.warned = true
                g.say("Couldn't save your place: ${g.explain(e)}")
            }
        }
    }

    LaunchedEffect(o) { next = runCatching { o.next() }.getOrNull() }
    LaunchedEffect(o) {
        snapshotFlow { now() }.distinctUntilChanged().drop(1).collectLatest {
            delay(1200)
            save(it)
        }
    }
    DisposableEffect(o) {
        onDispose {
            val last = now()
            g.scope.launch { save(last) }
        }
    }

    // Full screen while reading; the bars come back with the menus.
    DisposableEffect(chrome, window) {
        if (window != null) {
            val ctl = WindowCompat.getInsetsController(window, view)
            ctl.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            ctl.isAppearanceLightStatusBars = dex.readerSurface.luminance() > 0.5f
            ctl.isAppearanceLightNavigationBars = dex.readerSurface.luminance() > 0.5f
            if (chrome) ctl.show(WindowInsetsCompat.Type.systemBars()) else ctl.hide(WindowInsetsCompat.Type.systemBars())
        }
        onDispose {}
    }
    DisposableEffect(window) {
        onDispose {
            if (window != null) {
                val ctl = WindowCompat.getInsetsController(window, view)
                ctl.show(WindowInsetsCompat.Type.systemBars())
                ctl.isAppearanceLightStatusBars = themeLightBars
                ctl.isAppearanceLightNavigationBars = themeLightBars
            }
        }
    }

    val prefs = prefsOrNull ?: return
    DisposableEffect(prefs.keepScreenOn) {
        view.keepScreenOn = prefs.keepScreenOn
        onDispose { view.keepScreenOn = false }
    }
    val rtl = when (prefs.direction) {
        "ltr" -> false
        "rtl" -> true
        else -> o.rtl
    }
    val vertical = o.webtoon || prefs.layout == "vertical"
    val config = LocalConfiguration.current
    val context = LocalContext.current
    // Tablet mode: two pages side by side when the screen is sideways, and books turned page by page.
    val tablet = tabletMode(prefs.tablet, config.smallestScreenWidthDp)
    val landscape = config.screenWidthDp > config.screenHeightDp
    val lowRam = remember { context.lowRam() }
    val turn = TurnStyle.fromSetting(prefs.turn, lowRam)
    val toggle = { chrome = !chrome }
    val end: @Composable (Modifier) -> Unit = { m ->
        EndCard(o, next, m, onNext = { n -> nav.readInstead(n.source, n.key) }, onClose = { nav.back() })
    }

    Box(Modifier.fillMaxSize()) {
        when (val content = o.content) {
            is Content.Text -> TextView(
                content, spot, prefs.textScale, loader, jump, book = tablet, landscape = landscape, turn = turn, lowRam = lowRam,
                onJumped = { jump = null },
                onSpot = { spot = it; page = it.chapter },
                onEnd = { atEnd = it },
                onTap = toggle,
                end = end,
            )
            else -> key(vertical) {
                if (vertical) {
                    StripView(content, page, loader, jump, onJumped = { jump = null }, onPage = { page = it }, onEnd = { atEnd = it }, onTap = toggle, end = end)
                } else {
                    PagedView(content, rtl, prefs.fit == "width", tablet && landscape, turn, lowRam, page, loader, jump, onJumped = { jump = null }, onPage = { page = it }, onEnd = { atEnd = it }, onTap = toggle, end = end)
                }
            }
        }

        AnimatedVisibility(chrome, modifier = Modifier.align(Alignment.TopCenter), enter = fadeIn(), exit = fadeOut()) {
            Row(
                Modifier.fillMaxWidth().background(dex.readerSurface).statusBarsPadding().padding(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = { nav.back() }) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back", tint = dex.readerText) }
                Column(Modifier.weight(1f)) {
                    Text(o.title, style = MaterialTheme.typography.titleMedium, color = dex.readerText, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (o.subtitle.isNotBlank()) {
                        Text(o.subtitle, style = MaterialTheme.typography.bodySmall, color = dex.readerTextMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                IconButton(onClick = { settings = true }) {
                    Icon(if (isText) AppIcons.TextSize else AppIcons.Tune, contentDescription = "Reader settings", tint = dex.readerText)
                }
            }
        }
        AnimatedVisibility(chrome, modifier = Modifier.align(Alignment.BottomCenter), enter = fadeIn(), exit = fadeOut()) {
            Column(Modifier.fillMaxWidth().background(dex.readerSurface).navigationBarsPadding().padding(horizontal = 16.dp, vertical = 8.dp)) {
                var drag by remember(page) { mutableFloatStateOf(page.toFloat()) }
                val shown = drag.roundToInt() + 1
                Text(
                    if (isText) "Chapter $shown of $count" else "Page $shown of $count",
                    style = MaterialTheme.typography.bodySmall,
                    color = dex.readerTextMuted,
                )
                if (count > 1) {
                    CompositionLocalProvider(LocalLayoutDirection provides if (rtl && !isText) LayoutDirection.Rtl else LayoutDirection.Ltr) {
                        Slider(
                            value = drag,
                            onValueChange = { drag = it },
                            onValueChangeFinished = { jump = drag.roundToInt() },
                            valueRange = 0f..(count - 1).toFloat(),
                            colors = SliderDefaults.colors(thumbColor = dex.accentPrimary, activeTrackColor = dex.accentPrimary),
                        )
                    }
                }
            }
        }
    }

    if (settings) {
        ReaderSettings(prefs, isText, o.webtoon, o.rtl, tablet, turn, onChange = { p -> scope.launch { g.session.setReader(p) } }, onDismiss = { settings = false })
    }
}

// ------------------------------------------------------------------ page views

@Composable
private fun PagedView(
    content: Content,
    rtl: Boolean,
    fitWidth: Boolean,
    two: Boolean,
    turn: TurnStyle,
    lowRam: Boolean,
    start: Int,
    loader: ImageLoader,
    jump: Int?,
    onJumped: () -> Unit,
    onPage: (Int) -> Unit,
    onEnd: (Boolean) -> Unit,
    onTap: () -> Unit,
    end: @Composable (Modifier) -> Unit,
) {
    val count = content.count
    val pageNow by rememberUpdatedState(onPage)
    val endNow by rememberUpdatedState(onEnd)
    // Pages seen to be wider than tall (double-page scans), which are shown alone in two-page spreads.
    val wide = remember(content) { mutableStateMapOf<Int, Boolean>() }
    val wideSeen by remember(wide) { derivedStateOf { wide.keys.toSet() } }
    val spreadKey = if (two) wideSeen else emptySet()
    // The pager starts again on the current page when the spreads change (the screen turned, or a
    // wide page turned up), so the same page stays in view.
    key(two, spreadKey) {
        val spreads = remember { Spreads.build(count, two) { wide[it] == true } }
        val pager = rememberPagerState(initialPage = if (start >= count) spreads.size else Spreads.indexOf(spreads, start)) { spreads.size + 1 }
        val scope = rememberCoroutineScope()
        LaunchedEffect(pager) {
            snapshotFlow { pager.currentPage }.collect { i ->
                spreads.getOrNull(i)?.let { pageNow(it.first()) }
                endNow(i >= spreads.size)
            }
        }
        LaunchedEffect(jump) {
            if (jump != null) {
                pager.scrollToPage(if (jump >= count) spreads.size else Spreads.indexOf(spreads, jump))
                onJumped()
            }
        }
        val dex = LocalComiDex.current
        val look = TurnLook(turn, rtl, if (lowRam) 6 else 14, dex.readerText, dex.shadow)
        val grab = remember { TurnGrab() }
        val sized: (Int) -> (Int, Int) -> Unit = { i ->
            { w, h ->
                if (isWide(w, h) && wide[i] != true) {
                    wide[i] = true
                }
            }
        }
        HorizontalPager(
            state = pager,
            reverseLayout = rtl,
            beyondViewportPageCount = 1,
            key = { it },
            modifier = Modifier.fillMaxSize().trackGrab(grab),
        ) { i ->
            val shown = spreads.getOrNull(i)
            // Each page draws itself turning like paper (or flipping) as the pager moves.
            Box(Modifier.fillMaxSize().pageTurn(pager, i, look, grab) { spreads.getOrNull(it)?.size == 2 }) {
                if (shown == null) {
                    end(Modifier.fillMaxSize())
                } else {
                    Zoomable(onTap = { x, width ->
                        val edge = width / 3f
                        val target = when {
                            x < edge -> if (rtl) i + 1 else i - 1
                            x > width - edge -> if (rtl) i - 1 else i + 1
                            else -> null
                        }
                        if (target == null) onTap() else scope.launch { pager.animateScrollToPage(target.coerceIn(0, spreads.size)) }
                    }) {
                        if (shown.size == 2) {
                            // A left and a right page meeting in the middle, like an open book.
                            val (left, right) = if (rtl) shown[1] to shown[0] else shown[0] to shown[1]
                            Row(Modifier.fillMaxSize()) {
                                PageImage(content, left, loader, ContentScale.Fit, Modifier.weight(1f).fillMaxHeight(), alignment = Alignment.CenterEnd, onSize = sized(left))
                                PageImage(content, right, loader, ContentScale.Fit, Modifier.weight(1f).fillMaxHeight(), alignment = Alignment.CenterStart, onSize = sized(right))
                            }
                        } else if (fitWidth) {
                            Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                                PageImage(content, shown[0], loader, ContentScale.FillWidth, Modifier.fillMaxWidth(), onSize = sized(shown[0]))
                            }
                        } else {
                            PageImage(content, shown[0], loader, ContentScale.Fit, Modifier.fillMaxSize(), onSize = sized(shown[0]))
                        }
                    }
                }
            }
        }
    }
}

/** Long strips (webtoons): every page in one column, scrolled down. */
@Composable
private fun StripView(
    content: Content,
    start: Int,
    loader: ImageLoader,
    jump: Int?,
    onJumped: () -> Unit,
    onPage: (Int) -> Unit,
    onEnd: (Boolean) -> Unit,
    onTap: () -> Unit,
    end: @Composable (Modifier) -> Unit,
) {
    val count = content.count
    val list = rememberLazyListState(initialFirstVisibleItemIndex = start.coerceIn(0, count))
    val pageNow by rememberUpdatedState(onPage)
    val endNow by rememberUpdatedState(onEnd)
    LaunchedEffect(list) {
        snapshotFlow { list.firstVisibleItemIndex to (list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0) }.collect { (first, last) ->
            pageNow(first.coerceAtMost(count - 1))
            endNow(last >= count)
        }
    }
    LaunchedEffect(jump) {
        if (jump != null) {
            list.scrollToItem(jump.coerceIn(0, count))
            onJumped()
        }
    }
    LazyColumn(
        state = list,
        modifier = Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onTap = { onTap() }) },
    ) {
        items(count, key = { it }) { i -> PageImage(content, i, loader, ContentScale.FillWidth, Modifier.fillMaxWidth(), strip = true) }
        item(key = "end") { end(Modifier.fillMaxWidth().heightIn(min = 420.dp)) }
    }
}

private sealed interface PageBitmap {
    data object Loading : PageBitmap
    class Ready(val bitmap: Bitmap) : PageBitmap
    class Failed(val message: String) : PageBitmap
}

@Composable
private fun PageImage(
    content: Content,
    index: Int,
    loader: ImageLoader,
    scale: ContentScale,
    modifier: Modifier,
    strip: Boolean = false,
    alignment: Alignment = Alignment.Center,
    onSize: ((width: Int, height: Int) -> Unit)? = null,
) {
    val dex = LocalComiDex.current
    val config = LocalConfiguration.current
    val density = LocalDensity.current
    val longSide = with(density) { maxOf(config.screenWidthDp, config.screenHeightDp).dp.roundToPx() }
    val shortSide = with(density) { minOf(config.screenWidthDp, config.screenHeightDp).dp.roundToPx() }
    val placeholder = if (strip) Modifier.fillMaxWidth().height(480.dp) else Modifier.fillMaxSize()

    @Composable
    fun Waiting() = Box(placeholder, contentAlignment = Alignment.Center) { CircularProgressIndicator(color = dex.readerTextMuted) }

    @Composable
    fun Broken(message: String) = Box(placeholder.padding(24.dp), contentAlignment = Alignment.Center) {
        Text("Page ${index + 1}: $message", color = dex.readerTextMuted, textAlign = TextAlign.Center)
    }

    when (content) {
        is Content.RemotePages -> SubcomposeAsyncImage(
            model = ImageRequest.Builder(LocalContext.current).data(content.url(index)).build(),
            contentDescription = "Page ${index + 1}",
            imageLoader = loader,
            contentScale = scale,
            alignment = alignment,
            modifier = modifier,
            loading = { Waiting() },
            error = { Broken("couldn't load from the server") },
            onSuccess = { state -> onSize?.invoke(state.result.drawable.intrinsicWidth, state.result.drawable.intrinsicHeight) },
        )
        is Content.LocalPages, is Content.Pdf -> {
            val bmp by produceState<PageBitmap>(PageBitmap.Loading, content, index) {
                value = withContext(Dispatchers.IO) {
                    try {
                        val b = when (content) {
                            is Content.LocalPages -> decodePage(content.read(index), longSide)
                            is Content.Pdf -> content.doc.render(index, if (strip || scale == ContentScale.FillWidth) longSide else shortSide)
                            else -> null
                        }
                        if (b == null) PageBitmap.Failed("not a picture the phone can show") else PageBitmap.Ready(b)
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        PageBitmap.Failed(e.message ?: "couldn't be read")
                    }
                }
            }
            when (val b = bmp) {
                PageBitmap.Loading -> Waiting()
                is PageBitmap.Failed -> Broken(b.message)
                is PageBitmap.Ready -> {
                    val ratio = b.bitmap.width.toFloat() / b.bitmap.height.coerceAtLeast(1)
                    LaunchedEffect(b) { onSize?.invoke(b.bitmap.width, b.bitmap.height) }
                    Image(
                        bitmap = b.bitmap.asImageBitmap(),
                        contentDescription = "Page ${index + 1}",
                        contentScale = scale,
                        alignment = alignment,
                        modifier = if (scale == ContentScale.FillWidth) modifier.aspectRatio(ratio) else modifier,
                    )
                }
            }
        }
        is Content.Text -> Unit
    }
}

/**
 * Pinch to zoom, drag to look around a zoomed page, double-tap to zoom in or out. While the page
 * isn't zoomed, swipes pass through to the pager.
 */
@Composable
private fun Zoomable(onTap: (x: Float, width: Float) -> Unit, content: @Composable () -> Unit) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    var area by remember { mutableStateOf(IntSize.Zero) }
    val tapNow by rememberUpdatedState(onTap)

    fun clamp(o: Offset, s: Float): Offset {
        val maxX = area.width * (s - 1f) / 2f
        val maxY = area.height * (s - 1f) / 2f
        return Offset(o.x.coerceIn(-maxX, maxX), o.y.coerceIn(-maxY, maxY))
    }

    Box(
        Modifier
            .fillMaxSize()
            .onSizeChanged { area = it }
            .pointerInput(Unit) {
                detectTapGestures(
                    onDoubleTap = { p ->
                        if (scale > 1.05f) {
                            scale = 1f
                            offset = Offset.Zero
                        } else {
                            val s = 2.5f
                            val center = Offset(area.width / 2f, area.height / 2f)
                            offset = clamp((p - center) * (1f - s), s)
                            scale = s
                        }
                    },
                    onTap = { p -> tapNow(p.x, area.width.toFloat()) },
                )
            }
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    do {
                        val event = awaitPointerEvent()
                        val fingers = event.changes.count { it.pressed }
                        if (fingers >= 2 || scale > 1.01f) {
                            val s = (scale * event.calculateZoom()).coerceIn(1f, 5f)
                            offset = if (s <= 1.01f) Offset.Zero else clamp(offset + event.calculatePan(), s)
                            scale = s
                            event.changes.forEach { if (it.positionChanged()) it.consume() }
                        }
                    } while (event.changes.any { it.pressed })
                }
            },
    ) {
        Box(
            Modifier.fillMaxSize().graphicsLayer {
                scaleX = scale
                scaleY = scale
                translationX = offset.x
                translationY = offset.y
            },
            contentAlignment = Alignment.Center,
        ) { content() }
    }
}

// ------------------------------------------------------------------ text books

@Composable
private fun TextView(
    content: Content.Text,
    start: TextSpot,
    textScale: Float,
    loader: ImageLoader,
    jump: Int?,
    book: Boolean,
    landscape: Boolean,
    turn: TurnStyle,
    lowRam: Boolean,
    onJumped: () -> Unit,
    onSpot: (TextSpot) -> Unit,
    onEnd: (Boolean) -> Unit,
    onTap: () -> Unit,
    end: @Composable (Modifier) -> Unit,
) {
    val dex = LocalComiDex.current
    val count = content.count
    var chapter by rememberSaveable { mutableIntStateOf(start.chapter.coerceIn(0, count - 1)) }
    var restore by remember { mutableFloatStateOf(start.progression) }
    val spotNow by rememberUpdatedState(onSpot)
    val endNow by rememberUpdatedState(onEnd)
    LaunchedEffect(jump) {
        if (jump != null) {
            chapter = jump.coerceIn(0, count - 1)
            restore = 0f
            onJumped()
        }
    }
    val blocks by produceState<List<Block>?>(null, chapter) {
        value = null
        value = try {
            content.chapter(chapter)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            listOf(Block.Paragraph("This chapter couldn't be read (${e.message ?: "unknown error"})."))
        }
    }

    key(chapter) {
        val b = blocks
        if (b == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = dex.readerTextMuted) }
        } else if (book) {
            BookPagesView(
                b, chapter, count, textScale, content, loader, landscape, restore, turn, lowRam,
                onSpot = { progression, atEnd ->
                    spotNow(TextSpot(chapter, progression))
                    endNow(atEnd)
                },
                onPrevChapter = { if (chapter > 0) { chapter -= 1; restore = 1f } },
                onNextChapter = { if (chapter < count - 1) { chapter += 1; restore = 0f } },
                onTap = onTap,
                end = end,
            )
        } else {
            val list = rememberLazyListState()
            LaunchedEffect(b) {
                if (restore > 0f && b.isNotEmpty()) list.scrollToItem((restore * b.size).toInt().coerceIn(0, b.size - 1))
                restore = 0f
                snapshotFlow { list.firstVisibleItemIndex to list.canScrollForward }.collect { (first, more) ->
                    val progression = if (!more) 1f else first.toFloat() / b.size.coerceAtLeast(1)
                    spotNow(TextSpot(chapter, progression))
                    endNow(!more && chapter == count - 1)
                }
            }
            LazyColumn(
                state = list,
                contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 88.dp, bottom = 120.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onTap = { onTap() }) },
            ) {
                items(b.size) { i -> BlockView(b[i], textScale, content, loader) }
                item {
                    Column(Modifier.fillMaxWidth().padding(top = 24.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (chapter < count - 1) {
                            Button(onClick = { chapter += 1; restore = 0f }, colors = ButtonDefaults.buttonColors(containerColor = dex.accentPrimary, contentColor = dex.textOnAccent)) {
                                Text("NEXT CHAPTER")
                            }
                        } else {
                            end(Modifier.fillMaxWidth())
                        }
                        if (chapter > 0) TextButton(onClick = { chapter -= 1; restore = 0f }) { Text("PREVIOUS CHAPTER", color = dex.readerTextMuted) }
                    }
                }
            }
        }
    }
}

@Composable
private fun BlockView(block: Block, textScale: Float, content: Content.Text, loader: ImageLoader) {
    val dex = LocalComiDex.current
    fun TextStyle.scaled(): TextStyle {
        val size = if (fontSize.isSpecified) fontSize * textScale else 16.sp * textScale
        val line = if (lineHeight.isSpecified) lineHeight * textScale else size * 1.5f
        return copy(fontSize = size, lineHeight = line, color = dex.readerText)
    }
    when (block) {
        is Block.Heading -> Text(
            block.text,
            style = (if (block.level <= 1) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.titleLarge).scaled(),
            modifier = Modifier.padding(top = 12.dp),
        )
        is Block.Paragraph -> Text(block.text, style = MaterialTheme.typography.bodyLarge.copy(fontFamily = FontFamily.Serif).scaled())
        is Block.Image -> {
            val model by produceState<Any?>(null, block.src) { value = runCatching { content.image(block.src) }.getOrNull() }
            if (model != null) {
                AsyncImage(
                    model = model,
                    contentDescription = null,
                    imageLoader = loader,
                    contentScale = ContentScale.FillWidth,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
        Block.Rule -> HorizontalDivider(Modifier.padding(vertical = 12.dp), color = dex.readerTextMuted)
    }
}

// ------------------------------------------------------------------ end of the book, settings

@Composable
private fun EndCard(o: Opened, next: NextBook?, modifier: Modifier, onNext: (NextBook) -> Unit, onClose: () -> Unit) {
    val dex = LocalComiDex.current
    Column(
        modifier.background(dex.readerBg).padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
    ) {
        Text("THE END", style = MaterialTheme.typography.displaySmall, color = dex.accentPrimary)
        Text("You finished ${o.subtitle.ifBlank { o.title }}.", color = dex.readerText, textAlign = TextAlign.Center)
        if (next != null) {
            Spacer(Modifier.height(8.dp))
            Text("UP NEXT", style = MaterialTheme.typography.labelMedium, color = dex.readerTextMuted)
            Text(next.title, style = MaterialTheme.typography.titleMedium, color = dex.readerText, textAlign = TextAlign.Center)
            Button(
                onClick = { onNext(next) },
                colors = ButtonDefaults.buttonColors(containerColor = dex.accentPrimary, contentColor = dex.textOnAccent),
            ) { Text("READ NEXT") }
        }
        OutlinedButton(onClick = onClose) { Text("CLOSE BOOK", color = dex.readerText) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ReaderSettings(
    prefs: ReaderPrefs,
    isText: Boolean,
    webtoon: Boolean,
    seriesRtl: Boolean,
    tablet: Boolean,
    turn: TurnStyle,
    onChange: (ReaderPrefs) -> Unit,
    onDismiss: () -> Unit,
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 24.dp).navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text("READER", style = MaterialTheme.typography.titleMedium)
            if (isText) {
                var size by remember { mutableFloatStateOf(prefs.textScale) }
                Text("Text size", style = MaterialTheme.typography.labelLarge)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("A", fontSize = 13.sp)
                    Slider(
                        value = size,
                        onValueChange = { size = it },
                        onValueChangeFinished = { onChange(prefs.copy(textScale = size)) },
                        valueRange = 0.8f..1.8f,
                        modifier = Modifier.weight(1f),
                    )
                    Text("A", fontSize = 22.sp)
                }
            } else {
                Options("Layout", prefs.layout, listOf("paged" to "Pages", "vertical" to "Long strip"), enabled = !webtoon) {
                    onChange(prefs.copy(layout = it))
                }
                if (webtoon) Text("This series is a webtoon, so it always reads as a long strip.", style = MaterialTheme.typography.bodySmall)
                Options(
                    "Direction",
                    prefs.direction,
                    listOf(
                        "series" to (if (seriesRtl) "Series (right to left)" else "Series (left to right)"),
                        "ltr" to "Left to right",
                        "rtl" to "Right to left",
                    ),
                ) { onChange(prefs.copy(direction = it)) }
                Options("Fit", prefs.fit, listOf("screen" to "Whole page", "width" to "Page width")) { onChange(prefs.copy(fit = it)) }
            }
            if (!isText || tablet) {
                Options(
                    "Page turn",
                    turn.setting,
                    listOf(TurnStyle.Curl.setting to "Curl", TurnStyle.Flip.setting to "Flip", TurnStyle.Slide.setting to "Slide"),
                    enabled = isText || !(webtoon || prefs.layout == "vertical"),
                ) { onChange(prefs.copy(turn = it)) }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Keep the screen on", modifier = Modifier.weight(1f))
                Switch(checked = prefs.keepScreenOn, onCheckedChange = { onChange(prefs.copy(keepScreenOn = it)) })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text("Tablet mode")
                    Text(
                        if (isText) "Turn pages like a book, two side by side when the screen is sideways" else "Two pages side by side when the screen is sideways",
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                Switch(checked = tablet, onCheckedChange = { onChange(prefs.copy(tablet = if (it) "on" else "off")) })
            }
        }
    }
}

@Composable
private fun Options(label: String, value: String, options: List<Pair<String, String>>, enabled: Boolean = true, onPick: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, style = MaterialTheme.typography.labelLarge)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((v, text) in options) {
                FilterChip(selected = v == value, onClick = { onPick(v) }, label = { Text(text) }, enabled = enabled)
            }
        }
    }
}
