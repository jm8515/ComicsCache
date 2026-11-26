package app.comiccollect.core.offline

import app.comiccollect.core.api.ApiException
import app.comiccollect.core.api.BookCard
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.api.ReaderKind
import app.comiccollect.core.format.IMAGE_EXTENSIONS
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import java.io.File
import java.util.Locale
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** A book saved on the phone for reading without the server. */
@Serializable
data class OfflineBook(
    val card: BookCard,
    /** File name inside the book's folder: book.cbz, book.pdf, book.epub or book.mobi. */
    val fileName: String,
    val savedAt: Long,
    val bytes: Long,
)

/** Reading progress made while offline, sent to the server on the next sync. */
@Serializable
data class PendingProgress(val page: Int, val completed: Boolean, val locator: String = "", val at: Long)

/**
 * Offline downloads for one server account, kept under [root]:
 * `books/<id>/book.json` (the book's details), `books/<id>/book.<ext>` and `books/<id>/cover.jpg`,
 * plus `progress.json` for reading done offline.
 *
 * How each kind is saved: CBZ, PDF, EPUB and MOBI download the original file; a CBR (or an
 * image-only EPUB/MOBI) downloads its pages from the server, already converted to JPEG, into a
 * CBZ, so the phone never needs to unpack RAR for a server book.
 */
class OfflineStore(val root: File) {
    private val booksDir = File(root, "books")
    private val progressFile = File(root, "progress.json")
    private val json = ComicCollectApi.JSON
    private val lock = Any()

    fun folder(bookId: Long) = File(booksDir, bookId.toString())

    fun list(): List<OfflineBook> = synchronized(lock) {
        booksDir.listFiles().orEmpty().mapNotNull { dir -> read(dir) }.sortedByDescending { it.savedAt }
    }

    fun get(bookId: Long): OfflineBook? = synchronized(lock) { read(folder(bookId)) }

    fun isSaved(bookId: Long): Boolean = get(bookId) != null

    fun file(book: OfflineBook): File = File(folder(book.card.book.id), book.fileName)
    fun cover(bookId: Long): File = File(folder(bookId), "cover.jpg")

    fun delete(bookId: Long): Boolean = synchronized(lock) { folder(bookId).deleteRecursively() }

    fun totalBytes(): Long = list().sumOf { it.bytes }

    private fun read(dir: File): OfflineBook? {
        val meta = File(dir, "book.json")
        if (!meta.isFile) return null
        val b = runCatching { json.decodeFromString(OfflineBook.serializer(), meta.readText()) }.getOrNull() ?: return null
        return b.takeIf { File(dir, it.fileName).isFile }
    }

    /** What a book is saved as, without downloading anything. */
    fun planFor(card: BookCard): String {
        val fmt = card.book.format.lowercase(Locale.ROOT)
        return when {
            fmt == "cbz" -> "book.cbz"
            fmt == "pdf" -> "book.pdf"
            card.book.readerKind == ReaderKind.TEXT && (fmt == "epub" || fmt == "mobi") -> "book.$fmt"
            else -> "book.cbz"
        }
    }

    /**
     * Saves a book. [onProgress] gets 0..1. Cancelling the coroutine stops the download and
     * leaves nothing behind.
     */
    suspend fun save(api: ComicCollectApi, card: BookCard, onProgress: (Float) -> Unit = {}): OfflineBook {
        val id = card.book.id
        val dir = folder(id)
        val work = File(root, "incoming-$id")
        work.deleteRecursively()
        work.mkdirs()
        try {
            val fileName = planFor(card)
            val target = File(work, fileName)
            val fmt = card.book.format.lowercase(Locale.ROOT)
            if (fileName == "book.cbz" && fmt != "cbz") {
                pagesToCbz(api, id, target, onProgress)
            } else {
                api.download("books/$id/file", target) { done, total ->
                    val size = if (total > 0) total else card.book.size
                    if (size > 0) onProgress((done.toFloat() / size).coerceIn(0f, 1f))
                }
            }
            runCatching { api.download("books/$id/thumbnail", File(work, "cover.jpg")) }
            val saved = OfflineBook(card, fileName, System.currentTimeMillis(), target.length())
            File(work, "book.json").writeText(json.encodeToString(OfflineBook.serializer(), saved))
            synchronized(lock) {
                dir.deleteRecursively()
                booksDir.mkdirs()
                if (!work.renameTo(dir)) {
                    work.copyRecursively(dir, overwrite = true)
                    work.deleteRecursively()
                }
            }
            onProgress(1f)
            return saved
        } finally {
            work.deleteRecursively()
        }
    }

    private suspend fun pagesToCbz(api: ComicCollectApi, id: Long, target: File, onProgress: (Float) -> Unit) {
        val pages = api.pages(id)
        if (pages.isEmpty()) throw ApiException(404, "This book has no pages to save")
        withContext(Dispatchers.IO) {
            ZipOutputStream(target.outputStream().buffered()).use { zip ->
                // Pictures are already compressed; storing them is faster and no bigger.
                zip.setLevel(0)
                for ((i, p) in pages.withIndex()) {
                    currentCoroutineContext().ensureActive()
                    val bytes = api.bytes("books/$id/pages/${p.number}", mapOf("convert" to "jpeg"))
                    zip.putNextEntry(ZipEntry(String.format(Locale.ROOT, "%04d.%s", i + 1, extensionFor(bytes, p.name))))
                    zip.write(bytes)
                    zip.closeEntry()
                    onProgress((i + 1f) / pages.size)
                }
            }
        }
    }

    // ------------------------------------------------------------ offline reading progress

    fun pending(): Map<Long, PendingProgress> = synchronized(lock) {
        if (!progressFile.isFile) emptyMap()
        else runCatching { json.decodeFromString(PROGRESS, progressFile.readText()) }.getOrDefault(emptyMap())
    }

    fun recordProgress(bookId: Long, page: Int, completed: Boolean, locator: String = "") = synchronized(lock) {
        val all = pending().toMutableMap()
        all[bookId] = PendingProgress(page, completed, locator, System.currentTimeMillis())
        root.mkdirs()
        progressFile.writeText(json.encodeToString(PROGRESS, all))
    }

    /** The last place read offline, for opening a saved book where you left off. */
    fun lastPage(bookId: Long): PendingProgress? = pending()[bookId]

    /**
     * Sends offline progress to the server. A book removed from the server is dropped from the
     * queue; anything else that fails stays queued for the next try. Returns how many were sent.
     */
    suspend fun syncProgress(api: ComicCollectApi): Int {
        var sent = 0
        for ((id, p) in pending()) {
            try {
                api.saveProgress(id, p.page, p.completed, p.locator)
                sent++
                forget(id, p.at)
            } catch (e: ApiException) {
                if (e.status == 404) forget(id, p.at) else if (e.status == 0) break
            }
        }
        return sent
    }

    private fun forget(bookId: Long, at: Long) = synchronized(lock) {
        val all = pending().toMutableMap()
        // Keep it if it was read further while the request was out.
        if (all[bookId]?.at == at) all.remove(bookId)
        progressFile.writeText(json.encodeToString(PROGRESS, all))
    }

    companion object {
        private val PROGRESS = MapSerializer(Long.serializer(), PendingProgress.serializer())

        /** The page's real image type, so the saved CBZ opens in any reader. */
        internal fun extensionFor(bytes: ByteArray, name: String): String {
            fun at(i: Int) = if (i < bytes.size) bytes[i].toInt() and 0xff else -1
            return when {
                at(0) == 0xff && at(1) == 0xd8 -> "jpg"
                at(0) == 0x89 && at(1) == 'P'.code -> "png"
                at(0) == 'G'.code && at(1) == 'I'.code -> "gif"
                at(0) == 'R'.code && at(8) == 'W'.code -> "webp"
                else -> name.substringAfterLast('.', "jpg").lowercase(Locale.ROOT).takeIf { it in IMAGE_EXTENSIONS } ?: "jpg"
            }
        }

        /** Folder name for one account on one server, so two servers never mix their downloads. */
        fun accountKey(serverUrl: String, username: String): String {
            val raw = "${serverUrl.trimEnd('/').lowercase(Locale.ROOT)}|${username.lowercase(Locale.ROOT)}"
            val digest = java.security.MessageDigest.getInstance("SHA-256").digest(raw.toByteArray())
            return digest.take(8).joinToString("") { String.format(Locale.ROOT, "%02x", it) }
        }
    }
}
