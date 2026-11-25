package app.comiccollect.android

import android.app.Application
import android.content.Context
import app.comiccollect.android.data.Account
import app.comiccollect.android.data.PhoneLibrary
import app.comiccollect.android.data.Session
import app.comiccollect.core.api.ApiException
import app.comiccollect.core.api.BookCard
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.offline.OfflineStore
import app.comiccollect.core.theme.ComiDexTheme
import app.comiccollect.core.theme.ComiDexTokens
import coil.ImageLoader
import coil.disk.DiskCache
import coil.memory.MemoryCache
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.File

class ComicCollectApp : Application() {
    lateinit var graph: AppGraph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = AppGraph(this)
    }
}

val Context.graph: AppGraph get() = (applicationContext as ComicCollectApp).graph

/** One signed-in server account: its API client, its offline downloads and its picture loader. */
class Connection(val account: Account, context: Context) {
    val api = ComicCollectApi(account.serverUrl, account.token)
    val offline = OfflineStore(File(context.filesDir, "offline/" + OfflineStore.accountKey(account.serverUrl, account.username)))

    /** Covers and pages load through the same client, so they carry the sign-in. */
    val images: ImageLoader = ImageLoader.Builder(context)
        .okHttpClient(api.http)
        .memoryCache { MemoryCache.Builder(context).maxSizePercent(0.2).build() }
        .diskCache {
            DiskCache.Builder()
                .directory(File(context.cacheDir, "images/" + OfflineStore.accountKey(account.serverUrl, account.username)))
                .maxSizeBytes(300L * 1024 * 1024)
                .build()
        }
        .crossfade(true)
        .build()
}

/** App-wide objects. Lives as long as the app process. */
class AppGraph(private val app: Application) {
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    val session = Session(app)
    val phone = PhoneLibrary(app)

    val tokensJson: String = app.assets.open("comidex/tokens.json").use { it.readBytes().decodeToString() }
    val themes: List<ComiDexTheme> = ComiDexTokens.parse(tokensJson)

    /** Short notes for the person ("Saved to this phone"), shown as a snackbar. */
    val messages = MutableSharedFlow<String>(extraBufferCapacity = 16)

    /** A file another app asked us to open; the UI opens it once it's imported. */
    val pendingOpen = MutableStateFlow<String?>(null)

    private var cached: Connection? = null

    /** False until the saved sign-in has been read, so the app doesn't flash the sign-in screen. */
    val started = MutableStateFlow(false)

    val connection: StateFlow<Connection?> = session.account
        .map { a ->
            if (a == null) {
                cached = null
                null
            } else {
                cached?.takeIf { it.account == a } ?: Connection(a, app).also { cached = it }
            }
        }
        .onEach { started.value = true }
        .stateIn(scope, SharingStarted.Eagerly, null)

    /** Turns any failure into a sentence for the person; a lapsed sign-in signs out. */
    fun explain(e: Throwable): String {
        if (e is CancellationException) throw e
        if (e is ApiException && e.unauthorized) {
            scope.launch { session.signedOut() }
            return "Your sign-in has ended. Please sign in again."
        }
        return e.message?.takeIf { it.isNotBlank() } ?: "Something went wrong"
    }

    fun say(text: String) {
        messages.tryEmit(text)
    }

    // ------------------------------------------------------------ offline downloads

    private val _downloads = MutableStateFlow<Map<Long, Float>>(emptyMap())
    /** Books being saved to the phone right now, with their progress (0..1). */
    val downloads: StateFlow<Map<Long, Float>> = _downloads.asStateFlow()
    private val downloadJobs = mutableMapOf<Long, Job>()

    /** Bumped when a book is saved or removed, so lists of saved books refresh. */
    val offlineChanged = MutableStateFlow(0)

    fun saveForOffline(c: Connection, cards: List<BookCard>) {
        for (card in cards) {
            val id = card.book.id
            if (downloadJobs[id]?.isActive == true || c.offline.isSaved(id)) continue
            _downloads.update { it + (id to 0f) }
            downloadJobs[id] = scope.launch(Dispatchers.IO) {
                try {
                    c.offline.save(c.api, card) { f -> _downloads.update { m -> if (id in m) m + (id to f) else m } }
                    offlineChanged.update { it + 1 }
                    if (cards.size == 1) say("Saved ${card.book.displayTitle} to this phone")
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    say("Couldn't save ${card.book.displayTitle}: ${explain(e)}")
                } finally {
                    _downloads.update { it - id }
                    downloadJobs.remove(id)
                }
            }
        }
        if (cards.size > 1) say("Saving ${cards.size} books to this phone")
    }

    fun cancelDownload(bookId: Long) {
        downloadJobs.remove(bookId)?.cancel()
        _downloads.update { it - bookId }
    }

    fun removeOffline(c: Connection, bookId: Long) {
        c.offline.delete(bookId)
        offlineChanged.update { it + 1 }
    }

    /** Sends reading done offline to the server; quietly waits for next time if it can't reach it. */
    fun syncOfflineProgress(c: Connection) {
        scope.launch(Dispatchers.IO) {
            runCatching { c.offline.syncProgress(c.api) }
        }
    }

    suspend fun signOut() {
        val c = connection.value
        runCatching { c?.api?.logout() }
        session.signedOut()
    }
}
