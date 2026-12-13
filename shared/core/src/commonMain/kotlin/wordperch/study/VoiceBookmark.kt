package wordperch.study

import kotlinx.serialization.Serializable

/** Only the expected WordPerch reader travels to the preview. The server supplies the
 * operation and resolves its permitted anchor. No externally generated parameters. */
@Serializable
data class VoiceBookmarkStart(val readerId: String)

@Serializable
data class VoiceBookmarkGrant(val operationId: String)
