package app.comiccollect.core

import app.comiccollect.core.api.SettingsField
import app.comiccollect.core.api.changedSettings
import app.comiccollect.core.api.formChoices
import app.comiccollect.core.api.formHelp
import app.comiccollect.core.api.formValue
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SettingsFormsTest {
    private val port = SettingsField(key = "server_port", label = "Port", kind = "number", min = 1.0, max = 65535.0)
    private val key = SettingsField(key = "comicvine_api_key", label = "ComicVine key", kind = "secret")
    private val types = SettingsField(key = "file_types", label = "File types", kind = "list")
    private val on = SettingsField(key = "rss_enabled", label = "RSS", kind = "bool")
    private val dest = SettingsField(
        key = "destination_library_id", label = "Library", kind = "select", nullable = true, numeric = true,
        options = listOf(JsonArray(listOf(JsonPrimitive("1"), JsonPrimitive("Comics")))),
    )

    @Test
    fun formsStartFromTheCurrentValues() {
        assertEquals("8080", port.formValue(JsonPrimitive(8080)))
        assertEquals("cbz, pdf", types.formValue(JsonArray(listOf(JsonPrimitive("cbz"), JsonPrimitive("pdf")))))
        assertEquals("true", on.formValue(JsonPrimitive(true)))
        assertEquals("false", on.formValue(null))
        // A saved secret never comes back, and the form says it's saved.
        assertEquals("", key.formValue(JsonPrimitive("[set]")))
        assertTrue(key.formHelp(JsonPrimitive("[set]"))!!.contains("Saved"))
        assertEquals("1 to 65535", port.formHelp(null))
        assertEquals(listOf("" to "Not set", "1" to "Comics"), dest.formChoices)
    }

    @Test
    fun onlyChangedFieldsAreSent() {
        val fields = listOf(port, key, types, on, dest)
        val before = mapOf("server_port" to "8080", "comicvine_api_key" to "", "file_types" to "cbz, pdf", "rss_enabled" to "false", "destination_library_id" to "1")
        val after = before + mapOf("file_types" to "cbz, pdf, epub", "rss_enabled" to "true", "destination_library_id" to "")
        val c = changedSettings(fields, before, after)
        assertEquals(setOf("file_types", "rss_enabled", "destination_library_id"), c.values.keys)
        assertEquals(JsonArray(listOf(JsonPrimitive("cbz"), JsonPrimitive("pdf"), JsonPrimitive("epub"))), c.values["file_types"])
        assertEquals(JsonPrimitive(true), c.values["rss_enabled"])
        assertEquals(JsonNull, c.values["destination_library_id"])
        assertTrue(c.invalid.isEmpty())
    }

    @Test
    fun secretsAndNumbersAreChecked() {
        val fields = listOf(port, key)
        val before = mapOf("server_port" to "8080", "comicvine_api_key" to "")
        // An empty secret keeps the saved one, so nothing is sent for it.
        assertTrue(changedSettings(fields, before, before).values.isEmpty())
        val typed = changedSettings(fields, before, mapOf("server_port" to "80a", "comicvine_api_key" to "abc123"))
        assertEquals(JsonPrimitive("abc123"), typed.values["comicvine_api_key"])
        assertEquals(listOf("Port"), typed.invalid)
        assertEquals(JsonPrimitive(9090L), changedSettings(fields, before, mapOf("server_port" to " 9090 ")).values["server_port"])
    }
}
