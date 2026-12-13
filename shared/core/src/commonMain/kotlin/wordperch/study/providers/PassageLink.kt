package wordperch.study.providers

import kotlinx.serialization.Serializable

/** Only one-use enrollment data crosses the tab boundary. The signed reader session
 * supplies the passage, and the desktop must independently approve it. */
@Serializable
enum class PassageStep { ENROLL, START, STOP }

@Serializable
data class PassageCommand(
    val reader: String, val slot: Int, val operation: String, val step: PassageStep, val code: String? = null,
) {
    init {
        require(reader.matches(Regex("[A-Za-z0-9_-]{1,128}")) && slot in 0..2)
        require(operation.matches(Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")))
        require((step == PassageStep.ENROLL) == (code != null))
        require(code == null || code.matches(Regex("[23456789BCDFGHJKMNPQRSTVWXYZ]{12}")))
    }
    override fun toString() = "PassageCommand($step)"
}

@Serializable
data class PassageReply(val device: String, val confirmation: String? = null) {
    override fun toString() = "PassageReply(redacted)"
}

fun interface PersonalPassages {
    suspend fun perform(command: PassageCommand): PassageReply
}
