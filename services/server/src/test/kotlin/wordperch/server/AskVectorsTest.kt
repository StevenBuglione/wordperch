package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import wordperch.reader.WordLocation
import wordperch.reader.WordRequest
import wordperch.server.assistant.AskAnswer
import wordperch.server.assistant.AskBrief
import wordperch.server.assistant.AskDraft
import wordperch.server.assistant.AskDraftMoment
import wordperch.server.assistant.AskPart
import wordperch.server.assistant.AskPassage
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.LocalDictionary
import wordperch.server.assistant.WordDraft
import wordperch.server.assistant.WordLookup
import wordperch.server.assistant.XrayPerson
import wordperch.server.assistant.answerInConversation
import wordperch.server.assistant.answerInProse
import wordperch.server.assistant.answerLayouts
import wordperch.server.assistant.answerQuestion
import wordperch.server.assistant.askParts
import wordperch.server.assistant.askPassages
import wordperch.server.assistant.askPosition
import wordperch.server.assistant.askSubjects
import wordperch.server.assistant.askTerms
import wordperch.server.assistant.builtParts
import wordperch.server.assistant.explainNote
import wordperch.server.assistant.lookUpWord
import wordperch.server.assistant.planPassages
import wordperch.server.assistant.planReading
import wordperch.server.assistant.wordParts
import wordperch.server.assistant.xrayPerson
import wordperch.server.intelligence.AiAnswer
import wordperch.server.library.ReaderFailure
import wordperch.server.library.ReaderNote
import wordperch.server.providers.ContractTasks
import wordperch.study.AiPart
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The vectors of Ask, Word and X-Ray's person view (#268), `tests/fixtures/assistant/ask.json`: what Kotlin answers for
 * a reader's scope and a question, with no model, with a model's draft and in prose; the built views; a note's
 * explanation; a word looked up with and without a model; and one person's mentions. The scopes are synthetic: the
 * ask-position book, a book of names and places, an unstarted book, and books a seeded generator writes. Every draft and
 * every prose reply a "model" gives here is made from the brief it was sent, so the grounding checks see real excerpts.
 *
 * This test fails when the committed file is not what Kotlin answers now. To write it again, run it with
 * `-Pwordperch.test.writeAssistantVectors=true`, then run `tools/dev/cargo nextest run -p wordperch-intelligence --test ask_vectors`.
 */
class AskVectorsTest {
    private val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/assistant/ask.json")
    private val write = System.getProperty("wordperch.test.writeAssistantVectors") == "true"
    private val json = Json { encodeDefaults = true }

    /** Whether this book's answers are written out whole; the generated books' are kept as SHA-256 digests. */
    private var detail = true

    /** [value], or the SHA-256 of its compact JSON when it needn't be read: the Rust test digests its own the same way. */
    private fun kept(value: JsonElement, whole: Boolean = detail): JsonElement = if (whole) value else
        JsonPrimitive("sha256:" + java.security.MessageDigest.getInstance("SHA-256")
            .digest(Json.encodeToString(JsonElement.serializer(), value).encodeToByteArray()).toHexString())

    @Test fun vectors() {
        val vectors = buildJsonObject {
            put("books", JsonArray(books().mapIndexed { i, (scope, questions) -> detail = i < 3; bookVector(scope, questions) }))
        }
        val text = Json { prettyPrint = true; prettyPrintIndent = " " }.encodeToString(JsonObject.serializer(), vectors) + "\n"
        if (write) {
            Files.createDirectories(file.parent)
            Files.writeString(file, text)
        }
        assertTrue(Files.exists(file) && Files.readString(file) == text,
            "tests/fixtures/assistant/ask.json is not what Kotlin answers now: run this test with -Pwordperch.test.writeAssistantVectors=true")
    }

    private fun note(id: String, href: String, start: Int, end: Int, quote: String, body: String, chapter: Int?, placement: String? = null) =
        ReaderNote(id, "book", href, start, end, quote, body, chapter, 1, 1, placement)

    private fun scopeOf(chapters: List<Pair<Int, List<String>>>, upTo: Int?, notes: (List<AskPassage>) -> List<ReaderNote> = { emptyList() }): AskScope {
        if (upTo == null) return AskScope(null, emptyList(), emptyList(), "edition")
        val passages = ArrayList<AskPassage>()
        for ((chapter, texts) in chapters) {
            var at = 0
            for (text in texts) {
                passages += AskPassage(chapter, "c$chapter.xhtml", at, at + text.length, text)
                at += text.length + 2
            }
        }
        return AskScope(upTo, passages, notes(passages), "edition")
    }

    private fun positionBook(): AskScope {
        val root = Json.parseToJsonElement(Files.readString(Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/ask-position.json"))).jsonObject
        val upTo = root.getValue("upTo").jsonPrimitive.int
        val chapters = root.getValue("chapters").jsonArray.map { c ->
            val o = c.jsonObject
            o.getValue("chapter").jsonPrimitive.int to o.getValue("text").jsonArray.map { it.jsonPrimitive.content }
        }.filter { it.first <= upTo }
        return scopeOf(chapters, upTo) { passages ->
            val tobin = passages.first { it.chapter == 3 }
            val ledger = passages.first { it.chapter == 4 }
            val imre = passages.first { it.chapter == 6 }
            listOf(
                note("n-tobin", tobin.href, tobin.start, tobin.start + 34, tobin.text.take(34).trim(), "Does Tobin lie about the letters?", 3),
                note("n-ledger", ledger.href, ledger.start + 2, ledger.start + 40, ledger.text.substring(2, 40), "", 4),
                note("n-imre", imre.href, imre.start, imre.end, imre.text, "Imre and the guild archive", 6),
                note("n-review", imre.href, imre.start, imre.start + 20, imre.text.take(20), "Placed for review", 6, placement = "review"),
            )
        }
    }

    private fun namesBook(): AskScope {
        val one = listOf(
            "Chapter One",
            "Mara Quell walked to Port Vale with Jory. In Port Vale the bells rang for Mara Quell, and Jory laughed.",
            "“Stay close,” said Mara. Jory kept the lantern lit at Port Vale until morning, because Mara asked him to.",
            "Duncan Idaho arrived from Skye. Duncan Idaho said he had come to protect the harbour from the guild.",
        )
        val two = listOf(
            "Mara Quell met Duncan Idaho at the quay. Duncan Idaho told her the ledger was stolen from Skye.",
            "They sailed to Skye at dawn. In Skye the guild kept its archive, and Mara Quell wanted to read it.",
            "Jory asked Mara why she trusted Duncan Idaho. Mara said Duncan had saved Jory once at Port Vale.",
            "Élodie Brun, the archivist of Skye, refused them. Élodie Brun feared the guild more than the sea.",
        )
        val three = listOf(
            "Élodie Brun opened the archive at last. Mara Quell read the minutes while Jory watched the door.",
            "Duncan Idaho found his own name in the minutes. He had voted to sell the lighthouse to save the town.",
            "At Port Vale the bells rang again. Jory said Mara would go back to Skye before the tide turned.",
        )
        return scopeOf(listOf(1 to one, 2 to two, 3 to three), 3) { passages ->
            val p = passages.first { it.text.startsWith("Duncan Idaho found") }
            listOf(note("n-vote", p.href, p.start, p.start + 41, p.text.take(41), "Why did he vote that way?", 3))
        }
    }

    /** SplitMix64, as `JavaRuleVectors` draws it. */
    private class Random(seed: Long) {
        private val mix = JavaRuleVectors.SplitMix(seed)
        fun below(n: Int): Int = mix.below(n)
        fun <T> pick(items: List<T>): T = items[below(items.size)]
        fun chance(percent: Int) = below(100) < percent
    }

    private val names = listOf("Mara", "Jory", "Tobias Finch", "Port Vale", "Duncan Idaho", "Duncan", "Skye", "O’Neil",
        "Élodie", "Zoë", "Σοφία", "Anne-Marie", "Ada Lovelace", "Kim", "Imre")
    private val vocabulary = listOf("the", "lantern", "river", "key", "walked", "in", "at", "to", "from", "visited", "said",
        "because", "voted", "voting", "vote", "last", "first", "chapter", "chapters", "harbour", "guild", "naïve", "42",
        "don't", "well-known", "letters", "ledger", "ships", "sold", "saved", "town", "Blast", "lighthouse", "…", "ǅemal")
    private val stops = listOf(". ", "! ", "? ", ", ", ": ", "— ", " \"", "“", "” ", "'", "’ ", " ", "\n", "  ", "…")

    private fun sentence(r: Random): String = buildString {
        repeat(4 + r.below(10)) {
            when (r.below(10)) {
                0, 1, 2 -> append(r.pick(names))
                3 -> append(if (r.chance(50)) "in " else "at ").append(r.pick(names))
                else -> append(r.pick(vocabulary))
            }
            append(if (r.chance(75)) " " else r.pick(stops))
        }
        append(r.pick(listOf(". ", "! ", "?", ".", "\" ", "")))
    }

    private fun fuzzBook(r: Random): AskScope {
        val chapters = (1..(1 + r.below(6))).map { chapter ->
            chapter to (0 until 1 + r.below(5)).map { buildString { repeat(1 + r.below(4)) { append(sentence(r)) } }.trim() }
                .filter { it.length >= 2 }.ifEmpty { listOf("Mara.") }
        }
        return scopeOf(chapters, chapters.size) { passages ->
            passages.filter { r.chance(20) }.take(3).mapIndexed { i, p ->
                val end = (8 + r.below(60)).coerceAtMost(p.text.length)
                note("n-fuzz-$i", p.href, p.start, p.start + end, p.text.take(end).trim(), if (r.chance(50)) "" else "Note about ${r.pick(names)}", p.chapter)
            }
        }
    }

    private val fixed = listOf(
        "What was the last chapter about?", "what the last chapter about", "Who is Imre?", "Why did Tobin vote to sell the lighthouse?",
        "Quiz me on chapter 5", "Quiz me", "test me on the last three chapters", "What happened in chapter 20?",
        "Summarize so far", "Catch me up on the last two chapters", "What happened in the previous chapter?",
        "What is this chapter about?", "What did Wren copy?", "Who is Harlan?", "Tell me about the ledger",
        "Show me a table of the characters", "Who's who, top 3", "List the places so far", "A glossary of names, only places",
        "A glossary of terms just people", "Chart how often Tobin is mentioned", "Which names are mentioned most? top 4",
        "Chapter by chapter timeline", "Recap each chapter", "Show my notes and highlights", "Who is in chapter 2 only? cast table",
        "people in chapter 3", "Where does Mara first appear?", "Why did Duncan Idaho vote to sell?", "What is Skye?",
        "and why?", "Compare Mara and Jory", "Remind me who Élodie Brun is", "how many times is Jory mentioned",
        "Explain the guild", "What's going on?", "chapters 2 to 4", "ch. 3", "the chapter I just read", "Tell me again",
    )
    private val tokens = listOf("who", "is", "Mara", "Jory", "Tobin", "Wren", "Imre", "the", "last", "chapter", "chapters",
        "quiz", "me", "on", "why", "did", "vote", "voting", "harbour", "guild", "so", "far", "summarise", "2", "three",
        "table", "people", "places", "glossary", "chart", "mentions", "my", "notes", "Élodie", "Σοφία", "?", "’s", "Duncan",
        "Idaho", "top", "5", "only", "in", "recap", "timeline", "what", "happened", "letters", "ledger", "ships", "test",
        "Port", "Vale", "previous", "before", "it", "I", "just", "read")

    private fun questions(r: Random, count: Int): List<Pair<String, String?>> =
        fixed.mapIndexed { i, q -> q to (if (q == "and why?" || q == "Tell me again") fixed[i - 1] else null) } +
            (0 until count).map {
                val q = buildString { repeat(2 + r.below(7)) { append(r.pick(tokens)); append(r.pick(listOf(" ", " ", "", "  ", ", "))) } }.trim()
                (if (q.length < 2) "Who is Mara?" else q) to (if (r.chance(25)) "Who is Jory?" else null)
            }

    private fun books(): List<Pair<AskScope, List<Pair<String, String?>>>> {
        val r = Random(2681)
        return listOf(
            positionBook() to questions(r, 30),
            namesBook() to questions(r, 30),
            scopeOf(emptyList(), null) to questions(r, 2).take(6),
        ) + (0 until 8).map { fuzzBook(r) to questions(r, 12).let { it.take(10) + it.takeLast(12) } }
    }

    private fun passageJson(p: AskPassage) = buildJsonObject {
        put("chapter", p.chapter); put("href", p.href); put("start", p.start); put("end", p.end); put("text", p.text)
    }

    private fun scopeJson(scope: AskScope) = buildJsonObject {
        put("upTo", scope.upTo)
        put("passages", JsonArray(scope.passages.map(::passageJson)))
        putJsonArray("notes") {
            scope.notes.forEach { n ->
                addJsonObject {
                    put("id", n.id); put("href", n.href); put("start", n.start); put("end", n.end); put("quote", n.quote)
                    put("body", n.body); put("chapter", n.chapter); put("placement", n.placement)
                }
            }
        }
    }

    private fun bookVector(scope: AskScope, questions: List<Pair<String, String?>>): JsonObject = buildJsonObject {
        put("scope", scopeJson(scope))
        put("questions", JsonArray(questions.mapIndexed { i, (q, previous) -> questionVector(scope, q, previous, i) }))
        putJsonArray("notes") {
            (scope.notes.map { it.id } + listOf("missing")).forEachIndexed { i, id -> add(noteVector(scope, id, i)) }
        }
        putJsonArray("words") { wordCases(scope).forEach { add(it) } }
        putJsonArray("people") {
            val stats = wordperch.server.assistant.nameStats(scope).map { it.name }
            (stats.take(4) + listOf("Nobody Here", "Mara")).distinct().forEach { name ->
                add(buildJsonObject { put("name", name); put("person", json.encodeToJsonElement(XrayPerson.serializer(), xrayPerson(scope, name))) })
            }
        }
    }

    private fun indices(scope: AskScope, list: List<AskPassage>) = JsonArray(list.map { p -> JsonPrimitive(scope.passages.indexOf(p)) })

    private fun questionVector(scope: AskScope, q: String, previous: String?, i: Int): JsonObject = buildJsonObject {
        put("question", q)
        put("previous", previous)
        put("subjects", JsonArray(askSubjects(q).map(::JsonPrimitive)))
        put("terms", JsonArray(askTerms(q).map(::JsonPrimitive)))
        put("position", scope.upTo?.let { upTo -> askPosition(q.trim(), upTo) }?.let { p ->
            buildJsonObject { put("chapters", JsonArray(p.chapters.map(::JsonPrimitive))); put("ahead", p.ahead); put("label", p.label) }
        } ?: JsonNull)
        val plan = planReading(scope, q)
        put("plan", plan?.let { p ->
            buildJsonObject {
                put("intent", p.intent.name); put("subject", p.subject); put("chapters", JsonArray(p.chapters.map(::JsonPrimitive)))
                put("ahead", p.ahead); put("label", p.label); put("passages", indices(scope, planPassages(scope, p, q)))
            }
        } ?: JsonNull)
        put("passages", indices(scope, askPassages(scope, q)))
        put("parts", json.encodeToJsonElement(kotlinx.serialization.builtins.ListSerializer(AskPart.serializer()), builtParts(q, scope)))
        put("plain", answer { answerQuestion(scope, q, previous, null) })
        var brief: AskBrief? = null
        put("unwritten", answer(false) { answerQuestion(scope, q, previous) { b -> brief = b; null } })
        put("brief", brief?.let { b ->
            buildJsonObject { put("question", b.question); put("previous", b.previous); put("excerpts", JsonArray(b.excerpts.map(::JsonPrimitive))) }
        } ?: JsonNull)
        val drafts = brief?.let { listOf(draftFor(it, i), junkDraft(it)) }.orEmpty()
        put("drafts", JsonArray(drafts.mapIndexed { n, d ->
            buildJsonObject {
                put("draft", json.encodeToJsonElement(AskDraft.serializer(), d))
                put("answer", answer(detail && n == 0) { answerQuestion(scope, q, previous) { d } })
                put("strict", answer(false) { answerInConversation(scope, q, previous) { d } })
            }
        }))
        put("failing", answer { answerInConversation(scope, q, previous) { throw ReaderFailure("openrouter_failed") } })
        put("prose", JsonArray(proseFor(q, i).mapIndexed { n, (text, reasoning) ->
            var sent: AskBrief? = null
            buildJsonObject {
                put("text", text); put("reasoning", reasoning)
                put("answer", answer(detail && n == 0) { answerInProse(scope, q, previous) { b -> sent = b; ContractTasks.Prose(text, reasoning) } })
                put("brief", kept(sent?.let { b -> JsonArray(b.excerpts.map(::JsonPrimitive)) } ?: JsonNull, false))
            }
        }))
    }

    /** An answer with its two fields the wire never carries, its parts as a conversation keeps them, or the failure. */
    private fun answer(whole: Boolean = detail, block: suspend () -> AskAnswer): JsonElement = try {
        val a = runBlocking { block() }
        kept(buildJsonObject {
            put("answer", json.encodeToJsonElement(AskAnswer.serializer(), a))
            put("prose", a.prose); put("reasoning", a.reasoning)
            put("thread", kept(thread(askParts(a)), false))
        }, whole)
    } catch (failure: ReaderFailure) {
        buildJsonObject { put("failure", failure.reason) }
    }

    private val lean = Json { encodeDefaults = false }

    private fun thread(answer: AiAnswer) = buildJsonObject {
        put("parts", JsonArray(answer.parts.map { lean.encodeToJsonElement(AiPart.serializer(), it) }))
        put("upTo", answer.scope?.upToChapter)
        put("line", answer.line)
    }

    private fun sentences(text: String) = text.split(Regex("(?<=[.!?])\\s+")).map { it.trim() }.filter { it.isNotEmpty() }

    /** A draft a careful model might write from [brief]: grounded lines, and some that should be dropped. */
    private fun draftFor(brief: AskBrief, i: Int): AskDraft {
        val lines = brief.excerpts.flatMap(::sentences)
        val first = lines.firstOrNull().orEmpty()
        return AskDraft(
            title = first.split(' ').take(2).joinToString(" "),
            subtitle = lines.getOrNull(1)?.take(60).orEmpty(),
            facts = lines.take(3) + listOf("A character in the novel by an author", "Quantum zebras orbit marmalade galaxies",
                lines.lastOrNull()?.let { it.split(' ').take(4).joinToString(" ") + " th" }.orEmpty(), "  \"$first\"  ", first),
            because = lines.drop(1).take(2).joinToString(" ").trimEnd('.'),
            moments = brief.excerpts.indices.map { AskDraftMoment(it, lines.getOrNull(it)?.take(70) ?: "A moment") } +
                listOf(AskDraftMoment(brief.excerpts.size + 2, "Out of range")),
            followUps = listOf("What happens next?", "No question mark", "Who else was there in the very long question that goes on?"),
            openUi = when (i % 4) {
                0 -> answerLayouts[i % answerLayouts.size]
                1 -> "root = Stack([Summary(), Summary()])"
                2 -> null
                else -> "root = Stack([Recall(), Summary(), Compare(), Practice()])"
            },
        )
    }

    /** A draft with nothing the passages back up. */
    private fun junkDraft(brief: AskBrief) = AskDraft(
        title = "Something else", facts = listOf("Quantum zebras orbit marmalade galaxies"),
        because = "The passages say the thing being asked about.", moments = listOf(AskDraftMoment(0, "Zebras")),
    )

    private fun proseFor(q: String, i: Int): List<Pair<String, String>> = listOf(
        "The answer, as the book tells it [2]. It goes on [1, 3] and again [1] [42].\n\n**Why** it matters [3]." to "",
        "Plain words with no markers at all." to "  thinking  ",
        q to "",
        " [1]  [7] " to "why",
        (if (i % 2 == 0) "Before [12] and after [2,2] then [0]." else "Only [1]") to "r",
    )

    private fun noteVector(scope: AskScope, id: String, i: Int): JsonObject = buildJsonObject {
        put("id", id)
        val question = "Explain this passage"
        var brief: AskBrief? = null
        put("plain", answer { explainNote(scope, id, question, null) })
        put("unwritten", answer { explainNote(scope, id, question) { b -> brief = b; null } })
        put("brief", brief?.let { b -> JsonArray(b.excerpts.map(::JsonPrimitive)) } ?: JsonNull)
        brief?.let { b ->
            val draft = draftFor(b, i)
            put("draft", json.encodeToJsonElement(AskDraft.serializer(), draft))
            put("written", answer { explainNote(scope, id, question) { draft } })
        }
    }

    private val dictionary = LocalDictionary(mapOf("lantern" to ("noun" to "A lamp with a case."), "glow" to ("" to "To shine."),
        "harbour" to ("noun" to "A sheltered place for ships.")))

    private fun wordCases(scope: AskScope): List<JsonObject> {
        val words = (scope.passages.take(3).flatMap { Regex("[\\p{L}’'-]{3,}").findAll(it.text).map { m -> m.value }.take(3) } +
            listOf("lanterns", "“Harbour,”", "zzzz", "Élodie", "x", "1984", "glowed")).distinct()
        val out = ArrayList<JsonObject>()
        for ((n, w) in words.withIndex()) {
            val p = scope.passages.firstOrNull { it.text.contains(w) }
            val located = p?.let { at ->
                val i = at.text.indexOf(w)
                WordLocation("edition", at.href, at.start + i, at.start + i + w.length)
            }
            val requests = listOfNotNull(
                WordRequest(w),
                WordRequest(w, translateTo = "fr", define = n % 2 == 0),
                WordRequest(w, translateTo = "xx"),
                p?.let { WordRequest(w, sentence = sentences(it.text).firstOrNull { s -> s.contains(w) }) },
                WordRequest(w, sentence = "A sentence that is not in the book with $w"),
                located?.let { WordRequest(w, location = it, operationId = "5eedd000-0000-4000-8000-00000000000${n % 10}", translateTo = "de") },
                located?.let { WordRequest(w, location = it.copy(edition = "other"), operationId = "5eedd000-0000-4000-8000-000000000001") },
            )
            for (request in requests) out += buildJsonObject {
                val whole = detail && n < 3
                fun word(block: suspend () -> WordLookup) = kept(lookup(block), whole)
                put("request", json.encodeToJsonElement(WordRequest.serializer(), request))
                put("plain", word { lookUpWord(scope, request, null, null) })
                put("dictionary", word { lookUpWord(scope, request, dictionary, null) })
                val asked = ArrayList<JsonElement>()
                put("model", word {
                    lookUpWord(scope, request, if (n % 3 == 0) dictionary else null) { word, sentence, language ->
                        asked += buildJsonObject { put("word", word); put("sentence", sentence); put("language", language) }
                        WordDraft("  Noun ", "  A  thing\tin a book, said \"plainly\".  ", if (language == null) "" else "chose-$word", "Une phrase.")
                    }
                })
                put("asked", JsonArray(asked))
                put("busy", word { lookUpWord(scope, request, null) { _, _, _ -> throw ReaderFailure("local_provider_busy") } })
                put("down", word { lookUpWord(scope, request, null) { _, _, _ -> throw ReaderFailure("openrouter_unavailable") } })
                put("stopped", word { lookUpWord(scope, request, null) { _, _, _ -> throw ReaderFailure("ai_task_stopped") } })
                put("empty", word { lookUpWord(scope, request, null) { _, _, _ -> WordDraft() } })
            }
        }
        return out
    }

    private fun lookup(block: suspend () -> WordLookup): JsonElement = try {
        val w = runBlocking { block() }
        buildJsonObject {
            put("lookup", json.encodeToJsonElement(WordLookup.serializer(), w))
            put("thread", kept(thread(wordParts(w)), false))
        }
    } catch (failure: ReaderFailure) {
        buildJsonObject { put("failure", failure.reason) }
    }
}
