package app.comiccollect.core.format

import app.comiccollect.core.api.Block
import java.net.URLDecoder

/**
 * Turns a chapter's HTML (EPUB XHTML or MOBI tag soup) into the simple blocks the text reader
 * lays out: headings, paragraphs (with real line breaks from `<br>`), images and rules.
 * A port of the server's `loose_html_blocks`, so a book reads the same on the phone and the web.
 */
object Html {
    private val TAG = Regex("(?s)<!--.*?-->|<(/?)([A-Za-z][A-Za-z0-9:]*)([^>]*)>")
    private val SRC = Regex("""(?i)\b(?:xlink:href|src|href)\s*=\s*["']([^"']+)["']""")
    private val ENTITY = Regex("&(#[xX][0-9A-Fa-f]+|#[0-9]+|[A-Za-z]+);")
    private val BLOCK_TAGS = setOf(
        "p", "div", "li", "blockquote", "pre", "dt", "dd", "tr", "section", "figcaption", "mbp:pagebreak", "table", "ul", "ol",
    )

    fun blocks(html: String, base: String): List<Block> {
        val body = bodyOf(html)
        val out = mutableListOf<Block>()
        val text = StringBuilder()
        var heading: Int? = null
        var skip = 0
        var last = 0

        fun flush() {
            val t = decodeEntities(text.toString()).split('\n')
                .joinToString("\n") { line -> line.split(WS).filter { it.isNotEmpty() }.joinToString(" ") }
                .trim()
            if (t.isNotEmpty()) out += heading?.let { Block.Heading(it, t.replace('\n', ' ')) } ?: Block.Paragraph(t)
            text.setLength(0)
        }

        for (m in TAG.findAll(body)) {
            // Raw newlines in HTML are just spaces; only <br> makes a real line break.
            if (skip == 0) {
                text.append(body, last, m.range.first)
                replaceNewlines(text, m.range.first - last)
            }
            last = m.range.last + 1
            val nameGroup = m.groups[2] ?: continue
            val name = nameGroup.value.lowercase()
            val closing = m.groups[1]?.value?.isNotEmpty() == true
            val attrs = m.groups[3]?.value.orEmpty()
            when {
                name == "script" || name == "style" || name == "head" -> {
                    if (closing) skip = (skip - 1).coerceAtLeast(0) else if (!attrs.trimEnd().endsWith("/")) skip++
                }
                skip > 0 -> {}
                name == "br" -> text.append('\n')
                name.length == 2 && name[0] == 'h' && name[1] in '1'..'6' -> {
                    flush()
                    heading = if (closing) null else name.substring(1).toInt()
                }
                name in BLOCK_TAGS -> flush()
                name == "hr" -> { flush(); out += Block.Rule }
                (name == "img" || name == "image") && !closing -> {
                    SRC.find(attrs)?.let { src ->
                        flush()
                        out += Block.Image(resolve(base, src.groupValues[1]))
                    }
                }
            }
        }
        if (skip == 0 && last < body.length) {
            val before = text.length
            text.append(body, last, body.length)
            replaceNewlines(text, text.length - before)
        }
        flush()
        return out
    }

    /** Plain text of some HTML (book descriptions, image-only detection). */
    fun stripTags(s: String): String =
        decodeEntities(s.replace(Regex("(?s)<[^>]*>"), " ")).split(WS).filter { it.isNotEmpty() }.joinToString(" ")

    /** The part after `<body ...>`, or everything when there's no body tag. */
    fun bodyOf(html: String): String {
        val i = html.indexOf("<body", ignoreCase = true)
        if (i < 0) return html
        val gt = html.indexOf('>', i)
        return if (gt < 0) "" else html.substring(gt + 1)
    }

    /** Decodes the common named entities and every numeric one (`&#8217;`, `&#x2019;`). */
    fun decodeEntities(s: String): String {
        if ('&' !in s) return s
        return ENTITY.replace(s) { m ->
            val e = m.groupValues[1]
            val cp: Int? = when {
                e.startsWith("#x") || e.startsWith("#X") -> e.substring(2).toIntOrNull(16)
                e.startsWith("#") -> e.substring(1).toIntOrNull()
                else -> NAMED[e]
            }
            if (cp != null && Character.isValidCodePoint(cp)) String(Character.toChars(cp)) else m.value
        }
    }

    /** Resolves `href` relative to the folder of `base` (both paths inside the book). */
    fun resolve(base: String, href: String): String {
        val noFrag = href.substringBefore('#')
        val decoded = runCatching { URLDecoder.decode(noFrag.replace("+", "%2B"), "UTF-8") }.getOrDefault(noFrag)
        val parts = if (decoded.startsWith("/")) mutableListOf() else base.substringBeforeLast('/', "").split('/').filter { it.isNotEmpty() }.toMutableList()
        for (seg in decoded.trimStart('/').split('/')) {
            when (seg) {
                "", "." -> {}
                ".." -> if (parts.isNotEmpty()) parts.removeAt(parts.size - 1)
                else -> parts += seg
            }
        }
        return parts.joinToString("/")
    }

    private val WS = Regex("\\s+")

    private fun replaceNewlines(sb: StringBuilder, appended: Int) {
        for (k in sb.length - appended until sb.length) if (sb[k] == '\r' || sb[k] == '\n') sb.setCharAt(k, ' ')
    }

    private val NAMED = mapOf(
        "amp" to '&'.code, "lt" to '<'.code, "gt" to '>'.code, "quot" to '"'.code, "apos" to '\''.code, "nbsp" to ' '.code,
        "mdash" to 0x2014, "ndash" to 0x2013, "hellip" to 0x2026, "rsquo" to 0x2019, "lsquo" to 0x2018,
        "rdquo" to 0x201D, "ldquo" to 0x201C, "copy" to 0xA9, "eacute" to 0xE9,
    )
}
