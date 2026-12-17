package wordperch.server

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.assistant.AskScope
import wordperch.server.assistant.ChapterDebrief
import wordperch.server.assistant.XrayIndex
import wordperch.server.assistant.askScope
import wordperch.server.assistant.chapterDebrief
import wordperch.server.assistant.chapterRegex
import wordperch.server.assistant.chapterTitle
import wordperch.server.assistant.ordinalRegex
import wordperch.server.assistant.ordinalWords
import wordperch.server.assistant.paceRegex
import wordperch.server.assistant.recapScopes
import wordperch.server.assistant.sentenceAround
import wordperch.server.assistant.xrayIndex
import wordperch.server.install.Store
import wordperch.server.library.ReadPlace
import wordperch.server.library.ReaderFailure
import wordperch.server.library.installSource
import wordperch.study.RecapScopes
import java.nio.file.Files
import java.nio.file.Path
import java.sql.Connection
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The vectors of the reader's no-model Intelligence (#268), `tests/fixtures/assistant/vectors.json`: what Kotlin
 * answers for the reader's scope in a book (`askScope`, read from scratch rows), X-Ray's index, chapter debriefs, recap
 * scopes, chapter titles and sentences, and the patterns the assistant's turns read a query with. The scopes are
 * synthetic: hand-made cases, then ones a seeded generator writes from names, punctuation and Unicode edge cases.
 *
 * This test fails when the committed file is not what Kotlin answers now. To write it again, run it with
 * `-Pwordperch.test.writeAssistantVectors=true`, then run `tools/dev/cargo nextest run -p wordperch-domain`.
 */
class AssistantVectorsTest {
    @get:Rule val folder = TemporaryFolder()

    private val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/assistant/vectors.json")
    private val write = System.getProperty("wordperch.test.writeAssistantVectors") == "true"
    private val json = Json { encodeDefaults = true }
    private val store by lazy {
        val root = folder.root.toPath()
        Store(root.resolve("state"), root.resolve("assets")).also { store ->
            store.transaction { db ->
                val source = installSource(db, 1, "https://fixture.test", null)
                db.createStatement().use {
                    it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('ada','${source.id}',1,'Ada',X'00',1)")
                    it.addBook("book", "${source.id}", 1)
                }
            }
        }
    }

    @OptIn(ExperimentalSerializationApi::class)
    @Test fun vectors() {
        val vectors = buildJsonObject {
            put("scopes", JsonArray(cases().map { scopeVector(it) }))
            put("queries", JsonArray(queries().map { queryVector(it) }))
        }
        val text = Json { prettyPrint = true; prettyPrintIndent = " " }.encodeToString(JsonObject.serializer(), vectors) + "\n"
        if (write) {
            Files.createDirectories(file.parent)
            Files.writeString(file, text)
        }
        assertTrue(Files.exists(file) && Files.readString(file) == text,
            "tests/fixtures/assistant/vectors.json is not what Kotlin answers now: run this test with -Pwordperch.test.writeAssistantVectors=true")
    }

    private class Rollback(val value: Any?) : RuntimeException(null, null, false, false)

    @Suppress("UNCHECKED_CAST")
    private fun <T> scratch(action: (Connection) -> T): T = try {
        store.transaction { db -> throw Rollback(action(db)) }
    } catch (done: Rollback) {
        done.value as T
    }

    private fun Connection.exec(sql: String, vararg values: Any?) = prepareStatement(sql).use { statement ->
        values.forEachIndexed { i, value ->
            when (value) {
                null -> statement.setObject(i + 1, null)
                is Int -> statement.setInt(i + 1, value)
                is Long -> statement.setLong(i + 1, value)
                else -> statement.setString(i + 1, value.toString())
            }
        }
        statement.executeUpdate()
    }

    private data class Block(val href: String, val start: Int, val end: Int)
    private data class Note(val href: String, val start: Int, val end: Int, val quote: String, val body: String, val chapter: Int?)
    private data class Place(val href: String, val offset: Int, val whole: Boolean)
    private data class XrayAsk(val scope: String, val href: String?, val from: Int?, val to: Int?)

    private data class Case(
        val sections: List<Pair<String, String>>,
        /** Null: the edition has no blocks, so sections split at line breaks. */
        val blocks: List<Block>?,
        val place: Place?,
        val notes: List<Note>,
        val completions: List<Pair<String, Long>>,
        val xrays: List<XrayAsk>,
        val sentences: List<Pair<Int, Int>>,
    )

    private fun scopeOf(case: Case): AskScope = scratch { db ->
        db.exec("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
        case.sections.forEach { (href, text) -> db.exec("INSERT INTO reading_resource VALUES('edition',?,?,'h')", href, text) }
        case.blocks?.forEachIndexed { n, b ->
            val spine = case.sections.indexOfFirst { it.first == b.href }
            db.exec("INSERT INTO reading_block VALUES('edition',?,?,?,?,?,'h')", "b$n", b.href, spine, b.start, b.end)
        }
        case.notes.forEachIndexed { n, note ->
            db.exec("INSERT INTO reader_note(id,principal_id,book_id,edition_id,href,start_offset,end_offset,quote,body,chapter,created_at,updated_at) VALUES(?,'ada','book','edition',?,?,?,?,?,?,1,1)",
                "note-$n", note.href, note.start, note.end, note.quote, note.body, note.chapter)
        }
        askScope(db, "ada", "edition", "book", case.place?.let { ReadPlace(it.href, it.offset, 0, it.whole) })
    }

    private fun scopeVector(case: Case): JsonObject {
        val scope = scopeOf(case)
        return buildJsonObject {
            putJsonArray("sections") { case.sections.forEach { (href, text) -> addJsonObject { put("href", href); put("text", text) } } }
            put("blocks", case.blocks?.let { list -> buildJsonArray { list.forEach { addJsonObject { put("href", it.href); put("start", it.start); put("end", it.end) } } } } ?: JsonNull)
            put("place", case.place?.let { buildJsonObject { put("href", it.href); put("offset", it.offset); put("whole", it.whole) } } ?: JsonNull)
            putJsonArray("notes") {
                case.notes.forEach { n ->
                    addJsonObject {
                        put("href", n.href); put("start", n.start); put("end", n.end); put("quote", n.quote); put("body", n.body); put("chapter", n.chapter)
                    }
                }
            }
            putJsonArray("completions") { case.completions.forEach { (href, at) -> addJsonObject { put("href", href); put("at", at) } } }
            put("scope", buildJsonObject {
                put("upTo", scope.upTo)
                putJsonArray("passages") {
                    scope.passages.forEach { p -> addJsonObject { put("chapter", p.chapter); put("href", p.href); put("start", p.start); put("end", p.end); put("length", p.text.length) } }
                }
                putJsonArray("notes") { scope.notes.forEach { n -> addJsonObject { put("href", n.href); put("start", n.start); put("end", n.end) } } }
            })
            putJsonArray("xray") {
                case.xrays.forEach { ask ->
                    addJsonObject {
                        put("scope", ask.scope); put("href", ask.href); put("from", ask.from); put("to", ask.to)
                        try {
                            put("index", json.encodeToJsonElement(XrayIndex.serializer(), xrayIndex(scope, ask.scope, ask.href, ask.from, ask.to)))
                        } catch (e: ReaderFailure) {
                            put("failure", e.reason)
                        }
                    }
                }
            }
            val last = (scope.upTo ?: 0) + 1
            put("debriefs", JsonArray((0..last).map { json.encodeToJsonElement(ChapterDebrief.serializer(), chapterDebrief(scope, it)) }))
            put("titles", JsonArray((1..last).map { chapterTitle(scope, it)?.let(::JsonPrimitive) ?: JsonNull }))
            put("recap", json.encodeToJsonElement(RecapScopes.serializer(), recapScopes(scope, case.completions)))
            putJsonArray("sentences") {
                case.sentences.filter { (p, _) -> p < scope.passages.size }.forEach { (p, at) ->
                    val text = scope.passages[p].text
                    addJsonObject { put("passage", p); put("at", at.coerceAtMost(text.length)); put("sentence", sentenceAround(text, at.coerceAtMost(text.length))) }
                }
            }
        }
    }

    private fun queryVector(query: String): JsonObject = buildJsonObject {
        put("query", query)
        put("pace", paceRegex.find(query)?.let { m -> (m.groupValues[1].ifEmpty { m.groupValues[2] }).toIntOrNull() }?.coerceIn(60, 2400))
        put("chapter", chapterRegex.find(query)?.groupValues?.get(1)?.toIntOrNull())
        put("ordinal", ordinalRegex.find(query)?.groupValues?.get(1)?.lowercase()?.let { ordinalWords[it] ?: it.toIntOrNull() })
        put("cancels", query.equals("cancel", ignoreCase = true) || query.contains("never mind", ignoreCase = true))
        put("opens", query.contains("open", ignoreCase = true))
    }

    /** SplitMix64, as `JavaRuleVectors` draws it. */
    private class Random(seed: Long) {
        private val mix = JavaRuleVectors.SplitMix(seed)
        fun below(n: Int): Int = mix.below(n)
        fun <T> pick(items: List<T>): T = items[below(items.size)]
        fun chance(percent: Int) = below(100) < percent
    }

    private val names = listOf(
        "Mara", "Jory", "Tobias Finch", "Old Tobias Finch", "Isle of Skye", "Duncan", "Duncan Idaho", "Port Vale", "O’Neil",
        "O’neil", "Anne-Marie", "Élodie", "Ölaf", "İstanbul", "Zoë", "Σοφία", "𝐀lex", "Mara-Jo", "MaRa",
        "Van der Berg", "Jean de la Fontaine", "Ada Lovelace", "Lovelace", "Kim", "Ann Lee", "Vale", "Skye",
    )
    private val words = listOf(
        "the", "lantern", "mara", "jory", "river", "key", "walked", "in", "at", "to", "from", "visited", "reached", "said",
        "quietly", "don't", "well-known", "port", "vale", "of", "near", "left", "kim", "skye", "theory", "alright", "é́",
        "x_y", "42", "naïve", "ÿ", "ǅemal",
    )
    private val capitals = listOf("The", "When", "Chapter", "May", "June", "Monday", "God", "A", "He", "Still", "Next")
    private val stops = listOf(". ", "! ", "? ", ", ", ": ", "— ", " \"", "“", "” ", "'", "‘", "’ ", " ", "\n", "\n\n", "  ", "\t", "\u0085", " ", "…")
    private val openings = listOf(
        "Chapter 12: The Crossing", "XII. North", "12", "CHAPTER Twelve — Rain", "Mild weather.", "Chapterless", "IV",
        "Ⅻ: Roman", "C.", "One.", "Chapter 3", "MIX", "MIXa road", "7 - Seven", "chapter\tnine:", "3.14", "Part One", "…",
        "Wait..", " Chapter 1", "10\u0085", "",
    )

    private fun sentence(r: Random): String = buildString {
        repeat(3 + r.below(9)) {
            when (r.below(10)) {
                0, 1, 2 -> append(r.pick(names))
                3 -> append(r.pick(capitals))
                4 -> append(if (r.chance(50)) "in " else "to ").append(r.pick(names))
                else -> append(r.pick(words))
            }
            append(if (r.chance(75)) " " else r.pick(stops))
        }
        append(r.pick(listOf(". ", "! ", "?\n", ".\n\n", "\" ", "")))
    }

    private fun section(r: Random, long: Boolean): String = buildString {
        if (r.chance(60)) append(r.pick(openings)).append(r.pick(listOf("\n", "\n\n", " ")))
        val target = if (long) 1000 + r.below(400) else 40 + r.below(300)
        while (length < target) append(sentence(r))
    }

    private fun blocksOf(r: Random, sections: List<Pair<String, String>>): List<Block>? {
        if (r.chance(35)) return null
        val out = ArrayList<Block>()
        for ((href, text) in sections) {
            if (r.chance(15)) continue
            var at = 0
            while (at < text.length) {
                val end = (at + 20 + r.below(200)).coerceAtMost(text.length)
                out += Block(href, at, end)
                at = end + r.below(3)
            }
            when (r.below(6)) {
                0 -> out += Block(href, 5, text.length + 3)
                1 -> out += Block(href, 9, 9)
                2 -> out += Block(href, text.length + 1, text.length + 4)
            }
        }
        return out
    }

    private fun notesOf(r: Random, sections: List<Pair<String, String>>): List<Note> = (0 until r.below(5)).map {
        val (href, text) = if (r.chance(90)) r.pick(sections) else "missing.xhtml" to "nothing here at all"
        val start = r.below(text.length.coerceAtLeast(1))
        val end = (start + 1 + r.below(60)).coerceAtMost(text.length + 2)
        val quote = when (r.below(5)) {
            0 -> "not the passage"
            1 -> " "
            else -> text.substring(start.coerceAtMost(text.length), end.coerceAtMost(text.length)).trim()
        }
        val body = when (r.below(4)) {
            0 -> ""
            1 -> "  \n"
            2 -> "A thought about the 😀 lantern ".repeat(3)
            else -> "Short note ${r.below(9)}"
        }
        Note(href, start - (if (r.chance(5)) 9 else 0), end, quote, body, if (r.chance(15)) null else 1 + r.below(3))
    }

    private fun fuzzCase(r: Random): Case {
        val count = 1 + r.below(3)
        val sections = (0 until count).map { "s$it.xhtml" to section(r, r.chance(55)) }
        val (placeHref, placeText) = r.pick(sections)
        val place = when (r.below(10)) {
            0 -> null
            1 -> Place("elsewhere.xhtml", 3, false)
            2 -> Place(placeHref, Int.MAX_VALUE, true)
            else -> Place(placeHref, r.below(placeText.length + 10) - 5, false)
        }
        val completions = sections.map { it.first to (if (r.chance(20)) 0L else 1_000_000L + r.below(3) * 30_000L) } +
            listOf("missing.xhtml" to 5L)
        val hrefs = sections.map { it.first } + listOf("missing.xhtml")
        val xrays = listOf(XrayAsk("book", null, null, null), XrayAsk("chapter", r.pick(hrefs), null, null),
            XrayAsk("page", r.pick(hrefs), r.below(400) - 20, r.below(1400)), XrayAsk("page", r.pick(hrefs), null, null),
            XrayAsk("page", null, null, null), XrayAsk("Book", null, null, null))
        val sentences = (0 until 4).map { r.below(8) to r.below(300) }
        return Case(sections, blocksOf(r, sections), place, notesOf(r, sections), completions, xrays, sentences)
    }

    private fun handCases(): List<Case> {
        val story = "Mara left the old iron key with Jory by the river. Jory promised Mara he would keep the lantern lit until morning."
        val filler = "The lantern by the quay glowed steadily. ".repeat(30)
        val first = "Chapter 1: The Quay\n\n$filler\n\n$story\n\nJory watched Mara leave. Mara called to Jory. A last ferry crossed."
        val second = "XII. North\n\nThey walked to Port Vale. Mara visited Port Vale at dawn; in Port Vale the bells rang. " +
            "Duncan Idaho met Duncan Idaho's sister. Duncan laughed. “Jory,” said Mara, “come to Port Vale.” ".repeat(9)
        val sections = listOf("front.xhtml" to "Contents\nOne\nTwo", "c1.xhtml" to first, "c2.xhtml" to second)
        val notes = listOf(Note("c1.xhtml", first.indexOf(story), first.indexOf(story) + 31, story.substring(0, 31), "Who agreed to keep the lantern lit?", 1),
            Note("c2.xhtml", 12, 40, second.substring(12, 40).trim(), "", 2))
        val xrays = listOf(XrayAsk("book", null, null, null), XrayAsk("chapter", "c2.xhtml", null, null),
            XrayAsk("page", "c2.xhtml", 0, 300), XrayAsk("page", "c1.xhtml", first.length - 100, null), XrayAsk("x", null, null, null))
        val day = 86_400L
        val done = listOf("c1.xhtml" to 10 * day, "c2.xhtml" to 10 * day + 3600, "front.xhtml" to 9 * day)
        return listOf(
            Case(sections, null, Place("c2.xhtml", Int.MAX_VALUE, true), notes, done, xrays, listOf(0 to 0, 1 to 30, 2 to 999)),
            Case(sections, null, Place("c2.xhtml", 250, false), notes, done, xrays, listOf(3 to 5)),
            Case(sections, null, Place("c1.xhtml", 0, false), notes, emptyList(), xrays, emptyList()),
            Case(sections, null, null, notes, done, xrays, emptyList()),
        )
    }

    private fun cases(): List<Case> {
        val r = Random(268)
        return handCases() + (0 until 48).map { fuzzCase(r) }
    }

    private fun queries(): List<String> {
        val fixed = listOf(
            "Set  pace to 300", "pace 12345 then 250 WPM", "pace tomorrow 30", "wpm 9999", "pace to40", "set pace 45 wpm?",
            "open CHAPTER 1234 or chapter 007", "the second one", "someone 12 x7 the 3rd", "number 5", "Cancel", "CANCEL ",
            "never MİND", "nevER mınd", "OPEN it", "ope n", "the  first", "thethird", "_1", "1_", "é1", "chapter\t12",
            "300wpm", "300 wpms", "pace_300", "wpm 30́", "Ｐace 300", "set\npace\tto 2500",
        )
        val r = Random(2268)
        val tokens = listOf("set", "pace", "PACE", "wpm", "WPM", "to", "chapter", "Chapter", "the", "first", "2nd", "three",
            "one", "someone", "x", "_", "é", "?", "open", "never mind", "cancel", "ı", "İ", "K", "1", "12", "123", "1234",
            "12345", "9", "0", "07")
        val fuzz = (0 until 200).map {
            buildString { repeat(1 + r.below(6)) { append(r.pick(tokens)); append(r.pick(listOf(" ", " ", "", "  ", "\t", ",", " "))) } }
        }
        return fixed + fuzz
    }
}
