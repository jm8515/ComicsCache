package app.comiccollect.core.api

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull

// Turning the server's settings schema into form text and back. A form edits plain text, and
// only what the person changed is sent, so a setting they didn't touch is never overwritten.

/** The server shows a saved secret as "[set]" and never sends the secret itself. */
const val SAVED_SECRET = "[set]"

/** A value as one line of text: lists are joined with commas, null is empty. */
fun JsonElement?.formText(): String = when (this) {
    null -> ""
    is JsonPrimitive -> contentOrNull.orEmpty()
    is JsonArray -> mapNotNull { (it as? JsonPrimitive)?.contentOrNull }.joinToString(", ")
    is JsonObject -> toString()
}

/** True when the server has a secret saved for this field. */
fun SettingsField.hasSavedSecret(current: JsonElement?): Boolean = kind == "secret" && current.formText().isNotEmpty()

/** The text a form starts with. A secret starts empty: leaving it empty keeps what's saved. */
fun SettingsField.formValue(current: JsonElement?): String = when (kind) {
    "secret" -> ""
    "bool" -> ((current as? JsonPrimitive)?.booleanOrNull ?: false).toString()
    else -> current.formText()
}

/** The choices for a select, with "Not set" added when the setting may be empty. */
val SettingsField.formChoices: List<Pair<String, String>>
    get() = choices.let { if (nullable && it.none { c -> c.first.isEmpty() }) listOf("" to "Not set") + it else it }

/** The line under a field: its help, then its range and unit, then whether a secret is saved. */
fun SettingsField.formHelp(current: JsonElement?): String? {
    fun clean(d: Double) = if (d % 1.0 == 0.0) d.toLong().toString() else d.toString()
    val range = when {
        min != null && max != null -> "${clean(min)} to ${clean(max)}"
        min != null -> "At least ${clean(min)}"
        max != null -> "At most ${clean(max)}"
        else -> null
    }
    val unit = suffix?.takeIf { it.isNotBlank() }
    val parts = listOfNotNull(
        help?.takeIf { it.isNotBlank() },
        listOfNotNull(range, unit).joinToString(" ").takeIf { it.isNotBlank() },
        if (hasSavedSecret(current)) "Saved. Leave empty to keep it." else null,
    )
    return parts.joinToString(". ").takeIf { it.isNotBlank() }
}

/**
 * The value to send for [text], or null when nothing should be sent: an empty secret (keep what's
 * saved), or a number that isn't one.
 */
fun SettingsField.jsonValue(text: String): JsonElement? {
    val t = text.trim()
    return when (kind) {
        "bool" -> JsonPrimitive(t == "true")
        "secret" -> if (text.isEmpty() || text == SAVED_SECRET) null else JsonPrimitive(text)
        "number" -> when {
            t.isEmpty() -> if (nullable) JsonNull else null
            t.toLongOrNull() != null -> JsonPrimitive(t.toLong())
            t.toDoubleOrNull() != null -> JsonPrimitive(t.toDouble())
            else -> null
        }
        "list" -> JsonArray(t.split(',').map { it.trim() }.filter { it.isNotEmpty() }.map { JsonPrimitive(it) })
        "select" -> when {
            t.isEmpty() && nullable -> JsonNull
            numeric -> t.toLongOrNull()?.let { JsonPrimitive(it) }
            else -> JsonPrimitive(t)
        }
        else -> if (t.isEmpty() && nullable) JsonNull else JsonPrimitive(t)
    }
}

/** What to send after a form is edited: only the fields whose text changed, and the labels of numbers that weren't numbers. */
data class SettingsChanges(val values: JsonObject, val invalid: List<String>)

fun changedSettings(fields: List<SettingsField>, before: Map<String, String>, after: Map<String, String>): SettingsChanges {
    val out = LinkedHashMap<String, JsonElement>()
    val invalid = mutableListOf<String>()
    for (f in fields) {
        val now = after[f.key] ?: continue
        if (now == before[f.key]) continue
        val v = f.jsonValue(now)
        when {
            v != null -> out[f.key] = v
            f.kind == "number" -> invalid += f.label
        }
    }
    return SettingsChanges(JsonObject(out), invalid)
}
