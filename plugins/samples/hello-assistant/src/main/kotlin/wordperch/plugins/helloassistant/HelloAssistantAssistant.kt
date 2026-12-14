package wordperch.plugins.helloassistant

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.ChapterSummary
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Passage
import wordperch.plugin.api.ReadingAssistant
import wordperch.plugin.api.StudyQuestion
import java.io.IOException
import kotlin.coroutines.cancellation.CancellationException

/**
 * Hello Assistant as a WordPerch reading assistant: study questions and chapter summaries from [service]. The server passes
 * one passage at a time, after the owner's grants and the reader's consent, and checks every quote against the
 * passage again. This class never sees the reader, the book's other text or the library.
 */
class HelloAssistantAssistant(private val service: HelloAssistantModel) : ReadingAssistant {
    /** The server accepts lowercase letters, digits and dashes, up to 40. */
    override val id = "hello-assistant"
    override val model: String get() = service.name

    /** [Destination.LOCAL] while the model runs on the owner's own machines; [Destination.REMOTE] asks readers' consent. */
    override val destination = Destination.LOCAL

    override suspend fun ready(): Boolean = try {
        service.ready()
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        false
    }

    override suspend fun studyQuestion(passage: Passage): StudyQuestion {
        val reply = ask("Write one study question about the passage. Reply with JSON: question, and quote copied exactly from the passage.", passage)
        return StudyQuestion(reply.text("question"), grounded(reply.text("quote"), passage))
    }

    override suspend fun chapterSummary(passage: Passage, language: String): ChapterSummary {
        val reply = ask("Summarise the passage in the language '$language'. Reply with JSON: summary, and quote copied exactly from the passage.", passage)
        return ChapterSummary(reply.text("summary"), grounded(reply.text("quote"), passage))
    }

    /** A quote must appear in the passage word for word; the server drops anything else, so refuse it here first. */
    private fun grounded(quote: String, passage: Passage): String {
        if (quote.isBlank() || quote !in passage.text) throw IllegalStateException("The model quoted something the passage doesn't say")
        return quote
    }

    private suspend fun ask(instructions: String, passage: Passage): JsonObject {
        val text = try {
            service.complete(instructions, passage.text)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: IOException) {
            // The message never carries the passage or the model's output.
            throw IllegalStateException("The model is unreachable")
        }
        return runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull()
            ?: throw IllegalStateException("The model's reply was not a JSON object")
    }

    private fun JsonObject.text(key: String) = this[key]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
        ?.trim().orEmpty()
}
