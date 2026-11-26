package app.comiccollect.core.format

import java.io.Closeable
import java.io.File
import java.io.IOException

/** The formats the app reads. */
enum class BookFormat(val extension: String) {
    CBZ("cbz"), CBR("cbr"), PDF("pdf"), EPUB("epub"), MOBI("mobi");

    companion object {
        fun fromName(name: String): BookFormat? = when (name.substringAfterLast('.', "").lowercase()) {
            "cbz", "zip" -> CBZ
            "cbr", "rar" -> CBR
            "pdf" -> PDF
            "epub" -> EPUB
            "mobi", "prc", "azw" -> MOBI
            else -> null
        }

        /**
         * What the file really is, from its first bytes; a CBR that is really a zip (common)
         * reads as CBZ. An EPUB is a zip whose first entry is "mimetype" holding application/epub+zip.
         */
        fun sniff(file: File): BookFormat? {
            val head = ByteArray(80)
            val n = file.inputStream().use { it.read(head) }
            if (n < 4) return null
            fun startsWith(vararg b: Int) = b.indices.all { head[it].toInt() and 0xff == b[it] }
            return when {
                startsWith(0x50, 0x4b) -> if (String(head, 0, n, Charsets.ISO_8859_1).contains("application/epub+zip")) EPUB else CBZ
                startsWith(0x52, 0x61, 0x72, 0x21) -> CBR
                startsWith(0x25, 0x50, 0x44, 0x46) -> PDF
                n >= 68 && Mobi.isMobi(head) -> MOBI
                else -> null
            }
        }
    }
}

/** A book file on the phone, opened for the right reader. */
sealed class LocalBook : Closeable {
    abstract val file: File

    class Pages(override val file: File, val pages: ComicPages) : LocalBook() {
        override fun close() = pages.close()
    }

    class Text(override val file: File, val book: TextBook) : LocalBook() {
        override fun close() = book.close()
    }

    /** PDFs are drawn by Android's own PdfRenderer, so there's nothing to open here. */
    class Pdf(override val file: File) : LocalBook() {
        override fun close() {}
    }

    companion object {
        /** Opens [file], trusting its contents over its name. Image-only EPUBs open as pages. */
        fun open(file: File, nameHint: String = file.name): LocalBook {
            val fmt = BookFormat.sniff(file) ?: BookFormat.fromName(nameHint)
                ?: throw IOException("ComicCollect can't read this kind of file")
            return when (fmt) {
                BookFormat.CBZ -> Pages(file, ZipPages(file))
                BookFormat.CBR -> Pages(file, RarPages(file))
                BookFormat.PDF -> Pdf(file)
                BookFormat.EPUB, BookFormat.MOBI -> {
                    val book = if (fmt == BookFormat.EPUB) Epub.open(file) else Mobi.open(file)
                    if (book.imageOnly) Pages(file, book.asPages()) else Text(file, book)
                }
            }
        }
    }
}
