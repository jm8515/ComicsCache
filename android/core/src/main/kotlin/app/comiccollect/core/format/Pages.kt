package app.comiccollect.core.format

import com.github.junrar.Archive
import com.github.junrar.rarfile.FileHeader
import java.io.ByteArrayOutputStream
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
 * CBR (RAR) through junrar, which reads RAR 4 archives. RAR 5 archives (made by WinRAR 5 and
 * newer with default settings) can't be read on the phone; the server reads them, so a CBR from
 * the server is always downloaded as pages instead.
 */
class RarPages(file: File) : ComicPages {
    private val archive: Archive = try {
        Archive(file)
    } catch (e: Exception) {
        throw IOException(rarError(e), e)
    }
    private val headers: List<FileHeader> = archive.fileHeaders
        .filter { !it.isDirectory && isImageName(it.fileName) }
        .sortedWith { a, b -> NaturalOrder.compare(a.fileName, b.fileName) }

    override val names: List<String> = headers.map { it.fileName.replace('\\', '/') }

    @Synchronized
    override fun page(index: Int): ByteArray {
        val h = headers.getOrNull(index) ?: throw IndexOutOfBoundsException("No page ${index + 1}")
        val out = ByteArrayOutputStream(h.fullUnpackSize.coerceIn(0, Int.MAX_VALUE.toLong()).toInt())
        try {
            archive.extractFile(h, out)
        } catch (e: Exception) {
            throw IOException(rarError(e), e)
        }
        return out.toByteArray()
    }

    override fun close() = archive.close()

    companion object {
        private fun rarError(e: Exception): String {
            val name = e.javaClass.simpleName
            return when {
                name.contains("UnsupportedRarV5") -> "This CBR is a RAR 5 archive, which the phone can't open. Read it from the server, or convert it to CBZ there."
                name.contains("Encrypted", ignoreCase = true) -> "This CBR is password-protected, so it can't be opened."
                else -> "This file isn't a readable CBR/RAR (${e.message ?: name})"
            }
        }
    }
}
