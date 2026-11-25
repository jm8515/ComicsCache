package app.comiccollect.core.api

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

// The server's JSON, as documented in docs/openapi.json. Every field has a default so an older
// or newer server that adds or drops a field still parses.

@Serializable
data class User(
    val id: Long = 0,
    val username: String = "",
    val email: String = "",
    @SerialName("is_admin") val isAdmin: Boolean = false,
    @SerialName("all_libraries") val allLibraries: Boolean = true,
    @SerialName("library_ids") val libraryIds: List<Long> = emptyList(),
    @SerialName("age_rating_max") val ageRatingMax: Long? = null,
    @SerialName("labels_allow") val labelsAllow: String = "",
    @SerialName("labels_exclude") val labelsExclude: String = "",
    val locale: String = "",
)

@Serializable
data class LoginReply(val token: String, val user: User)

@Serializable
data class Page<T>(
    val items: List<T> = emptyList(),
    val total: Long = 0,
    val page: Int = 0,
    val size: Int = 0,
    val pages: Int = 0,
)

@Serializable
data class Library(
    val id: Long = 0,
    val name: String = "",
    @SerialName("root_path") val rootPath: String = "",
    val settings: JsonObject = JsonObject(emptyMap()),
    @SerialName("last_scan") val lastScan: String? = null,
)

@Serializable
data class Series(
    val id: Long = 0,
    @SerialName("library_id") val libraryId: Long? = null,
    @SerialName("folder_path") val folderPath: String = "",
    val name: String = "",
    @SerialName("sort_name") val sortName: String = "",
    val year: Long? = null,
    val volume: Long? = null,
    val publisher: String = "",
    val status: String = "",
    val summary: String = "",
    @SerialName("age_rating") val ageRating: Long? = null,
    val language: String = "",
    @SerialName("reading_direction") val readingDirection: String = "",
    val genres: String = "",
    val tags: String = "",
    val labels: String = "",
    @SerialName("total_issues") val totalIssues: Long? = null,
    @SerialName("cover_book_id") val coverBookId: Long? = null,
    @SerialName("comicvine_id") val comicvineId: String? = null,
    @SerialName("gcd_id") val gcdId: String? = null,
    val monitored: Boolean = false,
    val paused: Boolean = false,
    @SerialName("series_type") val seriesType: String = "",
    val locked: Boolean = false,
    @SerialName("book_count") val bookCount: Long = 0,
    val missing: Boolean = false,
    @SerialName("last_refreshed") val lastRefreshed: String? = null,
) {
    /** Right-to-left (manga) reading, as the series is set up on the server. */
    val rightToLeft: Boolean get() = readingDirection.equals("rtl", ignoreCase = true)
}

@Serializable
data class SeriesCard(
    val series: Series = Series(),
    @SerialName("read_count") val readCount: Long = 0,
    @SerialName("cover_book") val coverBook: Long? = null,
)

@Serializable
data class Book(
    val id: Long = 0,
    @SerialName("series_id") val seriesId: Long = 0,
    @SerialName("library_id") val libraryId: Long = 0,
    val path: String = "",
    @SerialName("file_name") val fileName: String = "",
    val format: String = "",
    val size: Long = 0,
    val mtime: Long = 0,
    @SerialName("file_hash") val fileHash: String = "",
    @SerialName("page_count") val pageCount: Int = 0,
    val number: String = "",
    @SerialName("number_sort") val numberSort: Double = 0.0,
    val title: String = "",
    val summary: String = "",
    @SerialName("release_date") val releaseDate: String = "",
    val writers: String = "",
    val artists: String = "",
    val publisher: String = "",
    val genres: String = "",
    val tags: String = "",
    @SerialName("age_rating") val ageRating: Long? = null,
    val isbn: String = "",
    @SerialName("comicvine_id") val comicvineId: String? = null,
    @SerialName("story_arc") val storyArc: String = "",
    @SerialName("is_annual") val isAnnual: Boolean = false,
    @SerialName("is_text") val isText: Boolean = false,
    val locked: Boolean = false,
    val missing: Boolean = false,
    @SerialName("deleted_at") val deletedAt: String? = null,
) {
    /** "#3 — The Long Night", "#3", or the file name, the same way the server titles books. */
    val displayTitle: String
        get() = when {
            number.isNotBlank() && title.isNotBlank() -> "#$number — $title"
            number.isNotBlank() -> "#$number"
            title.isNotBlank() -> title
            else -> fileName.substringBeforeLast('.')
        }

    /** How the app shows this book: as pages, as a PDF, or as flowing text. */
    val readerKind: ReaderKind
        get() = when (format.lowercase()) {
            "pdf" -> ReaderKind.PDF
            "epub", "mobi" -> if (isText) ReaderKind.TEXT else ReaderKind.PAGES
            else -> ReaderKind.PAGES
        }
}

enum class ReaderKind { PAGES, PDF, TEXT }

@Serializable
data class Progress(
    val page: Int = 0,
    val completed: Boolean = false,
    val locator: String = "",
    @SerialName("updated_at") val updatedAt: String = "",
)

@Serializable
data class BookCard(
    val book: Book = Book(),
    @SerialName("series_name") val seriesName: String = "",
    val progress: Progress? = null,
) {
    /** 0..1 for a progress bar. */
    val fraction: Float
        get() {
            val p = progress ?: return 0f
            if (p.completed) return 1f
            val total = book.pageCount.coerceAtLeast(1)
            return ((p.page + 1).toFloat() / total).coerceIn(0f, 1f)
        }
}

@Serializable
data class Adjacent(val previous: BookCard? = null, val next: BookCard? = null)

@Serializable
data class PageInfo(val number: Int = 0, val name: String = "", val size: Long = 0)

@Serializable
data class ChapterCount(val chapters: Int = 0)

@Serializable
data class Shelves(
    @SerialName("keep_reading") val keepReading: List<BookCard> = emptyList(),
    @SerialName("on_deck") val onDeck: List<BookCard> = emptyList(),
    @SerialName("recently_added_books") val recentlyAddedBooks: List<BookCard> = emptyList(),
    @SerialName("recently_added_series") val recentlyAddedSeries: List<SeriesCard> = emptyList(),
)

@Serializable
data class SearchResults(
    val series: List<SeriesCard> = emptyList(),
    @SerialName("series_total") val seriesTotal: Long = 0,
    val books: List<BookCard> = emptyList(),
    @SerialName("books_total") val booksTotal: Long = 0,
)

@Serializable
data class Facets(
    val publishers: List<String> = emptyList(),
    val genres: List<String> = emptyList(),
    val tags: List<String> = emptyList(),
    val languages: List<String> = emptyList(),
    val authors: List<String> = emptyList(),
)

@Serializable
data class Collection(
    val id: Long = 0,
    val name: String = "",
    val ordered: Boolean = false,
    @SerialName("series_count") val seriesCount: Long = 0,
)

@Serializable
data class ReadList(
    val id: Long = 0,
    val name: String = "",
    val summary: String = "",
    @SerialName("book_count") val bookCount: Long = 0,
)

@Serializable
data class Issue(
    val id: Long = 0,
    @SerialName("series_id") val seriesId: Long = 0,
    @SerialName("comicvine_id") val comicvineId: String? = null,
    val number: String = "",
    @SerialName("number_sort") val numberSort: Double = 0.0,
    val title: String = "",
    @SerialName("store_date") val storeDate: String = "",
    @SerialName("cover_date") val coverDate: String = "",
    val status: String = "",
    @SerialName("book_id") val bookId: Long? = null,
    @SerialName("is_annual") val isAnnual: Boolean = false,
)

@Serializable
data class WantedIssue(val issue: Issue = Issue(), @SerialName("series_name") val seriesName: String = "")

@Serializable
data class Job(
    val id: Long = 0,
    val kind: String = "",
    val title: String = "",
    val status: String = "",
    val progress: Float = 0f,
    val message: String = "",
    val seconds: Long = 0,
)

@Serializable
data class Jobs(
    val running: List<Job> = emptyList(),
    val queued: List<Job> = emptyList(),
    val finished: List<Job> = emptyList(),
)

/** What a "start this in the background" route answers: 202 with the new job's id. */
@Serializable
data class JobStarted(@SerialName("job_id") val jobId: Long? = null, val message: String = "")

@Serializable
data class Message(val message: String = "", val id: Long? = null)

@Serializable
data class ComicVineVolume(
    val id: String = "",
    val name: String = "",
    @SerialName("start_year") val startYear: String? = null,
    val publisher: String? = null,
    @SerialName("count_of_issues") val countOfIssues: Long? = null,
    val image: String? = null,
)

// ------------------------------------------------------------------ text chapters

/** One piece of a text chapter, the same shapes the server sends from /epub/chapters/{n}. */
@Serializable
sealed class Block {
    @Serializable
    @SerialName("heading")
    data class Heading(val level: Int = 2, val text: String = "") : Block()

    @Serializable
    @SerialName("paragraph")
    data class Paragraph(val text: String = "") : Block()

    /** `src` is a server URL path for server books, or a path inside the file for local books. */
    @Serializable
    @SerialName("image")
    data class Image(val src: String = "") : Block()

    @Serializable
    @SerialName("rule")
    data object Rule : Block()
}

// ------------------------------------------------------------------ settings schema

@Serializable
data class SettingsSchema(
    val groups: List<SettingsGroup> = emptyList(),
    @SerialName("library_fields") val libraryFields: List<SettingsField> = emptyList(),
    @SerialName("client_kinds") val clientKinds: List<ClientKind> = emptyList(),
    @SerialName("indexer_kinds") val indexerKinds: List<List<String>> = emptyList(),
    @SerialName("notification_kinds") val notificationKinds: List<NotificationKind> = emptyList(),
    @SerialName("client_help_note") val clientHelpNote: String = "",
    @SerialName("indexer_help_note") val indexerHelpNote: String = "",
)

@Serializable
data class SettingsGroup(
    val id: String = "",
    val title: String = "",
    val help: String? = null,
    val note: String? = null,
    val fields: List<SettingsField> = emptyList(),
)

@Serializable
data class SettingsField(
    val key: String = "",
    val label: String = "",
    /** bool, text, secret, number, list or select. */
    val kind: String = "text",
    val help: String? = null,
    val min: Double? = null,
    val max: Double? = null,
    val suffix: String? = null,
    /** Choices for a select, as [value, label] pairs or plain values (the server sends both). */
    val options: List<JsonElement> = emptyList(),
    val nullable: Boolean = false,
    val numeric: Boolean = false,
) {
    /** Each choice as (value, label). */
    val choices: List<Pair<String, String>>
        get() = options.mapNotNull { o ->
            when (o) {
                is JsonArray -> {
                    val parts = o.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }
                    parts.firstOrNull()?.let { it to (parts.getOrNull(1) ?: it) }
                }
                is JsonPrimitive -> o.contentOrNull?.let { it to it }
                else -> null
            }
        }
}

@Serializable
data class ClientKind(
    val kind: String = "",
    val label: String = "",
    val protocol: String = "",
    val url: Boolean = true,
    val username: Boolean = false,
    val password: Boolean = false,
    @SerialName("api_key") val apiKey: Boolean = false,
    val category: Boolean = false,
    @SerialName("directory_label") val directoryLabel: String? = null,
    @SerialName("key_help") val keyHelp: String? = null,
    /** Extra setup advice for this kind, such as JDownloader's. Empty when there is none. */
    val note: String? = null,
)

@Serializable
data class NotificationKind(
    val kind: String = "",
    val label: String = "",
    val fields: List<NotificationField> = emptyList(),
)

@Serializable
data class NotificationField(val key: String = "", val label: String = "", val secret: Boolean = false)
