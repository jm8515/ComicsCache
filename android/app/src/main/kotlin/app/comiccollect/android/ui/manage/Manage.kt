package app.comiccollect.android.ui.manage

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import app.comiccollect.android.data.ReaderPrefs
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.common.Choice
import app.comiccollect.android.ui.common.ConfirmDialog
import app.comiccollect.android.ui.common.Field
import app.comiccollect.android.ui.common.FormDialog
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Loaded
import app.comiccollect.android.ui.common.LocalConnection
import app.comiccollect.android.ui.common.Note
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.SectionTitle
import app.comiccollect.android.ui.common.act
import app.comiccollect.android.ui.common.arr
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.long
import app.comiccollect.android.ui.common.objOrNull
import app.comiccollect.android.ui.common.rememberDialog
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.common.str
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.Job
import app.comiccollect.core.reading.tabletMode
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** The admin hub: everything the desktop window and web app can change. */
@Composable
fun ManageScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    val sections = listOf(
        "Library" to listOf(
            Triple("Libraries", "Folders, scans and ComicVine matching", "manage/libraries"),
            Triple("Wanted and downloads", "Wanted issues, the download queue and post-processing", "manage/wanted"),
            Triple("Pull list", "This week's releases", "manage/pull"),
            Triple("History", "What was grabbed, downloaded or failed", "manage/history"),
        ),
        "Server" to listOf(
            Triple("Jobs", "Scans, downloads and other work in the background", "manage/jobs"),
            Triple("Settings", "Everything in the desktop window's Settings", "manage/settings"),
            Triple("Download clients", "SABnzbd, qBittorrent and others", "manage/clients"),
            Triple("Indexers", "Newznab, Torznab, RSS and direct downloads", "manage/indexers"),
            Triple("Notifications", "Where to send word of grabs and downloads", "manage/notifications"),
            Triple("Users", "Accounts, admin rights and library access", "manage/users"),
        ),
        "Tools" to listOf(
            Triple("Maintenance", "Backups, duplicates, missing files and repair tools", "manage/maintenance"),
            Triple("Trash", "Files ComicCollect removed, ready to restore", "manage/trash"),
            Triple("Logs", "Recent log lines", "manage/logs"),
        ),
        "You" to listOf(
            Triple("Your account", "Theme, reader, offline books and signing out", "account"),
            Triple("API keys", "Keys for OPDS readers, KOReader and scripts", "manage/apikeys"),
        ),
    )
    Screen(title = "Manage") { padding ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
            item { Label("${c.account.username} on ${c.account.serverUrl}", Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) }
            for ((title, rows) in sections) {
                item(key = title) { SectionTitle(title, Modifier.padding(top = 8.dp)) }
                items(rows, key = { it.third }) { (name, detail, route) ->
                    ItemRow(name, detail, Modifier.clickable { nav.go(route) })
                }
            }
        }
    }
}

// ------------------------------------------------------------------ your account

@Composable
fun AccountScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val theme by g.session.theme.collectAsState(initial = "system")
    val reader by g.session.reader.collectAsState(initial = ReaderPrefs())
    var signOut by remember { mutableStateOf(false) }
    val asTab = nav.controller.currentBackStackEntry?.destination?.route != "account"
    val version = remember {
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull().orEmpty()
    }

    Screen(title = "Your account", onBack = if (asTab) null else ({ nav.back() })) { padding ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
            item {
                Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(c.account.username, style = MaterialTheme.typography.headlineSmall)
                    Label(c.account.serverUrl)
                    if (c.account.isAdmin) Label("Administrator", color = LocalComiDex.current.accentPrimary)
                }
            }
            item { SectionTitle("Look") }
            item {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Choice(
                        "Theme",
                        theme,
                        listOf("system" to "Match the phone (Light or Dark)") + g.themes.map { it.id to it.name },
                        onChange = { id -> scope.launch { g.session.setTheme(id) } },
                    )
                }
            }
            item { SectionTitle("Reader") }
            item {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    fun set(p: ReaderPrefs) = scope.launch { g.session.setReader(p) }
                    Choice("Layout", reader.layout, listOf("paged" to "Pages", "vertical" to "Long strip"), onChange = { set(reader.copy(layout = it)) })
                    Choice(
                        "Direction",
                        reader.direction,
                        listOf("series" to "As the series is set", "ltr" to "Left to right", "rtl" to "Right to left"),
                        onChange = { set(reader.copy(direction = it)) },
                    )
                    Choice("Fit", reader.fit, listOf("screen" to "Whole page", "width" to "Page width"), onChange = { set(reader.copy(fit = it)) })
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Keep the screen on while reading", Modifier.weight(1f))
                        Switch(checked = reader.keepScreenOn, onCheckedChange = { set(reader.copy(keepScreenOn = it)) })
                    }
                    val smallest = LocalConfiguration.current.smallestScreenWidthDp
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Tablet mode")
                            Label("Two pages side by side when the screen is sideways, and books turned page by page")
                        }
                        Switch(
                            checked = tabletMode(reader.tablet, smallest),
                            onCheckedChange = { set(reader.copy(tablet = if (it) "on" else "off")) },
                        )
                    }
                }
            }
            item { SectionTitle("Offline") }
            item {
                Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Your place in books read without a connection is sent to the server when the app opens. You can send it now too.", style = MaterialTheme.typography.bodyMedium)
                    OutlinedButton(onClick = { g.syncOfflineProgress(c); g.say("Sending your reading progress") }) { Text("SYNC READING PROGRESS") }
                }
            }
            item { SectionTitle("Access") }
            item { ItemRow("API keys", "Keys for OPDS readers, KOReader and scripts", Modifier.clickable { nav.go("manage/apikeys") }) }
            item {
                Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Button(
                        onClick = { signOut = true },
                        colors = ButtonDefaults.buttonColors(containerColor = LocalComiDex.current.danger, contentColor = LocalComiDex.current.textOnAccent),
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("SIGN OUT") }
                    if (version.isNotBlank()) Label("ComicCollect for Android $version")
                }
            }
        }
    }

    if (signOut) {
        ConfirmDialog(
            "Sign out?",
            "Books you saved for offline reading stay on this phone and come back when you sign in to this server again.",
            "Sign out",
            onConfirm = { scope.launch { g.signOut() } },
            onDismiss = { signOut = false },
        )
    }
}

// ------------------------------------------------------------------ API keys

private data class ApiKey(val id: Long, val name: String, val prefix: String, val createdAt: String, val lastUsed: String)

private fun Context.copy(label: String, text: String) {
    (getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText(label, text))
}

@Composable
fun ApiKeysScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val load = rememberLoad {
        c.api.json("GET", "me/api-keys").arr.mapNotNull { it.objOrNull }.map { o ->
            ApiKey(o.long("id") ?: 0, o.str("name").orEmpty(), o.str("prefix").orEmpty(), o.str("created_at").orEmpty(), o.str("last_used").orEmpty())
        }
    }
    var creating by remember { mutableStateOf(false) }
    var shown by remember { mutableStateOf<String?>(null) }
    var delete by rememberDialog<ApiKey>()

    Screen(
        title = "API keys",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { creating = true }) { Icon(Icons.Default.Add, contentDescription = "New API key") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { keys ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item { Note("An API key lets an OPDS reader, KOReader or a script use your account without your password. Keep keys private, and delete one you no longer use.") }
                items(keys, key = { it.id }) { k ->
                    ItemRow(
                        k.name.ifBlank { "API key" },
                        listOf(
                            k.prefix.takeIf { it.isNotBlank() }?.let { "Starts $it" },
                            k.createdAt.takeIf { it.isNotBlank() }?.let { "made ${it.take(10)}" },
                            if (k.lastUsed.isBlank()) "never used" else "last used ${k.lastUsed.take(10)}",
                        ).filterNotNull().joinToString(" · "),
                    ) {
                        IconButton(onClick = { delete = k }) { Icon(Icons.Default.Delete, contentDescription = "Delete ${k.name}") }
                    }
                }
            }
        }
    }

    if (creating) {
        FormDialog("New API key", listOf(Field("name", "What it's for", help = "For example: KOReader on my e-reader")), submit = "Create", onDismiss = { creating = false }) { v ->
            scope.launch {
                try {
                    val r = c.api.json("POST", "me/api-keys", body = buildJsonObject { put("name", v["name"].orEmpty().trim().ifEmpty { "API key" }) })
                    shown = (r as? JsonObject)?.str("key")
                    load.reload()
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (e: Exception) {
                    g.say(g.explain(e))
                }
            }
        }
    }
    shown?.let { key ->
        AlertDialog(
            onDismissRequest = { },
            title = { Text("Copy your new key") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("This is the only time the key is shown.")
                    Text(key, fontFamily = FontFamily.Monospace)
                }
            },
            confirmButton = { Button(onClick = { context.copy("ComicCollect API key", key); g.say("Copied the key") }) { Text("COPY") } },
            dismissButton = { TextButton(onClick = { shown = null }) { Text("DONE") } },
        )
    }
    delete?.let { k ->
        ConfirmDialog(
            "Delete ${k.name.ifBlank { "this key" }}?",
            "Anything that uses this key stops working until you give it a new one.",
            "Delete",
            danger = true,
            onConfirm = { scope.act(g, done = "Deleted the key", after = { load.reload() }) { c.api.json("DELETE", "me/api-keys/${k.id}") } },
            onDismiss = { delete = null },
        )
    }
}

// ------------------------------------------------------------------ jobs

@Composable
fun JobsScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { c.api.jobs() }
    // Jobs move quickly, so the list refreshes every two seconds while it's open.
    LaunchedEffect(load) {
        while (true) {
            delay(2000)
            if (!load.loading) load.reload()
        }
    }
    var cancel by rememberDialog<Job>()

    Screen(title = "Jobs", onBack = { nav.back() }) { padding ->
        Loaded(load, Modifier.padding(padding)) { jobs ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                fun section(title: String, list: List<Job>, cancellable: Boolean) {
                    item(key = "h$title") { SectionTitle(title) }
                    if (list.isEmpty()) item(key = "e$title") { Note("Nothing ${title.lowercase()}.") }
                    items(list, key = { "$title${it.id}" }) { j -> JobRow(j, if (cancellable) ({ cancel = j }) else null) }
                }
                section("Running", jobs.running, true)
                section("Queued", jobs.queued, true)
                section("Finished", jobs.finished, false)
            }
        }
    }
    cancel?.let { j ->
        ConfirmDialog("Cancel ${j.title}?", "The job stops where it is. You can start it again later.", "Cancel job",
            onConfirm = { scope.act(g, done = "Cancelled", after = { load.reload() }) { c.api.cancelJob(j.id) } },
            onDismiss = { cancel = null })
    }
}

@Composable
private fun JobRow(j: Job, onCancel: (() -> Unit)?) {
    val dex = LocalComiDex.current
    Column(Modifier.fillMaxWidth()) {
        ItemRow(
            j.title.ifBlank { j.kind },
            listOf(j.status, j.message, if (j.seconds > 0) "${j.seconds / 60}m ${j.seconds % 60}s" else "").filter { it.isNotBlank() }.joinToString(" · "),
        ) {
            if (onCancel != null) IconButton(onClick = onCancel) { Icon(Icons.Default.Close, contentDescription = "Cancel ${j.title}") }
        }
        if (j.progress in 0.001f..0.999f) {
            LinearProgressIndicator(
                progress = { j.progress },
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                color = dex.accentPrimary,
                trackColor = dex.surfaceSunken,
            )
        }
    }
}
