package wordperch.server.content

import kotlinx.serialization.Serializable
import wordperch.reader.validOffsets

@Serializable internal data class BlockDescriptor(
    val id: String, val href: String, val spineIndex: Int, val start: Int, val end: Int, val sha256: String,
)

@Serializable internal data class ReadingManifest(
    val editionId: String, val sourceSha256: String, val textVersion: String, val blocks: List<BlockDescriptor>,
)

@Serializable internal data class TextBlock(
    val descriptor: BlockDescriptor,
    val text: String,
)

internal fun readingBlocks(resources: List<ReadingResource>): List<BlockDescriptor> = resources.flatMapIndexed { spine, resource ->
    val content = resource.text
    val result = mutableListOf<BlockDescriptor>()
    var from = 0
    do {
        var end = minOf(from + 8192, content.length)
        if (!validOffsets(content, end, end)) end--
        val digest = sha256(content.substring(from, end).encodeToByteArray())
        val id = sha256("${resource.href}\n$from\n$end\n$digest".encodeToByteArray())
        result.add(BlockDescriptor(id, resource.href, spine, from, end, digest))
        from = end
    } while (from < content.length)
    result
}
