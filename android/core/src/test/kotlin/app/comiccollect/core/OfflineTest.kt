package app.comiccollect.core

import app.comiccollect.core.api.BookCard
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.format.LocalBook
import app.comiccollect.core.offline.OfflineStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import okio.Buffer
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class OfflineTest {
    private val dir: File = Files.createTempDirectory("cc-offline").toFile()
    private val cbz = Fixtures.zip(File(dir, "src.cbz"), listOf("1.jpg" to Fixtures.png(1), "2.jpg" to Fixtures.png(2)))
    private val progressPuts = mutableListOf<String>()
    private val server = MockWebServer().apply {
        dispatcher = object : Dispatcher() {
            override fun dispatch(request: RecordedRequest): MockResponse {
                val path = request.path!!
                return when {
                    path == "/api/v2/books/1/file" -> MockResponse().setBody(Buffer().write(cbz.readBytes()))
                    path == "/api/v2/books/2/pages" -> MockResponse().setBody("""[{"number":0,"name":"a.webp","size":1},{"number":1,"name":"b.webp","size":1}]""")
                    path.startsWith("/api/v2/books/2/pages/") -> MockResponse().setBody(Buffer().write(byteArrayOf(0xff.toByte(), 0xd8.toByte(), 0xff.toByte(), path[22].code.toByte())))
                    path.endsWith("/thumbnail") -> MockResponse().setBody(Buffer().write(byteArrayOf(0xff.toByte(), 0xd8.toByte())))
                    path == "/api/v2/books/3/progress" -> MockResponse().setResponseCode(404).setBody("""{"error":"Not found"}""")
                    path.endsWith("/progress") -> { progressPuts += path + " " + request.body.readUtf8(); MockResponse() }
                    else -> MockResponse().setResponseCode(404)
                }
            }
        }
        start()
    }
    private val api = ComicCollectApi(server.url("/").toString(), token = "t")
    private val store = OfflineStore(File(dir, "account"))

    @AfterTest
    fun stop() {
        server.shutdown()
        dir.deleteRecursively()
    }

    private fun card(id: Long, format: String, isText: Boolean = false) =
        ComicCollectApi.JSON.decodeFromString(BookCard.serializer(), """{"book":{"id":$id,"format":"$format","is_text":$isText,"page_count":2,"size":${cbz.length()}},"series_name":"Stars"}""")

    @Test
    fun cbzDownloadsTheOriginalFile() = runBlocking {
        val seen = mutableListOf<Float>()
        val saved = store.save(api, card(1, "cbz")) { seen += it }
        assertEquals("book.cbz", saved.fileName)
        assertContentEquals(cbz.readBytes(), store.file(saved).readBytes())
        assertTrue(store.cover(1).isFile)
        assertEquals(1f, seen.last())
        assertEquals(listOf(1L), store.list().map { it.card.book.id })
        assertFalse(File(store.root, "incoming-1").exists())
    }

    @Test
    fun cbrIsSavedAsPagesInACbz() = runBlocking {
        val saved = store.save(api, card(2, "cbr"))
        assertEquals("book.cbz", saved.fileName)
        val book = LocalBook.open(store.file(saved))
        assertIs<LocalBook.Pages>(book)
        assertEquals(listOf("0001.jpg", "0002.jpg"), book.pages.names, "pages are named by their real type")
        assertEquals('1'.code.toByte(), book.pages.page(1)[3])
        book.close()
        assertTrue(store.delete(2))
        assertEquals(null, store.get(2))
    }

    @Test
    fun aFailedDownloadLeavesNothingBehind() = runBlocking {
        assertFailsWith<Exception> { store.save(api, card(9, "cbz")) }
        assertEquals(emptyList(), store.list())
        assertFalse(File(store.root, "incoming-9").exists())
        val cancelled = runCatching { store.save(api, card(1, "cbz")) { throw CancellationException("stop") } }
        assertTrue(cancelled.isFailure)
        assertEquals(emptyList(), store.list())
    }

    @Test
    fun offlineProgressIsQueuedThenSynced() = runBlocking {
        store.recordProgress(1, 5, false)
        store.recordProgress(1, 6, false)
        store.recordProgress(3, 1, true)
        assertEquals(6, store.lastPage(1)!!.page)
        val sent = store.syncProgress(api)
        assertEquals(1, sent)
        assertEquals(1, progressPuts.size)
        assertTrue(progressPuts.single().contains("\"page\":6"))
        assertTrue(store.pending().isEmpty(), "a book the server no longer has is dropped from the queue")
    }

    @Test
    fun accountsGetTheirOwnFolders() {
        val a = OfflineStore.accountKey("http://nas:8080", "john")
        assertEquals(a, OfflineStore.accountKey("HTTP://NAS:8080/", "John"))
        assertNotNull(a.takeIf { it != OfflineStore.accountKey("http://nas:8080", "kid") })
    }
}
