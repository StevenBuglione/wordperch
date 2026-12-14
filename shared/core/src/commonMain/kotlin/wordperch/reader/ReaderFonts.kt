package wordperch.reader

import kotlinx.serialization.Serializable

/**
 * One font file a reader added for their own reading (#144). Files that share [family] make one typeface; [weight]
 * and [italic] say which face of it this file is. [size] is the stored, unpacked size in bytes.
 */
@Serializable
data class ReaderFont(
    val id: String,
    val family: String,
    val style: String,
    val weight: Int = 400,
    val italic: Boolean = false,
    val variable: Boolean = false,
    val format: String,
    val fileName: String,
    val scripts: List<String> = emptyList(),
    val size: Long,
    val sha256: String,
    val createdAt: Long,
)

/** A reader's fonts, with the limits that apply to them. */
@Serializable
data class ReaderFonts(
    val fonts: List<ReaderFont> = emptyList(),
    val maxFileBytes: Long = MAX_FILE_BYTES,
    val maxFonts: Int = MAX_FONTS,
    val maxTotalBytes: Long = MAX_TOTAL_BYTES,
) {
    /** The reader's typefaces, each with its files, in name order. */
    val families: Map<String, List<ReaderFont>> get() =
        fonts.groupBy { it.family }.entries.sortedBy { it.key.lowercase() }
            .associate { (family, files) -> family to files.sortedWith(compareBy({ it.italic }, { it.weight })) }

    companion object {
        const val MAX_FILE_BYTES = 10L * 1024 * 1024
        const val MAX_FONTS = 40
        const val MAX_TOTAL_BYTES = 200L * 1024 * 1024
    }
}

/** A new name for the typeface a font belongs to. */
@Serializable
data class FontRename(val family: String) {
    val valid get() = family.trim().length in 1..80 && family.none { it.isISOControl() }
}
