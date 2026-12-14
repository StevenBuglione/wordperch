package wordperch.server.providers

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.plugin.api.Citation
import wordperch.plugin.api.Draft
import wordperch.plugin.api.StudyItem
import wordperch.plugin.api.TaskRequest

/**
 * One tool-free task as a single structured completion (#172, #183): the JSON schema OpenRouter is asked to follow,
 * what the model is told, the most it may write, and how its reply becomes a [Draft]. Passages are numbered from 1 in
 * the prompt and from 0 in a draft. A reply that doesn't fit is null, never repaired.
 */
internal class RouterFormat private constructor(
    val name: String,
    /** The most output tokens the task may use: its `max_tokens`, and the bound on its price. */
    val budget: Int,
    val instruction: String,
    /** What follows the numbered passages in the reader's message: the question, word or subject. */
    val ask: String?,
    /** The JSON schema the reply follows, or null for a prose answer, which is plain text. */
    val schema: JsonObject?,
    private val parse: (JsonObject) -> Draft?,
) {
    /** A prose answer (#215): plain Markdown, no schema, with the model's reasoning shown where it returns any. */
    val prose get() = schema == null

    fun draft(content: String, reasoning: String = ""): Draft? {
        if (schema == null) return content.trim().takeIf { it.isNotEmpty() && it.length <= PROSE_CHARS }?.let { Draft.Prose(it, reasoning) }
        val fields = runCatching { Json.parseToJsonElement(content) as? JsonObject }.getOrNull() ?: return null
        if (fields.keys != (schema["properties"] as JsonObject).keys) return null
        return runCatching { parse(fields) }.getOrNull()
    }

    companion object {
        const val SINGLE = 600
        /** The most a prose answer may say, in characters. */
        const val PROSE_CHARS = 6000
        private const val TEXT = 1200
        private const val QUOTE = 600
        private const val LINE = 300

        /** The format for [request], or null when OpenRouter doesn't serve it. */
        fun of(request: TaskRequest): RouterFormat? {
            val n = request.passages.size
            val study = request.study
            if (study != null) return if (study.mode == request.task) studySet(request, n) else null
            return when (request.task) {
                "explain" -> single("explanation", "meaning", "evidence",
                    "For meaning, explain in one or two plain sentences what the passage says. For evidence, copy the exact " +
                        "words from one passage that support it, character for character.") { t, q -> Draft.Explanation(t, q) }
                "quiz" -> single("question", "question", "quote",
                    "For question, ask one short question that the passages answer. For quote, copy the exact words from one " +
                        "passage that answer it, character for character.") { t, q -> Draft.Question(t, q) }
                "recap" -> single("summary", "summary", "quote",
                    "For summary, recap the passages in two to four plain sentences, in order. For quote, copy the exact words " +
                        "from one passage that anchor the recap, character for character.") { t, q -> Draft.Summary(t, q) }
                "ask" -> request.question?.takeIf { it.isNotBlank() }?.let { if (request.prose) prose(request) else answer(request, n) }
                "xray" -> request.subject?.takeIf { it.isNotBlank() }?.let { entity(request, it, n) }
                "word" -> request.word?.takeIf { it.isNotBlank() }?.let { word(request, it) }
                else -> null
            }
        }

        private fun single(name: String, text: String, quote: String, instruction: String, make: (String, String) -> Draft) =
            RouterFormat(name, SINGLE, instruction, null, objectOf(text to string, quote to string)) { fields ->
                val t = fields.text(text, TEXT) ?: return@RouterFormat null
                val q = fields.text(quote, QUOTE) ?: return@RouterFormat null
                if (t.isEmpty() || q.isEmpty()) null else make(t, q)
            }

        private fun answer(request: TaskRequest, n: Int) = RouterFormat("answer", 900,
            "Answer the reader's question from the passages only. For title, name what the question is about, as the " +
                "passages write it. For subtitle, say who or what it is in a few words. For facts, give up to three short " +
                "plain facts. For because, answer directly in one or two sentences. For citations, list each passage the " +
                "answer comes from, by its number, with a two to five word label. For followUps, suggest up to three short " +
                "questions the reader might ask next. If the passages don't answer it, say so in because.",
            buildString {
                request.previous?.takeIf { it.isNotBlank() }?.let { append("Earlier question: ").append(it).append('\n') }
                append("Question: ").append(request.question)
            },
            objectOf("title" to string, "subtitle" to string, "facts" to many(string), "because" to string,
                "citations" to many(citation(n)), "followUps" to many(string)),
        ) { fields ->
            val title = fields.text("title", LINE)?.takeIf { it.isNotEmpty() } ?: return@RouterFormat null
            val because = fields.text("because", TEXT)?.takeIf { it.isNotEmpty() } ?: return@RouterFormat null
            Draft.Answer(title, fields.text("subtitle", LINE) ?: return@RouterFormat null,
                fields.lines("facts") ?: return@RouterFormat null, because,
                fields.citations("citations", n) ?: return@RouterFormat null, fields.lines("followUps") ?: return@RouterFormat null)
        }

        /**
         * Ask in prose, for a conversation (#215): the answer in the model's own words, which a small model writes far more
         * reliably than a schema. Passages are cited with their numbers in brackets, which core turns into citations.
         */
        private fun prose(request: TaskRequest) = RouterFormat("prose", 1600,
            "Answer the reader's question from the passages only, in plain prose. Be direct: start with the answer, in " +
                "a few short paragraphs at most. You may use Markdown lists and bold. After each claim, cite the passage it " +
                "comes from by its number in brackets, such as [2]. If the passages don't answer it, say so in one sentence. " +
                "Never repeat the question.",
            buildString {
                request.previous?.takeIf { it.isNotBlank() }?.let { append("Earlier question: ").append(it).append('\n') }
                append("Question: ").append(request.question)
            },
            null,
        ) { null }

        private fun entity(request: TaskRequest, subject: String, n: Int) = RouterFormat("entity", 800,
            "Describe one person or place from the passages only. For name, copy \"$subject\" exactly. For role, say who " +
                "or what it is in a few words. For description, write one or two sentences. For facts, give up to three short " +
                "plain facts. For citations, list each passage it comes from, by its number, with a two to five word label.",
            "Subject: $subject",
            objectOf("name" to string, "role" to string, "description" to string, "facts" to many(string),
                "citations" to many(citation(n))),
        ) { fields ->
            val name = fields.text("name", LINE)?.takeIf { it == subject.trim() } ?: return@RouterFormat null
            val description = fields.text("description", TEXT)?.takeIf { it.isNotEmpty() } ?: return@RouterFormat null
            Draft.Entity(name, fields.text("role", LINE) ?: return@RouterFormat null, description,
                fields.lines("facts") ?: return@RouterFormat null, fields.citations("citations", n) ?: return@RouterFormat null)
        }

        private fun word(request: TaskRequest, word: String): RouterFormat {
            val target = request.translateTo?.takeIf { it.isNotBlank() }
            return RouterFormat("definition", SINGLE,
                "The only passage is the sentence the reader's word sits in. For partOfSpeech, give its grammatical role in " +
                    "that sentence, such as noun. For definition, say what it means there in one plain sentence. " +
                    if (target == null) "Leave translation and sentence empty."
                    else "For translation, translate the word into $target. For sentence, translate the whole sentence into $target.",
                "Word: $word" + (target?.let { "\nTranslate into: $it" } ?: ""),
                objectOf("partOfSpeech" to string, "definition" to string, "translation" to string, "sentence" to string),
            ) { fields ->
                val definition = fields.text("definition", TEXT)?.takeIf { it.isNotEmpty() } ?: return@RouterFormat null
                val translation = fields.text("translation", LINE) ?: return@RouterFormat null
                val sentence = fields.text("sentence", TEXT) ?: return@RouterFormat null
                if (target != null && translation.isEmpty()) return@RouterFormat null
                Draft.Definition(fields.text("partOfSpeech", 40) ?: return@RouterFormat null, definition,
                    if (target == null) "" else translation, if (target == null) "" else sentence)
            }
        }

        /** Kinds a study item may take, per mode, as the study page shows them. */
        private val kinds = mapOf(
            "explain" to listOf("Meaning", "Definition", "Motivation", "Context", "Analogy", "Reasoning"),
            "quiz" to listOf("Context", "Motivation", "Reasoning"),
            "recap" to listOf("Recap", "TurningPoint", "Context", "Motivation"),
        )

        private fun studySet(request: TaskRequest, n: Int): RouterFormat {
            val spec = request.study!!
            val limit = when (spec.mode) {
                "quiz" -> spec.count
                "explain" -> 3
                else -> when (spec.depth) { "quick" -> 2; "deep" -> 10; else -> 5 }
            }
            val explain = spec.mode == "explain"
            val task = when (spec.mode) {
                "explain" -> "Focus on passage $n; earlier passages are context. " +
                    (wordperch.server.assistant.lenses[spec.lens] ?: wordperch.server.assistant.lenses.getValue("meaning")) +
                    " Give up to $limit items, each citing passage $n. For point, write one plain sentence. For prompt, ask a " +
                    "short question the point answers. For quote, copy the exact words of passage $n that support it."
                "quiz" -> "Ask up to $limit distinct who, what, where or when questions, one per passage where you can. Each " +
                    "answer must be stated in its passage. For prompt, write the question. For point, write a short model answer. " +
                    "For quote, copy the exact words of that passage that answer it." +
                    (if (spec.focus.isEmpty()) "" else " Revisit these skills where they fit: ${spec.focus.joinToString()}.")
                else -> "Recap what happened in order, in up to $limit items. Cover distinct events and include where the reader " +
                    "left off. For point, write one plain sentence. Leave prompt empty. For quote, copy the exact words of the " +
                    "passage that anchor it."
            }
            val allowed = kinds.getValue(spec.mode)
            val item = objectOf("passage" to passage(if (explain) listOf(n) else (1..n).toList()),
                "kind" to buildJsonObject { put("type", "string"); putJsonArray("enum") { allowed.forEach(::add) } },
                "point" to string, "prompt" to string, "quote" to string)
            return RouterFormat("study_set", minOf(2000, 220 + limit * 155),
                "$task Every quote must be copied character for character. Use each kind only as listed.", null,
                objectOf("items" to many(item)),
            ) { fields ->
                val items = (fields["items"] as? JsonArray ?: return@RouterFormat null).take(limit).map {
                    val line = it as? JsonObject ?: return@RouterFormat null
                    val index = (line["passage"] as? JsonPrimitive)?.content?.toIntOrNull()?.minus(1)
                        ?.takeIf { i -> i in 0 until n && (!explain || i == n - 1) } ?: return@RouterFormat null
                    val kind = line.text("kind", 40)?.takeIf { k -> k in allowed } ?: return@RouterFormat null
                    val point = line.text("point", TEXT)?.takeIf { p -> p.isNotEmpty() } ?: return@RouterFormat null
                    val prompt = line.text("prompt", LINE) ?: return@RouterFormat null
                    if (spec.mode == "quiz" && !prompt.endsWith("?")) return@RouterFormat null
                    StudyItem(index, kind, point, prompt, line.text("quote", QUOTE) ?: return@RouterFormat null)
                }
                if (items.isEmpty()) null else Draft.StudySet(items)
            }
        }

        private val string = buildJsonObject { put("type", "string") }

        private fun passage(numbers: List<Int>) =
            buildJsonObject { put("type", "integer"); putJsonArray("enum") { numbers.forEach { add(it) } } }

        private fun citation(n: Int) = objectOf("passage" to passage((1..n).toList()), "label" to string)

        private fun many(items: JsonObject) = buildJsonObject { put("type", "array"); put("items", items) }

        /** A strict object: every field required and nothing else allowed, as structured outputs need. */
        private fun objectOf(vararg fields: Pair<String, JsonElement>) = buildJsonObject {
            put("type", "object")
            putJsonObject("properties") { for ((name, schema) in fields) put(name, schema) }
            putJsonArray("required") { fields.forEach { add(it.first) } }
            put("additionalProperties", false)
        }

        private fun JsonObject.text(name: String, max: Int) =
            (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim()?.takeIf { it.length <= max }

        private fun JsonObject.lines(name: String) = (this[name] as? JsonArray)?.map {
            (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content?.trim()?.takeIf { t -> t.length <= LINE } ?: return null
        }?.filter(String::isNotEmpty)?.take(3)

        private fun JsonObject.citations(name: String, n: Int) = (this[name] as? JsonArray)?.map {
            val c = it as? JsonObject ?: return null
            val index = (c["passage"] as? JsonPrimitive)?.content?.toIntOrNull()?.minus(1)?.takeIf { i -> i in 0 until n } ?: return null
            Citation(index, c.text("label", 80)?.takeIf { l -> l.isNotEmpty() } ?: return null)
        }?.distinctBy { it.passage }
    }
}
