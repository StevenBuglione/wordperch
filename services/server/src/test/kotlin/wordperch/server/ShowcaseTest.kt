package wordperch.server

import wordperch.plugin.api.library.Cover

import wordperch.server.library.Showcase
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull

/** The sign-in wall keeps covers by position only, one slot per book, and survives a restart. */
class ShowcaseTest {
    private fun png(n: Int) = Cover("image/png", byteArrayOf(0x89.toByte(), 0x50, 0x4e, 0x47, n.toByte()))

    @Test
    fun oneSlotPerBookAndAtMostTwentyFour() {
        val dir = Files.createTempDirectory("showcase")
        val wall = Showcase(dir)
        wall.remember("book-1", png(1))
        wall.remember("book-1", png(9))
        assertEquals(listOf(0), wall.slots())
        assertContentEquals(png(1).bytes, wall.cover(0)!!.bytes)
        (2..40).forEach { wall.remember("book-$it", png(it)) }
        assertEquals(Showcase.SLOTS, wall.slots().size)
    }

    @Test
    fun nothingOnDiskNamesTheBook() {
        val dir = Files.createTempDirectory("showcase")
        Showcase(dir).remember("Dune by Frank Herbert", png(1))
        Files.list(dir).use { files ->
            files.forEach { assertFalse(Files.readString(it, Charsets.ISO_8859_1).contains("Dune"), "$it names the book") }
        }
    }

    @Test
    fun survivesARestartAndRefusesNonImages() {
        val dir = Files.createTempDirectory("showcase")
        Showcase(dir).apply {
            remember("a", png(1))
            remember("b", Cover("text/html", "<script>".encodeToByteArray()))
        }
        val again = Showcase(dir)
        assertEquals(listOf(0), again.slots())
        assertEquals("image/png", again.cover(0)!!.type)
        assertNull(again.cover(1))
    }

    /** Behind the front door one process writes the wall (N5-1): the other lists and serves what it wrote at once. */
    @Test
    fun aWallAnotherProcessWritesIsReadAtOnce() {
        val dir = Files.createTempDirectory("showcase")
        val reading = Showcase(dir, records = false)
        assertEquals(emptyList(), reading.slots())
        val writing = Showcase(dir)
        writing.remember("a", png(1))
        writing.remember("b", png(2))
        assertEquals(listOf(0, 1), reading.slots())
        assertContentEquals(png(2).bytes, reading.cover(1)!!.bytes)
        reading.remember("c", png(3))
        assertEquals(listOf(0, 1), writing.slots(), "a process that doesn't record the wall never writes it")
        Files.delete(dir.resolve("index.json"))
        assertEquals(emptyList(), reading.slots())
        assertNull(reading.cover(0))
    }
}
