package app.comiccollect.android.ui.lists

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.SeriesTile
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
import app.comiccollect.android.ui.common.arr
import app.comiccollect.android.ui.common.bool
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.long
import app.comiccollect.android.ui.common.objOrNull
import app.comiccollect.android.ui.common.rememberDialog
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.common.str
import app.comiccollect.android.ui.reader.ReadSource
import app.comiccollect.android.ui.rememberSavedIds
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.android.ui.uploadBody
import app.comiccollect.core.api.Collection
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.api.ReadList
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** A story arc as the server lists it. */
private data class Arc(
    val id: Long,
    val name: String,
    val publisher: String,
    val comicvineId: Long?,
    val total: Long,
    val owned: Long,
    val useArcFolder: Boolean,
    val wantMissing: Boolean,
)

private fun arcOf(o: JsonObject) = Arc(
    id = o.long("id") ?: 0,
    name = o.str("name").orEmpty(),
    publisher = o.str("publisher").orEmpty(),
    comicvineId = o.long("comicvine_id"),
    total = o.long("total") ?: 0,
    owned = o.long("owned") ?: 0,
    useArcFolder = o.bool("use_arc_folder") ?: false,
    wantMissing = o.bool("want_missing") ?: false,
)

/** Collections, read lists and (for admins) story arcs. */
@Composable
fun ListsScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val admin = c.account.isAdmin
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val collections = rememberLoad { c.api.collections() }
    val readLists = rememberLoad { c.api.readLists() }
    val arcs = rememberLoad(admin) { if (admin) c.api.json("GET", "arcs").arr.mapNotNull { it.objOrNull?.let(::arcOf) } else emptyList() }
    var creating by remember { mutableStateOf(false) }
    var deleteCollection by rememberDialog<Collection>()
    var deleteReadList by rememberDialog<ReadList>()
    var deleteArc by rememberDialog<Arc>()

    val importCbl = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.act(g, after = { readLists.reload() }) {
            val (_, body) = g.uploadBody(context, uri)
            val text = withContext(Dispatchers.IO) { c.api.raw("POST", "readlists/import-cbl", body = body).use { r -> r.body?.string().orEmpty() } }
            runCatching { ComicCollectApi.JSON.parseToJsonElement(text) }.getOrNull()
        }
    }

    Screen(
        title = "Lists",
        actions = {
            if (admin) {
                if (tab == 1) {
                    MoreMenu(listOf("Import a ComicRack .cbl file" to { importCbl.launch(arrayOf("*/*")) }))
                }
                IconButton(onClick = { creating = true }) { Icon(Icons.Default.Add, contentDescription = "New") }
            }
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(top = padding.calculateTopPadding())) {
            TabRow(selectedTabIndex = tab, containerColor = MaterialTheme.colorScheme.background) {
                Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text("COLLECTIONS") })
                Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text("READ LISTS") })
                if (admin) Tab(selected = tab == 2, onClick = { tab = 2 }, text = { Text("STORY ARCS") })
            }
            when (tab) {
                0 -> Loaded(collections) { list ->
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (list.isEmpty()) item { Note("No collections yet. A collection groups series, such as everything in one universe.") }
                        items(list, key = { it.id }) { col ->
                            ItemRow(
                                col.name,
                                "${col.seriesCount} series",
                                Modifier.clickable { nav.go("collection/${col.id}") },
                            ) {
                                if (admin) IconButton(onClick = { deleteCollection = col }) { Icon(Icons.Default.Delete, contentDescription = "Delete ${col.name}") }
                            }
                        }
                    }
                }
                1 -> Loaded(readLists) { list ->
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (list.isEmpty()) item { Note("No read lists yet. A read list puts books from different series in reading order, such as a crossover event.") }
                        items(list, key = { it.id }) { rl ->
                            ItemRow(
                                rl.name,
                                listOf("${rl.bookCount} books", rl.summary).filter { it.isNotBlank() }.joinToString(" · "),
                                Modifier.clickable { nav.go("readlist/${rl.id}") },
                            ) {
                                if (admin) IconButton(onClick = { deleteReadList = rl }) { Icon(Icons.Default.Delete, contentDescription = "Delete ${rl.name}") }
                            }
                        }
                    }
                }
                else -> Loaded(arcs) { list ->
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (list.isEmpty()) item { Note("No story arcs yet. Add one from ComicVine to see which of its issues you have.") }
                        items(list, key = { it.id }) { a ->
                            ItemRow(
                                a.name,
                                listOf("${a.owned} of ${a.total} issues", a.publisher).filter { it.isNotBlank() }.joinToString(" · "),
                                Modifier.clickable { nav.go("arc/${a.id}") },
                            ) {
                                IconButton(onClick = { deleteArc = a }) { Icon(Icons.Default.Delete, contentDescription = "Delete ${a.name}") }
                            }
                        }
                    }
                }
            }
        }
    }

    if (creating) {
        when (tab) {
            0 -> FormDialog("New collection", listOf(Field("name", "Name")), submit = "Create", onDismiss = { creating = false }) { v ->
                val name = v["name"].orEmpty().trim()
                if (name.isNotEmpty()) scope.act(g, done = "Made $name", after = { collections.reload() }) { c.api.createCollection(name) }
            }
            1 -> FormDialog(
                "New read list",
                listOf(Field("name", "Name"), Field("summary", "Summary", kind = "multiline")),
                submit = "Create",
                onDismiss = { creating = false },
            ) { v ->
                val name = v["name"].orEmpty().trim()
                if (name.isNotEmpty()) scope.act(g, done = "Made $name", after = { readLists.reload() }) { c.api.createReadList(name, v["summary"].orEmpty().trim()) }
            }
            else -> FormDialog(
                "New story arc",
                listOf(
                    Field("name", "Name"),
                    Field("publisher", "Publisher"),
                    Field("comicvine_id", "ComicVine story arc ID", kind = "number", help = "The number at the end of the arc's ComicVine address, such as 4045-56385. Fills in the issues."),
                ),
                submit = "Create",
                onDismiss = { creating = false },
            ) { v ->
                val name = v["name"].orEmpty().trim()
                val cv = v["comicvine_id"].orEmpty().trim().substringAfterLast('-').toLongOrNull()
                if (name.isNotEmpty() || cv != null) scope.act(g, after = { arcs.reload() }) {
                    c.api.json("POST", "arcs", body = buildJsonObject {
                        put("name", name)
                        v["publisher"]?.trim()?.takeIf { it.isNotEmpty() }?.let { put("publisher", it) }
                        if (cv != null) put("comicvine_id", cv)
                    })
                }
            }
        }
    }
    deleteCollection?.let { col ->
        ConfirmDialog("Delete ${col.name}?", "The collection goes away. Its series and books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted ${col.name}", after = { collections.reload() }) { c.api.deleteCollection(col.id) } },
            onDismiss = { deleteCollection = null })
    }
    deleteReadList?.let { rl ->
        ConfirmDialog("Delete ${rl.name}?", "The read list goes away. Its books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted ${rl.name}", after = { readLists.reload() }) { c.api.deleteReadList(rl.id) } },
            onDismiss = { deleteReadList = null })
    }
    deleteArc?.let { a ->
        ConfirmDialog("Delete ${a.name}?", "The story arc goes away. Its books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted ${a.name}", after = { arcs.reload() }) { c.api.json("DELETE", "arcs/${a.id}") } },
            onDismiss = { deleteArc = null })
    }
}

// ------------------------------------------------------------------ one collection

@Composable
fun CollectionScreen(id: Long) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val admin = c.account.isAdmin
    val load = rememberLoad(id) { c.api.collections().firstOrNull { it.id == id } to c.api.collectionSeries(id) }
    var editing by remember { mutableStateOf(false) }
    var remove by rememberDialog<Pair<Long, String>>()
    var delete by remember { mutableStateOf(false) }
    val name = load.data?.first?.name ?: "Collection"

    Screen(
        title = name,
        onBack = { nav.back() },
        actions = {
            if (admin) {
                IconButton(onClick = { editing = !editing }) { Icon(Icons.Default.Edit, contentDescription = if (editing) "Done editing" else "Edit") }
                MoreMenu(listOf("Delete collection" to { delete = true }))
            }
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { (_, series) ->
            LazyVerticalGrid(
                GridCells.Adaptive(112.dp),
                contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = padding.calculateTopPadding() + 8.dp, bottom = 24.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (editing) item(span = { GridItemSpan(maxLineSpan) }) { Note("Tap a series to take it out of this collection.") }
                if (series.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Note("No series in this collection yet. Add one from a series' menu.") }
                items(series, key = { it.series.id }) { s ->
                    SeriesTile(s) {
                        if (editing) {
                            remove = s.series.id to s.series.name
                        } else {
                            nav.series(s.series.id)
                        }
                    }
                }
            }
        }
    }

    remove?.let { (sid, sname) ->
        ConfirmDialog("Take $sname out?", "It stays in your library; it's only removed from $name.", "Remove",
            onConfirm = { scope.act(g, done = "Removed $sname", after = { load.reload() }) { c.api.removeFromCollection(id, sid) } },
            onDismiss = { remove = null })
    }
    if (delete) {
        ConfirmDialog("Delete $name?", "The collection goes away. Its series and books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted $name", after = { nav.back() }) { c.api.deleteCollection(id) } },
            onDismiss = { delete = false })
    }
}

// ------------------------------------------------------------------ one read list

@Composable
fun ReadListScreen(id: Long) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    val admin = c.account.isAdmin
    val load = rememberLoad(id) { c.api.readLists().firstOrNull { it.id == id } to c.api.readListBooks(id) }
    val saved = rememberSavedIds(c)
    var editing by remember { mutableStateOf(false) }
    var delete by remember { mutableStateOf(false) }
    val rl = load.data?.first
    val name = rl?.name ?: "Read list"

    Screen(
        title = name,
        onBack = { nav.back() },
        actions = {
            load.data?.second?.let { books ->
                if (books.isNotEmpty()) IconButton(onClick = { g.saveForOffline(c, books) }) { Icon(AppIcons.Download, contentDescription = "Save all to this phone") }
            }
            if (admin) {
                IconButton(onClick = { editing = !editing }) { Icon(Icons.Default.Edit, contentDescription = if (editing) "Done editing" else "Reorder") }
                MoreMenu(listOf("Delete read list" to { delete = true }))
            }
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { (_, books) ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item {
                    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (!rl?.summary.isNullOrBlank()) Text(rl?.summary.orEmpty(), style = MaterialTheme.typography.bodyMedium)
                        val read = books.count { it.progress?.completed == true }
                        Label("${books.size} books · $read read", color = dex.textSecondary)
                        val nextUp = books.firstOrNull { it.progress?.completed != true }
                        if (nextUp != null) {
                            Button(onClick = {
                                val bid = nextUp.book.id
                                nav.read(if (bid in saved) ReadSource.OFFLINE else ReadSource.SERVER, bid.toString())
                            }) { Text(if (read == 0 && nextUp.progress == null) "START READING" else "CONTINUE: ${nextUp.book.displayTitle}".take(40)) }
                        }
                    }
                }
                itemsIndexed(books, key = { _, b -> b.book.id }) { i, b ->
                    ItemRow(
                        "${i + 1}. ${b.seriesName.ifBlank { b.book.displayTitle }}",
                        listOfNotNull(
                            b.book.displayTitle.takeIf { b.seriesName.isNotBlank() },
                            when {
                                b.progress?.completed == true -> "Read"
                                b.progress != null -> "Page ${b.progress!!.page + 1} of ${b.book.pageCount}"
                                else -> null
                            },
                            "On phone".takeIf { b.book.id in saved },
                        ).joinToString(" · "),
                        Modifier.clickable { nav.book(b.book.id) },
                        leading = { Cover(c.api.bookThumbUrl(b.book.id).toString(), Modifier.fillMaxWidth(), fraction = b.fraction) },
                    ) {
                        if (editing) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                IconButton(onClick = { scope.act(g, after = { load.reload() }) { c.api.moveInReadList(id, b.book.id, up = true) } }, enabled = i > 0) {
                                    Icon(Icons.Default.KeyboardArrowUp, contentDescription = "Move up")
                                }
                                IconButton(onClick = { scope.act(g, after = { load.reload() }) { c.api.moveInReadList(id, b.book.id, up = false) } }, enabled = i < books.size - 1) {
                                    Icon(Icons.Default.KeyboardArrowDown, contentDescription = "Move down")
                                }
                                IconButton(onClick = { scope.act(g, done = "Removed from $name", after = { load.reload() }) { c.api.removeFromReadList(id, b.book.id) } }) {
                                    Icon(Icons.Default.Delete, contentDescription = "Remove from the read list")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (delete) {
        ConfirmDialog("Delete $name?", "The read list goes away. Its books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted $name", after = { nav.back() }) { c.api.deleteReadList(id) } },
            onDismiss = { delete = false })
    }
}

// ------------------------------------------------------------------ one story arc

private data class ArcEntry(val position: Long, val seriesName: String, val number: String, val bookId: Long?, val status: String)

@Composable
fun ArcScreen(id: Long) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad(id) {
        val arc = c.api.json("GET", "arcs").arr.mapNotNull { it.objOrNull?.let(::arcOf) }.firstOrNull { it.id == id }
        val entries = c.api.json("GET", "arcs/$id").arr.mapNotNull { it.objOrNull }.map { o ->
            ArcEntry(o.long("position") ?: 0, o.str("series_name").orEmpty(), o.str("number").orEmpty(), o.long("book_id"), o.str("status").orEmpty())
        }
        arc to entries
    }
    var delete by remember { mutableStateOf(false) }
    val arc = load.data?.first
    val name = arc?.name ?: "Story arc"

    fun patch(body: JsonObject) = scope.act(g, after = { load.reload() }) { c.api.json("PATCH", "arcs/$id", body = body) }

    Screen(
        title = name,
        onBack = { nav.back() },
        actions = {
            MoreMenu(
                listOfNotNull(
                    ("Refresh from ComicVine" to { scope.act(g, after = { load.reload() }) { c.api.json("POST", "arcs/$id/refresh") } }).takeIf { arc?.comicvineId != null },
                    "Make a read list in arc order" to { scope.act(g) { c.api.json("POST", "arcs/$id/readlist") } },
                    "Delete story arc" to { delete = true },
                ),
            )
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { (a, entries) ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                if (a != null) item {
                    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Label(listOf("${a.owned} of ${a.total} issues", a.publisher).filter { it.isNotBlank() }.joinToString(" · "))
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("Keep the arc's files in their own folder", Modifier.weight(1f))
                            Switch(checked = a.useArcFolder, onCheckedChange = { patch(buildJsonObject { put("use_arc_folder", it) }) })
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("Want the issues I'm missing", Modifier.weight(1f))
                            Switch(checked = a.wantMissing, onCheckedChange = { patch(buildJsonObject { put("want_missing", it) }) })
                        }
                    }
                }
                if (entries.isEmpty()) item { Note("No issues listed for this arc yet.") }
                items(entries, key = { "${it.position}-${it.seriesName}-${it.number}" }) { e ->
                    ItemRow(
                        "${e.position}. ${e.seriesName} #${e.number}",
                        e.status.replaceFirstChar { it.uppercase() },
                        if (e.bookId != null) Modifier.clickable { nav.book(e.bookId) } else Modifier,
                    )
                }
            }
        }
    }

    if (delete) {
        ConfirmDialog("Delete $name?", "The story arc goes away. Its books stay in your library.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted $name", after = { nav.back() }) { c.api.json("DELETE", "arcs/$id") } },
            onDismiss = { delete = false })
    }
}
