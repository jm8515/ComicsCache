package app.comiccollect.core

import app.comiccollect.core.api.ApiException
import app.comiccollect.core.api.Block
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.api.ReaderKind
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ApiTest {
    private val server = MockWebServer().apply { start() }
    private val api = ComicCollectApi(server.url("/").toString())

    @AfterTest
    fun stop() = server.shutdown()

    private fun reply(body: String, code: Int = 200) = server.enqueue(MockResponse().setResponseCode(code).setBody(body).addHeader("Content-Type", "application/json"))

    @Test
    fun serverAddressesAreForgiving() {
        assertEquals("http://192.168.1.5:8080/", ComicCollectApi.normalizeServerUrl("192.168.1.5:8080")!!.toString())
        assertEquals("http://nas:8080/", ComicCollectApi.normalizeServerUrl(" http://nas:8080/ ")!!.toString())
        assertEquals("https://comics.example.com/cc", ComicCollectApi.normalizeServerUrl("https://comics.example.com/cc/web/series/3?x=1")!!.toString())
        assertNull(ComicCollectApi.normalizeServerUrl("   "))
        val behindProxy = ComicCollectApi("https://example.com/cc")
        assertEquals("https://example.com/cc/api/v2/books/3/pages/0?convert=jpeg", behindProxy.pageUrl(3, 0).toString())
    }

    @Test
    fun loginKeepsTheTokenAndSendsItAsBearer() = runBlocking {
        reply("""{"token":"tok123","user":{"id":1,"username":"john","is_admin":true,"extra_field":"ignored"}}""")
        reply("""{"id":1,"username":"john","is_admin":true}""")
        val r = api.login("john", "pw")
        assertEquals("tok123", r.token)
        assertTrue(r.user.isAdmin)
        val loginReq = server.takeRequest()
        assertEquals("/api/v2/login", loginReq.path)
        val body = ComicCollectApi.JSON.parseToJsonElement(loginReq.body.readUtf8()).jsonObject
        assertEquals("john", body["username"]!!.jsonPrimitive.content)
        assertEquals("true", body["remember"]!!.jsonPrimitive.content)
        assertNull(loginReq.getHeader("Authorization"))
        api.me()
        assertEquals("Bearer tok123", server.takeRequest().getHeader("Authorization"))
    }

    @Test
    fun serverErrorsKeepTheirMessage() = runBlocking {
        reply("""{"error":"Wrong username or password","status":401}""", 401)
        val e = assertFailsWith<ApiException> { api.login("x", "y") }
        assertEquals(401, e.status)
        assertEquals("Wrong username or password", e.message)
        reply("", 403)
        val e2 = assertFailsWith<ApiException> { api.settings() }
        assertEquals("Only an admin can do that", e2.message)
    }

    @Test
    fun unreachableServerSaysSo() = runBlocking {
        val dead = ComicCollectApi("http://127.0.0.1:1")
        val e = assertFailsWith<ApiException> { dead.me() }
        assertEquals(0, e.status)
        assertTrue(e.message!!.startsWith("Can't reach the server"))
    }

    @Test
    fun pagedListsAndBooks() = runBlocking {
        reply(
            """{"items":[{"book":{"id":7,"series_id":2,"format":"epub","is_text":true,"page_count":1,"number":"3","title":"Night"},"series_name":"Stars","progress":{"page":0,"completed":true}}],"total":1,"page":0,"size":50,"pages":1}""",
        )
        val page = api.books(seriesId = 2, readStatus = "unread")
        val req = server.takeRequest()
        assertEquals("/api/v2/books?page=0&size=50&series_id=2&read_status=unread", req.path)
        val card = page.items.single()
        assertEquals("#3 — Night", card.book.displayTitle)
        assertEquals(ReaderKind.TEXT, card.book.readerKind)
        assertEquals(1f, card.fraction)
    }

    @Test
    fun chapterBlocksDecode() = runBlocking {
        reply("""[{"type":"heading","level":1,"text":"One"},{"type":"paragraph","text":"Hi"},{"type":"image","src":"/api/v2/books/7/epub/resource?path=a.png"},{"type":"rule"}]""")
        val blocks = api.chapter(7, 0)
        assertEquals(listOf(Block.Heading(1, "One"), Block.Paragraph("Hi"), Block.Image("/api/v2/books/7/epub/resource?path=a.png"), Block.Rule), blocks)
        assertEquals("http://${server.hostName}:${server.port}/api/v2/books/7/epub/resource?path=a.png", api.url((blocks[2] as Block.Image).src).toString())
    }

    @Test
    fun progressIsSavedWithTheDevice() = runBlocking {
        reply("")
        api.saveProgress(7, 4, completed = false)
        val req = server.takeRequest()
        assertEquals("PUT", req.method)
        val body = ComicCollectApi.JSON.parseToJsonElement(req.body.readUtf8()).jsonObject
        assertEquals("4", body["page"]!!.jsonPrimitive.content)
        assertEquals("android", body["device"]!!.jsonPrimitive.content)
        reply("null")
        assertNull(api.progress(7))
    }

    @Test
    fun readListsAcceptPagedOrPlainLists() = runBlocking {
        reply("""{"items":[{"book":{"id":1},"series_name":"A"}],"total":1}""")
        assertEquals(1, api.readListBooks(5).size)
        reply("""[{"book":{"id":1},"series_name":"A"},{"book":{"id":2},"series_name":"A"}]""")
        assertEquals(2, api.readListBooks(5).size)
    }

    @Test
    fun linkingComicVineSetsTheIdThenWatches() = runBlocking {
        reply("""{"id":4,"name":"Stars","comicvine_id":"4050-1"}""")
        reply("""{"series_id":4}""")
        api.linkComicVine(4, "4050-1", want = "all")
        val patch = server.takeRequest()
        assertEquals("PATCH", patch.method)
        assertEquals("/api/v2/series/4", patch.path)
        val watch = server.takeRequest()
        assertEquals("/api/v2/watchlist", watch.path)
        assertTrue(watch.body.readUtf8().contains("\"want\":\"all\""))
    }

    @Test
    fun settingsChoicesAcceptPairsAndPlainValues() = runBlocking {
        reply(
            """{"groups":[{"id":"interface","title":"Interface","fields":[
              {"key":"language","label":"Language","kind":"select","options":[["en","English"]]},
              {"key":"ui_theme","label":"Desktop theme","kind":"select","options":["comic","noir"]},
              {"key":"server_port","label":"Port","kind":"number","min":1,"max":65535}]}],
              "client_kinds":[{"kind":"blackhole","label":"Blackhole","url":false,"directory_label":"Folder"},
                {"kind":"jdownloader","label":"JDownloader 2","url":true,"note":"Turn on the remote API."}],
              "indexer_kinds":[["newznab","Newznab (Usenet)"]]}""",
        )
        val schema = api.settingsSchema()
        val fields = schema.groups.single().fields
        assertEquals(listOf("en" to "English"), fields[0].choices)
        assertEquals(listOf("comic" to "comic", "noir" to "noir"), fields[1].choices)
        assertEquals(65535.0, fields[2].max)
        assertEquals(false, schema.clientKinds[0].url)
        assertEquals(null, schema.clientKinds[0].note)
        assertEquals("Turn on the remote API.", schema.clientKinds[1].note)
    }
}
