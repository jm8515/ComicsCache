package app.comiccollect.core.format

import app.comiccollect.core.api.Block
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.util.zip.ZipFile

/** Book details read from an EPUB package file or MOBI header. */
data class BookMeta(
    val title: String = "",
    val creators: List<String> = emptyList(),
    val publisher: String = "",
    val date: String = "",
    val description: String = "",
    val subjects: List<String> = emptyList(),
    val language: String = "",
    val isbn: String = "",
    val series: String = "",
    val seriesIndex: String = "",
)

data class SpineItem(val href: String, val mediaType: String)

/** Where a book's files live: an EPUB zip on disk, or files unpacked into memory (MOBI). */
internal interface Store : Closeable {
    val names: Collection<String>
    fun read(name: String): ByteArray?
}

private class ZipStore(file: File) : Store {
    private val zip = try {
        ZipFile(file)
    } catch (e: IOException) {
        throw IOException("This file isn't a readable EPUB (${e.message})", e)
    }
    override val names: List<String> = zip.entries().asSequence().filter { !it.isDirectory }.map { it.name }.toList()
    override fun read(name: String): ByteArray? = zip.getEntry(name)?.let { e -> zip.getInputStream(e).use { it.readBytes() } }
    override fun close() = zip.close()
}

internal class MemoryStore(private val files: Map<String, ByteArray>) : Store {
    override val names: Collection<String> get() = files.keys
    override fun read(name: String): ByteArray? = files[name]
    override fun close() {}
}

/**
 * An EPUB or MOBI book: chapters as [Block]s for the text reader, its pictures by path, and,
 * for picture books (every chapter is just an image), its pages for the comic reader.
 * The same rules as the server's `formats::epub::Epub`.
 */
class TextBook internal constructor(
    private val store: Store,
    /** "epub" or "mobi". */
    val format: String,
    val meta: BookMeta,
    val spine: List<SpineItem>,
    val coverPath: String?,
) : Closeable {
    private val namesLower: Map<String, String> = store.names.associateBy { it.lowercase() }

    /** True when every chapter is a picture with almost no text (comics and picture books in EPUB form). */
    val imageOnly: Boolean
    /** Picture paths in reading order for an image-only book; otherwise just the cover. */
    val pagePaths: List<String>

    init {
        val paths = mutableListOf<String>()
        var textChars = 0
        for (item in spine) {
            if (item.mediaType.startsWith("image/")) {
                paths += item.href
                continue
            }
            val html = read(item.href)?.let { String(it, Charsets.UTF_8) } ?: continue
            val body = Html.bodyOf(html)
            textChars += Html.stripTags(body).count { it.isLetterOrDigit() }
            for (m in IMG.findAll(body)) paths += Html.resolve(item.href, m.groupValues[1])
        }
        val n = spine.size.coerceAtLeast(1)
        imageOnly = paths.isNotEmpty() && textChars / n < 40 && paths.size + 1 >= spine.size
        pagePaths = if (imageOnly) {
            paths.fold(mutableListOf()) { acc, p -> if (acc.lastOrNull() != p) acc += p; acc }
        } else {
            val imgs = store.names.filter(::isImageName).sortedWith(NaturalOrder).toMutableList()
            coverPath?.let { c -> imgs.remove(c); imgs.add(0, c) }
            imgs.take(1)
        }
    }

    val chapterCount: Int get() = spine.size

    /** A picture or other file inside the book; paths are matched without regard to case. */
    fun resource(path: String): ByteArray? = read(path)

    private fun read(path: String): ByteArray? {
        val real = namesLower[path.lowercase()] ?: return null
        return store.read(real)
    }

    /** One chapter as blocks. Image paths in the blocks are paths inside the book. */
    fun chapter(index: Int): List<Block> {
        val item = spine.getOrNull(index) ?: return emptyList()
        val raw = read(item.href) ?: return listOf(Block.Paragraph("(This chapter is missing from the file.)"))
        if (item.mediaType.startsWith("image/")) return listOf(Block.Image(item.href))
        return Html.blocks(String(raw, Charsets.UTF_8), item.href)
    }

    /** An image-only book's pictures as comic pages. */
    fun asPages(): ComicPages {
        val book = this
        return object : ComicPages {
            override val names: List<String> = pagePaths
            override fun page(index: Int): ByteArray =
                book.read(pagePaths.getOrNull(index) ?: throw IndexOutOfBoundsException("No page ${index + 1}"))
                    ?: throw IOException("Page ${index + 1} is missing from the file")
            override fun close() = book.close()
        }
    }

    fun cover(): ByteArray? = pagePaths.firstOrNull()?.let(::read)

    override fun close() = store.close()

    companion object {
        private val IMG = Regex("""(?i)<(?:img[^>]+src|image[^>]+(?:xlink:)?href)\s*=\s*["']([^"']+)["']""")
    }
}

/** EPUB 2 and 3: META-INF/container.xml, then the package file's metadata, manifest and spine. */
object Epub {
    fun open(file: File): TextBook {
        val store = ZipStore(file)
        try {
            return open(store)
        } catch (e: Exception) {
            store.close()
            throw e
        }
    }

    internal fun open(store: Store): TextBook {
        val container = store.read("META-INF/container.xml")?.let { String(it, Charsets.UTF_8) }
            ?: throw IOException("This EPUB has no META-INF/container.xml")
        val opfPath = Xml.elements(container).firstOrNull { it.name == "rootfile" }?.attrs?.get("full-path")
            ?: throw IOException("container.xml doesn't point to a package file")
        val opf = store.read(opfPath)?.let { String(it, Charsets.UTF_8) } ?: throw IOException("The EPUB package file is missing")

        var title = ""
        val creators = mutableListOf<String>()
        var publisher = ""
        var date = ""
        var description = ""
        val subjects = mutableListOf<String>()
        var language = ""
        var isbn = ""
        var series = ""
        var seriesIndex = ""
        var coverId: String? = null
        val manifest = mutableMapOf<String, Triple<String, String, String>>()
        val itemrefs = mutableListOf<String>()
        var coverHref: String? = null

        for (el in Xml.elements(opf)) {
            val text = el.text.trim()
            when (el.name) {
                "title" -> if (title.isEmpty()) title = text
                "creator" -> creators += text
                "publisher" -> publisher = text
                "date" -> if (date.isEmpty()) date = text
                "description" -> description = Html.stripTags(text)
                "subject" -> subjects += text
                "language" -> language = text
                "identifier" -> {
                    val digits = text.filter { it.isDigit() || it == 'X' }
                    if (text.lowercase().contains("isbn") || digits.length == 13 || digits.length == 10) isbn = digits
                }
                "meta" -> {
                    val name = el.attrs["name"].orEmpty()
                    val content = el.attrs["content"].orEmpty()
                    val prop = el.attrs["property"].orEmpty()
                    if (name == "cover") coverId = content
                    if (name == "calibre:series" || prop == "belongs-to-collection") series = content.ifEmpty { text }
                    if (name == "calibre:series_index" || prop == "group-position") seriesIndex = content.ifEmpty { text }
                }
                "item" -> {
                    val id = el.attrs["id"].orEmpty()
                    val href = Html.resolve(opfPath, el.attrs["href"].orEmpty())
                    val props = el.attrs["properties"].orEmpty()
                    manifest[id] = Triple(href, el.attrs["media-type"].orEmpty(), props)
                    if ("cover-image" in props) coverHref = href
                }
                "itemref" -> el.attrs["idref"]?.let { itemrefs += it }
            }
        }
        if (coverHref == null) coverHref = coverId?.let { manifest[it]?.first }
        val spine = itemrefs.mapNotNull { manifest[it] }.map { SpineItem(it.first, it.second) }
        val meta = BookMeta(title, creators, publisher, date, description, subjects, language, isbn, series, seriesIndex)
        return TextBook(store, "epub", meta, spine, coverHref)
    }
}

/** Just enough XML for container.xml and package files: element names (without prefix), attributes and text. */
internal object Xml {
    data class Element(val name: String, val attrs: Map<String, String>, val text: String)

    private val TAG = Regex("(?s)<!--.*?-->|<!\\[CDATA\\[.*?]]>|<\\?.*?\\?>|<!.*?>|<([A-Za-z_][-A-Za-z0-9_:.]*)((?:\\s+[^>]*?)?)\\s*/?>")
    private val ATTR = Regex("""([A-Za-z_:][-A-Za-z0-9_:.]*)\s*=\s*(?:"([^"]*)"|'([^']*)')""")

    fun elements(xml: String): List<Element> {
        val out = mutableListOf<Element>()
        for (m in TAG.findAll(xml)) {
            val qname = m.groups[1]?.value ?: continue
            val attrs = ATTR.findAll(m.groupValues[2]).associate { a ->
                a.groupValues[1].substringAfter(':') to Html.decodeEntities(a.groups[2]?.value ?: a.groups[3]?.value.orEmpty())
            }
            val selfClosing = m.value.endsWith("/>")
            val text = if (selfClosing) "" else {
                val end = xml.indexOf('<', m.range.last + 1).let { if (it < 0) xml.length else it }
                var t = xml.substring(m.range.last + 1, end)
                // CDATA sections (common in descriptions) hold text too.
                if (xml.startsWith("<![CDATA[", end)) {
                    val close = xml.indexOf("]]>", end)
                    if (close > 0) t += xml.substring(end + 9, close)
                }
                Html.decodeEntities(t)
            }
            out += Element(qname.substringAfter(':'), attrs, text)
        }
        return out
    }
}
