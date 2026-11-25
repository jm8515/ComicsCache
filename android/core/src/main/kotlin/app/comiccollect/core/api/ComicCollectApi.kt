package app.comiccollect.core.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.serializer
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.util.concurrent.TimeUnit

/** A request the server refused or couldn't answer. `status` is 0 when the server wasn't reached. */
class ApiException(val status: Int, message: String) : IOException(message) {
    val unauthorized: Boolean get() = status == 401
}

/**
 * The ComicCollect server's REST API (/api/v2). One instance per signed-in server; the token is
 * the session token from [login] and is sent as `Authorization: Bearer`.
 *
 * Every call runs on [Dispatchers.IO] and throws [ApiException] with the server's own message.
 */
class ComicCollectApi(
    serverUrl: String,
    @Volatile var token: String? = null,
    client: OkHttpClient? = null,
) {
    val baseUrl: HttpUrl = normalizeServerUrl(serverUrl)
        ?: throw IllegalArgumentException("Not a server address: $serverUrl")

    /** Shared client; it adds the session token to every request to this server. */
    val http: OkHttpClient = (client ?: defaultClient()).newBuilder()
        .addInterceptor { chain ->
            val req = chain.request()
            val t = token
            if (t != null && req.url.host == baseUrl.host && req.header("Authorization") == null) {
                chain.proceed(req.newBuilder().header("Authorization", "Bearer $t").build())
            } else {
                chain.proceed(req)
            }
        }
        .build()

    // ------------------------------------------------------------ plumbing

    /** Full URL for a server path such as `/api/v2/books/3/pages/0`. */
    fun url(path: String, query: Map<String, Any?> = emptyMap()): HttpUrl {
        val withSlash = if (path.startsWith("/")) path else "/api/v2/$path"
        val (p, q) = withSlash.split('?', limit = 2).let { it[0] to it.getOrNull(1) }
        val b = baseUrl.newBuilder().encodedPath(baseUrl.encodedPath.trimEnd('/') + p)
        if (q != null) b.encodedQuery(q)
        for ((k, v) in query) if (v != null && v.toString().isNotEmpty()) b.addQueryParameter(k, v.toString())
        return b.build()
    }

    private suspend fun call(req: Request): Response = withContext(Dispatchers.IO) {
        val resp = try {
            http.newCall(req).execute()
        } catch (e: IOException) {
            throw ApiException(0, "Can't reach the server at ${baseUrl.host}: ${e.message ?: e.javaClass.simpleName}")
        }
        if (!resp.isSuccessful) {
            val body = resp.body?.string().orEmpty()
            resp.close()
            throw ApiException(resp.code, errorMessage(resp.code, body))
        }
        resp
    }

    suspend fun raw(method: String, path: String, query: Map<String, Any?> = emptyMap(), body: RequestBody? = null): Response {
        val b = Request.Builder().url(url(path, query))
        val sendBody = body ?: if (method == "POST" || method == "PUT" || method == "PATCH") ByteArray(0).toRequestBody(null) else null
        b.method(method, sendBody)
        return call(b.build())
    }

    /** Any route, answered as JSON (`null` for an empty reply). Used by the admin screens. */
    suspend fun json(method: String, path: String, query: Map<String, Any?> = emptyMap(), body: JsonElement? = null): JsonElement {
        val rb = body?.let { JSON.encodeToString(JsonElement.serializer(), it).toRequestBody(JSON_TYPE) }
        val text = raw(method, path, query, rb).use { withContext(Dispatchers.IO) { it.body?.string().orEmpty() } }
        return if (text.isBlank()) JsonNull else JSON.parseToJsonElement(text)
    }

    private suspend fun <T> typed(ser: KSerializer<T>, method: String, path: String, query: Map<String, Any?> = emptyMap(), body: JsonElement? = null): T =
        JSON.decodeFromJsonElement(ser, json(method, path, query, body))

    private suspend inline fun <reified T> get(path: String, query: Map<String, Any?> = emptyMap()): T = typed(serializer(), "GET", path, query)
    private suspend inline fun <reified T> post(path: String, body: JsonElement? = null, query: Map<String, Any?> = emptyMap()): T = typed(serializer(), "POST", path, query, body)

    suspend fun bytes(path: String, query: Map<String, Any?> = emptyMap()): ByteArray =
        raw("GET", path, query).use { r -> withContext(Dispatchers.IO) { r.body!!.bytes() } }

    /** Streams a download to [dest] (written to a temp file first, so a broken download leaves nothing half-done). */
    suspend fun download(path: String, dest: File, query: Map<String, Any?> = emptyMap(), onProgress: (Long, Long) -> Unit = { _, _ -> }) {
        raw("GET", path, query).use { r ->
            withContext(Dispatchers.IO) {
                val body = r.body ?: throw ApiException(r.code, "The server sent an empty file")
                val total = body.contentLength()
                dest.parentFile?.mkdirs()
                val tmp = File(dest.parentFile, dest.name + ".part")
                body.byteStream().use { input -> tmp.outputStream().use { out -> copy(input, out, total, onProgress) } }
                if (dest.exists()) dest.delete()
                if (!tmp.renameTo(dest)) throw IOException("Couldn't save ${dest.name}")
            }
        }
    }

    // ------------------------------------------------------------ session

    suspend fun login(username: String, password: String, remember: Boolean = true): LoginReply {
        val body = buildJsonObject { put("username", username); put("password", password); put("remember", remember) }
        val reply: LoginReply = typed(serializer(), "POST", "login", body = body)
        token = reply.token
        return reply
    }

    suspend fun logout() {
        try { json("POST", "logout") } finally { token = null }
    }

    suspend fun me(): User = get("me")

    // ------------------------------------------------------------ browsing

    suspend fun shelves(): Shelves = get("shelves")
    suspend fun stats(): JsonObject = json("GET", "stats").jsonObject
    suspend fun libraries(): List<Library> = get("libraries")
    suspend fun facets(): Facets = get("facets")
    suspend fun search(q: String): SearchResults = get("search", mapOf("q" to q))

    suspend fun series(
        page: Int = 0, size: Int = 50, q: String? = null, libraryId: Long? = null, readStatus: String? = null,
        sort: String? = null, publisher: String? = null, genre: String? = null, tag: String? = null,
        author: String? = null, language: String? = null, collectionId: Long? = null, watched: Boolean = false,
    ): Page<SeriesCard> = get(
        "series",
        mapOf(
            "page" to page, "size" to size, "q" to q, "library_id" to libraryId, "read_status" to readStatus, "sort" to sort,
            "publisher" to publisher, "genre" to genre, "tag" to tag, "author" to author, "language" to language,
            "collection_id" to collectionId, "watched" to if (watched) "true" else null,
        ),
    )

    suspend fun seriesOne(id: Long): Series = get("series/$id")
    suspend fun seriesBooks(id: Long): Page<BookCard> = get("series/$id/books", mapOf("size" to 500))
    suspend fun seriesCollections(id: Long): List<Collection> = get("series/$id/collections")
    suspend fun seriesIssues(id: Long): List<Issue> = get("series/$id/issues")

    suspend fun books(
        page: Int = 0, size: Int = 50, q: String? = null, seriesId: Long? = null, libraryId: Long? = null,
        readlistId: Long? = null, readStatus: String? = null, format: String? = null, sort: String? = null,
    ): Page<BookCard> = get(
        "books",
        mapOf(
            "page" to page, "size" to size, "q" to q, "series_id" to seriesId, "library_id" to libraryId,
            "readlist_id" to readlistId, "read_status" to readStatus, "format" to format, "sort" to sort,
        ),
    )

    suspend fun book(id: Long): BookCard = get("books/$id")
    suspend fun adjacent(id: Long): Adjacent = get("books/$id/adjacent")
    suspend fun pages(id: Long): List<PageInfo> = get("books/$id/pages")
    suspend fun chapterCount(id: Long): Int = get<ChapterCount>("books/$id/epub/chapters").chapters
    suspend fun chapter(id: Long, n: Int): List<Block> = get("books/$id/epub/chapters/$n")

    fun pageUrl(bookId: Long, n: Int): HttpUrl = url("books/$bookId/pages/$n", mapOf("convert" to "jpeg"))
    fun bookThumbUrl(bookId: Long): HttpUrl = url("books/$bookId/thumbnail")
    fun seriesThumbUrl(seriesId: Long): HttpUrl = url("series/$seriesId/thumbnail")
    fun fileUrl(bookId: Long): HttpUrl = url("books/$bookId/file")

    // ------------------------------------------------------------ reading progress

    suspend fun progress(bookId: Long): Progress? = json("GET", "books/$bookId/progress").let {
        if (it is JsonNull) null else JSON.decodeFromJsonElement(Progress.serializer(), it)
    }

    suspend fun saveProgress(bookId: Long, page: Int, completed: Boolean, locator: String = "", device: String = "android") {
        json("PUT", "books/$bookId/progress", body = buildJsonObject {
            put("page", page); put("completed", completed); put("locator", locator); put("device", device)
        })
    }

    suspend fun clearProgress(bookId: Long) { json("DELETE", "books/$bookId/progress") }
    suspend fun markSeriesRead(id: Long) { json("POST", "series/$id/read") }
    suspend fun markSeriesUnread(id: Long) { json("POST", "series/$id/unread") }

    // ------------------------------------------------------------ editing and curation

    suspend fun patchSeries(id: Long, fields: JsonObject): Series = typed(serializer(), "PATCH", "series/$id", body = fields)
    suspend fun patchBook(id: Long, fields: JsonObject): Book = typed(serializer(), "PATCH", "books/$id", body = fields)
    suspend fun deleteBook(id: Long) { json("DELETE", "books/$id", mapOf("confirm" to "true")) }
    suspend fun convertBook(id: Long): JsonElement = json("POST", "books/$id/convert")
    suspend fun tagBook(id: Long): JsonElement = json("POST", "books/$id/tag")

    /** Series tools that answer with a message or a job. */
    suspend fun seriesAction(id: Long, action: String, query: Map<String, Any?> = emptyMap()): JsonElement =
        json("POST", "series/$id/$action", query)

    /** Adds a comic or book file to a series folder (`POST /series/{id}/files`). */
    suspend fun uploadToSeries(id: Long, fileName: String, body: RequestBody, rename: Boolean = true): JsonElement {
        val text = raw("POST", "series/$id/files", mapOf("name" to fileName, "rename" to rename.toString()), body)
            .use { withContext(Dispatchers.IO) { it.body?.string().orEmpty() } }
        return if (text.isBlank()) JsonNull else JSON.parseToJsonElement(text)
    }

    suspend fun comicVineSearch(q: String): List<ComicVineVolume> = get("comicvine/search", mapOf("q" to q))

    /** Links a series to a ComicVine volume and starts watching it for new issues. */
    suspend fun linkComicVine(seriesId: Long, volumeId: String, want: String = "keep"): JsonElement {
        patchSeries(seriesId, buildJsonObject { put("comicvine_id", volumeId) })
        return json("POST", "watchlist", body = buildJsonObject { put("comicvine_id", volumeId); put("want", want) })
    }

    // ------------------------------------------------------------ collections and read lists

    suspend fun collections(): List<Collection> = get("collections")
    suspend fun collectionSeries(id: Long): List<SeriesCard> = json("GET", "collections/$id/series").let(::seriesCards)
    suspend fun createCollection(name: String): JsonElement = json("POST", "collections", body = buildJsonObject { put("name", name) })
    suspend fun deleteCollection(id: Long) { json("DELETE", "collections/$id") }
    suspend fun addToCollection(id: Long, seriesId: Long) { json("POST", "collections/$id/series", body = buildJsonObject { put("series_id", seriesId) }) }
    suspend fun removeFromCollection(id: Long, seriesId: Long) { json("DELETE", "collections/$id/series/$seriesId") }

    suspend fun readLists(): List<ReadList> = get("readlists")
    suspend fun readListBooks(id: Long): List<BookCard> = json("GET", "readlists/$id/books").let(::bookCards)
    suspend fun createReadList(name: String, summary: String = ""): JsonElement =
        json("POST", "readlists", body = buildJsonObject { put("name", name); put("summary", summary) })
    suspend fun deleteReadList(id: Long) { json("DELETE", "readlists/$id") }
    suspend fun addToReadList(id: Long, bookId: Long) { json("POST", "readlists/$id/books", body = buildJsonObject { put("book_id", bookId) }) }
    suspend fun removeFromReadList(id: Long, bookId: Long) { json("DELETE", "readlists/$id/books/$bookId") }
    suspend fun moveInReadList(id: Long, bookId: Long, up: Boolean) {
        json("POST", "readlists/$id/books/$bookId/move", body = buildJsonObject { put("direction", if (up) "up" else "down") })
    }

    // ------------------------------------------------------------ admin

    suspend fun jobs(): Jobs = get("jobs")
    suspend fun cancelJob(id: Long) { json("POST", "jobs/$id/cancel") }
    suspend fun settingsSchema(): SettingsSchema = get("settings/schema")
    suspend fun settings(): JsonObject = json("GET", "settings").jsonObject
    suspend fun patchSettings(changes: JsonObject): JsonElement = json("PATCH", "settings", body = changes)
    suspend fun wanted(status: String = "Wanted"): List<WantedIssue> = get("wanted", mapOf("status" to status))
    suspend fun setIssueStatus(id: Long, status: String) { json("PATCH", "issues/$id", body = buildJsonObject { put("status", status) }) }
    suspend fun searchIssue(id: Long): JsonElement = json("POST", "issues/$id/search")

    companion object {
        val JSON = Json {
            ignoreUnknownKeys = true
            explicitNulls = false
            coerceInputValues = true
            isLenient = true
            classDiscriminator = "type"
            encodeDefaults = true
        }
        private val JSON_TYPE = "application/json; charset=utf-8".toMediaType()

        fun defaultClient(): OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(120, TimeUnit.SECONDS)
            .writeTimeout(10, TimeUnit.MINUTES)
            .build()

        /**
         * "192.168.1.5:8080", "http://nas:8080/" and "https://comics.example.com" all become a
         * usable base URL. With no scheme, http is assumed, since home servers rarely have TLS.
         */
        fun normalizeServerUrl(input: String): HttpUrl? {
            val t = input.trim().trimEnd('/')
            if (t.isEmpty()) return null
            val withScheme = if (t.contains("://")) t else "http://$t"
            val u = withScheme.toHttpUrlOrNull() ?: return null
            // Someone may paste a page address from the web app; keep only the part before /api or /web.
            val keep = u.encodedPathSegments.takeWhile { it != "api" && it != "web" && it.isNotEmpty() }
            return u.newBuilder().query(null).fragment(null).encodedPath("/" + keep.joinToString("/")).build()
        }

        internal fun errorMessage(code: Int, body: String): String {
            val fromJson = runCatching { JSON.parseToJsonElement(body).jsonObject["error"]?.jsonPrimitive?.contentOrNull }.getOrNull()
            return when {
                !fromJson.isNullOrBlank() -> fromJson
                code == 401 -> "Please sign in again"
                code == 403 -> "Only an admin can do that"
                code == 404 -> "Not found on the server"
                else -> "The server answered $code"
            }
        }

        private fun seriesCards(e: JsonElement): List<SeriesCard> = when (e) {
            is JsonObject -> JSON.decodeFromJsonElement(Page.serializer(SeriesCard.serializer()), e).items
            else -> JSON.decodeFromJsonElement(kotlinx.serialization.builtins.ListSerializer(SeriesCard.serializer()), e)
        }

        private fun bookCards(e: JsonElement): List<BookCard> = when (e) {
            is JsonObject -> JSON.decodeFromJsonElement(Page.serializer(BookCard.serializer()), e).items
            else -> JSON.decodeFromJsonElement(kotlinx.serialization.builtins.ListSerializer(BookCard.serializer()), e)
        }

        internal fun copy(input: InputStream, out: java.io.OutputStream, total: Long, onProgress: (Long, Long) -> Unit) {
            val buf = ByteArray(64 * 1024)
            var done = 0L
            var lastReport = 0L
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                out.write(buf, 0, n)
                done += n
                if (done - lastReport > 256 * 1024) { onProgress(done, total); lastReport = done }
            }
            onProgress(done, total)
        }
    }
}

/** For callers that build a URL from a stored string. */
fun String.toServerUrl(): HttpUrl = ComicCollectApi.normalizeServerUrl(this) ?: this.toHttpUrl()
