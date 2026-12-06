@file:OptIn(ExperimentalMaterial3Api::class)

package app.comiccollect.android.ui

import app.comiccollect.android.ui.theme.DexButton
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.comiccollect.android.ui.common.ConfirmDialog
import app.comiccollect.android.ui.common.Cover
import app.comiccollect.android.ui.common.Field
import app.comiccollect.android.ui.common.FormDialog
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Loaded
import app.comiccollect.android.ui.common.LocalConnection
import app.comiccollect.android.ui.common.MoreMenu
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.act
import app.comiccollect.android.ui.common.formatBytes
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.rememberLoad
import app.comiccollect.android.ui.reader.ReadSource
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.android.ui.theme.pop
import app.comiccollect.core.api.Book
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Composable
fun BookScreen(id: Long) {
    val c = LocalConnection.current
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    val admin = c.account.isAdmin
    val card = rememberLoad(c, id) { c.api.book(id) }
    val saved = rememberSavedIds(c)
    val downloads by g.downloads.collectAsStateWithLifecycle()

    var editing by remember { mutableStateOf(false) }
    var listing by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }
    var confirmTag by remember { mutableStateOf(false) }
    var confirmConvert by remember { mutableStateOf(false) }

    val b = card.data?.book
    Screen(
        b?.displayTitle ?: "Book",
        onBack = { nav.back() },
        actions = {
            val cur = card.data
            if (cur != null) {
                val items = buildList<Pair<String, () -> Unit>> {
                    if (cur.progress?.completed == true) {
                        add("Mark as unread" to { scope.act(g, "Marked as unread", after = { card.reload() }) { c.api.clearProgress(id) } })
                    } else {
                        add("Mark as read" to {
                            scope.act(g, "Marked as read", after = { card.reload() }) {
                                c.api.saveProgress(id, (cur.book.pageCount - 1).coerceAtLeast(0), completed = true)
                            }
                        })
                    }
                    add("Add to a read list" to { listing = true })
                    if (admin) {
                        add("Edit details" to { editing = true })
                        add("Use as the series cover" to {
                            scope.act(g, "Cover changed") { c.api.patchSeries(cur.book.seriesId, buildJsonObject { put("cover_book_id", id) }) }
                        })
                        val fmt = cur.book.format.lowercase()
                        if (fmt == "cbr") add("Convert to CBZ" to { confirmConvert = true })
                        if (fmt == "cbz" || fmt == "cbr") add("Write ComicInfo into the file" to { confirmTag = true })
                        add("Delete file" to { confirmDelete = true })
                    }
                }
                MoreMenu(items)
            }
        },
    ) { p ->
        Loaded(card, Modifier.padding(p)) { bc ->
            val book = bc.book
            Column(
                Modifier.padding(p).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row {
                    Cover(c.api.bookThumbUrl(book.id).toString(), Modifier.width(140.dp), book.displayTitle, bc.fraction)
                    Spacer(Modifier.width(16.dp))
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        if (bc.seriesName.isNotBlank()) {
                            Text(
                                bc.seriesName.uppercase(),
                                style = MaterialTheme.typography.titleLarge,
                                color = dex.accentPrimary,
                                modifier = Modifier.clickable { nav.series(book.seriesId) },
                            )
                        }
                        Text(book.displayTitle, style = MaterialTheme.typography.titleMedium)
                        Label(listOf(book.format.uppercase(), "${book.pageCount} pages", formatBytes(book.size)).joinToString(" · "))
                        val p0 = bc.progress
                        when {
                            p0?.completed == true -> Label("Read", color = dex.success)
                            p0 != null -> Label("On page ${p0.page + 1} of ${book.pageCount}", color = dex.info)
                        }
                        if (book.missing) Label("File missing on the server", color = dex.danger)
                    }
                }

                val offline = book.id in saved
                val d = downloads[book.id]
                val started = bc.progress != null && bc.progress?.completed != true
                Button(
                    onClick = { nav.read(if (offline) ReadSource.OFFLINE else ReadSource.SERVER, book.id.toString()) },
                    modifier = Modifier.fillMaxWidth().height(52.dp).pop(dex, offset = 3.dp),
                    enabled = !book.missing || offline,
                ) { Text(if (started) "CONTINUE READING" else "READ") }
                when {
                    d != null -> Column {
                        LinearProgressIndicator(progress = { d }, modifier = Modifier.fillMaxWidth(), color = dex.accentPrimary)
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("Saving to this phone, ${(d * 100).toInt()}%", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                            DexButton("CANCEL", onClick = { g.cancelDownload(book.id) }, small = true)
                        }
                    }
                    offline -> OutlinedButton(onClick = { g.removeOffline(c, book.id); g.say("Removed from this phone") }, modifier = Modifier.fillMaxWidth()) {
                        Text("REMOVE FROM THIS PHONE")
                    }
                    !book.missing -> OutlinedButton(onClick = { g.saveForOffline(c, listOf(bc)) }, modifier = Modifier.fillMaxWidth()) {
                        Text("SAVE TO THIS PHONE (${formatBytes(book.size)})")
                    }
                }

                Details(book)
            }
        }
    }

    val cur = card.data
    if (editing && cur != null) EditBookDialog(cur.book, onDismiss = { editing = false }) { patch ->
        scope.act(g, "Saved", after = { card.reload() }) { c.api.patchBook(id, patch) }
    }
    if (listing) AddToReadListDialog(id, onDismiss = { listing = false })
    if (confirmDelete && cur != null) ConfirmDialog(
        "Delete this book?",
        "${cur.book.fileName} goes to the server's trash bin, where you can bring it back from Manage, Trash. If the trash is turned off in Settings, the file is deleted for good.",
        "Delete",
        onConfirm = {
            scope.act(g, after = {
                g.removeOffline(c, id)
                nav.back()
            }) { c.api.deleteBook(id) }
        },
        onDismiss = { confirmDelete = false },
        danger = true,
    )
    if (confirmTag) ConfirmDialog(
        "Write ComicInfo into the file?",
        "This writes the book's details into a ComicInfo.xml inside the file. The pages aren't changed.",
        "Write",
        onConfirm = { scope.act(g) { c.api.tagBook(id) } },
        onDismiss = { confirmTag = false },
    )
    if (confirmConvert) ConfirmDialog(
        "Convert to CBZ?",
        "The server repacks this CBR as a CBZ with the same pages. The old CBR goes to the trash bin.",
        "Convert",
        onConfirm = { scope.act(g, after = { card.reload() }) { c.api.convertBook(id) } },
        onDismiss = { confirmConvert = false },
    )
}

@Composable
private fun Details(b: Book) {
    val dex = LocalComiDex.current
    val rows = listOf(
        "Writers" to b.writers, "Artists" to b.artists, "Publisher" to b.publisher, "Released" to b.releaseDate,
        "Story arc" to b.storyArc, "Genres" to b.genres, "Tags" to b.tags, "ISBN" to b.isbn,
    ).filter { it.second.isNotBlank() }
    for ((k, v) in rows) {
        Column {
            Label(k)
            Text(v, style = MaterialTheme.typography.bodyMedium)
        }
    }
    if (b.summary.isNotBlank()) {
        Column {
            Label("Summary")
            Text(b.summary, style = MaterialTheme.typography.bodyMedium)
        }
    }
    Column {
        Label("File")
        Text(b.path.ifBlank { b.fileName }, style = MaterialTheme.typography.labelSmall, color = dex.textSecondary)
    }
}

@Composable
private fun EditBookDialog(b: Book, onDismiss: () -> Unit, onSave: (JsonObject) -> Unit) {
    val fields = remember(b) {
        listOf(
            Field("number", "Number", value = b.number),
            Field("title", "Title", value = b.title),
            Field("summary", "Summary", "multiline", b.summary),
            Field("release_date", "Release date", value = b.releaseDate, help = "YYYY-MM-DD"),
            Field("writers", "Writers", value = b.writers, help = "Separated by commas"),
            Field("artists", "Artists", value = b.artists, help = "Separated by commas"),
            Field("publisher", "Publisher", value = b.publisher),
            Field("story_arc", "Story arc", value = b.storyArc),
            Field("genres", "Genres", value = b.genres),
            Field("tags", "Tags", value = b.tags),
            Field("age_rating", "Age rating", "number", b.ageRating?.toString().orEmpty()),
            Field("isbn", "ISBN", value = b.isbn),
            Field("is_annual", "Annual", "bool", b.isAnnual.toString()),
            Field("locked", "Lock details", "bool", b.locked.toString(), help = "Scans leave locked details alone"),
        )
    }
    FormDialog("Edit book", fields, onDismiss = onDismiss) { v ->
        onSave(patchFrom(v, numbers = setOf("age_rating"), bools = setOf("is_annual", "locked")))
    }
}

@Composable
fun AddToReadListDialog(bookId: Long, onDismiss: () -> Unit) {
    val c = LocalConnection.current
    val g = graph()
    val scope = rememberCoroutineScope()
    val lists = rememberLoad(c) { c.api.readLists() }
    var naming by remember { mutableStateOf(false) }
    if (naming) {
        FormDialog("New read list", listOf(Field("name", "Name"), Field("summary", "About", "multiline")), submit = "Create", onDismiss = onDismiss) { v ->
            val name = v["name"].orEmpty().trim()
            if (name.isNotEmpty()) scope.act(g, "Added to $name") {
                c.api.createReadList(name, v["summary"].orEmpty())
                val list = c.api.readLists().lastOrNull { it.name == name } ?: error("The read list was made, but couldn't be found")
                c.api.addToReadList(list.id, bookId)
            }
        }
        return
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Add to a read list") },
        text = {
            Loaded(lists, Modifier.height(160.dp)) { all ->
                LazyColumn(Modifier.heightIn(max = 400.dp)) {
                    items(all, key = { it.id }) { rl ->
                        ItemRow(rl.name, "${rl.bookCount} books", Modifier.clickable {
                            onDismiss()
                            scope.act(g, "Added to ${rl.name}") { c.api.addToReadList(rl.id, bookId) }
                        })
                    }
                    item { DexButton("NEW READ LIST", onClick = { naming = true }, small = true) }
                }
            }
        },
        confirmButton = {},
        dismissButton = { DexButton("CANCEL", onClick = onDismiss) },
    )
}
