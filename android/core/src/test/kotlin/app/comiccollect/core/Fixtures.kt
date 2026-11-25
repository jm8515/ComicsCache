package app.comiccollect.core

import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Small books built in the tests, so no binary fixtures live in the repo. */
object Fixtures {
    /** A 1x1 PNG with a colour byte that differs per page, so pages can be told apart. */
    fun png(shade: Int): ByteArray {
        val base = byteArrayOf(
            0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A,
        )
        // Not a decodable picture, just PNG-shaped bytes; the readers only move bytes around.
        return base + "page-$shade".toByteArray()
    }

    fun zip(file: File, entries: List<Pair<String, ByteArray>>, stored: Set<String> = emptySet()): File {
        ZipOutputStream(file.outputStream()).use { z ->
            for ((name, bytes) in entries) {
                val e = ZipEntry(name)
                if (name in stored) {
                    e.method = ZipEntry.STORED
                    e.size = bytes.size.toLong()
                    e.crc = CRC32().apply { update(bytes) }.value
                }
                z.putNextEntry(e)
                z.write(bytes)
                z.closeEntry()
            }
        }
        return file
    }

    fun epub(file: File, title: String, chapters: List<String>, images: Map<String, ByteArray> = emptyMap(), coverHref: String? = null): File {
        val manifest = StringBuilder()
        val spine = StringBuilder()
        chapters.forEachIndexed { i, _ ->
            manifest.append("""<item id="c$i" href="text/ch$i.xhtml" media-type="application/xhtml+xml"/>""")
            spine.append("""<itemref idref="c$i"/>""")
        }
        images.keys.forEachIndexed { i, href ->
            val props = if (href == coverHref) """ properties="cover-image"""" else ""
            manifest.append("""<item id="img$i" href="$href" media-type="image/png"$props/>""")
        }
        val opf = """<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>$title</dc:title><dc:creator>Ada Lune</dc:creator><dc:publisher>Sample Press</dc:publisher>
<dc:language>en</dc:language><dc:identifier>urn:isbn:9780000000019</dc:identifier>
<dc:description>&lt;p&gt;A short &amp;amp; sweet book.&lt;/p&gt;</dc:description>
<meta name="calibre:series" content="Night Books"/><meta name="calibre:series_index" content="2"/>
</metadata><manifest>$manifest</manifest><spine>$spine</spine></package>"""
        val entries = mutableListOf(
            "mimetype" to "application/epub+zip".toByteArray(),
            "META-INF/container.xml" to """<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>""".toByteArray(),
            "OEBPS/content.opf" to opf.toByteArray(),
        )
        chapters.forEachIndexed { i, body ->
            entries += "OEBPS/text/ch$i.xhtml" to """<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml"><head><title>x</title><style>p{}</style></head><body>$body</body></html>""".toByteArray()
        }
        for ((href, bytes) in images) entries += "OEBPS/$href" to bytes
        return zip(file, entries, stored = setOf("mimetype"))
    }

    // ---------------------------------------------------------------- MOBI (port of the server's test writer)

    fun palmdocCompress(input: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        var i = 0
        fun b(k: Int) = input[k].toInt() and 0xff
        while (i < input.size) {
            var bestDist = 0
            var bestLen = 0
            if (i + 3 <= input.size) {
                for (start in maxOf(0, i - 2047) until i) {
                    var l = 0
                    while (l < 10 && i + l < input.size && input[start + l] == input[i + l]) l++
                    if (l >= 3 && l > bestLen) { bestDist = i - start; bestLen = l }
                }
            }
            if (bestLen >= 3) {
                val v = 0x8000 or (bestDist shl 3) or (bestLen - 3)
                out.write(v shr 8); out.write(v and 0xff)
                i += bestLen
                continue
            }
            val c = b(i)
            if (c == ' '.code && i + 1 < input.size && b(i + 1) in 0x40..0x7f) {
                out.write(b(i + 1) xor 0x80); i += 2
            } else if (c == 0 || c in 0x09..0x7f) {
                out.write(c); i++
            } else {
                var n = 0
                while (n < 8 && i + n < input.size && (b(i + n) == 0 || b(i + n) in 0x01..0x08 || b(i + n) >= 0x80)) n++
                n = maxOf(n, 1)
                out.write(n); out.write(input, i, n); i += n
            }
        }
        return out.toByteArray()
    }

    private fun be16(v: Int) = byteArrayOf((v shr 8).toByte(), v.toByte())
    private fun be32(v: Long) = byteArrayOf((v shr 24).toByte(), (v shr 16).toByte(), (v shr 8).toByte(), v.toByte())
    private fun ByteArray.put(at: Int, b: ByteArray) = b.copyInto(this, at)

    fun mobi(title: String, author: String, html: String, images: List<ByteArray>, compress: Boolean): ByteArray {
        val text = html.toByteArray(Charsets.UTF_8)
        val textRecords = text.toList().chunked(4096).map { it.toByteArray() }.map { if (compress) palmdocCompress(it) else it }
            .ifEmpty { listOf(ByteArray(0)) }
            // Every text record gets one multibyte trailing byte (flag bit 0) to exercise trailing-entry handling.
            .map { it + byteArrayOf(0) }
        val firstImage = 1 + textRecords.size

        val exth = ByteArrayOutputStream()
        var exthCount = 0L
        fun add(kind: Long, v: ByteArray) { exth.write(be32(kind)); exth.write(be32(v.size + 8L)); exth.write(v); exthCount++ }
        add(100, author.toByteArray()); add(101, "Sample Press".toByteArray()); add(103, "A short sample MOBI book.".toByteArray())
        add(104, "9780000000019".toByteArray()); add(524, "en".toByteArray())
        if (images.isNotEmpty()) add(201, be32(0))
        val exthBlock = ByteArrayOutputStream().apply {
            write("EXTH".toByteArray()); write(be32(12L + exth.size())); write(be32(exthCount)); write(exth.toByteArray())
            while (size() % 4 != 0) write(0)
        }.toByteArray()

        val headerLen = 0xe8
        val r0 = ByteArray(16 + headerLen)
        r0.put(0, be16(if (compress) 2 else 1)); r0.put(4, be32(text.size.toLong())); r0.put(8, be16(textRecords.size)); r0.put(10, be16(4096))
        r0.put(16, "MOBI".toByteArray()); r0.put(20, be32(headerLen.toLong())); r0.put(24, be32(2)); r0.put(28, be32(65001)); r0.put(36, be32(6))
        r0.put(80, be32(firstImage.toLong()))
        val nameOff = r0.size + exthBlock.size
        r0.put(84, be32(nameOff.toLong())); r0.put(88, be32(title.toByteArray().size.toLong())); r0.put(108, be32(firstImage.toLong()))
        r0.put(128, be32(0x40)); r0.put(0xf2, be16(1))
        val rec0 = r0 + exthBlock + title.toByteArray() + byteArrayOf(0, 0)

        val recs = listOf(rec0) + textRecords + images + listOf("FLIS\u0000\u0000\u0000\u0008".toByteArray())
        val header = ByteArray(78 + recs.size * 8 + 2)
        val name = title.filter { it.isLetterOrDigit() || it == ' ' }.take(31).replace(' ', '_').toByteArray()
        header.put(0, name); header.put(60, "BOOKMOBI".toByteArray()); header.put(76, be16(recs.size))
        var offset = header.size.toLong()
        recs.forEachIndexed { i, r -> header.put(78 + i * 8, be32(offset)); header.put(82 + i * 8, be32((i * 2L) and 0xffffff)); offset += r.size }
        return recs.fold(header) { acc, r -> acc + r }
    }

    // ---------------------------------------------------------------- RAR 4 (stored, uncompressed)

    /**
     * A RAR 4 archive whose files are stored without compression, written from the published
     * RAR 4 file format notes. Enough for junrar to list and extract, which is what's tested.
     */
    fun rar4(entries: List<Pair<String, ByteArray>>): ByteArray {
        val out = ByteArrayOutputStream()
        fun le16(v: Int) = byteArrayOf(v.toByte(), (v shr 8).toByte())
        fun le32(v: Long) = byteArrayOf(v.toByte(), (v shr 8).toByte(), (v shr 16).toByte(), (v shr 24).toByte())
        fun headCrc(body: ByteArray) = (CRC32().apply { update(body) }.value and 0xffff).toInt()
        out.write(byteArrayOf(0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x00))
        // Archive header: type 0x73, no flags, 13 bytes, two reserved fields.
        val main = byteArrayOf(0x73) + le16(0) + le16(13) + le16(0) + le32(0)
        out.write(le16(headCrc(main))); out.write(main)
        for ((name, data) in entries) {
            val nameBytes = name.toByteArray(Charsets.ISO_8859_1)
            val crc = CRC32().apply { update(data) }.value
            // File header: type 0x74, LONG_BLOCK flag (data follows), stored method 0x30, unpack version 2.0, DOS host.
            val body = byteArrayOf(0x74) + le16(0x8000) + le16(32 + nameBytes.size) +
                le32(data.size.toLong()) + le32(data.size.toLong()) + byteArrayOf(0) + le32(crc) +
                le32(0x5A210000L) + byteArrayOf(20, 0x30) + le16(nameBytes.size) + le32(0x20) + nameBytes
            out.write(le16(headCrc(body))); out.write(body); out.write(data)
        }
        // End of archive.
        val end = byteArrayOf(0x7B) + le16(0x4000) + le16(7)
        out.write(le16(headCrc(end))); out.write(end)
        return out.toByteArray()
    }
}
