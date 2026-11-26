@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)

package app.comiccollect.android.ui

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.comiccollect.android.AppGraph
import app.comiccollect.android.Connection
import app.comiccollect.android.ui.common.AppIcons
import app.comiccollect.android.ui.common.ConfirmDialog
import app.comiccollect.android.ui.common.Cover
import app.comiccollect.android.ui.common.Field
import app.comiccollect.android.ui.common.FormDialog
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Loaded
import app.comiccollect.android.ui.common.LocalConnection
import app.comiccollect.android.ui.common.MoreMenu
import app.comiccollect.android.ui.common.Note
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.act
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.Collection
import app.comiccollect.core.api.ComicVineVolume
import app.comiccollect.core.api.Series
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody
import okio.BufferedSink
import okio.source

// ------------------------------------------------------------------ shared helpers

/** Ids of the books saved on this phone for [c], kept fresh as books are saved or removed. */
@Composable
fun rememberSavedIds(c: Connection): Set<Long> {
    val g = graph()
    val version by g.offlineChanged.collectAsStateWithLifecycle()
    return produceState(emptySet(), c, version) {
        value = withContext(Dispatchers.IO) { c.offline.list().map { it.card.book.id }.toSet() }
    }.value
}

/**
 * Turns a form's text values into a PATCH body: blank numbers become null, "true"/"false"
 * become booleans, everything else stays text.
 */
fun patchFrom(values: Map<String, String>, numbers: Set<String> = emptySet(), bools: Set<String> = emptySet()): JsonObject = buildJsonObject {
    for ((k, v) in values) {
        when (k) {
            in numbers -> put(k, v.trim().toLongOrNull()?.let { JsonPrimitive(it) } ?: JsonNull)
            in bools -> put(k, v == "true")
            else -> put(k, v)
        }
    }
}

/** A streamed request body for a file picked with the system file picker. */
fun AppGraph.uploadBody(context: android.content.Context, uri: Uri): Pair<String, RequestBody> {
    val resolver = context.contentResolver
    var name = "upload"
    var size = -1L
    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
        if (c.moveToFirst()) {
            name = c.getString(0) ?: name
            if (!c.isNull(1)) size = c.getLong(1)
        }
    }
    val body = object : RequestBody() {
        override fun contentType() = "application/octet-stream".toMediaType()
        override fun contentLength() = size
        override fun writeTo(sink: BufferedSink) {
            val input = resolver.openInputStream(uri) ?: throw java.io.IOException("The file couldn't be opened")
            input.source().use { sink.writeAll(it) }
        }
    }
    return name to body
}

// ------------------------------------------------------------------ series

@Composable
fun SeriesScreen(id: Long) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val admin = c.account.isAdmin

    val series = rememberLoad(c, id) { c.api.seriesOne(id) }
    val books = rememberLoad(c, id) { c.api.seriesBooks(id).items }
    val inCollections = rememberLoad(c, id) { c.api.seriesCollections(id) }
    val saved = rememberSavedIds(c)
    val downloads by g.downloads.collectAsStateWithLifecycle()

    var tab by rememberSaveable { mutableIntStateOf(0) }
    var editing by remember { mutableStateOf(false) }
    var linking by remember { mutableStateOf(false) }
    var collecting by remember { mutableStateOf(false) }
    var confirmTag by remember { mutableStateOf(false) }
    var confirmUnwatch by remember { mutableStateOf(false) }

    fun refreshAll() {
        series.reload(); books.reload(); inCollections.reload()
    }

    val upload = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            val (name, body) = g.uploadBody(context, uri)
            g.say("Uploading $name…")
            scope.act(g, after = { books.reload() }) { c.api.uploadToSeries(id, name, body) }
        }
    }

    val s = series.data
    Screen(
        s?.name ?: "Series",
        onBack = { nav.back() },
        actions = {
            val list = books.data
            if (!list.isNullOrEmpty()) {
                IconButton(onClick = { g.saveForOffline(c, list) }) { Icon(AppIcons.Download, contentDescription = "Save every book to this phone") }
            }
            if (s != null) {
                val items = buildList<Pair<String, () -> Unit>> {
                    add("Mark all as read" to { scope.act(g, "Marked as read", after = { books.reload() }) { c.api.markSeriesRead(id) } })
                    add("Mark all as unread" to { scope.act(g, "Marked as unread", after = { books.reload() }) { c.api.markSeriesUnread(id) } })
                    add("Add to a collection" to { collecting = true })
                    if (admin) {
                        add("Edit details" to { editing = true })
                        add((if (s.comicvineId.isNullOrBlank()) "Find on ComicVine" else "Change ComicVine match") to { linking = true })
                        if (s.monitored) {
                            add("Stop watching" to { confirmUnwatch = true })
                            add((if (s.paused) "Resume watching" else "Pause watching") to {
                                scope.act(g, if (s.paused) "Watching again" else "Paused", after = { series.reload() }) {
                                    c.api.seriesAction(id, if (s.paused) "resume" else "pause")
                                }
                            })
                        } else if (!s.comicvineId.isNullOrBlank()) {
                            add("Watch for new issues" to { scope.act(g, "Watching for new issues", after = { series.reload() }) { c.api.seriesAction(id, "watch") } })
                        }
                        if (!s.comicvineId.isNullOrBlank()) {
                            add("Refresh from ComicVine" to { scope.act(g, "Refreshing from ComicVine", after = { refreshAll() }) { c.api.seriesAction(id, "refresh") } })
                        }
                        add("Look up on comics.org" to { scope.act(g) { c.api.seriesAction(id, "gcd") } })
                        add("Copy book details to the series" to { scope.act(g, after = { series.reload() }) { c.api.seriesAction(id, "rollup") } })
                        add("Write series.json" to { scope.act(g, "Wrote series.json") { c.api.seriesAction(id, "series-json") } })
                        add("Write ComicInfo into files" to { confirmTag = true })
                        add("Rebuild thumbnails" to { scope.act(g) { c.api.seriesAction(id, "thumbnails") } })
                        add("Add a file" to { upload.launch(arrayOf("*/*")) })
                    }
                }
                MoreMenu(items)
            }
        },
    ) { p ->
        Loaded(series, Modifier.padding(p)) { sr ->
            val showIssues = admin || !sr.comicvineId.isNullOrBlank()
            LazyVerticalGrid(
                columns = GridCells.Adaptive(112.dp),
                contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = p.calculateTopPadding(), bottom = p.calculateBottomPadding() + 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                item(span = { GridItemSpan(maxLineSpan) }) {
                    SeriesHeader(sr, inCollections.data.orEmpty()) { nav.go("collection/$it") }
                }
                if (showIssues) {
                    item(span = { GridItemSpan(maxLineSpan) }) {
                        TabRow(selectedTabIndex = tab, containerColor = MaterialTheme.colorScheme.background) {
                            Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text("BOOKS") })
                            Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text("ISSUES") })
                        }
                    }
                }
                if (tab == 0 || !showIssues) {
                    val list = books.data
                    when {
                        list == null && books.error != null -> item(span = { GridItemSpan(maxLineSpan) }) { Note(books.error.orEmpty()) }
                        list == null -> item(span = { GridItemSpan(maxLineSpan) }) {
                            Box(Modifier.fillMaxWidth().padding(24.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
                        }
                        list.isEmpty() -> item(span = { GridItemSpan(maxLineSpan) }) { Note("No books in this series yet.") }
                        else -> items(list, key = { it.book.id }) { b ->
                            Column {
                                BookTile(b) { nav.book(b.book.id) }
                                val d = downloads[b.book.id]
                                when {
                                    d != null -> Label("Saving ${(d * 100).toInt()}%", Modifier.padding(horizontal = 4.dp), color = dex.info)
                                    b.book.id in saved -> Label("On phone", Modifier.padding(horizontal = 4.dp), color = dex.success)
                                }
                            }
                        }
                    }
                } else {
                    item(span = { GridItemSpan(maxLineSpan) }) { IssuesList(id, admin) }
                }
            }
        }
    }

    if (editing && s != null) EditSeriesDialog(s, onDismiss = { editing = false }) { patch ->
        scope.act(g, "Saved", after = { series.reload() }) { c.api.patchSeries(id, patch) }
    }
    if (linking && s != null) ComicVineDialog(s, onDismiss = { linking = false }) { vol, want ->
        scope.act(g, "Linked to ${vol.name}", after = { refreshAll() }) { c.api.linkComicVine(id, vol.id, want) }
    }
    if (collecting) AddToCollectionDialog(id, onDismiss = { collecting = false }) { inCollections.reload() }
    if (confirmTag) ConfirmDialog(
        "Write ComicInfo into files?",
        "This writes the series' details into a ComicInfo.xml inside every CBZ and CBR file of ${s?.name ?: "this series"}. The comics' pages aren't changed.",
        "Write",
        onConfirm = { scope.act(g) { c.api.seriesAction(id, "tag", mapOf("confirm" to "true")) } },
        onDismiss = { confirmTag = false },
    )
    if (confirmUnwatch) ConfirmDialog(
        "Stop watching?",
        "ComicCollect stops looking for new issues of ${s?.name ?: "this series"}. Its files stay as they are.",
        "Stop watching",
        onConfirm = { scope.act(g, "Not watching any more", after = { series.reload() }) { c.api.seriesAction(id, "unwatch") } },
        onDismiss = { confirmUnwatch = false },
    )
}

@Composable
private fun SeriesHeader(s: Series, collections: List<Collection>, openCollection: (Long) -> Unit) {
    val c = LocalConnection.current
    val dex = LocalComiDex.current
    var more by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.padding(vertical = 8.dp)) {
        Row {
            Cover(c.api.seriesThumbUrl(s.id).toString(), Modifier.width(120.dp), s.name)
            Spacer(Modifier.width(16.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(s.name.uppercase(), style = MaterialTheme.typography.headlineSmall)
                val line = listOfNotNull(s.year?.toString(), s.volume?.let { "Vol. $it" }, s.publisher.ifBlank { null }).joinToString(" · ")
                if (line.isNotBlank()) Text(line, style = MaterialTheme.typography.bodyMedium, color = dex.textSecondary)
                val count = buildString {
                    append("${s.bookCount} ${if (s.bookCount == 1L) "book" else "books"}")
                    s.totalIssues?.let { append(" of $it") }
                }
                Text(count, style = MaterialTheme.typography.bodyMedium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (s.status.isNotBlank()) Label(s.status)
                    if (s.monitored) Label(if (s.paused) "Watch paused" else "Watched", color = if (s.paused) dex.warning else dex.success)
                    if (s.rightToLeft) Label("Right to left")
                    if (s.locked) Label("Locked")
                }
            }
        }
        if (s.summary.isNotBlank()) {
            Text(
                s.summary,
                style = MaterialTheme.typography.bodyMedium,
                maxLines = if (more) Int.MAX_VALUE else 4,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = 12.dp).clickable { more = !more },
            )
        }
        val chips = (s.genres.split(',') + s.tags.split(',')).map { it.trim() }.filter { it.isNotEmpty() }.distinct()
        if (chips.isNotEmpty()) {
            Text(chips.take(12).joinToString(" · "), style = MaterialTheme.typography.bodySmall, color = dex.textSecondary, modifier = Modifier.padding(top = 8.dp))
        }
        if (collections.isNotEmpty()) {
            FlowRow(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (col in collections) AssistChip(onClick = { openCollection(col.id) }, label = { Text(col.name) }, leadingIcon = { Icon(AppIcons.Bookmarks, contentDescription = null) })
            }
        }
    }
}

@Composable
private fun IssuesList(seriesId: Long, admin: Boolean) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    val issues = rememberLoad(c, seriesId) { c.api.seriesIssues(seriesId) }
    Loaded(issues, Modifier.heightIn(min = 120.dp)) { list ->
        Column {
            if (list.isEmpty()) Note("No issue list yet. Link the series to ComicVine to see every issue, owned or not.")
            for (i in list) {
                val owned = i.bookId != null
                ItemRow(
                    "#${i.number}" + if (i.title.isNotBlank()) " — ${i.title}" else "",
                    listOf(i.storeDate.ifBlank { i.coverDate }, if (owned) "Owned" else i.status).filter { it.isNotBlank() }.joinToString(" · "),
                    if (owned) Modifier.clickable { nav.book(i.bookId!!) } else Modifier,
                    trailing = {
                        if (owned) {
                            Icon(Icons.Default.Check, contentDescription = "Owned", tint = dex.success)
                        } else if (admin) {
                            if (i.status == "Wanted") {
                                TextButton(onClick = { scope.act(g) { c.api.searchIssue(i.id) } }) { Text("SEARCH") }
                                TextButton(onClick = { scope.act(g, "Skipped #${i.number}", after = { issues.reload() }) { c.api.setIssueStatus(i.id, "Skipped") } }) { Text("SKIP") }
                            } else {
                                TextButton(onClick = { scope.act(g, "Wanted #${i.number}", after = { issues.reload() }) { c.api.setIssueStatus(i.id, "Wanted") } }) { Text("WANT") }
                            }
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun EditSeriesDialog(s: Series, onDismiss: () -> Unit, onSave: (JsonObject) -> Unit) {
    val fields = remember(s) {
        listOf(
            Field("name", "Name", value = s.name),
            Field("sort_name", "Sort as", value = s.sortName),
            Field("year", "Year", "number", s.year?.toString().orEmpty()),
            Field("volume", "Volume", "number", s.volume?.toString().orEmpty()),
            Field("publisher", "Publisher", value = s.publisher),
            Field("status", "Status", value = s.status, help = "For example Ongoing or Ended"),
            Field("series_type", "Kind", "select", s.seriesType, options = listOf("ongoing" to "Ongoing series", "tpb" to "Trade paperbacks", "gn" to "Graphic novels", "oneshot" to "One-shots")),
            Field("summary", "Summary", "multiline", s.summary),
            Field("total_issues", "Total issues", "number", s.totalIssues?.toString().orEmpty()),
            Field("age_rating", "Age rating", "number", s.ageRating?.toString().orEmpty(), help = "The youngest age the series suits, for library limits"),
            Field("language", "Language", value = s.language, help = "A language code, such as en or ja"),
            Field("reading_direction", "Reading direction", "select", s.readingDirection, options = listOf("" to "Automatic", "ltr" to "Left to right", "rtl" to "Right to left (manga)", "webtoon" to "Webtoon (scroll down)")),
            Field("genres", "Genres", value = s.genres, help = "Separated by commas"),
            Field("tags", "Tags", value = s.tags, help = "Separated by commas"),
            Field("labels", "Labels", value = s.labels, help = "For user limits; separated by commas"),
            Field("locked", "Lock details", "bool", s.locked.toString(), help = "Scans and metadata refreshes leave locked details alone"),
        )
    }
    FormDialog("Edit series", fields, onDismiss = onDismiss) { v ->
        onSave(patchFrom(v, numbers = setOf("year", "volume", "total_issues", "age_rating"), bools = setOf("locked")))
    }
}

@Composable
private fun ComicVineDialog(s: Series, onDismiss: () -> Unit, onPick: (ComicVineVolume, String) -> Unit) {
    val c = LocalConnection.current
    val dex = LocalComiDex.current
    var q by rememberSaveable { mutableStateOf(s.name) }
    var searched by remember { mutableStateOf<String?>(null) }
    var picked by remember { mutableStateOf<ComicVineVolume?>(null) }
    val results = searched?.let { query -> rememberLoad(c, query) { c.api.comicVineSearch(query) } }
    val chosen = picked
    if (chosen != null) {
        AlertDialog(
            onDismissRequest = onDismiss,
            title = { Text("Watch ${chosen.name}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("ComicCollect links the series to this ComicVine volume and watches it. Which issues should it want?")
                    for ((mode, label) in listOf("keep" to "Only what I pick", "future" to "New issues from now on", "all" to "Every issue I'm missing")) {
                        OutlinedButton(onClick = { onDismiss(); onPick(chosen, mode) }, modifier = Modifier.fillMaxWidth()) { Text(label) }
                    }
                }
            },
            confirmButton = {},
            dismissButton = { TextButton(onClick = { picked = null }) { Text("BACK") } },
        )
        return
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Find on ComicVine") },
        text = {
            Column {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(q, { q = it }, singleLine = true, modifier = Modifier.weight(1f), label = { Text("Series name") })
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { searched = q.trim() }, enabled = q.isNotBlank()) { Text("FIND") }
                }
                Spacer(Modifier.height(8.dp))
                if (results != null) {
                    Loaded(results, Modifier.height(200.dp)) { vols ->
                        if (vols.isEmpty()) Text("Nothing found on ComicVine.", color = dex.textSecondary)
                        LazyColumn(Modifier.heightIn(max = 360.dp)) {
                            items(vols, key = { it.id }) { v ->
                                ItemRow(
                                    v.name,
                                    listOfNotNull(v.startYear, v.publisher, v.countOfIssues?.let { "$it issues" }).joinToString(" · "),
                                    Modifier.clickable { picked = v },
                                )
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = onDismiss) { Text("CANCEL") } },
    )
}

@Composable
fun AddToCollectionDialog(seriesId: Long, onDismiss: () -> Unit, onChanged: () -> Unit) {
    val c = LocalConnection.current
    val g = graph()
    val scope = rememberCoroutineScope()
    val collections = rememberLoad(c) { c.api.collections() }
    var naming by remember { mutableStateOf(false) }
    if (naming) {
        FormDialog("New collection", listOf(Field("name", "Name")), submit = "Create", onDismiss = onDismiss) { v ->
            val name = v["name"].orEmpty().trim()
            if (name.isNotEmpty()) scope.act(g, "Added to $name", after = onChanged) {
                val made = c.api.createCollection(name)
                val newId = (made as? JsonObject)?.get("id")?.let { (it as? JsonPrimitive)?.content?.toLongOrNull() }
                    ?: c.api.collections().firstOrNull { it.name == name }?.id
                    ?: error("The collection was made, but couldn't be found")
                c.api.addToCollection(newId, seriesId)
            }
        }
        return
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Add to a collection") },
        text = {
            Loaded(collections, Modifier.height(160.dp)) { list ->
                LazyColumn(Modifier.heightIn(max = 400.dp)) {
                    items(list, key = { it.id }) { col ->
                        ItemRow(col.name, "${col.seriesCount} series", Modifier.clickable {
                            onDismiss()
                            scope.act(g, "Added to ${col.name}", after = onChanged) { c.api.addToCollection(col.id, seriesId) }
                        })
                    }
                    item { TextButton(onClick = { naming = true }) { Text("NEW COLLECTION") } }
                }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = onDismiss) { Text("CANCEL") } },
    )
}
