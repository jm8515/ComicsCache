package app.comicscache.core

import app.comicscache.core.format.RarArchive
import java.io.File
import java.io.IOException
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The phone's RAR reader against real WinRAR archives: libarchive's own test files, compressed,
 * solid, with RAR 4 filters, and password-protected. libarchive checks each file's checksum as it
 * unpacks, so a read that comes back at all came back intact.
 */
class RarTest {
    private val dir: File = Files.createTempDirectory("cc-rar").toFile()

    @AfterTest
    fun cleanUp() {
        dir.deleteRecursively()
    }

    /** libarchive's test data: little-endian ints k*k - 3k + (1 + magic), with k from 1, floored at 0. */
    private fun assertSampleData(data: ByteArray, magic: Int) {
        for (i in 0 until data.size / 4) {
            val k = i + 1
            val expected = maxOf(0, k * k - 3 * k + 1 + magic)
            val actual = (data[i * 4].toInt() and 0xff) or ((data[i * 4 + 1].toInt() and 0xff) shl 8) or
                ((data[i * 4 + 2].toInt() and 0xff) shl 16) or ((data[i * 4 + 3].toInt() and 0xff) shl 24)
            assertEquals(expected, actual, "int $i")
        }
    }

    @Test
    fun compressedRar5() {
        RarArchive(Fixtures.libarchiveSample("test_read_format_rar5_compressed.rar", dir)).use { a ->
            assertEquals(listOf("test.bin"), a.entries.map { it.name })
            assertEquals(1200L, a.entries[0].size)
            val data = a.read(a.entries[0])
            assertEquals(1200, data.size)
            assertSampleData(data, 0)
        }
    }

    @Test
    fun solidRar5InAnyOrder() {
        RarArchive(Fixtures.libarchiveSample("test_read_format_rar5_multiple_files_solid.rar", dir)).use { a ->
            assertEquals(listOf("test1.bin", "test2.bin", "test3.bin", "test4.bin"), a.entries.map { it.name })
            // Forward, back, forward again: each solid file needs the ones before it unpacked first.
            for (n in listOf(3, 1, 2, 4, 4)) {
                val data = a.read(a.entries[n - 1])
                assertEquals(4096, data.size)
                assertSampleData(data, n)
            }
        }
    }

    @Test
    fun compressedRar4SkipsLinksAndFolders() {
        RarArchive(Fixtures.libarchiveSample("test_read_format_rar_compress_normal.rar", dir)).use { a ->
            val names = a.entries.map { it.name }
            assertEquals("LibarchiveAddingTest.html", names.first())
            assertTrue("testdir/test.txt" in names, names.toString())
            assertFalse("testlink" in names, "symlinks aren't pages")
            assertFalse("testdir" in names, "folders aren't pages")
            val bytes = a.read(a.entries[0])
            assertEquals(20111, bytes.size)
            val html = String(bytes, Charsets.UTF_8)
            assertTrue(html.endsWith("</BODY>\n</HTML>"), html.takeLast(40))
            assertEquals("test text document\r\n", String(a.read(a.entries.first { it.name == "testdir/test.txt" })))
        }
    }

    @Test
    fun rar4WithFilters() {
        RarArchive(Fixtures.libarchiveSample("test_read_format_rar_filter.rar", dir)).use { a ->
            val data = a.read(a.entries.single())
            assertEquals(204288, data.size)
            assertEquals("MZ", String(data, 0, 2, Charsets.US_ASCII))
        }
    }

    @Test
    fun passwordProtectedArchivesSaySo() {
        RarArchive(Fixtures.libarchiveSample("test_read_format_rar4_encrypted.rar", dir)).use { a ->
            val locked = a.entries.first { it.encrypted }
            val e = assertFailsWith<IOException> { a.read(locked) }
            assertEquals(RarArchive.PASSWORD, e.message)
        }
        // Encrypted file names: nothing can even be listed.
        val e = assertFailsWith<IOException> {
            RarArchive(Fixtures.libarchiveSample("test_read_format_rar5_encrypted_filenames.rar", dir)).close()
        }
        assertEquals(RarArchive.PASSWORD, e.message)
    }
}
