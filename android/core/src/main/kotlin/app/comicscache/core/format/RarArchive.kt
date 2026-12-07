package app.comicscache.core.format

import java.io.Closeable
import java.io.File
import java.io.IOException

/**
 * A RAR 4 or RAR 5 archive (solid archives too), read through libarchive. libarchive is BSD
 * licensed and is built from source with the app (android/native), so no part of the reader
 * comes from RARLAB's UnRAR code. Password-protected archives aren't supported.
 *
 * libarchive reads an archive from front to back. Reading entries in archive order (the usual
 * page-by-page case) walks it once; going back to an earlier entry opens the file again.
 */
class RarArchive(private val file: File) : Closeable {
    /** One file in the archive. [name] uses '/' between folders. */
    class Entry internal constructor(
        val name: String,
        val size: Long,
        val encrypted: Boolean,
        internal val index: Int,
    )

    private var handle = 0L
    /** Index (in archive order, folders included) of the entry the reader stands on; -1 before the first. */
    private var position = -1
    /** True once that entry's data has been read, or the reader has run past the end. */
    private var used = false

    /** The files in the archive, in archive order. */
    val entries: List<Entry>

    init {
        handle = open()
        try {
            val list = ArrayList<Entry>()
            while (native { NativeArchive.next(handle) }) {
                position++
                if (NativeArchive.isFile(handle)) {
                    list += Entry(entryName(), NativeArchive.size(handle), NativeArchive.isEncrypted(handle), position)
                }
            }
            used = true
            entries = list
        } catch (e: Throwable) {
            close()
            throw e
        }
    }

    /** The whole of [entry]'s data. */
    @Synchronized
    fun read(entry: Entry): ByteArray {
        if (handle == 0L) throw IOException("The archive is closed")
        if (entry.encrypted) throw IOException(PASSWORD)
        if (entry.index < position || (entry.index == position && used)) {
            NativeArchive.close(handle)
            handle = 0L
            handle = open()
            position = -1
            used = false
        }
        try {
            while (position < entry.index) {
                if (!native { NativeArchive.next(handle) }) throw IOException("This file isn't a readable CBR/RAR (an entry is missing)")
                position++
                used = false
            }
            used = true
            return native { NativeArchive.read(handle, MAX_ENTRY_BYTES) }
        } catch (e: IOException) {
            // Where the reader stands is unknown after a failure; the next read starts again.
            used = true
            position = Int.MAX_VALUE
            throw e
        }
    }

    @Synchronized
    override fun close() {
        if (handle != 0L) NativeArchive.close(handle)
        handle = 0L
    }

    private fun open(): Long = native { NativeArchive.open(file.absolutePath.toByteArray(Charsets.UTF_8)) }

    private fun entryName(): String =
        String(NativeArchive.name(handle) ?: ByteArray(0), Charsets.UTF_8).replace('\\', '/')

    companion object {
        const val PASSWORD = "This CBR is password-protected, so it can't be opened."

        /** No single page is allowed to be bigger than this (256 MB). */
        private const val MAX_ENTRY_BYTES = 256L * 1024 * 1024

        /** Runs a libarchive call and turns its errors into messages a reader can act on. */
        private inline fun <T> native(block: () -> T): T = try {
            block()
        } catch (e: LinkageError) {
            throw IOException("This copy of the app can't open CBR files (its RAR reader is missing).", e)
        } catch (e: IOException) {
            val m = e.message.orEmpty()
            throw when {
                m.startsWith("This ") -> e
                m.contains("ncrypt", ignoreCase = true) || m.contains("passphrase", ignoreCase = true) ||
                    m.contains("password", ignoreCase = true) -> IOException(PASSWORD, e)
                else -> IOException("This file isn't a readable CBR/RAR ($m)", e)
            }
        }
    }
}

/** The JNI functions in android/native/archive_jni.c. Handles are libarchive readers. */
internal object NativeArchive {
    init {
        System.loadLibrary("comicscache_archive")
    }

    @JvmStatic external fun open(path: ByteArray): Long
    @JvmStatic external fun next(handle: Long): Boolean
    @JvmStatic external fun name(handle: Long): ByteArray?
    @JvmStatic external fun isFile(handle: Long): Boolean
    @JvmStatic external fun size(handle: Long): Long
    @JvmStatic external fun isEncrypted(handle: Long): Boolean
    @JvmStatic external fun read(handle: Long, limit: Long): ByteArray
    @JvmStatic external fun close(handle: Long)
}
