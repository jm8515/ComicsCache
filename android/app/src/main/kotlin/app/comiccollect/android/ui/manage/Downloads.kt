package app.comiccollect.android.ui.manage

import app.comiccollect.android.ui.theme.DexButton
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.common.ConfirmDialog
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
import app.comiccollect.android.ui.common.formatBytes
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.long
import app.comiccollect.android.ui.common.obj
import app.comiccollect.android.ui.common.objOrNull
import app.comiccollect.android.ui.common.rememberDialog
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.common.str
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.ClientKind
import app.comiccollect.core.api.NotificationKind
import app.comiccollect.core.api.SAVED_SECRET
import kotlinx.coroutines.delay
import app.comiccollect.core.api.SettingsSchema
import app.comiccollect.core.api.WantedIssue
import app.comiccollect.core.api.formText
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import java.time.LocalDate
import java.time.format.DateTimeFormatter

private fun date(s: String?) = s?.take(16)?.replace('T', ' ').orEmpty()

// ------------------------------------------------------------------ wanted and the download queue

/** Download states in which a torrent is still downloading or seeding. */
private val ACTIVE = setOf("Snatched", "Downloading", "Seeding")

private class WantedData(val wanted: List<WantedIssue>, val skipped: List<WantedIssue>, val downloads: List<JsonObject>)

@Composable
fun WantedScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val load = rememberLoad {
        WantedData(c.api.wanted("Wanted"), c.api.wanted("Skipped"), c.api.json("GET", "downloads").arr.mapNotNull { it.objOrNull })
    }
    var postprocess by remember { mutableStateOf(false) }
    var addingTorrent by remember { mutableStateOf(false) }
    var failing by rememberDialog<JsonObject>()
    var removing by rememberDialog<JsonObject>()
    // Torrents in ComicsCache's built-in client: keep their progress moving while the list is open.
    val activeTorrents = load.data?.downloads?.any { it.bool("builtin_torrent") == true && it.str("status") in ACTIVE } == true
    LaunchedEffect(tab, activeTorrents, load.data) {
        if (tab == 2 && activeTorrents) {
            delay(3000)
            load.reload()
        }
    }

    Screen(
        title = "Wanted and downloads",
        onBack = { nav.back() },
        actions = {
            IconButton(onClick = { load.reload() }) { Icon(Icons.Default.Refresh, contentDescription = "Refresh") }
            MoreMenu(
                listOf(
                    "Search for every wanted issue" to { scope.act(g) { c.api.json("POST", "search-wanted") } },
                    "Check the RSS feeds now" to { scope.act(g) { c.api.json("POST", "rss-check") } },
                    "Check on downloads now" to { scope.act(g) { c.api.json("POST", "downloads/poll") } },
                    "Refresh watched series" to { scope.act(g) { c.api.json("POST", "watchlist/refresh") } },
                    "Import a finished download" to { postprocess = true },
                    "Add a torrent (magnet link)" to { addingTorrent = true },
                ),
            )
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item {
                    TabRow(selectedTabIndex = tab, containerColor = MaterialTheme.colorScheme.background) {
                        listOf("WANTED (${data.wanted.size})", "SKIPPED", "DOWNLOADS").forEachIndexed { i, t ->
                            Tab(selected = tab == i, onClick = { tab = i }, text = { Text(t, maxLines = 1) })
                        }
                    }
                }
                when (tab) {
                    0, 1 -> {
                        val list = if (tab == 0) data.wanted else data.skipped
                        if (list.isEmpty()) {
                            item { Note(if (tab == 0) "Nothing is wanted. Watch a series from the pull list or a series page to want its issues." else "No skipped issues.") }
                        }
                        items(list, key = { it.issue.id }) { w ->
                            val i = w.issue
                            ItemRow(
                                "${w.seriesName} #${i.number}",
                                listOfNotNull(i.title.takeIf { it.isNotBlank() }, i.storeDate.takeIf { it.isNotBlank() }?.let { "Out $it" }).joinToString(" · "),
                                Modifier.clickable { nav.series(i.seriesId) },
                            ) {
                                MoreMenu(
                                    if (tab == 0) listOf(
                                        "Search now" to { scope.act(g) { c.api.searchIssue(i.id) } },
                                        "Skip it" to { scope.act(g, done = "Skipped", after = { load.reload() }) { c.api.setIssueStatus(i.id, "Skipped") } },
                                    ) else listOf(
                                        "Want it again" to { scope.act(g, done = "Wanted", after = { load.reload() }) { c.api.setIssueStatus(i.id, "Wanted") } },
                                    ),
                                    description = "More for ${w.seriesName} #${i.number}",
                                )
                            }
                        }
                    }
                    else -> {
                        if (data.downloads.isEmpty()) item { Note("Nothing has been sent to a download client yet.") }
                        items(data.downloads, key = { it.long("id") ?: 0L }) { d ->
                            val status = d.str("status").orEmpty()
                            val builtin = d.bool("builtin_torrent") == true
                            val paused = d.obj("torrent").str("state") == "paused"
                            ItemRow(
                                d.str("title").orEmpty(),
                                listOfNotNull(
                                    status,
                                    d.str("progress_text")?.takeIf { it.isNotBlank() && status in ACTIVE },
                                    d.str("indexer")?.takeIf { it.isNotBlank() },
                                    d.long("size")?.takeIf { it > 0 }?.let(::formatBytes),
                                    d.str("message")?.takeIf { it.isNotBlank() },
                                    date(d.str("updated_at")),
                                ).joinToString(" · "),
                            ) {
                                val id = d.long("id") ?: 0L
                                if (builtin && status in ACTIVE) {
                                    MoreMenu(
                                        listOfNotNull(
                                            if (d["torrent"] is JsonObject) {
                                                (if (paused) "Resume" else "Pause") to { scope.act(g, after = { load.reload() }) { c.api.json("POST", "torrents/$id/${if (paused) "resume" else "pause"}") } }
                                            } else null,
                                            "Remove torrent" to { removing = d },
                                        ),
                                        description = "More for this torrent",
                                    )
                                } else if (status == "Snatched" || status == "Downloading") {
                                    MoreMenu(listOf("Mark as failed" to { failing = d }), description = "More for this download")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (addingTorrent) {
        FormDialog(
            "Add a torrent",
            listOf(Field("link", "Magnet link", help = "Or the web address of a .torrent file. ComicsCache downloads it and adds the finished comics to the library by itself. It seeds only while ComicsCache is running.")),
            submit = "Add",
            onDismiss = { addingTorrent = false },
        ) { v ->
            val link = v["link"].orEmpty().trim()
            if (link.isNotEmpty()) {
                scope.act(g, done = "Added; it starts once its details arrive", after = { tab = 2; load.reload() }) {
                    c.api.json("POST", "torrents", body = buildJsonObject { put("link", link) })
                }
            }
        }
    }
    removing?.let { d ->
        ConfirmDialog(
            "Remove this torrent?",
            "${d.str("title").orEmpty()} stops, and its copy in the torrent folder is deleted. Anything already added to the library stays.",
            "Remove",
            onConfirm = {
                scope.act(g, done = "Removed", after = { load.reload() }) {
                    c.api.json("POST", "torrents/${d.long("id") ?: 0L}/remove", body = buildJsonObject { put("delete_files", true) })
                }
            },
            onDismiss = { removing = null },
            danger = true,
        )
    }
    if (postprocess) {
        FormDialog(
            "Import a finished download",
            listOf(Field("path", "Folder or file", help = "A path on the computer running ComicsCache. It's renamed, tagged and filed like any download.")),
            submit = "Import",
            onDismiss = { postprocess = false },
        ) { v ->
            val path = v["path"].orEmpty().trim()
            if (path.isNotEmpty()) scope.act(g) { c.api.json("POST", "postprocess", body = buildJsonObject { put("path", path) }) }
        }
    }
    failing?.let { d ->
        ConfirmDialog(
            "Mark this download as failed?",
            "${d.str("title").orEmpty()} is set aside, and the issue is searched for again if retrying is on in Settings.",
            "Mark as failed",
            onConfirm = { scope.act(g, done = "Marked as failed", after = { load.reload() }) { c.api.json("POST", "downloads/${d.long("id")}/fail") } },
            onDismiss = { failing = null },
        )
    }
}

// ------------------------------------------------------------------ history

@Composable
fun HistoryScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val load = rememberLoad { c.api.json("GET", "history").arr.mapNotNull { it.objOrNull } }
    Screen(
        title = "History",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { load.reload() }) { Icon(Icons.Default.Refresh, contentDescription = "Refresh") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { rows ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                if (rows.isEmpty()) item { Note("Nothing has happened yet.") }
                items(rows) { h ->
                    val event = h.str("event").orEmpty()
                    ItemRow(
                        h.str("message").orEmpty(),
                        "$event · ${date(h.str("at"))}",
                        leading = {
                            Label(
                                event.uppercase(),
                                color = when {
                                    event.contains("fail", ignoreCase = true) -> dex.danger
                                    event.contains("download", ignoreCase = true) || event.contains("import", ignoreCase = true) -> dex.success
                                    else -> dex.textMuted
                                },
                            )
                        },
                    )
                }
            }
        }
    }
}

// ------------------------------------------------------------------ pull list

private val iso = DateTimeFormatter.ISO_LOCAL_DATE

@Composable
fun PullListScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    // The week is kept as a day inside it; the server answers with that week's Monday or Sunday.
    var day by rememberSaveable { mutableStateOf(LocalDate.now().format(iso)) }
    val load = rememberLoad(day) { c.api.json("GET", "pull-list", mapOf("week" to day)).objOrNull ?: JsonObject(emptyMap()) }
    var watching by rememberDialog<JsonObject>()

    fun move(weeks: Long) {
        day = LocalDate.parse(day, iso).plusWeeks(weeks).format(iso)
    }

    Screen(
        title = "Pull list",
        onBack = { nav.back() },
        actions = {
            IconButton(onClick = { scope.act(g) { c.api.json("POST", "pull-list/refresh", mapOf("week" to day)) } }) {
                Icon(Icons.Default.Refresh, contentDescription = "Fetch this week's releases again")
            }
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { o ->
            val releases = o["releases"]?.arr?.mapNotNull { it.objOrNull }.orEmpty()
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = { move(-1) }) { Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, contentDescription = "Week before") }
                        Text(
                            "Week of ${o.str("week") ?: day}",
                            style = MaterialTheme.typography.titleMedium,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.weight(1f),
                        )
                        IconButton(onClick = { move(1) }) { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = "Week after") }
                    }
                }
                if (releases.isEmpty()) {
                    item { Note("No releases for this week yet. Use the refresh button to fetch them from ComicVine.") }
                }
                items(releases, key = { it.long("id") ?: it.hashCode().toLong() }) { r ->
                    val seriesId = r.long("series_id")
                    val status = r.str("issue_status")
                    ItemRow(
                        "${r.str("series_name").orEmpty()} #${r.str("number").orEmpty()}",
                        listOfNotNull(r.str("store_date"), if (seriesId != null) (status ?: "Watched") else null).joinToString(" · "),
                        if (seriesId != null) Modifier.clickable { nav.series(seriesId) } else Modifier,
                    ) {
                        if (seriesId == null && !r.str("comicvine_volume_id").isNullOrBlank()) {
                            DexButton("WATCH", onClick = { watching = r }, small = true)
                        }
                    }
                }
            }
        }
    }

    watching?.let { r ->
        FormDialog(
            "Watch ${r.str("series_name").orEmpty()}?",
            listOf(
                Field(
                    "want", "Which issues to want", kind = "select", value = "future",
                    options = listOf("future" to "New issues from now on", "all" to "Every issue I don't have", "keep" to "None for now"),
                ),
                Field(
                    "type", "Kind of series", kind = "select", value = "ongoing",
                    options = listOf("ongoing" to "Ongoing", "tpb" to "Trade paperbacks", "gn" to "Graphic novels", "oneshot" to "One-shots"),
                ),
            ),
            submit = "Watch",
            onDismiss = { watching = null },
        ) { v ->
            scope.act(g, done = "Watching ${r.str("series_name").orEmpty()}", after = { load.reload() }) {
                c.api.json("POST", "watchlist", body = buildJsonObject {
                    put("comicvine_id", r.str("comicvine_volume_id").orEmpty())
                    put("want", v["want"] ?: "future")
                    put("type", v["type"] ?: "ongoing")
                })
            }
        }
    }
}

// ------------------------------------------------------------------ download clients

private class ClientsData(val rows: List<JsonObject>, val schema: SettingsSchema)

private fun clientFields(k: ClientKind, current: JsonObject?): List<Field> {
    val editing = current != null
    fun secretHelp(saved: Boolean, extra: String?) = listOfNotNull(
        extra?.takeIf { it.isNotBlank() },
        if (editing && saved) "Saved. Leave empty to keep it, or type clear to remove it." else null,
    ).joinToString(" ").ifBlank { null }
    return buildList {
        add(Field("name", "Name", value = current?.str("name") ?: k.label, help = k.note?.takeIf { it.isNotBlank() }))
        if (k.url) add(Field("url", "Address", value = current?.str("url").orEmpty(), help = "For example: http://192.168.1.20:8080"))
        if (k.username) add(Field("username", "User name", value = current?.str("username").orEmpty()))
        if (k.password) add(Field("password", "Password", kind = "secret", help = secretHelp(current?.bool("has_password") == true, null)))
        if (k.apiKey) add(Field("api_key", "API key", kind = "secret", help = secretHelp(current?.bool("has_api_key") == true, k.keyHelp)))
        if (k.category) add(Field("category", "Category", value = current?.str("category") ?: "comics"))
        k.directoryLabel?.takeIf { it.isNotBlank() }?.let { add(Field("directory", it, value = current?.str("directory").orEmpty())) }
        add(Field("priority", "Priority", kind = "number", value = (current?.long("priority") ?: 0).toString(), help = "Higher numbers are tried first"))
        add(Field("enabled", "Turned on", kind = "bool", value = (current?.bool("enabled") ?: true).toString()))
    }
}

/** Form values as JSON: numbers and switches as themselves, secrets only when typed. */
private fun JsonObjectBuilder.putForm(fields: List<Field>, v: Map<String, String>) {
    for (f in fields) {
        val text = v[f.key].orEmpty()
        when (f.kind) {
            "bool" -> put(f.key, text == "true")
            "number" -> put(f.key, text.trim().toLongOrNull() ?: 0L)
            "secret" -> if (text.isNotEmpty()) put(f.key, text)
            else -> put(f.key, text.trim())
        }
    }
}

@Composable
fun ClientsScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { ClientsData(c.api.json("GET", "clients").arr.mapNotNull { it.objOrNull }, c.api.settingsSchema()) }
    var picking by remember { mutableStateOf(false) }
    var form by remember { mutableStateOf<Pair<ClientKind, JsonObject?>?>(null) }
    var deleting by rememberDialog<JsonObject>()

    Screen(
        title = "Download clients",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { picking = true }) { Icon(Icons.Default.Add, contentDescription = "Add a download client") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item { Note(data.schema.clientHelpNote.ifBlank { "Where ComicsCache sends what it finds." }) }
                items(data.rows, key = { it.long("id") ?: 0L }) { row ->
                    val kind = data.schema.clientKinds.firstOrNull { it.kind == row.str("kind") }
                    ItemRow(
                        row.str("name").orEmpty(),
                        listOfNotNull(
                            kind?.label ?: row.str("kind"),
                            row.str("url")?.takeIf { it.isNotBlank() } ?: row.str("directory"),
                            if (row.bool("enabled") == false) "Off" else null,
                        ).joinToString(" · "),
                        Modifier.clickable { if (kind != null) form = kind to row },
                    ) {
                        MoreMenu(
                            listOfNotNull(
                                "Test the connection" to { scope.act(g) { c.api.json("POST", "clients/${row.long("id")}/test") } },
                                kind?.let { k -> "Edit" to { form = k to row } },
                                "Delete" to { deleting = row },
                            ),
                            description = "More for ${row.str("name")}",
                        )
                    }
                }
            }
        }
    }

    if (picking) {
        PickDialog("Which download client?", load.data?.schema?.clientKinds.orEmpty().map { it.kind to "${it.label} (${it.protocol})" }, onDismiss = { picking = false }) { k ->
            load.data?.schema?.clientKinds?.firstOrNull { it.kind == k }?.let { form = it to null }
        }
    }
    form?.let { (kind, current) ->
        val fields = remember(kind, current) { clientFields(kind, current) }
        FormDialog(if (current == null) "Add ${kind.label}" else "Edit ${current.str("name").orEmpty()}", fields, onDismiss = { form = null }) { v ->
            val body = buildJsonObject {
                if (current == null) put("kind", kind.kind)
                putForm(fields, v)
            }
            scope.act(g, done = "Saved. Use Test to check it.", after = { load.reload() }) {
                if (current == null) c.api.json("POST", "clients", body = body) else c.api.json("PATCH", "clients/${current.long("id")}", body = body)
            }
        }
    }
    deleting?.let { row ->
        ConfirmDialog(
            "Delete ${row.str("name").orEmpty()}?", "ComicsCache stops sending downloads to it. The client itself isn't touched.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted", after = { load.reload() }) { c.api.json("DELETE", "clients/${row.long("id")}") } },
            onDismiss = { deleting = null },
        )
    }
}

// ------------------------------------------------------------------ indexers

private class IndexersData(val rows: List<JsonObject>, val schema: SettingsSchema)

private fun indexerFields(kinds: List<Pair<String, String>>, current: JsonObject?): List<Field> = listOf(
    Field("name", "Name", value = current?.str("name").orEmpty()),
    Field("kind", "Type", kind = "select", value = current?.str("kind") ?: kinds.firstOrNull()?.first.orEmpty(), options = kinds),
    Field("url", "Address", value = current?.str("url").orEmpty()),
    Field(
        "api_key", "API key", kind = "secret",
        help = if (current?.bool("has_api_key") == true) "Saved. Leave empty to keep it. Changing the address or type needs the key again." else null,
    ),
    Field("categories", "Categories", value = current?.str("categories") ?: "7030", help = "Newznab category numbers, separated by commas. 7030 is comics."),
    Field("priority", "Priority", kind = "number", value = (current?.long("priority") ?: 0).toString(), help = "Higher numbers are searched first"),
    Field("enabled", "Turned on", kind = "bool", value = (current?.bool("enabled") ?: true).toString()),
)

@Composable
fun IndexersScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { IndexersData(c.api.json("GET", "indexers").arr.mapNotNull { it.objOrNull }, c.api.settingsSchema()) }
    var form by remember { mutableStateOf<JsonObject?>(null) }
    var adding by remember { mutableStateOf(false) }
    var deleting by rememberDialog<JsonObject>()

    Screen(
        title = "Indexers",
        onBack = { nav.back() },
        actions = {
            IconButton(onClick = { adding = true }) { Icon(Icons.Default.Add, contentDescription = "Add an indexer") }
            MoreMenu(listOf("Copy indexers from Prowlarr" to { scope.act(g, after = { load.reload() }) { c.api.json("POST", "indexers/sync-prowlarr") } }))
        },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            val kinds = data.schema.indexerKinds.mapNotNull { p -> p.firstOrNull()?.let { it to (p.getOrNull(1) ?: it) } }
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item { Note(data.schema.indexerHelpNote.ifBlank { "Where ComicsCache looks for releases." }) }
                items(data.rows, key = { it.long("id") ?: 0L }) { row ->
                    ItemRow(
                        row.str("name").orEmpty(),
                        listOfNotNull(
                            kinds.firstOrNull { it.first == row.str("kind") }?.second ?: row.str("kind"),
                            row.str("url"),
                            row.str("source")?.takeIf { it.isNotBlank() && it != "manual" }?.let { "from $it" },
                            if (row.bool("enabled") == false) "Off" else null,
                        ).joinToString(" · "),
                        Modifier.clickable { form = row },
                    ) {
                        MoreMenu(
                            listOf(
                                "Test it" to { scope.act(g) { c.api.json("POST", "indexers/${row.long("id")}/test") } },
                                "Edit" to { form = row },
                                "Delete" to { deleting = row },
                            ),
                            description = "More for ${row.str("name")}",
                        )
                    }
                }
            }
        }
    }

    val kinds = load.data?.schema?.indexerKinds.orEmpty().mapNotNull { p -> p.firstOrNull()?.let { it to (p.getOrNull(1) ?: it) } }
    if (adding || form != null) {
        val current = form
        val fields = remember(current, kinds) { indexerFields(kinds, current) }
        FormDialog(if (current == null) "Add an indexer" else "Edit ${current.str("name").orEmpty()}", fields, onDismiss = { adding = false; form = null }) { v ->
            val body = buildJsonObject { putForm(fields, v) }
            scope.act(g, done = "Saved. Use Test to check it.", after = { load.reload() }) {
                if (current == null) c.api.json("POST", "indexers", body = body) else c.api.json("PATCH", "indexers/${current.long("id")}", body = body)
            }
        }
    }
    deleting?.let { row ->
        ConfirmDialog(
            "Delete ${row.str("name").orEmpty()}?", "ComicsCache stops searching it.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted", after = { load.reload() }) { c.api.json("DELETE", "indexers/${row.long("id")}") } },
            onDismiss = { deleting = null },
        )
    }
}

// ------------------------------------------------------------------ notifications

private class NotificationsData(val rows: List<JsonObject>, val kinds: List<NotificationKind>)

private fun notificationFields(k: NotificationKind, current: JsonObject?): List<Field> {
    val config = current?.obj("config")
    return buildList {
        add(Field("name", "Name", value = current?.str("name") ?: k.label))
        for (f in k.fields) {
            val now = config?.get(f.key).formText()
            if (f.secret) {
                add(Field("config.${f.key}", f.label, kind = "secret", help = if (now == SAVED_SECRET || (now.isNotEmpty() && current != null)) "Saved. Leave empty to keep it." else null))
            } else {
                add(Field("config.${f.key}", f.label, value = now))
            }
        }
        add(Field("on_snatch", "When a release is grabbed", kind = "bool", value = (current?.bool("on_snatch") ?: true).toString()))
        add(Field("on_download", "When a download is filed", kind = "bool", value = (current?.bool("on_download") ?: true).toString()))
        add(Field("on_fail", "When a download fails", kind = "bool", value = (current?.bool("on_fail") ?: true).toString()))
        add(Field("enabled", "Turned on", kind = "bool", value = (current?.bool("enabled") ?: true).toString()))
    }
}

@Composable
fun NotificationsScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { NotificationsData(c.api.json("GET", "notifications").arr.mapNotNull { it.objOrNull }, c.api.settingsSchema().notificationKinds) }
    var picking by remember { mutableStateOf(false) }
    var form by remember { mutableStateOf<Pair<NotificationKind, JsonObject?>?>(null) }
    var deleting by rememberDialog<JsonObject>()

    Screen(
        title = "Notifications",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { picking = true }) { Icon(Icons.Default.Add, contentDescription = "Add a notification") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                if (data.rows.isEmpty()) item { Note("Nothing set up. Add one to hear when a comic is grabbed, filed or fails.") }
                items(data.rows, key = { it.long("id") ?: 0L }) { row ->
                    val kind = data.kinds.firstOrNull { it.kind == row.str("kind") }
                    val events = listOfNotNull(
                        "grabbed".takeIf { row.bool("on_snatch") == true },
                        "filed".takeIf { row.bool("on_download") == true },
                        "failed".takeIf { row.bool("on_fail") == true },
                    )
                    ItemRow(
                        row.str("name").orEmpty(),
                        listOfNotNull(
                            kind?.label ?: row.str("kind"),
                            if (events.isEmpty()) "No events" else "When " + events.joinToString(", "),
                            if (row.bool("enabled") == false) "Off" else null,
                        ).joinToString(" · "),
                        Modifier.clickable { if (kind != null) form = kind to row },
                    ) {
                        MoreMenu(
                            listOfNotNull(
                                "Send a test" to { scope.act(g, done = "Sent a test") { c.api.json("POST", "notifications/${row.long("id")}/test") } },
                                kind?.let { k -> "Edit" to { form = k to row } },
                                "Delete" to { deleting = row },
                            ),
                            description = "More for ${row.str("name")}",
                        )
                    }
                }
            }
        }
    }

    if (picking) {
        PickDialog("Send notifications with", load.data?.kinds.orEmpty().map { it.kind to it.label }, onDismiss = { picking = false }) { k ->
            load.data?.kinds?.firstOrNull { it.kind == k }?.let { form = it to null }
        }
    }
    form?.let { (kind, current) ->
        val fields = remember(kind, current) { notificationFields(kind, current) }
        FormDialog(if (current == null) "Add ${kind.label}" else "Edit ${current.str("name").orEmpty()}", fields, onDismiss = { form = null }) { v ->
            val body = buildJsonObject {
                if (current == null) put("kind", kind.kind)
                putForm(fields.filter { !it.key.startsWith("config.") }, v)
                // Settings go in "config"; an empty secret is left out so the saved one stays.
                putJsonObject("config") {
                    for (f in fields.filter { it.key.startsWith("config.") }) {
                        val text = v[f.key].orEmpty()
                        if (f.kind == "secret" && text.isEmpty()) continue
                        put(f.key.removePrefix("config."), text.trim())
                    }
                }
            }
            scope.act(g, done = "Saved. Use Send a test to check it.", after = { load.reload() }) {
                if (current == null) c.api.json("POST", "notifications", body = body) else c.api.json("PATCH", "notifications/${current.long("id")}", body = body)
            }
        }
    }
    deleting?.let { row ->
        ConfirmDialog(
            "Delete ${row.str("name").orEmpty()}?", "You stop hearing from ComicsCache this way.", "Delete", danger = true,
            onConfirm = { scope.act(g, done = "Deleted", after = { load.reload() }) { c.api.json("DELETE", "notifications/${row.long("id")}") } },
            onDismiss = { deleting = null },
        )
    }
}
