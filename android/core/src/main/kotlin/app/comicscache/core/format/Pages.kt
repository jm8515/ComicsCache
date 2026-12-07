package app.comicscache.core.format

import java.io.Closeable
import java.io.File
import java.io.IOException
import java.util.zip.ZipEntry
import java.util.zip.ZipFile

/** A comic's pages in reading order. Page numbers start at 0, as on the server. */
interface ComicPages : Closeable {
    val names: List<String>
    val count: Int get() = names.size
    fun page(index: Int): ByteArray
}

val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "gif", "webp", "bmp", "avif", "jxl", "heic")

/** True for a picture inside an archive, skipping macOS metadata and hidden files. */
fun isImageName(name: String): Boolean {
    val lower = name.lowercase()
    val file = lower.substringAfterLast('/').substringAfterLast('\\')
    if (file.startsWith('.') || lower.contains("__macosx/")) return false
    return IMAGE_EXTENSIONS.any { file.endsWith(".$it") }
}

/**
 * Natural ordering so "page2" sorts before "page10", the same rules as the server
 * (`formats::natural_cmp`): digit runs compare by value, then by length; letters ignore case.
 */
object NaturalOrder : Comparator<String> {
    override fun compare(a: String, b: String): Int {
        var i = 0
        var j = 0
        while (true) {
            if (i >= a.length && j >= b.length) return 0
            if (i >= a.length) return -1
            if (j >= b.length) return 1
            val x = a[i]
            val y = b[j]
            if (x.isAsciiDigit() && y.isAsciiDigit()) {
                val si = i
                while (i < a.length && a[i].isAsciiDigit()) i++
                val sj = j
                while (j < b.length && b[j].isAsciiDigit()) j++
                val na = a.substring(si, i)
                val nb = b.substring(sj, j)
                val ta = na.trimStart('0')
                val tb = nb.trimStart('0')
                val o = compareValuesBy(ta, tb, { it.length }, { it }).takeIf { it != 0 } ?: na.length.compareTo(nb.length)
                if (o != 0) return o
            } else {
                val o = x.lowercaseChar().compareTo(y.lowercaseChar())
                if (o != 0) return o
                i++
                j++
            }
        }
    }

    private fun Char.isAsciiDigit() = this in '0'..'9'
}

/** CBZ (any zip of pictures). */
class ZipPages(file: File) : ComicPages {
    private val zip = try {
        ZipFile(file)
    } catch (e: IOException) {
        throw IOException("This file isn't a readable CBZ/ZIP (${e.message})", e)
    }
    private val entries: List<ZipEntry> = zip.entries().asSequence()
        .filter { !it.isDirectory && isImageName(it.name) }
        .sortedWith { a, b -> NaturalOrder.compare(a.name, b.name) }
        .toList()

    override val names: List<String> = entries.map { it.name }

    override fun page(index: Int): ByteArray {
        val e = entries.getOrNull(index) ?: throw IndexOutOfBoundsException("No page ${index + 1}")
        return zip.getInputStream(e).use { it.readBytes() }
    }

    override fun close() = zip.close()
}

/**
 * CBR (RAR 4 and RAR 5, solid archives included) through libarchive ([RarArchive]). Only
 * password-protected archives can't be opened; the message says so.
 */
class RarPages(file: File) : ComicPages {
    private val archive = RarArchive(file)
    private val entries: List<RarArchive.Entry> = archive.entries
        .filter { isImageName(it.name) }
        .sortedWith { a, b -> NaturalOrder.compare(a.name, b.name) }

    init {
        if (entries.any { it.encrypted }) {
            archive.close()
            throw IOException(RarArchive.PASSWORD)
        }
    }

    override val names: List<String> = entries.map { it.name }

    override fun page(index: Int): ByteArray {
        val e = entries.getOrNull(index) ?: throw IndexOutOfBoundsException("No page ${index + 1}")
        return archive.read(e)
    }

    override fun close() = archive.close()
}
