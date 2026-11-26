package app.comiccollect.android.ui.reader

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import app.comiccollect.android.AppGraph
import app.comiccollect.android.Connection
import app.comiccollect.core.api.Block
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.api.ReaderKind
import app.comiccollect.core.format.ComicPages
import app.comiccollect.core.format.LocalBook
import app.comiccollect.core.format.NaturalOrder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import java.io.Closeable
import java.io.File
import java.io.IOException

/** Where a book is read from: the server, a copy saved for offline, or a file on the phone. */
enum class ReadSource { SERVER, OFFLINE, PHONE }

/** What the reader shows. */
sealed interface Content : Closeable {
    val count: Int
    override fun close() {}

    /** Server pages, each a picture URL (converted to JPEG by the server, so any archive works). */
    class RemotePages(override val count: Int, val url: (Int) -> String) : Content

    /** Pages read from an archive on the phone. Reads and closing lock [pages], since RAR reading isn't thread-safe. */
    class LocalPages(val pages: ComicPages) : Content {
        override val count: Int get() = pages.count
        fun read(index: Int): ByteArray = synchronized(pages) { pages.page(index) }
        override fun close() = synchronized(pages) { pages.close() }
    }

    class Pdf(val doc: PdfDoc) : Content {
        override val count: Int get() = doc.count
        override fun close() = doc.close()
    }

    /** Flowing text, one chapter at a time. [image] gives a picture model for Coil (a URL or bytes). */
    class Text(
        override val count: Int,
        val chapter: suspend (Int) -> List<Block>,
        val image: suspend (String) -> Any?,
        private val onClose: () -> Unit = {},
    ) : Content {
        override fun close() = onClose()
    }
}

/** The next book to offer at the end. */
data class NextBook(val source: ReadSource, val key: String, val title: String)

/** A book opened and ready to read, with how to save its progress. */
class Opened(
    val title: String,
    val subtitle: String,
    val content: Content,
    /** 0-based page (or chapter, for text). */
    val startPage: Int,
    val startLocator: String,
    /** The series reads right to left (manga). */
    val rtl: Boolean,
    /** The series is a webtoon: one long strip, scrolled down. */
    val webtoon: Boolean,
    val save: suspend (page: Int, completed: Boolean, locator: String) -> Unit,
    val next: suspend () -> NextBook?,
)

/** Locator for text books: which chapter, and how far through it (0..1). */
data class TextSpot(val chapter: Int, val progression: Float) {
    fun encode(): String = buildJsonObject { put("chapter", chapter); put("progression", progression) }.toString()

    companion object {
        fun decode(s: String, fallbackChapter: Int): TextSpot = runCatching {
            val o = ComicCollectApi.JSON.parseToJsonElement(s).jsonObject
            TextSpot(
                o["chapter"]?.jsonPrimitive?.intOrNull ?: fallbackChapter,
                (o["progression"]?.jsonPrimitive?.doubleOrNull ?: 0.0).toFloat().coerceIn(0f, 1f),
            )
        }.getOrDefault(TextSpot(fallbackChapter, 0f))
    }
}

/** Android's PdfRenderer, which can only have one page open at a time. */
class PdfDoc(file: File) : Closeable {
    private val fd = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    private val renderer = try {
        PdfRenderer(fd)
    } catch (e: Exception) {
        fd.close()
        throw IOException("This PDF can't be opened (${e.message ?: "damaged or password-protected"})", e)
    }
    private val lock = Mutex()
    val count: Int = renderer.pageCount
    @Volatile private var closed = false

    /** Draws page [index] about [targetWidth] pixels wide on a white background. */
    suspend fun render(index: Int, targetWidth: Int): Bitmap = withContext(Dispatchers.IO) {
        lock.withLock {
            if (closed) throw IOException("The PDF is closed")
            renderer.openPage(index).use { page ->
                val w = targetWidth.coerceIn(200, 2400)
                val h = (w.toFloat() * page.height / page.width.coerceAtLeast(1)).toInt().coerceIn(1, 6000)
                val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                bmp.eraseColor(Color.WHITE)
                page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                bmp
            }
        }
    }

    override fun close() {
        // Wait for a page that is being drawn, so the renderer isn't closed under it.
        kotlinx.coroutines.runBlocking { lock.withLock { closed = true } }
        runCatching { renderer.close() }
        runCatching { fd.close() }
    }
}

/**
 * Decodes a page picture no bigger than needed: at least [target] pixels on its long side (the
 * screen's long side), so zoomed pages stay sharp without holding huge bitmaps. Pages go into
 * graphics memory where the phone allows it, which keeps the app's own memory free.
 */
fun decodePage(bytes: ByteArray, target: Int): Bitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
    val longSide = maxOf(bounds.outWidth, bounds.outHeight)
    val want = target.coerceIn(1080, 3200)
    var sample = 1
    while (longSide / (sample * 2) >= want) sample *= 2
    val hardware = BitmapFactory.Options().apply { inSampleSize = sample; inPreferredConfig = Bitmap.Config.HARDWARE }
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, hardware)
        ?: BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
}

// ------------------------------------------------------------------ opening books

/** Thrown with a sentence for the person when a book can't be opened. */
class OpenFailed(message: String) : IOException(message)

suspend fun openBook(
    source: ReadSource,
    key: String,
    c: Connection?,
    g: AppGraph,
    context: Context,
    onProgress: (Float) -> Unit,
): Opened = when (source) {
    ReadSource.SERVER -> openServer(key.toLongOrNull() ?: throw OpenFailed("Not a book"), requireNotNull(c), context, onProgress)
    ReadSource.OFFLINE -> openOffline(key.toLongOrNull() ?: throw OpenFailed("Not a book"), requireNotNull(c))
    ReadSource.PHONE -> openPhone(key, g)
}

private suspend fun seriesDirection(c: Connection, seriesId: Long): String =
    withTimeoutOrNull(4000) { runCatching { c.api.seriesOne(seriesId).readingDirection }.getOrNull() }.orEmpty()

private fun nextFromServer(c: Connection, bookId: Long): suspend () -> NextBook? = {
    runCatching { c.api.adjacent(bookId).next }.getOrNull()?.let { n ->
        val id = n.book.id
        NextBook(if (c.offline.isSaved(id)) ReadSource.OFFLINE else ReadSource.SERVER, id.toString(), n.book.displayTitle)
    } ?: c.offline.list().map { it.card }.let { saved ->
        // Offline: the next saved book of the same series, by number.
        val here = saved.firstOrNull { it.book.id == bookId } ?: return@let null
        saved.filter { it.book.seriesId == here.book.seriesId && it.book.numberSort > here.book.numberSort }
            .minByOrNull { it.book.numberSort }
            ?.let { NextBook(ReadSource.OFFLINE, it.book.id.toString(), it.book.displayTitle) }
    }
}

/** Saves to the server, or keeps it on the phone to send later when the server can't be reached. */
private fun serverSaver(c: Connection, bookId: Long): suspend (Int, Boolean, String) -> Unit = { page, completed, locator ->
    try {
        c.api.saveProgress(bookId, page, completed, locator)
    } catch (e: kotlinx.coroutines.CancellationException) {
        throw e
    } catch (e: Exception) {
        if (e is app.comiccollect.core.api.ApiException && e.status != 0) throw e
        c.offline.recordProgress(bookId, page, completed, locator)
    }
}

private suspend fun openServer(id: Long, c: Connection, context: Context, onProgress: (Float) -> Unit): Opened {
    val card = c.api.book(id)
    val b = card.book
    val dir = seriesDirection(c, b.seriesId)
    val progress = card.progress
    val start = if (progress == null || progress.completed) 0 else progress.page
    val content: Content = when (b.readerKind) {
        ReaderKind.PAGES -> {
            val count = b.pageCount.takeIf { it > 0 } ?: c.api.pages(id).size
            if (count == 0) throw OpenFailed("This book has no pages the server can show")
            Content.RemotePages(count) { n -> c.api.pageUrl(id, n).toString() }
        }
        ReaderKind.PDF -> {
            val cache = File(context.cacheDir, "reader").apply { mkdirs() }
            // Only one server PDF is kept in the cache at a time.
            val file = File(cache, "$id.pdf")
            if (!file.isFile || file.length() != b.size) {
                cache.listFiles().orEmpty().forEach { it.delete() }
                c.api.download("books/$id/file", file) { done, total -> if (total > 0) onProgress(done.toFloat() / total) }
            }
            Content.Pdf(withContext(Dispatchers.IO) { PdfDoc(file) })
        }
        ReaderKind.TEXT -> {
            val chapters = c.api.chapterCount(id)
            if (chapters == 0) throw OpenFailed("This book has no chapters the server can show")
            Content.Text(chapters, { n -> c.api.chapter(id, n) }, { src -> c.api.url(src).toString() })
        }
    }
    return Opened(
        title = card.seriesName.ifBlank { b.displayTitle },
        subtitle = if (card.seriesName.isBlank()) "" else b.displayTitle,
        content = content,
        startPage = start.coerceIn(0, (content.count - 1).coerceAtLeast(0)),
        startLocator = progress?.locator.orEmpty(),
        rtl = dir == "rtl",
        webtoon = dir == "webtoon",
        save = serverSaver(c, id),
        next = nextFromServer(c, id),
    )
}

private suspend fun openOffline(id: Long, c: Connection): Opened {
    val saved = c.offline.get(id) ?: throw OpenFailed("This book isn't saved on the phone any more")
    val file = c.offline.file(saved)
    val book = withContext(Dispatchers.IO) { LocalBook.open(file, saved.fileName) }
    val b = saved.card.book
    // The newest progress: the server's if it can be reached quickly, else what was read offline.
    val fromServer = withTimeoutOrNull(3000) { runCatching { c.api.progress(id) }.getOrNull() }
    val local = c.offline.lastPage(id)
    val progress = when {
        local != null -> app.comiccollect.core.api.Progress(local.page, local.completed, local.locator)
        fromServer != null -> fromServer
        else -> saved.card.progress
    }
    val dir = seriesDirection(c, b.seriesId)
    val start = if (progress == null || progress.completed) 0 else progress.page
    val content = localContent(book)
    return Opened(
        title = saved.card.seriesName.ifBlank { b.displayTitle },
        subtitle = if (saved.card.seriesName.isBlank()) "" else b.displayTitle,
        content = content,
        startPage = start.coerceIn(0, (content.count - 1).coerceAtLeast(0)),
        startLocator = progress?.locator.orEmpty(),
        rtl = dir == "rtl",
        webtoon = dir == "webtoon",
        save = serverSaver(c, id),
        next = nextFromServer(c, id),
    )
}

private suspend fun openPhone(name: String, g: AppGraph): Opened {
    val pf = g.phone.get(name) ?: throw OpenFailed("That file isn't on the phone any more")
    val book = withContext(Dispatchers.IO) { LocalBook.open(pf.file, pf.name) }
    val p = g.phone.progressOf(name)
    val start = if (p == null || p.completed) 0 else p.page
    val content = localContent(book)
    val meta = (book as? LocalBook.Text)?.book?.meta
    return Opened(
        title = meta?.title?.takeIf { it.isNotBlank() } ?: pf.title,
        subtitle = meta?.creators?.joinToString(", ").orEmpty(),
        content = content,
        startPage = start.coerceIn(0, (content.count - 1).coerceAtLeast(0)),
        startLocator = p?.locator.orEmpty(),
        rtl = false,
        webtoon = false,
        save = { page, completed, locator -> withContext(Dispatchers.IO) { g.phone.saveProgress(name, page, completed, locator) } },
        next = {
            val files = g.phone.list().sortedWith { a, b -> NaturalOrder.compare(a.name, b.name) }
            val i = files.indexOfFirst { it.name == name }
            files.getOrNull(i + 1)?.takeIf { i >= 0 }?.let { NextBook(ReadSource.PHONE, it.name, it.title) }
        },
    )
}

private suspend fun localContent(book: LocalBook): Content = when (book) {
    is LocalBook.Pages -> Content.LocalPages(book.pages)
    is LocalBook.Pdf -> Content.Pdf(withContext(Dispatchers.IO) { PdfDoc(book.file) })
    is LocalBook.Text -> Content.Text(
        book.book.chapterCount,
        { n -> withContext(Dispatchers.IO) { synchronized(book.book) { book.book.chapter(n) } } },
        { src -> withContext(Dispatchers.IO) { synchronized(book.book) { book.book.resource(src) } } },
        onClose = { synchronized(book.book) { book.close() } },
    )
}
