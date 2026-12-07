package app.comicscache.core

import app.comicscache.core.api.Block
import app.comicscache.core.format.BookFormat
import app.comicscache.core.format.Epub
import app.comicscache.core.format.Html
import app.comicscache.core.format.LocalBook
import app.comicscache.core.format.Mobi
import app.comicscache.core.format.NaturalOrder
import app.comicscache.core.format.RarPages
import app.comicscache.core.format.ZipPages
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

class FormatTest {
    private val dir: File = Files.createTempDirectory("cc-format").toFile()

    @AfterTest
    fun cleanUp() {
        dir.deleteRecursively()
    }

    @Test
    fun naturalOrderMatchesTheServer() {
        val names = listOf("page10.jpg", "Page2.jpg", "page1.jpg", "page02.jpg", "cover.jpg")
        assertEquals(listOf("cover.jpg", "page1.jpg", "Page2.jpg", "page02.jpg", "page10.jpg"), names.sortedWith(NaturalOrder))
    }

    @Test
    fun cbzPagesSkipJunkAndSortNaturally() {
        val f = Fixtures.zip(
            File(dir, "a.cbz"),
            listOf(
                "Issue/p10.jpg" to Fixtures.png(10), "Issue/p2.jpg" to Fixtures.png(2), "Issue/p1.png" to Fixtures.png(1),
                "ComicInfo.xml" to "<ComicInfo/>".toByteArray(), "__MACOSX/Issue/._p1.png" to byteArrayOf(1), "Issue/.DS_Store" to byteArrayOf(0),
            ),
        )
        ZipPages(f).use { p ->
            assertEquals(listOf("Issue/p1.png", "Issue/p2.jpg", "Issue/p10.jpg"), p.names)
            assertContentEquals(Fixtures.png(10), p.page(2))
        }
        assertEquals(BookFormat.CBZ, BookFormat.sniff(f))
    }

    @Test
    fun cbrPagesReadThroughLibarchive() {
        val f = File(dir, "a.cbr").apply {
            writeBytes(Fixtures.rar4(listOf("b\\p10.jpg" to Fixtures.png(10), "b\\p9.jpg" to Fixtures.png(9), "notes.txt" to "hi".toByteArray())))
        }
        assertEquals(BookFormat.CBR, BookFormat.sniff(f))
        RarPages(f).use { p ->
            assertEquals(listOf("b/p9.jpg", "b/p10.jpg"), p.names)
            assertContentEquals(Fixtures.png(9), p.page(0))
            assertContentEquals(Fixtures.png(10), p.page(1))
            // Going back to an earlier page opens the archive again.
            assertContentEquals(Fixtures.png(9), p.page(0))
        }
        // A "CBR" that is really a zip (common) opens as a zip.
        val fake = Fixtures.zip(File(dir, "zip.cbr"), listOf("1.jpg" to Fixtures.png(1)))
        val book = LocalBook.open(fake)
        assertIs<LocalBook.Pages>(book)
        assertEquals(1, book.pages.count)
        book.close()
    }

    @Test
    fun rar5CbrPagesOpenOnThePhone() {
        val f = File(dir, "b.cbr").apply {
            writeBytes(
                Fixtures.rar5(
                    listOf(
                        "Bände/p2.jpg" to Fixtures.png(2), "Bände/p10.jpg" to Fixtures.png(10), "Bände/p1.jpg" to Fixtures.png(1),
                        "ComicInfo.xml" to "<ComicInfo/>".toByteArray(),
                    ),
                ),
            )
        }
        assertEquals(BookFormat.CBR, BookFormat.sniff(f))
        val book = LocalBook.open(f)
        assertIs<LocalBook.Pages>(book)
        book.use { b ->
            assertEquals(listOf("Bände/p1.jpg", "Bände/p2.jpg", "Bände/p10.jpg"), b.pages.names)
            assertContentEquals(Fixtures.png(10), b.pages.page(2))
            assertContentEquals(Fixtures.png(1), b.pages.page(0))
        }
    }

    @Test
    fun brokenFilesGiveAPlainMessage() {
        val junk = File(dir, "junk.cbr").apply { writeBytes("Rar!not really".toByteArray()) }
        val e = assertFailsWith<java.io.IOException> { RarPages(junk) }
        assertTrue(e.message!!.contains("CBR"), e.message)
        val unknown = File(dir, "x.bin").apply { writeBytes(ByteArray(10)) }
        assertFailsWith<java.io.IOException> { LocalBook.open(unknown) }
    }

    @Test
    fun htmlBlocksLikeTheServer() {
        val html = """<html><head><title>T</title><style>p { x }</style></head><body>
            <h2>Chapter&nbsp;One</h2>
            <p>It was a
               dark &amp; stormy night&#8230;<br/>Then &#x2019;quiet&#8217;.</p>
            <div><img src="../images/pic%201.png"/></div><hr/><script>var a = "<p>no</p>";</script><p>The end.</p></body></html>"""
        val blocks = Html.blocks(html, "OEBPS/text/ch1.xhtml")
        assertEquals(
            listOf(
                Block.Heading(2, "Chapter One"),
                Block.Paragraph("It was a dark & stormy night…\nThen ’quiet’."),
                Block.Image("OEBPS/images/pic 1.png"),
                Block.Rule,
                Block.Paragraph("The end."),
            ),
            blocks,
        )
        assertEquals("OEBPS/a/b.png", Html.resolve("OEBPS/text/x.html", "../a/./b.png#frag"))
        assertEquals("top.png", Html.resolve("OEBPS/x.html", "/top.png"))
    }

    @Test
    fun epubMetadataChaptersAndCover() {
        val f = Fixtures.epub(
            File(dir, "b.epub"), "The Lighthouse Letters",
            listOf("<h1>One</h1><p>Hello there, this is a real chapter with words in it. The keeper wrote every night about the ships that passed the rocks.</p>", "<h1>Two</h1><p><img src=\"../img/map.png\"/>The map.</p>"),
            images = mapOf("img/cover.png" to Fixtures.png(0), "img/map.png" to Fixtures.png(5)), coverHref = "img/cover.png",
        )
        assertEquals(BookFormat.EPUB, BookFormat.sniff(f))
        Epub.open(f).use { b ->
            assertEquals("The Lighthouse Letters", b.meta.title)
            assertEquals(listOf("Ada Lune"), b.meta.creators)
            assertEquals("9780000000019", b.meta.isbn)
            assertEquals("Night Books", b.meta.series)
            assertEquals("2", b.meta.seriesIndex)
            assertEquals("A short & sweet book.", b.meta.description)
            assertEquals("OEBPS/img/cover.png", b.coverPath)
            assertFalse(b.imageOnly)
            assertEquals(2, b.chapterCount)
            assertEquals(Block.Heading(1, "One"), b.chapter(0).first())
            val two = b.chapter(1)
            assertEquals(listOf(Block.Heading(1, "Two"), Block.Image("OEBPS/img/map.png"), Block.Paragraph("The map.")), two)
            assertContentEquals(Fixtures.png(5), b.resource("oebps/IMG/map.png"), "paths match without regard to case")
            assertContentEquals(Fixtures.png(0), b.cover())
        }
        assertIs<LocalBook.Text>(LocalBook.open(f).also { it.close() })
    }

    @Test
    fun pictureEpubsOpenAsPages() {
        val pics = (1..3).associate { "img/$it.png" to Fixtures.png(it) }
        val f = Fixtures.epub(File(dir, "pics.epub"), "Pictures", (1..3).map { "<div><img src=\"../img/$it.png\"/></div>" }, images = pics)
        val book = LocalBook.open(f)
        assertIs<LocalBook.Pages>(book)
        assertEquals(listOf("OEBPS/img/1.png", "OEBPS/img/2.png", "OEBPS/img/3.png"), book.pages.names)
        assertContentEquals(Fixtures.png(3), book.pages.page(2))
        book.close()
    }

    @Test
    fun palmdocKnownCodesAndRoundTrip() {
        // literal 'a', space+'b' (0xE2), a 2-byte literal run, then copy 3 bytes from 5 back.
        val input = byteArrayOf('a'.code.toByte(), 0xe2.toByte(), 0x02, 0x01, 'c'.code.toByte(), 0x80.toByte(), 0x28)
        assertContentEquals(byteArrayOf('a'.code.toByte(), ' '.code.toByte(), 'b'.code.toByte(), 0x01, 'c'.code.toByte(), 'a'.code.toByte(), ' '.code.toByte(), 'b'.code.toByte()), Mobi.palmdocDecompress(input))
        val text = "<p>Hello hello hello, world! Hello hello hello, world! été</p>".repeat(20).toByteArray()
        val packed = Fixtures.palmdocCompress(text)
        assertTrue(packed.size < text.size)
        assertContentEquals(text, Mobi.palmdocDecompress(packed))
    }

    @Test
    fun mobiTrailingEntriesAndWindows1252() {
        val rec = byteArrayOf('x'.code.toByte(), 'y'.code.toByte(), 0x01, 0xaa.toByte(), 0xbb.toByte(), 0x83.toByte())
        assertEquals(5, Mobi.trailingSize(rec, 0b11))
        assertEquals(1, Mobi.trailingSize(byteArrayOf('x'.code.toByte(), 0), 1))
        assertEquals("“hi”é", Mobi.cp1252(byteArrayOf(0x93.toByte(), 'h'.code.toByte(), 'i'.code.toByte(), 0x94.toByte(), 0xe9.toByte())))
    }

    @Test
    fun mobiChaptersImagesAndMetadata() {
        val png = Fixtures.png(7)
        val para = "<p>It was a long night on the station, and nobody slept a wink at all.</p>".repeat(30)
        val html = "<html><head><guide></guide></head><body><h1>One</h1>$para<p><img recindex=\"00001\"></p><mbp:pagebreak/><h1>Two</h1><p>The end &amp; more.</p></body></html>"
        for (compress in listOf(false, true)) {
            val f = File(dir, "n$compress.mobi").apply { writeBytes(Fixtures.mobi("Night Shift", "Ada Lune", html, listOf(png), compress)) }
            assertEquals(BookFormat.MOBI, BookFormat.sniff(f))
            val book = LocalBook.open(f)
            assertIs<LocalBook.Text>(book)
            val b = book.book
            assertEquals("Night Shift", b.meta.title)
            assertEquals(listOf("Ada Lune"), b.meta.creators)
            assertEquals("9780000000019", b.meta.isbn)
            assertEquals("en", b.meta.language)
            assertEquals(2, b.chapterCount)
            val one = b.chapter(0)
            assertEquals(Block.Heading(1, "One"), one.first())
            assertTrue(Block.Image("images/00001.png") in one)
            assertEquals(Block.Paragraph("The end & more."), b.chapter(1)[1])
            assertContentEquals(png, b.resource("images/00001.png"))
            assertContentEquals(png, b.cover())
            book.close()
        }
    }

    @Test
    fun mobiRefusesDrmAndSplitsLongText() {
        val data = Fixtures.mobi("Locked", "A", "<p>x</p>", emptyList(), false)
        val r0 = ((data[78].toInt() and 0xff) shl 24) or ((data[79].toInt() and 0xff) shl 16) or ((data[80].toInt() and 0xff) shl 8) or (data[81].toInt() and 0xff)
        data[r0 + 12] = 0
        data[r0 + 13] = 2
        val e = assertFailsWith<java.io.IOException> { Mobi.parse(data) }
        assertTrue(e.message!!.contains("DRM"))
        val parts = Mobi.splitChapters("<body>" + "<p>words words words words words</p>".repeat(5000) + "</body>")
        assertTrue(parts.size > 1)
        assertTrue(parts.all { it.length < Mobi.CHAPTER_TARGET * 3 })
    }
}
