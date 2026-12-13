package wordperch.study

import kotlinx.serialization.Serializable

/** Only the expected WordPerch reader travels to the preview. The server supplies the
 * operation and resolves its permitted anchor. No externally generated parameters. */
@Serializable
data class VoiceBookmarkStart(val readerId: String)

@Serializable
data class VoiceBookmarkGrant(val operationId: String)

/** Session-only estimate in millionths of a credit. Zero or an absent result
 * cannot establish that a subscription session was free. No floating-point rounding. */
object VoiceUsage {
    fun creditEstimate(micros: String): String? {
        if (micros.length !in 1..19 || micros.first() == '0' || micros.any { it !in '0'..'9' }) return null
        val value = micros.toLongOrNull() ?: return null
        val whole = value / 1_000_000
        val part = (value % 1_000_000).toString().padStart(6, '0').trimEnd('0')
        return if (part.isEmpty()) whole.toString() else "$whole.$part"
    }
}
