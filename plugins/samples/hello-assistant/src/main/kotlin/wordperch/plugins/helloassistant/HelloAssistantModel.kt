package wordperch.plugins.helloassistant

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The model Hello Assistant runs on, reduced to the one call the plugin needs: answer [instructions] about [passage] with
 * one JSON object. Replace [FirstSentence] with a client for the real model, and keep the stand-in in the tests
 * answering in the same shape. Throw [java.io.IOException] when the model can't be reached.
 */
interface HelloAssistantModel {
    /** The model's name as receipts show it, such as `llama3.1:8b`. */
    val name: String

    /** Whether the model answers right now. Never throws. */
    suspend fun ready(): Boolean

    /** One JSON object with the fields [instructions] asks for. */
    suspend fun complete(instructions: String, passage: String): String

    /**
     * A model that needs no service: it quotes the passage's first sentence. It keeps the plugin working end to end
     * while the real client is written, and is what the stand-in builds on.
     */
    class FirstSentence : HelloAssistantModel {
        override val name = "first-sentence-1"
        override suspend fun ready() = true
        override suspend fun complete(instructions: String, passage: String): String {
            val sentence = passage.trim().substringBefore(". ").removeSuffix(".").trim()
            return buildJsonObject {
                put("meaning", "In plain words: $sentence.")
                put("evidence", sentence)
                put("answer", sentence)
                put("because", "The passage says so: $sentence.")
                put("question", "What happens when $sentence?")
                put("quote", sentence)
                put("summary", "This part begins: $sentence.")
            }.toString()
        }
    }
}
