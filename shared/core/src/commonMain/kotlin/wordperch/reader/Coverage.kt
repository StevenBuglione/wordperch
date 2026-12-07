package wordperch.reader

import kotlin.js.ExperimentalJsExport
import kotlin.js.JsExport

data class ReadRange(val start: Int, val end: Int)

/** Normalizes acknowledged ranges for one immutable resource. A seek is never a range. */
fun mergeReadRanges(text: String, ranges: List<ReadRange>): List<ReadRange>? {
    if (ranges.any { it.start == it.end || !validOffsets(text, it.start, it.end) }) return null
    val merged = mutableListOf<ReadRange>()
    for (range in ranges.sortedBy(ReadRange::start)) {
        val last = merged.lastOrNull()
        if (last != null && range.start <= last.end) {
            merged[merged.lastIndex] = ReadRange(last.start, maxOf(last.end, range.end))
        } else {
            merged.add(range)
        }
    }
    return merged
}

/** Accepts flat pairs of UTF-16 offsets for a single resource. Returns -1 for invalid inputs. */
@OptIn(ExperimentalJsExport::class)
@JsExport
fun confirmedPrefixEnd(text: String, offsets: IntArray): Int {
    if (offsets.size % 2 != 0) return -1
    val ranges = (offsets.indices step 2).map { ReadRange(offsets[it], offsets[it + 1]) }
    val merged = mergeReadRanges(text, ranges) ?: return -1
    return merged.firstOrNull()?.takeIf { it.start == 0 }?.end ?: 0
}
