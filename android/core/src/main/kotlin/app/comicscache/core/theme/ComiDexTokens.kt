package app.comicscache.core.theme

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** One ComiDex theme with every colour token resolved to ARGB (0xAARRGGBB). */
data class ComiDexTheme(val id: String, val name: String, val colors: Map<String, Long>) {
    fun color(token: String): Long = colors[token] ?: error("No ComiDex colour token '$token'")

    /** Dark themes get light status-bar icons. Judged from the page background, as a person would. */
    val isDark: Boolean
        get() {
            val c = color("surface-page")
            val r = (c shr 16 and 0xff) / 255.0
            val g = (c shr 8 and 0xff) / 255.0
            val b = (c and 0xff) / 255.0
            return 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.5
        }
}

/**
 * Reads the ComiDex design system's `tokens.json` (src/design-system/tokens.json, copied into
 * the app's assets at build time) so the app uses the very same colours as the web and desktop
 * apps, in every theme. References like `{paper-100}` are followed; `rgba()` keeps its alpha.
 */
object ComiDexTokens {
    /** Themes that were renamed or replaced: a saved old id opens its successor. */
    val RENAMED = mapOf("carnival" to "hardboiled")

    fun parse(tokensJson: String): List<ComiDexTheme> {
        val root = Json.parseToJsonElement(tokensJson).jsonObject
        val color = root["color"]!!.jsonObject
        val themes = color["themes"]!!.jsonArray.map { it.jsonObject }
        val tokens = color["tokens"]!!.jsonArray.map { it.jsonObject }
        val raw: Map<String, Any> = tokens.associate { t ->
            val name = t["name"]!!.jsonPrimitive.content
            val v = t["value"]!!
            name to if (v is JsonPrimitive) v.content else (v as JsonObject).mapValues { it.value.jsonPrimitive.contentOrNull.orEmpty() }
        }
        return themes.map { th ->
            val id = th["id"]!!.jsonPrimitive.content
            val resolved = LinkedHashMap<String, Long>()
            fun resolve(name: String, depth: Int = 0): Long {
                resolved[name]?.let { return it }
                require(depth < 20) { "Token references loop at '$name'" }
                val entry = raw[name] ?: error("Unknown ComiDex token '$name'")
                val value = if (entry is String) entry else {
                    @Suppress("UNCHECKED_CAST")
                    val perTheme = entry as Map<String, String>
                    perTheme[id] ?: perTheme["light"] ?: error("Token '$name' has no value for '$id'")
                }
                val argb = if (value.startsWith("{")) resolve(value.trim('{', '}'), depth + 1) else parseColor(value)
                resolved[name] = argb
                return argb
            }
            raw.keys.forEach { resolve(it) }
            ComiDexTheme(id, th["name"]?.jsonPrimitive?.content ?: id, resolved)
        }
    }

    /** `#RGB`, `#RRGGBB`, `#RRGGBBAA` or `rgba(r,g,b,a)` as 0xAARRGGBB. */
    fun parseColor(s: String): Long {
        val v = s.trim()
        if (v.startsWith("#")) {
            val hex = v.substring(1)
            return when (hex.length) {
                3 -> 0xff000000L or hex.map { "$it$it" }.joinToString("").toLong(16)
                6 -> 0xff000000L or hex.toLong(16)
                8 -> (hex.substring(6).toLong(16) shl 24) or hex.substring(0, 6).toLong(16)
                else -> error("Bad colour '$s'")
            }
        }
        val m = Regex("""rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)\s*(?:,\s*([\d.]+)\s*)?\)""").matchEntire(v)
            ?: error("Bad colour '$s'")
        val (r, g, b) = (1..3).map { m.groupValues[it].toDouble().toLong().coerceIn(0, 255) }
        val a = (m.groups[4]?.value?.toDouble() ?: 1.0).let { Math.round(it * 255).coerceIn(0, 255) }
        return (a shl 24) or (r shl 16) or (g shl 8) or b
    }
}
