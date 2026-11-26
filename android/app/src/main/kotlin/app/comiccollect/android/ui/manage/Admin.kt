package app.comiccollect.android.ui.manage

import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import app.comiccollect.android.AppGraph
import app.comiccollect.android.Connection
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.common.ConfirmDialog
import app.comiccollect.android.ui.common.Field
import app.comiccollect.android.ui.common.FieldEditor
import app.comiccollect.android.ui.common.FormDialog
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Loaded
import app.comiccollect.android.ui.common.LocalConnection
import app.comiccollect.android.ui.common.MoreMenu
import app.comiccollect.android.ui.common.Note
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.SectionTitle
import app.comiccollect.android.ui.common.act
import app.comiccollect.android.ui.common.arr
import app.comiccollect.android.ui.common.bool
import app.comiccollect.android.ui.common.formatBytes
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.long
import app.comiccollect.android.ui.common.objOrNull
import app.comiccollect.android.ui.common.rememberDialog
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.common.str
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.api.ComicCollectApi
import app.comiccollect.core.api.Library
import app.comiccollect.core.api.SettingsField
import app.comiccollect.core.api.User
import app.comiccollect.core.api.changedSettings
import app.comiccollect.core.api.formChoices
import app.comiccollect.core.api.formHelp
import app.comiccollect.core.api.formValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody

// ------------------------------------------------------------------ shared pieces

/** A schema field as a form field, filled with the current value. */
internal fun SettingsField.asField(current: JsonElement?) = Field(
    key = key,
    label = label,
    kind = when (kind) {
        "bool", "secret", "number", "select" -> kind
        else -> "text"
    },
    value = formValue(current),
    help = formHelp(current),
    options = formChoices,
)

/** Says which numbers couldn't be read, or returns true when the changes can be sent. */
internal fun AppGraph.checkNumbers(invalid: List<String>): Boolean {
    if (invalid.isEmpty()) return true
    say("${invalid.joinToString(", ")} needs a number")
    return false
}

/** Picks one of several kinds (a download client, a notification service). */
@Composable
internal fun PickDialog(title: String, options: List<Pair<String, String>>, onDismiss: () -> Unit, onPick: (String) -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            LazyColumn(Modifier.heightIn(max = 420.dp)) {
                items(options, key = { it.first }) { (value, label) ->
                    Text(
                        label,
                        style = MaterialTheme.typography.bodyLarge,
                        modifier = Modifier.fillMaxWidth().clickable { onDismiss(); onPick(value) }.padding(vertical = 12.dp),
                    )
                }
            }
        },
        confirmButton = {},
        dismissButton = { TextButton(onClick = onDismiss) { Text("CANCEL") } },
    )
}

/** Copies a server download (a backup, an export) into a file the person chose. */
internal suspend fun Connection.saveTo(context: Context, uri: Uri, path: String) = withContext(Dispatchers.IO) {
    api.raw("GET", path).use { r ->
        val body = r.body ?: error("The server sent nothing")
        context.contentResolver.openOutputStream(uri)?.use { out -> body.byteStream().copyTo(out) } ?: error("Couldn't write to that file")
    }
}

// ------------------------------------------------------------------ libraries

private class LibrariesData(val libraries: List<Library>, val fields: List<SettingsField>)

@Composable
fun LibrariesScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { LibrariesData(c.api.libraries(), c.api.settingsSchema().libraryFields) }
    var adding by remember { mutableStateOf(false) }
    var editing by rememberDialog<Library>()
    var settingsOf by rememberDialog<Library>()
    var deleting by rememberDialog<Library>()

    Screen(
        title = "Libraries",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { adding = true }) { Icon(Icons.Default.Add, contentDescription = "Add a library") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                if (data.libraries.isEmpty()) item { Note("No libraries yet. Add the folder your comics are in, on the computer running ComicCollect.") }
                items(data.libraries, key = { it.id }) { lib ->
                    ItemRow(
                        lib.name,
                        listOfNotNull(lib.rootPath, lib.lastScan?.let { "Last scanned ${it.take(16).replace('T', ' ')}" } ?: "Not scanned yet").joinToString(" · "),
                    ) {
                        MoreMenu(
                            listOf(
                                "Scan now" to { scope.act(g) { c.api.json("POST", "libraries/${lib.id}/scan") } },
                                "Match with ComicVine" to { scope.act(g) { c.api.json("POST", "libraries/${lib.id}/match") } },
                                "Match and want missing issues" to {
                                    scope.act(g) { c.api.json("POST", "libraries/${lib.id}/match", mapOf("want_missing" to "true")) }
                                },
                                "Read ISBN barcodes" to { scope.act(g) { c.api.json("POST", "libraries/${lib.id}/isbn") } },
                                "Edit name and folder" to { editing = lib },
                                "Library settings" to { settingsOf = lib },
                                "Delete" to { deleting = lib },
                            ),
                            description = "More for ${lib.name}",
                        )
                    }
                }
            }
        }
    }

    if (adding) {
        FormDialog(
            "Add a library",
            listOf(
                Field("name", "Name", help = "For example: Comics"),
                Field("root_path", "Folder", help = "A folder path on the computer running ComicCollect. It's scanned once added."),
            ),
            submit = "Add",
            onDismiss = { adding = false },
        ) { v ->
            scope.act(g, done = "Added. Scanning it now.", after = { load.reload() }) {
                c.api.json("POST", "libraries", body = buildJsonObject {
                    put("name", v["name"].orEmpty().trim())
                    put("root_path", v["root_path"].orEmpty().trim())
                })
            }
        }
    }
    editing?.let { lib ->
        FormDialog(
            "Edit ${lib.name}",
            listOf(Field("name", "Name", value = lib.name), Field("root_path", "Folder", value = lib.rootPath, help = "Changing the folder doesn't move any files.")),
            onDismiss = { editing = null },
        ) { v ->
            scope.act(g, done = "Saved", after = { load.reload() }) {
                c.api.json("PATCH", "libraries/${lib.id}", body = buildJsonObject {
                    put("name", v["name"].orEmpty().trim())
                    put("root_path", v["root_path"].orEmpty().trim())
                })
            }
        }
    }
    settingsOf?.let { lib ->
        val fields = load.data?.fields.orEmpty()
        val start = remember(lib, fields) { fields.associate { it.key to it.formValue(lib.settings[it.key]) } }
        FormDialog(
            "${lib.name} settings",
            fields.map { it.asField(lib.settings[it.key]) },
            onDismiss = { settingsOf = null },
        ) { v ->
            val changes = changedSettings(fields, start, v)
            if (g.checkNumbers(changes.invalid) && changes.values.isNotEmpty()) {
                // The server replaces a library's settings as a whole, so the changes go on top of what's there.
                val merged = JsonObject(lib.settings + changes.values)
                scope.act(g, done = "Saved", after = { load.reload() }) {
                    c.api.json("PATCH", "libraries/${lib.id}", body = buildJsonObject { put("settings", merged) })
                }
            }
        }
    }
    deleting?.let { lib ->
        ConfirmDialog(
            "Delete ${lib.name}?",
            "The library and its books leave ComicCollect, with their reading progress. The files in ${lib.rootPath} aren't touched.",
            "Delete",
            danger = true,
            onConfirm = { scope.act(g, done = "Deleted ${lib.name}", after = { load.reload() }) { c.api.json("DELETE", "libraries/${lib.id}") } },
            onDismiss = { deleting = null },
        )
    }
}

// ------------------------------------------------------------------ users

private class UsersData(val users: List<User>, val libraries: List<Library>)

@Composable
fun UsersScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad {
        val users = c.api.json("GET", "users").arr.map { ComicCollectApi.JSON.decodeFromJsonElement(User.serializer(), it) }
        UsersData(users, c.api.libraries())
    }
    var adding by remember { mutableStateOf(false) }
    var editing by rememberDialog<User>()
    var deleting by rememberDialog<User>()

    Screen(
        title = "Users",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { adding = true }) { Icon(Icons.Default.Add, contentDescription = "Add a user") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                items(data.users, key = { it.id }) { u ->
                    val access = when {
                        u.isAdmin -> "Administrator"
                        u.allLibraries -> "All libraries"
                        else -> data.libraries.filter { it.id in u.libraryIds }.joinToString(", ") { it.name }.ifBlank { "No libraries" }
                    }
                    ItemRow(
                        u.username,
                        listOfNotNull(access, u.email.takeIf { it.isNotBlank() }, u.ageRatingMax?.let { "Ages up to $it" }).joinToString(" · "),
                        Modifier.clickable { editing = u },
                    ) {
                        if (u.username != c.account.username) {
                            MoreMenu(listOf("Edit" to { editing = u }, "Delete" to { deleting = u }), description = "More for ${u.username}")
                        }
                    }
                }
            }
        }
    }

    if (adding) {
        FormDialog(
            "Add a user",
            listOf(
                Field("username", "User name"),
                Field("password", "Password", kind = "secret"),
                Field("is_admin", "Administrator", kind = "bool", value = "false", help = "Can change settings, libraries and other users"),
            ),
            submit = "Add",
            onDismiss = { adding = false },
        ) { v ->
            scope.act(g, done = "Added ${v["username"].orEmpty().trim()}", after = { load.reload() }) {
                c.api.json("POST", "users", body = buildJsonObject {
                    put("username", v["username"].orEmpty().trim())
                    put("password", v["password"].orEmpty())
                    put("is_admin", v["is_admin"] == "true")
                })
            }
        }
    }
    editing?.let { u ->
        UserDialog(u, load.data?.libraries.orEmpty(), isYou = u.username == c.account.username, onDismiss = { editing = null }) { body ->
            scope.act(g, done = "Saved", after = { load.reload() }) { c.api.json("PATCH", "users/${u.id}", body = body) }
        }
    }
    deleting?.let { u ->
        ConfirmDialog(
            "Delete ${u.username}?",
            "Their account, reading progress and API keys are removed. Books and files aren't touched.",
            "Delete",
            danger = true,
            onConfirm = { scope.act(g, done = "Deleted ${u.username}", after = { load.reload() }) { c.api.json("DELETE", "users/${u.id}") } },
            onDismiss = { deleting = null },
        )
    }
}

@Composable
private fun UserDialog(u: User, libraries: List<Library>, isYou: Boolean, onDismiss: () -> Unit, onSave: (JsonObject) -> Unit) {
    var admin by remember { mutableStateOf(u.isAdmin) }
    var all by remember { mutableStateOf(u.allLibraries) }
    val chosen = remember { mutableStateListOf<Long>().apply { addAll(u.libraryIds) } }
    var email by remember { mutableStateOf(u.email) }
    var age by remember { mutableStateOf(u.ageRatingMax?.toString().orEmpty()) }
    var allow by remember { mutableStateOf(u.labelsAllow) }
    var exclude by remember { mutableStateOf(u.labelsExclude) }
    var password by remember { mutableStateOf("") }
    val g = graph()

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Edit ${u.username}") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Administrator", Modifier.weight(1f))
                    // You can't take away your own admin rights here, so you can't lock yourself out.
                    Switch(checked = admin, onCheckedChange = { admin = it }, enabled = !isYou)
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Sees every library", Modifier.weight(1f))
                    Switch(checked = all, onCheckedChange = { all = it })
                }
                if (!all) {
                    for (lib in libraries) {
                        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().clickable {
                            if (lib.id in chosen) chosen.remove(lib.id) else chosen.add(lib.id)
                        }) {
                            Checkbox(checked = lib.id in chosen, onCheckedChange = { on -> if (on) chosen.add(lib.id) else chosen.remove(lib.id) })
                            Text(lib.name)
                        }
                    }
                }
                OutlinedTextField(email, { email = it }, label = { Text("Email") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(
                    age, { age = it.filter(Char::isDigit) },
                    label = { Text("Highest age rating") },
                    supportingText = { Text("Leave empty for no limit") },
                    singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(allow, { allow = it }, label = { Text("Only show these labels") }, supportingText = { Text("Separate with commas. Empty shows everything.") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(exclude, { exclude = it }, label = { Text("Hide these labels") }, supportingText = { Text("Separate with commas") }, modifier = Modifier.fillMaxWidth())
                OutlinedTextField(
                    password, { password = it },
                    label = { Text("New password") },
                    supportingText = { Text("Leave empty to keep the current one") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(onClick = {
                if (!all && chosen.isEmpty() && !admin) {
                    g.say("Pick at least one library, or let them see every library")
                    return@Button
                }
                onDismiss()
                onSave(buildJsonObject {
                    if (!isYou) put("is_admin", admin)
                    put("all_libraries", all)
                    put("library_ids", JsonArray(chosen.map { JsonPrimitive(it) }))
                    put("email", email.trim())
                    put("age_rating_max", age.toLongOrNull()?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("labels_allow", allow.trim())
                    put("labels_exclude", exclude.trim())
                    if (password.isNotEmpty()) put("password", password)
                })
            }) { Text("SAVE") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("CANCEL") } },
    )
}

// ------------------------------------------------------------------ settings

@Composable
fun SettingsScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    val load = rememberLoad { c.api.settingsSchema() }
    Screen(title = "Settings", onBack = { nav.back() }) { padding ->
        Loaded(load, Modifier.padding(padding)) { schema ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item { Note("The same settings as the desktop window. Download clients, indexers and notifications have their own pages under Manage.") }
                items(schema.groups, key = { it.id }) { group ->
                    ItemRow(
                        group.title,
                        group.fields.take(4).joinToString(", ") { it.label } + if (group.fields.size > 4) "…" else "",
                        Modifier.clickable { nav.go("manage/settings/${group.id}") },
                    )
                }
            }
        }
    }
}

private class GroupData(val title: String, val note: String?, val fields: List<SettingsField>, val values: JsonObject)

@Composable
fun SettingsGroupScreen(group: String) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad(group) {
        val schema = c.api.settingsSchema()
        val grp = schema.groups.firstOrNull { it.id == group } ?: error("That settings page wasn't found")
        GroupData(grp.title, grp.note, grp.fields, c.api.settings())
    }
    var saving by remember { mutableStateOf(false) }

    Screen(title = load.data?.title ?: "Settings", onBack = { nav.back() }) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            val start = remember(data) { data.fields.associate { it.key to it.formValue(data.values[it.key]) } }
            val values = remember(data) { mutableStateMapOf<String, String>().apply { putAll(start) } }
            val changes = changedSettings(data.fields, start, values)
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 8.dp, bottom = 32.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                data.note?.takeIf { it.isNotBlank() }?.let { n -> item { Text(n, style = MaterialTheme.typography.bodyMedium, color = LocalComiDex.current.textSecondary) } }
                items(data.fields, key = { it.key }) { f ->
                    FieldEditor(f.asField(data.values[f.key]), values[f.key].orEmpty()) { values[f.key] = it }
                }
                item {
                    Button(
                        enabled = !saving && (changes.values.isNotEmpty() || changes.invalid.isNotEmpty()),
                        onClick = {
                            if (!g.checkNumbers(changes.invalid)) return@Button
                            saving = true
                            scope.launch {
                                try {
                                    c.api.patchSettings(changes.values)
                                    g.say("Saved")
                                    load.reload()
                                } catch (e: CancellationException) {
                                    throw e
                                } catch (e: Exception) {
                                    g.say(g.explain(e))
                                } finally {
                                    saving = false
                                }
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text(if (saving) "SAVING" else "SAVE CHANGES") }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ maintenance

private class MaintenanceData(val system: JsonObject, val modeOn: Boolean, val backups: List<JsonObject>)

private data class Tool(val action: String, val title: String, val detail: String, val confirm: String? = null)

private val tools = listOf(
    Tool("update-check", "Check for updates", "Asks whether a newer ComicCollect is out"),
    Tool("thumbnails", "Rebuild thumbnails", "Makes every cover picture again"),
    Tool("hash-pages", "Fingerprint pages", "Needed to find pages repeated across books"),
    Tool("reindex", "Rebuild the search index", "Fixes search results that look wrong"),
    Tool(
        "convert-cbr", "Convert CBR files to CBZ", "Rewrites RAR comics as ZIP",
        confirm = "This rewrites CBR files in your libraries as CBZ. It only runs when file changes are allowed in Settings, Safety.",
    ),
    Tool(
        "fix-extensions", "Fix wrong file extensions", "Renames files whose extension doesn't match what's inside",
        confirm = "This renames files in your libraries. It only runs when file changes are allowed in Settings, Safety.",
    ),
)

@Composable
fun MaintenanceScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val load = rememberLoad {
        MaintenanceData(
            c.api.json("GET", "maintenance/system").objOrNull ?: JsonObject(emptyMap()),
            c.api.settings().bool("maintenance_mode") ?: false,
            c.api.json("GET", "maintenance/backups").arr.mapNotNull { it.objOrNull },
        )
    }
    var confirmTool by rememberDialog<Tool>()
    var restore by rememberDialog<String>()
    var importing by rememberDialog<Uri>()
    var showMissing by remember { mutableStateOf(false) }
    var showDupeFiles by remember { mutableStateOf(false) }
    var showDupePages by remember { mutableStateOf(false) }

    // One "save as" picker serves the backup, the export and the diagnostics download.
    var pendingDownload by remember { mutableStateOf<String?>(null) }
    val saveAs = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val path = pendingDownload
        pendingDownload = null
        if (uri != null && path != null) {
            g.say("Downloading")
            scope.act(g, done = "Saved") { c.saveTo(context, uri, path) }
        }
    }
    fun download(path: String, name: String) {
        pendingDownload = path
        saveAs.launch(name)
    }
    val pickImport = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) importing = uri }

    Screen(
        title = "Maintenance",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { load.reload() }) { Icon(Icons.Default.Refresh, contentDescription = "Refresh") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { data ->
            val s = data.system
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 32.dp)) {
                item { SectionTitle("Server") }
                item {
                    Column(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text("ComicCollect ${s.str("version").orEmpty()} on ${s.str("os").orEmpty()} ${s.str("arch").orEmpty()}", style = MaterialTheme.typography.bodyLarge)
                        Label(
                            listOf(
                                "${s.long("books") ?: 0} books in ${s.long("series") ?: 0} series",
                                "${s.long("watched_series") ?: 0} watched",
                                "${s.long("wanted_issues") ?: 0} wanted",
                                "database ${formatBytes(s.long("database_bytes") ?: 0)}",
                            ).joinToString(" · "),
                        )
                        val unreachable = s["libraries_reachable"]?.arr?.count { (it as? JsonPrimitive)?.content == "false" } ?: 0
                        if (unreachable > 0) Label("$unreachable library folders can't be reached right now", color = LocalComiDex.current.warning)
                    }
                }
                item {
                    Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Text("Maintenance mode", style = MaterialTheme.typography.titleSmall)
                            Label("Stops all background work, and turning it on cancels running jobs")
                        }
                        Switch(checked = data.modeOn, onCheckedChange = { on ->
                            scope.act(g, done = if (on) "Maintenance mode is on" else "Maintenance mode is off", after = { load.reload() }) {
                                c.api.json("POST", "maintenance/mode", body = buildJsonObject { put("on", on) })
                            }
                        })
                    }
                }
                item { SectionTitle("Tools") }
                items(tools, key = { it.action }) { t ->
                    ItemRow(t.title, t.detail, Modifier.clickable {
                        if (t.confirm != null) confirmTool = t else scope.act(g) { c.api.json("POST", "maintenance/action/${t.action}") }
                    })
                }
                item { SectionTitle("Find problems") }
                item { ItemRow("Missing files", "Books whose file is no longer on disk", Modifier.clickable { showMissing = true }) }
                item { ItemRow("Duplicate files", "Identical files in more than one place", Modifier.clickable { showDupeFiles = true }) }
                item { ItemRow("Repeated pages", "Pages, like scanner credits, found in many books", Modifier.clickable { showDupePages = true }) }
                item { SectionTitle("Backups") }
                item { ItemRow("Back up now", "Saves a copy of the database in the server's backups folder", Modifier.clickable { scope.act(g, after = { load.reload() }) { c.api.json("POST", "maintenance/backup") } }) }
                item { ItemRow("Download a backup", "Saves a copy of the database to this phone", Modifier.clickable { download("maintenance/backup", "comiccollect-backup.db") }) }
                item { ItemRow("Export as JSON", "Your library, progress and lists in a readable file", Modifier.clickable { download("maintenance/export", "comiccollect-export.json") }) }
                item { ItemRow("Import a JSON export", "Adds what's in an export from ComicCollect", Modifier.clickable { pickImport.launch(arrayOf("application/json", "*/*")) }) }
                item { ItemRow("Diagnostics", "A zip of settings, system details and logs with secrets removed, for a bug report", Modifier.clickable { download("maintenance/diagnostics", "comiccollect-diagnostics.zip") }) }
                if (data.backups.isNotEmpty()) {
                    item { SectionTitle("Saved backups") }
                    items(data.backups, key = { it.str("name").orEmpty() }) { b ->
                        val name = b.str("name").orEmpty()
                        ItemRow(name, listOfNotNull(b.long("size")?.let(::formatBytes), b.str("modified")?.take(16)?.replace('T', ' ')).joinToString(" · ")) {
                            TextButton(onClick = { restore = name }) { Text("RESTORE") }
                        }
                    }
                }
            }
        }
    }

    confirmTool?.let { t ->
        ConfirmDialog(t.title + "?", t.confirm.orEmpty(), "Start", danger = true,
            onConfirm = { scope.act(g) { c.api.json("POST", "maintenance/action/${t.action}", mapOf("confirm" to "true")) } },
            onDismiss = { confirmTool = null })
    }
    restore?.let { name ->
        ConfirmDialog(
            "Restore $name?",
            "The whole database is replaced with this backup the next time ComicCollect starts. Anything changed since the backup is lost.",
            "Restore",
            danger = true,
            onConfirm = { scope.act(g) { c.api.json("POST", "maintenance/backups/$name/restore", mapOf("confirm" to "true")) } },
            onDismiss = { restore = null },
        )
    }
    importing?.let { uri ->
        ConfirmDialog(
            "Import this export?",
            "What's in the file is added to this server: libraries, reading progress, collections and read lists.",
            "Import",
            onConfirm = {
                scope.act(g) {
                    val bytes = withContext(Dispatchers.IO) {
                        context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: error("Couldn't read that file")
                    }
                    val reply = withContext(Dispatchers.IO) {
                        c.api.raw("POST", "maintenance/import", body = bytes.toRequestBody("application/json".toMediaType())).use { it.body?.string().orEmpty() }
                    }
                    runCatching { ComicCollectApi.JSON.parseToJsonElement(reply) }.getOrNull()
                }
            },
            onDismiss = { importing = null },
        )
    }
    if (showMissing) MissingDialog { showMissing = false }
    if (showDupeFiles) DuplicateFilesDialog { showDupeFiles = false }
    if (showDupePages) RepeatedPagesDialog { showDupePages = false }
}

@Composable
private fun MissingDialog(onDismiss: () -> Unit) {
    val c = LocalConnection.current
    val load = rememberLoad { c.api.json("GET", "maintenance/missing").arr.mapNotNull { it.objOrNull } }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Missing files") },
        text = {
            Loaded(load, Modifier.heightIn(max = 200.dp)) { rows ->
                if (rows.isEmpty()) Text("Every book's file is where ComicCollect expects it.")
                else LazyColumn(Modifier.heightIn(max = 420.dp)) {
                    item { Text("${rows.size} books point at files that aren't there. A library scan removes them, or finds them if they moved.", Modifier.padding(bottom = 8.dp)) }
                    items(rows, key = { it.long("id") ?: 0L }) { r -> Text(r.str("path").orEmpty(), style = MaterialTheme.typography.bodySmall, modifier = Modifier.padding(vertical = 4.dp)) }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("CLOSE") } },
    )
}

@Composable
private fun DuplicateFilesDialog(onDismiss: () -> Unit) {
    val c = LocalConnection.current
    val g = graph()
    val scope = rememberCoroutineScope()
    val load = rememberLoad { c.api.json("GET", "maintenance/duplicates/files").objOrNull ?: JsonObject(emptyMap()) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Duplicate files") },
        text = {
            Loaded(load, Modifier.heightIn(max = 200.dp)) { o ->
                val groups = o["groups"]?.arr?.mapNotNull { it.objOrNull }.orEmpty()
                val finished = o.str("finished_at")
                LazyColumn(Modifier.heightIn(max = 420.dp)) {
                    item {
                        Text(
                            when {
                                finished == null -> "No search has run yet. Start one; it runs in the background."
                                groups.isEmpty() -> "No identical files were found (searched ${finished.take(16).replace('T', ' ')})."
                                else -> "${groups.size} sets of identical files (searched ${finished.take(16).replace('T', ' ')}). Remove the extra copies from each book's page."
                            },
                            Modifier.padding(bottom = 8.dp),
                        )
                    }
                    items(groups, key = { it.str("hash").orEmpty() }) { grp ->
                        Column(Modifier.padding(vertical = 6.dp)) {
                            Label(formatBytes(grp.long("size") ?: 0))
                            grp["paths"]?.arr?.forEach { p -> Text((p as? JsonPrimitive)?.content.orEmpty(), style = MaterialTheme.typography.bodySmall) }
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = { scope.act(g, after = onDismiss) { c.api.json("POST", "maintenance/duplicates/files") } }) { Text("SEARCH AGAIN") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("CLOSE") } },
    )
}

@Composable
private fun RepeatedPagesDialog(onDismiss: () -> Unit) {
    val c = LocalConnection.current
    val g = graph()
    val scope = rememberCoroutineScope()
    val load = rememberLoad { c.api.json("GET", "maintenance/duplicates/pages", mapOf("min_books" to 3)).arr.mapNotNull { it.objOrNull } }
    var remove by rememberDialog<JsonObject>()
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Repeated pages") },
        text = {
            Loaded(load, Modifier.heightIn(max = 200.dp)) { rows ->
                LazyColumn(Modifier.heightIn(max = 460.dp)) {
                    item {
                        Text(
                            if (rows.isEmpty()) "No page appears in three or more books. Run Fingerprint pages first if you haven't."
                            else "Pages found in three or more books. Removing one takes it out of every book that has it.",
                            Modifier.padding(bottom = 8.dp),
                        )
                    }
                    items(rows, key = { it.str("hash").orEmpty() }) { r ->
                        val book = r.long("example_book_id")
                        val page = r.long("example_page")
                        Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                            if (book != null && page != null) {
                                app.comiccollect.android.ui.common.Cover(c.api.pageUrl(book, page.toInt()).toString(), Modifier.weight(0.3f))
                            }
                            Column(Modifier.weight(0.7f).padding(start = 12.dp)) {
                                Text("In ${r.long("books") ?: 0} books", style = MaterialTheme.typography.bodyLarge)
                                Label(formatBytes(r.long("size") ?: 0))
                                TextButton(onClick = { remove = r }) { Text("REMOVE EVERYWHERE") }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onDismiss) { Text("CLOSE") } },
    )
    remove?.let { r ->
        ConfirmDialog(
            "Remove this page from ${r.long("books") ?: 0} books?",
            "Each book's file is rewritten without it. Books go to the trash first when the trash is on in Settings, Safety. This only runs when file changes are allowed there too.",
            "Remove",
            danger = true,
            onConfirm = {
                scope.act(g, after = { load.reload() }) {
                    c.api.json("POST", "maintenance/duplicates/pages/${r.str("hash")}/remove", mapOf("confirm" to "true"))
                }
            },
            onDismiss = { remove = null },
        )
    }
}

// ------------------------------------------------------------------ trash

@Composable
fun TrashScreen() {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val scope = rememberCoroutineScope()
    val load = rememberLoad { c.api.json("GET", "maintenance/trash").arr.mapNotNull { it.objOrNull } }
    var emptying by remember { mutableStateOf(false) }

    Screen(title = "Trash", onBack = { nav.back() }) { padding ->
        Loaded(load, Modifier.padding(padding)) { rows ->
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item {
                    Note(
                        if (rows.isEmpty()) "The trash is empty."
                        else "${rows.size} files, ${formatBytes(rows.sumOf { it.long("size") ?: 0 })}. Restoring puts a file back where it was.",
                    )
                }
                items(rows, key = { it.long("id") ?: 0L }) { t ->
                    val path = t.str("original_path").orEmpty()
                    ItemRow(
                        path.substringAfterLast('/').substringAfterLast('\\'),
                        listOfNotNull(path, t.long("size")?.let(::formatBytes), t.str("deleted_at")?.take(16)?.replace('T', ' ')).joinToString(" · "),
                    ) {
                        TextButton(onClick = { scope.act(g, after = { load.reload() }) { c.api.json("POST", "maintenance/trash/${t.long("id")}/restore") } }) { Text("RESTORE") }
                    }
                }
                if (rows.isNotEmpty()) {
                    item {
                        OutlinedButton(onClick = { emptying = true }, modifier = Modifier.fillMaxWidth().padding(16.dp)) { Text("EMPTY THE TRASH") }
                    }
                }
            }
        }
    }
    if (emptying) {
        val count = load.data?.size ?: 0
        ConfirmDialog(
            "Delete $count files for good?",
            "Emptying the trash permanently deletes these files from the server's disk. This can't be undone.",
            "Delete for good",
            danger = true,
            onConfirm = { scope.act(g, after = { load.reload() }) { c.api.json("POST", "maintenance/trash/empty", mapOf("confirm" to "true")) } },
            onDismiss = { emptying = false },
        )
    }
}

// ------------------------------------------------------------------ logs

@Composable
fun LogsScreen() {
    val c = LocalConnection.current
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val load = rememberLoad { c.api.json("GET", "maintenance/logs", mapOf("limit" to 400)).arr.mapNotNull { it.objOrNull } }
    var problemsOnly by remember { mutableStateOf(false) }

    Screen(
        title = "Logs",
        onBack = { nav.back() },
        actions = { IconButton(onClick = { load.reload() }) { Icon(Icons.Default.Refresh, contentDescription = "Refresh") } },
    ) { padding ->
        Loaded(load, Modifier.padding(padding)) { rows ->
            val shown = if (problemsOnly) rows.filter { it.str("level").orEmpty().uppercase() in setOf("WARN", "WARNING", "ERROR") } else rows
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
                item {
                    Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        FilterChip(selected = !problemsOnly, onClick = { problemsOnly = false }, label = { Text("Everything") })
                        FilterChip(selected = problemsOnly, onClick = { problemsOnly = true }, label = { Text("Warnings and errors") })
                    }
                }
                if (shown.isEmpty()) item { Note("Nothing to show.") }
                items(shown) { l ->
                    val level = l.str("level").orEmpty().uppercase()
                    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
                        Label(
                            "${l.str("time").orEmpty().take(19).replace('T', ' ')}  $level  ${l.str("target").orEmpty()}",
                            color = when (level) {
                                "ERROR" -> dex.danger
                                "WARN", "WARNING" -> dex.warning
                                else -> dex.textMuted
                            },
                        )
                        Text(l.str("message").orEmpty(), style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
                    }
                }
            }
        }
    }
}
