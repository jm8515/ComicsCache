package app.comiccollect.core.format

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException

/**
 * MOBI (Mobipocket / older Kindle) books, ported from the server's `formats::mobi`: PalmDB
 * records, the MOBI and EXTH headers, PalmDOC-compressed text and embedded images. The book is
 * unpacked into memory and read through [TextBook], exactly like an EPUB.
 *
 * Supported: MOBI 6 text, uncompressed or PalmDOC, UTF-8 or Windows-1252, including the MOBI 6
 * part of dual MOBI/KF8 files. Not supported, with a clear message: DRM and Huffman compression.
 */
object Mobi {
    /** Chapters without a page break are cut near this size so one chapter never holds a whole book. */
    const val CHAPTER_TARGET = 60_000

    fun open(file: File): TextBook = parse(file.readBytes()).toTextBook()

    fun isMobi(head: ByteArray): Boolean {
        if (head.size < 68) return false
        val type = String(head, 60, 8, Charsets.ISO_8859_1)
        return type == "BOOKMOBI" || type == "TEXtREAd"
    }

    class Parsed(val meta: BookMeta, val html: String, val images: List<Triple<Int, String, ByteArray>>, val coverRecindex: Int?)

    private fun u16(b: ByteArray, o: Int): Int? = if (o < 0 || o + 2 > b.size) null else ((b[o].toInt() and 0xff) shl 8) or (b[o + 1].toInt() and 0xff)
    private fun u32(b: ByteArray, o: Int): Long? =
        if (o < 0 || o + 4 > b.size) null else ((u16(b, o)!!.toLong() shl 16) or u16(b, o + 2)!!.toLong())

    private fun records(data: ByteArray): List<ByteArray> {
        val n = u16(data, 76) ?: throw IOException("This MOBI file is too short")
        val offsets = (0 until n).map { i -> (u32(data, 78 + i * 8) ?: throw IOException("This MOBI file's record list is cut off")).toInt() }
        return (0 until n).map { i ->
            val start = offsets[i]
            val end = if (i + 1 < n) offsets[i + 1] else data.size
            if (start < 0 || start > end || end > data.size) throw IOException("This MOBI file's records point outside the file")
            data.copyOfRange(start, end)
        }
    }

    /** PalmDOC (LZ77-style) decompression of one text record. */
    fun palmdocDecompress(input: ByteArray): ByteArray {
        val out = ByteArrayOutputStream(input.size * 2)
        var buf = ByteArray(0)
        var len = 0
        fun push(b: Int) {
            if (len == buf.size) buf = buf.copyOf(maxOf(16, buf.size * 2))
            buf[len++] = b.toByte()
        }
        var i = 0
        while (i < input.size) {
            val c = input[i].toInt() and 0xff
            i++
            when (c) {
                in 0x01..0x08 -> {
                    val end = minOf(i + c, input.size)
                    for (k in i until end) push(input[k].toInt() and 0xff)
                    i = end
                }
                in 0x80..0xbf -> {
                    if (i >= input.size) break
                    val c2 = input[i].toInt() and 0xff
                    i++
                    val v = (c shl 8) or c2
                    val dist = (v shr 3) and 0x07ff
                    val n = (v and 0x07) + 3
                    if (dist == 0 || dist > len) continue
                    val start = len - dist
                    for (k in 0 until n) push(buf[start + k].toInt() and 0xff)
                }
                in 0xc0..0xff -> { push(' '.code); push(c xor 0x80) }
                else -> push(c)
            }
        }
        out.write(buf, 0, len)
        return out.toByteArray()
    }

    /** Size of the trailing entries a text record carries after its text (MOBI extra data flags). */
    internal fun trailingSize(rec: ByteArray, extraFlags: Int): Int {
        var num = 0
        var flags = extraFlags shr 1
        while (flags != 0) {
            if (flags and 1 != 0) {
                // A backwards variable-length integer at the end of what's left.
                var p = (rec.size - num).coerceAtLeast(0)
                var bitpos = 0
                var result = 0
                while (p > 0) {
                    val v = rec[p - 1].toInt() and 0xff
                    result = result or ((v and 0x7f) shl bitpos)
                    bitpos += 7
                    p--
                    if (v and 0x80 != 0 || bitpos >= 28) break
                }
                num += result
            }
            flags = flags shr 1
        }
        if (extraFlags and 1 != 0) {
            val o = rec.size - (num + 1)
            if (o >= 0) num += (rec[o].toInt() and 0x3) + 1
        }
        return num.coerceAtMost(rec.size)
    }

    private val CP1252_HIGH = charArrayOf(
        '€', '\u0081', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u008D', 'Ž', '\u008F',
        '\u0090', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u009D', 'ž', 'Ÿ',
    )

    /** Windows-1252 to text (the bytes 0x80 to 0x9F differ from Latin-1). */
    fun cp1252(bytes: ByteArray): String {
        val sb = StringBuilder(bytes.size)
        for (b in bytes) {
            val v = b.toInt() and 0xff
            sb.append(if (v in 0x80..0x9f) CP1252_HIGH[v - 0x80] else v.toChar())
        }
        return sb.toString()
    }

    private fun imageExt(b: ByteArray): String? = when {
        b.size >= 3 && (b[0].toInt() and 0xff) == 0xff && (b[1].toInt() and 0xff) == 0xd8 && (b[2].toInt() and 0xff) == 0xff -> "jpg"
        b.size >= 4 && (b[0].toInt() and 0xff) == 0x89 && b[1] == 'P'.code.toByte() && b[2] == 'N'.code.toByte() && b[3] == 'G'.code.toByte() -> "png"
        b.size >= 4 && String(b, 0, 4, Charsets.ISO_8859_1) == "GIF8" -> "gif"
        b.size > 14 && b[0] == 'B'.code.toByte() && b[1] == 'M'.code.toByte() -> "bmp"
        else -> null
    }

    fun parse(data: ByteArray): Parsed {
        if (!isMobi(data)) throw IOException("Not a MOBI file")
        val recs = records(data)
        val r0 = recs.firstOrNull() ?: throw IOException("This MOBI file has no records")
        val compression = u16(r0, 0) ?: throw IOException("This MOBI file's header is cut off")
        val textCount = u16(r0, 8) ?: 0
        val encryption = u16(r0, 12) ?: 0
        if (encryption != 0) throw IOException("This MOBI book is DRM-protected, so it can't be opened")
        if (compression == 17480) throw IOException("This MOBI book uses Huffman compression, which ComicCollect can't read yet")
        if (compression != 1 && compression != 2) throw IOException("This MOBI book uses an unknown compression ($compression)")

        var title = ""
        val creators = mutableListOf<String>()
        var publisher = ""
        var description = ""
        var isbn = ""
        val subjects = mutableListOf<String>()
        var date = ""
        var language = ""
        var encoding = 1252L
        var extraFlags = 0
        var firstImage = Int.MAX_VALUE
        var coverOffset: Int? = null

        if (r0.size >= 20 && String(r0, 16, 4, Charsets.ISO_8859_1) == "MOBI") {
            val headerLen = (u32(r0, 20) ?: 0).toInt()
            encoding = u32(r0, 28) ?: 1252
            val nameOff = (u32(r0, 84) ?: 0).toInt()
            val nameLen = (u32(r0, 88) ?: 0).toInt()
            firstImage = u32(r0, 108)?.toInt()?.takeIf { it >= 0 } ?: Int.MAX_VALUE
            if (headerLen >= 0xe4) extraFlags = u16(r0, 0xf2) ?: 0
            val decode = { b: ByteArray -> if (encoding == 65001L) String(b, Charsets.UTF_8) else cp1252(b) }
            if (nameOff >= 0 && nameLen >= 0 && nameOff + nameLen <= r0.size) title = decode(r0.copyOfRange(nameOff, nameOff + nameLen)).trim()
            val exthFlags = u32(r0, 128) ?: 0
            val exth = 16 + headerLen
            if (exthFlags and 0x40 != 0L && exth + 4 <= r0.size && String(r0, exth, 4, Charsets.ISO_8859_1) == "EXTH") {
                val count = (u32(r0, exth + 8) ?: 0).toInt()
                var p = exth + 12
                for (k in 0 until count) {
                    val kind = u32(r0, p) ?: break
                    val len = (u32(r0, p + 4) ?: break).toInt()
                    if (len < 8 || p + len > r0.size) break
                    val v = r0.copyOfRange(p + 8, p + len)
                    val text = { decode(v).trim() }
                    when (kind.toInt()) {
                        100 -> creators += text()
                        101 -> publisher = text()
                        103 -> description = text()
                        104 -> isbn = text().filter { it.isDigit() || it == 'X' }
                        105 -> subjects += text()
                        106 -> date = text()
                        201 -> if (v.size >= 4) coverOffset = u32(v, 0)?.toInt()
                        503 -> title = text()
                        524 -> language = text()
                    }
                    p += len
                }
            }
        }
        if (title.isEmpty()) {
            val head = data.copyOfRange(0, minOf(32, data.size))
            val end = head.indexOfFirst { it.toInt() == 0 }.let { if (it < 0) head.size else it }
            title = cp1252(head.copyOfRange(0, end)).replace('_', ' ').trim()
        }

        // Text: records 1..textCount, each stripped of trailing entries and decompressed.
        val raw = ByteArrayOutputStream()
        for (rec in recs.drop(1).take(textCount)) {
            val body = rec.copyOfRange(0, rec.size - trailingSize(rec, extraFlags))
            raw.write(if (compression == 2) palmdocDecompress(body) else body)
        }
        val bytes = raw.toByteArray()
        val html = if (encoding == 65001L) String(bytes, Charsets.UTF_8) else cp1252(bytes)

        // Images: from the first image record onwards; recindex counts from 1 at that record.
        val images = mutableListOf<Triple<Int, String, ByteArray>>()
        if (firstImage < recs.size) {
            for (i in firstImage until recs.size) imageExt(recs[i])?.let { images += Triple(i - firstImage + 1, it, recs[i]) }
        }
        val cover = coverOffset?.plus(1)?.takeIf { ri -> images.any { it.first == ri } } ?: images.firstOrNull()?.first
        val meta = BookMeta(title, creators, publisher, date, description, subjects, language, isbn)
        return Parsed(meta, html, images, cover)
    }

    private val PAGEBREAK = Regex("(?i)<mbp:pagebreak\\s*/?>")
    private val RECINDEX = Regex("""(?i)<img\b([^>]*?)\brecindex\s*=\s*["']?0*(\d+)["']?([^>]*)>""")

    /** Cuts the book's HTML into chapters at page breaks, then cuts any very long chapter at a paragraph. */
    fun splitChapters(html: String): List<String> {
        var body = Html.bodyOf(html)
        val end = body.lastIndexOf("</body", ignoreCase = true)
        if (end >= 0) body = body.substring(0, end)
        val out = mutableListOf<String>()
        for (part in body.split(PAGEBREAK)) {
            var rest = part
            while (rest.length > CHAPTER_TARGET * 2) {
                var cut = -1
                for (i in CHAPTER_TARGET until rest.length - 1) {
                    if (rest[i] == '<' && rest[i + 1].lowercaseChar() == 'p') { cut = i; break }
                }
                if (cut < 0) break
                out += rest.substring(0, cut)
                rest = rest.substring(cut)
            }
            if (Html.blocks(rest, "").isNotEmpty()) out += rest
        }
        if (out.isEmpty()) out += ""
        return out
    }

    fun Parsed.toTextBook(): TextBook {
        val names = images.associate { (ri, ext, _) -> ri to String.format(java.util.Locale.ROOT, "images/%05d.%s", ri, ext) }
        // <img recindex="00012"> points at image record 12; give it a real file path.
        val linked = RECINDEX.replace(html) { m ->
            val ri = m.groupValues[2].toIntOrNull() ?: 0
            names[ri]?.let { """<img src="$it"${m.groupValues[1]}${m.groupValues[3]}>""" } ?: ""
        }
        val files = LinkedHashMap<String, ByteArray>()
        val spine = mutableListOf<SpineItem>()
        splitChapters(linked).forEachIndexed { i, ch ->
            val name = String.format(java.util.Locale.ROOT, "part%04d.html", i + 1)
            files[name] = "<html><body>$ch</body></html>".toByteArray(Charsets.UTF_8)
            spine += SpineItem(name, "application/xhtml+xml")
        }
        for ((ri, _, b) in images) files[names.getValue(ri)] = b
        return TextBook(MemoryStore(files), "mobi", meta, spine, coverRecindex?.let { names[it] })
    }
}
