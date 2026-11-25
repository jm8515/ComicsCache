package app.comiccollect.android.ui.phone

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.comiccollect.android.Connection
import app.comiccollect.android.data.PhoneFile
import app.comiccollect.android.ui.LocalNav
import app.comiccollect.android.ui.common.AppIcons
import app.comiccollect.android.ui.common.ConfirmDialog
import app.comiccollect.android.ui.common.Cover
import app.comiccollect.android.ui.common.ItemRow
import app.comiccollect.android.ui.common.Label
import app.comiccollect.android.ui.common.Note
import app.comiccollect.android.ui.common.Screen
import app.comiccollect.android.ui.common.SectionTitle
import app.comiccollect.android.ui.common.formatBytes
import app.comiccollect.android.ui.common.graph
import app.comiccollect.android.ui.common.rememberDialog
import app.comiccollect.android.ui.reader.ReadSource
import app.comiccollect.android.ui.theme.LocalComiDex
import app.comiccollect.core.offline.OfflineBook
import app.comiccollect.core.offline.PendingProgress
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private class PhoneLists(
    val saved: List<OfflineBook> = emptyList(),
    val savedBytes: Long = 0,
    val files: List<PhoneFile> = emptyList(),
    val progress: Map<String, PendingProgress> = emptyMap(),
)

/**
 * Books on the phone: copies saved from the server for offline reading (when signed in), and
 * files opened from the phone itself. [c] is null when nobody is signed in.
 */
@Composable
fun PhoneScreen(c: Connection?) {
    val g = graph()
    val nav = LocalNav.current
    val dex = LocalComiDex.current
    val scope = rememberCoroutineScope()
    var version by remember { mutableIntStateOf(0) }
    val offlineChanged by g.offlineChanged.collectAsState()
    val lists by produceState(PhoneLists(), c, version, offlineChanged) {
        value = withContext(Dispatchers.IO) {
            val saved = c?.offline?.list().orEmpty().sortedByDescending { it.savedAt }
            PhoneLists(saved, saved.sumOf { it.bytes }, g.phone.list(), g.phone.progress())
        }
    }
    var removeSaved by rememberDialog<OfflineBook>()
    var removeFile by rememberDialog<PhoneFile>()

    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isEmpty()) return@rememberLauncherForActivityResult
        scope.launch {
            val added = mutableListOf<PhoneFile>()
            for (uri in uris) {
                try {
                    added += g.phone.import(uri)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    g.say(g.explain(e))
                }
            }
            version++
            when {
                added.size == 1 -> nav.read(ReadSource.PHONE, added.single().name)
                added.size > 1 -> g.say("Added ${added.size} files")
            }
        }
    }
    // Comic files often have no proper type on Android, so every file is offered and checked on import.
    val addFile = { pick.launch(arrayOf("*/*")) }

    Screen(
        title = "On this phone",
        onBack = if (c == null) ({ nav.back() }) else null,
        actions = { IconButton(onClick = addFile) { Icon(AppIcons.Upload, contentDescription = "Add a file from this phone") } },
    ) { padding ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = padding.calculateTopPadding(), bottom = 24.dp)) {
            if (c != null) {
                item {
                    SectionTitle("Saved from your server")
                    Note(
                        if (lists.saved.isEmpty()) "Books you save for offline reading show up here. Use the download button on a book or a series."
                        else "${lists.saved.size} books, ${formatBytes(lists.savedBytes)}. Reading here syncs your place when the server is back.",
                    )
                }
                items(lists.saved, key = { "s${it.card.book.id}" }) { b ->
                    val cover = c.offline.cover(b.card.book.id).takeIf { it.isFile }?.toURI()?.toString()
                    ItemRow(
                        title = b.card.seriesName.ifBlank { b.card.book.displayTitle },
                        detail = listOfNotNull(
                            b.card.book.displayTitle.takeIf { b.card.seriesName.isNotBlank() },
                            formatBytes(b.bytes),
                        ).joinToString(" · "),
                        modifier = Modifier.clickable { nav.read(ReadSource.OFFLINE, b.card.book.id.toString()) },
                        leading = { Cover(cover, Modifier.fillMaxWidth()) },
                    ) {
                        IconButton(onClick = { removeSaved = b }) { Icon(Icons.Default.Delete, contentDescription = "Remove from this phone") }
                    }
                }
            }
            item {
                SectionTitle("Files from this phone")
                Note(
                    if (lists.files.isEmpty()) "Open a CBZ, CBR, PDF, EPUB or MOBI file from your phone to read it here, even without a server."
                    else "Your place in these is kept on this phone. Removing one here doesn't touch the original file.",
                )
            }
            items(lists.files, key = { "f${it.name}" }) { f ->
                val p = lists.progress[f.name]
                ItemRow(
                    title = f.title,
                    detail = listOfNotNull(
                        f.format?.name,
                        formatBytes(f.file.length()),
                        when {
                            p == null -> null
                            p.completed -> "Finished"
                            else -> "Read to page ${p.page + 1}"
                        },
                    ).joinToString(" · "),
                    modifier = Modifier.clickable { nav.read(ReadSource.PHONE, f.name) },
                    leading = {
                        Box(
                            Modifier.fillMaxWidth().aspectRatio(2f / 3f).background(dex.surfaceSunken),
                            contentAlignment = Alignment.Center,
                        ) { Label(f.format?.name ?: "?") }
                    },
                ) {
                    IconButton(onClick = { removeFile = f }) { Icon(Icons.Default.Delete, contentDescription = "Remove from the app") }
                }
            }
            item {
                Button(onClick = addFile, modifier = Modifier.fillMaxWidth().padding(16.dp)) { Text("ADD A FILE") }
                if (c == null) {
                    OutlinedButton(onClick = { nav.back() }, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                        Text("SIGN IN TO A SERVER")
                    }
                }
            }
        }
    }

    removeSaved?.let { b ->
        ConfirmDialog(
            title = "Remove from this phone?",
            text = "${b.card.book.displayTitle} stays on your server. Only this phone's copy is removed.",
            confirm = "Remove",
            onConfirm = { if (c != null) g.removeOffline(c, b.card.book.id) },
            onDismiss = { removeSaved = null },
        )
    }
    removeFile?.let { f ->
        ConfirmDialog(
            title = "Remove ${f.title}?",
            text = "This removes the app's copy and your place in it. The original file on your phone isn't touched.",
            confirm = "Remove",
            onConfirm = {
                scope.launch {
                    withContext(Dispatchers.IO) { g.phone.delete(f) }
                    version++
                }
            },
            onDismiss = { removeFile = null },
        )
    }
}
