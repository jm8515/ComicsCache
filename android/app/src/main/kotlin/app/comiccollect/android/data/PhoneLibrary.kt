package app.comiccollect.android.data

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.format.BookFormat
import app.comiccollect.core.offline.PendingProgress
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import java.io.File
import java.io.IOException

/** A comic or book file the user added from the phone itself (not from a server). */
data class PhoneFile(val file: File, val format: BookFormat?) {
    val name: String get() = file.name
    val title: String get() = file.nameWithoutExtension
}

/**
 * Files opened from the phone. Each one is copied into the app's own storage, so it keeps working
 * if the original is moved, and nothing outside the app is ever changed. Reading progress for these
 * files stays on the phone.
 */
class PhoneLibrary(context: Context) {
    private val resolver = context.contentResolver
    val dir = File(context.filesDir, "phone").apply { mkdirs() }
    private val progressFile = File(dir, ".progress.json")
    private val json = ComicCollectApi.JSON
    private val serializer = MapSerializer(String.serializer(), PendingProgress.serializer())
    private val lock = Any()

    fun list(): List<PhoneFile> = dir.listFiles().orEmpty()
        .filter { it.isFile && !it.name.startsWith(".") }
        .sortedByDescending { it.lastModified() }
        .map { PhoneFile(it, BookFormat.fromName(it.name)) }

    fun get(name: String): PhoneFile? = File(dir, name).takeIf { it.isFile && it.parentFile == dir }?.let { PhoneFile(it, BookFormat.fromName(it.name)) }

    /** Copies a picked file in. Returns the saved copy; a second copy of the same name gets "(2)". */
    suspend fun import(uri: Uri): PhoneFile = withContext(Dispatchers.IO) {
        val shown = displayName(uri) ?: "book"
        val safe = shown.replace(Regex("[\\\\/:*?\"<>|\\u0000-\\u001f]"), "_").trim().trimStart('.').ifEmpty { "book" }
        var target = File(dir, safe)
        var n = 2
        while (target.exists()) {
            target = File(dir, "${safe.substringBeforeLast('.')} ($n)${if ('.' in safe) "." + safe.substringAfterLast('.') else ""}")
            n++
        }
        val part = File(dir, ".${target.name}.part")
        try {
            val input = resolver.openInputStream(uri) ?: throw IOException("The file couldn't be opened")
            input.use { inp -> part.outputStream().use { inp.copyTo(it) } }
            // Opening the same file again reuses the copy already here, rather than adding "(2)".
            val same = File(dir, safe).takeIf { it.isFile && sameContent(it, part) }
            if (same != null) return@withContext PhoneFile(same, BookFormat.sniff(same) ?: BookFormat.fromName(same.name))
            // A file without a known extension is named by what it really is.
            val fmt = BookFormat.sniff(part) ?: BookFormat.fromName(target.name)
                ?: throw IOException("ComicCollect can't read this kind of file")
            if (BookFormat.fromName(target.name) == null) {
                target = File(dir, "${target.name}.${fmt.extension}")
            }
            if (!part.renameTo(target)) throw IOException("The file couldn't be saved")
            PhoneFile(target, fmt)
        } finally {
            part.delete()
        }
    }

    private fun sameContent(a: File, b: File): Boolean {
        if (a.length() != b.length()) return false
        a.inputStream().buffered().use { x ->
            b.inputStream().buffered().use { y ->
                while (true) {
                    val i = x.read()
                    if (i != y.read()) return false
                    if (i < 0) return true
                }
            }
        }
    }

    private fun displayName(uri: Uri): String? =
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        } ?: uri.lastPathSegment?.substringAfterLast('/')

    fun delete(file: PhoneFile) = synchronized(lock) {
        file.file.delete()
        save(progress() - file.name)
    }

    fun progress(): Map<String, PendingProgress> = synchronized(lock) {
        if (!progressFile.isFile) emptyMap()
        else runCatching { json.decodeFromString(serializer, progressFile.readText()) }.getOrDefault(emptyMap())
    }

    fun progressOf(name: String): PendingProgress? = progress()[name]

    fun saveProgress(name: String, page: Int, completed: Boolean, locator: String = "") = synchronized(lock) {
        save(progress() + (name to PendingProgress(page, completed, locator, System.currentTimeMillis())))
    }

    private fun save(map: Map<String, PendingProgress>) {
        progressFile.writeText(json.encodeToString(serializer, map))
    }
}
