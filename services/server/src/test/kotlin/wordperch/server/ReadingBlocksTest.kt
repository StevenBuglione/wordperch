package wordperch.server

import wordperch.server.content.ReadingResource
import wordperch.server.content.readingBlocks
import wordperch.server.content.sha256
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import wordperch.reader.validOffsets

class ReadingBlocksTest {
    @Test
    fun keepsSurrogatePairsOnOneSideOfAnImmutableBlockBoundary() {
        val source = "a".repeat(8191) + "📖" + "z".repeat(10)
        val first = ReadingResource("chapter.xhtml", source, source.length, sha256(source.encodeToByteArray()))
        val blank = ReadingResource("blank.xhtml", "", 0, sha256(byteArrayOf()))
        val blocks = readingBlocks(listOf(first, blank))
        assertEquals(listOf(0, 0, 1), blocks.map { it.spineIndex })
        assertEquals(listOf(0, 8191, 0), blocks.map { it.start })
        assertTrue(blocks.take(2).all { validOffsets(source, it.start, it.end) })
        assertEquals(source, blocks.take(2).joinToString("") { source.substring(it.start, it.end) })
        assertEquals(blocks, readingBlocks(listOf(first, blank)))
        assertEquals(3, blocks.map { it.id }.toSet().size)
    }
}
