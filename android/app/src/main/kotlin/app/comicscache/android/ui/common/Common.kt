@file:OptIn(ExperimentalMaterial3Api::class)

package app.comicscache.android.ui.common

import app.comicscache.android.ui.theme.DexButton
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.comicscache.android.AppGraph
import app.comicscache.android.Connection
import app.comicscache.android.graph
import app.comicscache.android.ui.theme.LocalComiDex
import app.comicscache.android.ui.theme.pop
import coil.compose.AsyncImage
import coil.request.ImageRequest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import java.util.Locale

/** The signed-in server, for screens that only exist while signed in. */
val LocalConnection = staticCompositionLocalOf<Connection> { error("Not signed in") }

@Composable
fun graph(): AppGraph = LocalContext.current.graph

// ------------------------------------------------------------------ loading data

/** Something loaded from the server, with its error and a way to load it again. */
@Stable
class Load<T> internal constructor() {
    var data by mutableStateOf<T?>(null)
        internal set
    var error by mutableStateOf<String?>(null)
        internal set
    var loading by mutableStateOf(true)
        internal set
    internal var version by mutableIntStateOf(0)

    fun reload() {
        version++
    }
}

/** Loads with [block] when first shown, again when [keys] change, and on [Load.reload]. */
@Composable
fun <T> rememberLoad(vararg keys: Any?, block: suspend () -> T): Load<T> {
    val g = graph()
    val load = remember(*keys) { Load<T>() }
    LaunchedEffect(load, load.version) {
        load.loading = true
        try {
            load.data = block()
            load.error = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            load.error = g.explain(e)
        } finally {
            load.loading = false
        }
    }
    return load
}

/** Shows a spinner while loading, the error with Try again, or the content. */
@Composable
fun <T> Loaded(load: Load<T>, modifier: Modifier = Modifier, content: @Composable (T) -> Unit) {
    val data = load.data
    when {
        data != null -> content(data)
        load.error != null -> Column(
            modifier.fillMaxSize().padding(24.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(load.error.orEmpty(), style = MaterialTheme.typography.bodyLarge)
            Spacer(Modifier.height(16.dp))
            Button(onClick = { load.reload() }) { Text("TRY AGAIN") }
        }
        else -> Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
    }
}

/**
 * Runs a server action and tells the person how it went: [done] if given, otherwise the
 * server's own message (or "Started; follow it under Jobs" for background work).
 */
fun CoroutineScope.act(g: AppGraph, done: String? = null, after: () -> Unit = {}, block: suspend () -> Any?) {
    launch {
        try {
            val result = block()
            val msg = done ?: messageOf(result)
            if (msg != null) g.say(msg)
            after()
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            g.say(g.explain(e))
        }
    }
}

private fun messageOf(result: Any?): String? {
    val o = (result as? JsonElement)?.objOrNull ?: return null
    o.str("message")?.let { return it }
    if (o["job_id"] != null) return if (o["job_id"] is JsonNull) "That's already running" else "Started. Follow it under Manage, Jobs."
    return null
}

// ------------------------------------------------------------------ JSON helpers

val JsonElement.objOrNull: JsonObject? get() = this as? JsonObject
val JsonElement.arr: List<JsonElement> get() = (this as? JsonArray) ?: emptyList()
fun JsonObject.str(key: String): String? = (this[key] as? JsonPrimitive)?.contentOrNull
fun JsonObject.long(key: String): Long? = (this[key] as? JsonPrimitive)?.let { it.longOrNull ?: it.doubleOrNull?.toLong() }
fun JsonObject.bool(key: String): Boolean? = (this[key] as? JsonPrimitive)?.booleanOrNull
fun JsonObject.obj(key: String): JsonObject = (this[key] as? JsonObject) ?: JsonObject(emptyMap())

fun formatBytes(n: Long): String {
    if (n < 1024) return "$n B"
    val units = listOf("KB", "MB", "GB", "TB")
    var v = n / 1024.0
    var i = 0
    while (v >= 1024 && i < units.lastIndex) {
        v /= 1024
        i++
    }
    return String.format(Locale.getDefault(), if (v < 10) "%.1f %s" else "%.0f %s", v, units[i])
}

// ------------------------------------------------------------------ layout pieces

@Composable
fun Screen(
    title: String,
    onBack: (() -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {},
    content: @Composable (PaddingValues) -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(title.uppercase(), maxLines = 1, overflow = TextOverflow.Ellipsis) },
                navigationIcon = {
                    if (onBack != null) {
                        IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back") }
                    }
                },
                actions = actions,
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
            )
        },
        containerColor = MaterialTheme.colorScheme.background,
        content = content,
    )
}

@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text.uppercase(),
        style = MaterialTheme.typography.headlineSmall,
        modifier = modifier.padding(horizontal = 16.dp, vertical = 8.dp),
    )
}

@Composable
fun Note(text: String, modifier: Modifier = Modifier) {
    Text(text, style = MaterialTheme.typography.bodyMedium, color = LocalComiDex.current.textSecondary, modifier = modifier.padding(16.dp))
}

/** A small uppercase monospaced label, ComiDex's micro-label. */
@Composable
fun Label(text: String, modifier: Modifier = Modifier, color: Color = LocalComiDex.current.textMuted) {
    Text(text.uppercase(), style = MaterialTheme.typography.labelMedium, color = color, modifier = modifier)
}

/** A cover picture from the server, square-cornered with an ink border and hard shadow. */
@Composable
fun Cover(url: String?, modifier: Modifier = Modifier, description: String? = null, fraction: Float = 0f) {
    val dex = LocalComiDex.current
    val c = LocalConnection.current
    Box(modifier.aspectRatio(2f / 3f).pop(dex, offset = 3.dp).background(dex.surfaceSunken)) {
        if (url != null) {
            AsyncImage(
                model = ImageRequest.Builder(LocalContext.current).data(url).build(),
                imageLoader = c.images,
                contentDescription = description,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize(),
            )
        }
        if (fraction > 0f) {
            LinearProgressIndicator(
                progress = { fraction },
                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(5.dp),
                color = dex.accentPrimary,
                trackColor = dex.surfaceSunken,
            )
        }
    }
}

/** An overflow menu of (label, action) pairs. */
@Composable
fun MoreMenu(items: List<Pair<String, () -> Unit>>, description: String = "More") {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }) { Icon(Icons.Default.MoreVert, contentDescription = description) }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((label, run) in items) {
                DropdownMenuItem(text = { Text(label) }, onClick = { open = false; run() })
            }
        }
    }
}

/** A button that opens a list of choices; shows the chosen one. */
@Composable
fun <T> Choice(label: String, value: T, options: List<Pair<T, String>>, onChange: (T) -> Unit, modifier: Modifier = Modifier) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        OutlinedButton(onClick = { open = true }, contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp)) {
            Text("$label: ${options.firstOrNull { it.first == value }?.second ?: "—"}", maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium)
            Icon(Icons.Default.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((v, text) in options) {
                DropdownMenuItem(text = { Text(text) }, onClick = { open = false; onChange(v) })
            }
        }
    }
}

@Composable
fun ConfirmDialog(
    title: String,
    text: String,
    confirm: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    danger: Boolean = false,
) {
    val dex = LocalComiDex.current
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = { Text(text) },
        confirmButton = {
            Button(
                onClick = { onDismiss(); onConfirm() },
                colors = if (danger) ButtonDefaults.buttonColors(containerColor = dex.danger, contentColor = dex.textOnAccent) else ButtonDefaults.buttonColors(),
            ) { Text(confirm.uppercase()) }
        },
        dismissButton = { DexButton("CANCEL", onClick = onDismiss) },
    )
}

/** Keeps a "show this dialog" flag together with what it's about. */
@Composable
fun <T> rememberDialog(): MutableState<T?> = remember { mutableStateOf(null) }

// ------------------------------------------------------------------ simple forms

/** One field of a [FormDialog]. kind: text, secret, number, bool, select, multiline. */
data class Field(
    val key: String,
    val label: String,
    val kind: String = "text",
    val value: String = "",
    val help: String? = null,
    val options: List<Pair<String, String>> = emptyList(),
)

@Composable
fun FormDialog(title: String, fields: List<Field>, submit: String = "Save", onDismiss: () -> Unit, onSubmit: (Map<String, String>) -> Unit) {
    val values = remember(fields) { mutableStateMapOf<String, String>().apply { fields.forEach { put(it.key, it.value) } } }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (f in fields) FieldEditor(f, values[f.key].orEmpty()) { values[f.key] = it }
            }
        },
        confirmButton = { Button(onClick = { onDismiss(); onSubmit(values.toMap()) }) { Text(submit.uppercase()) } },
        dismissButton = { DexButton("CANCEL", onClick = onDismiss) },
    )
}

@Composable
fun FieldEditor(f: Field, value: String, onChange: (String) -> Unit) {
    when (f.kind) {
        "bool" -> Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
            Column(Modifier.weight(1f)) {
                Text(f.label, style = MaterialTheme.typography.bodyLarge)
                f.help?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = LocalComiDex.current.textSecondary) }
            }
            Switch(checked = value == "true", onCheckedChange = { onChange(it.toString()) })
        }
        "select" -> Column {
            Choice(f.label, value, f.options, onChange)
            f.help?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = LocalComiDex.current.textSecondary) }
        }
        else -> {
          val help = f.help?.takeIf { it.isNotBlank() }
          val secret = f.kind == "secret"
          // Secrets start hidden; the Show/Hide button inside the field reveals what was typed or pasted.
          var shown by remember(f.key) { mutableStateOf(false) }
          OutlinedTextField(
            value = value,
            onValueChange = onChange,
            label = { Text(f.label) },
            supportingText = if (help != null) { { Text(help) } } else null,
            singleLine = f.kind != "multiline",
            minLines = if (f.kind == "multiline") 3 else 1,
            visualTransformation = if (secret && !shown) PasswordVisualTransformation() else androidx.compose.ui.text.input.VisualTransformation.None,
            trailingIcon = if (secret) { { TextButton(onClick = { shown = !shown }) { Text(if (shown) "HIDE" else "SHOW") } } } else null,
            keyboardOptions = KeyboardOptions(
                keyboardType = when (f.kind) {
                    "number" -> KeyboardType.Number
                    "secret" -> KeyboardType.Password
                    else -> KeyboardType.Text
                },
            ),
            modifier = Modifier.fillMaxWidth(),
          )
        }
    }
}

/** A row in an admin list: a title, a line of detail, and its actions. */
@Composable
fun ItemRow(
    title: String,
    detail: String? = null,
    modifier: Modifier = Modifier,
    leading: (@Composable () -> Unit)? = null,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    Column(modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            if (leading != null) {
                Box(Modifier.width(56.dp)) { leading() }
                Spacer(Modifier.size(12.dp))
            }
            Column(Modifier.weight(1f)) {
                Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                if (!detail.isNullOrBlank()) {
                    Text(detail, style = MaterialTheme.typography.bodySmall, color = LocalComiDex.current.textSecondary, maxLines = 3, overflow = TextOverflow.Ellipsis)
                }
            }
            trailing()
        }
        HorizontalDivider(color = LocalComiDex.current.borderSoft)
    }
}
