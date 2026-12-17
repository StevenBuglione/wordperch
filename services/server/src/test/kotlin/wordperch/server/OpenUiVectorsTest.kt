package wordperch.server

import com.openui.lang.EvaluationContext
import com.openui.lang.Library
import com.openui.lang.OpenUIArray
import com.openui.lang.OpenUIElement
import com.openui.lang.OpenUIInternalApi
import com.openui.lang.OpenUIObject
import com.openui.lang.OpenUIValue
import java.lang.reflect.InvocationTargetException
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import wordperch.server.assistant.ReadingUi
import wordperch.server.assistant.answerLayouts
import wordperch.study.Challenge
import wordperch.study.StudyBlock
import wordperch.study.StudyPage

/**
 * The OpenUI vectors (#268), `tests/fixtures/openui/vectors.json`: what `com.openui:openui-lang:1.3.0` and
 * WordPerch's own checks in `assistant/ReadingUi.kt` decide about a synthetic corpus. The Rust server's
 * `wordperch-openui` parser must decide the same.
 *
 * - **tree:** `ReadingUi`'s private `tree` on a program: accepted with the root `Stack`'s children (component names
 *   and props), or rejected at a stage (`parse`, `evaluate`, `root`, `children`), with the library's `meta` beside it.
 *   Cases marked `dynamic` use the language's expressions, state, queries, actions or code fences, which WordPerch never
 *   writes and its model input can't reach (`answer` only takes calls without arguments); Rust refuses every one of them.
 * - **large:** programs too big to write out, built from a repeated part on both sides.
 * - **fuzz:** token-level mutations of the corpus with a fixed seed, marked `dynamic` as the named cases are.
 * - **answer**, **compose** and **forms:** WordPerch's three uses, the first with every ordering of its blocks.
 *
 * This test fails when the committed file is not what Kotlin decides now. To write it again, run it with
 * `-Pwordperch.test.writeOpenUiVectors=true`.
 */
@OptIn(OpenUIInternalApi::class)
class OpenUiVectorsTest {
    private val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/openui/vectors.json")
    private val write = System.getProperty("wordperch.test.writeOpenUiVectors") == "true"

    private val library = ReadingUi::class.java.getDeclaredField("library").apply { isAccessible = true }.get(ReadingUi) as Library
    private val treeMethod = ReadingUi::class.java.getDeclaredMethod("tree", String::class.java).apply { isAccessible = true }

    @Test fun vectors() {
        val vectors = buildJsonObject {
            put("library", "com.openui:openui-lang:1.3.0")
            put("tree", JsonArray((OpenUiCorpus.programs + OpenUiCorpus.dynamic).map { (name, program) -> treeCase(name, program) }))
            put("large", JsonArray(OpenUiCorpus.large.map { largeCase(it) }))
            put("fuzz", JsonArray(OpenUiCorpus.fuzz(OpenUiCorpus.programs.map { it.second }).map { treeCase(null, it) }))
            put("answer", JsonArray(OpenUiCorpus.answers().map { source ->
                buildJsonObject {
                    put("source", source?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("components", JsonArray(ReadingUi.answer(source).map { JsonPrimitive(it) }))
                }
            }))
            put("compose", JsonArray(OpenUiCorpus.compositions().map { (blocks, questions) -> composeCase(blocks, questions) }))
            putJsonObject("forms") { for ((name, slots) in ReadingUi.forms) put(name, JsonArray(slots.map { JsonPrimitive(it) })) }
        }
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        if (write) {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/openui/vectors.json is not what Kotlin decides now: run this test with -Pwordperch.test.writeOpenUiVectors=true")
    }

    /** The answer layouts WordPerch ships are in the corpus, and its dynamic cases are exactly the ones it lists so. */
    @Test fun corpusCoversWhatWordPerchWrites() {
        for (layout in answerLayouts) assertTrue(layout in OpenUiCorpus.programs.map { it.second }, layout)
        assertEquals(setOf("note", "reflection", "card"), ReadingUi.forms.keys)
        for ((name, program) in OpenUiCorpus.dynamic) assertTrue(dynamic(program), name)
        for ((name, program) in OpenUiCorpus.programs) assertTrue(!dynamic(program), name)
    }

    private fun dynamic(program: String) = OpenUiFragment.dynamic(program)

    // ---- tree ----

    private sealed interface Outcome {
        data class Accepted(val children: List<OpenUIElement>) : Outcome
        data class Rejected(val stage: String) : Outcome
    }

    /** ReadingUi.tree itself, and its stages replayed on the same library to say where a program fails. */
    private fun decide(program: String): Outcome {
        val real = try {
            @Suppress("UNCHECKED_CAST")
            treeMethod.invoke(ReadingUi, program) as List<OpenUIElement>
        } catch (e: InvocationTargetException) {
            null
        }
        val parsed = library.parse(program)
        val meta = parsed.meta
        val stage = when {
            !parsed.hasRoot || meta.incomplete || meta.errors.isNotEmpty() || meta.unresolved.isNotEmpty() || meta.orphaned.isNotEmpty() -> "parse"
            else -> {
                var reported = false
                val root = parsed.evaluateRoot(EvaluationContext(reportError = { reported = true }))
                when {
                    reported -> "evaluate"
                    root == null || root.typeName != "Stack" || root.partial -> "root"
                    (root.props["children"] as? OpenUIArray)?.items.orEmpty().any { it !is OpenUIElement } -> "children"
                    else -> null
                }
            }
        }
        assertEquals(real == null, stage != null, "stages disagree with ReadingUi.tree for $program")
        return real?.let { Outcome.Accepted(it) } ?: Outcome.Rejected(stage!!)
    }

    private fun treeCase(name: String?, program: String): JsonObject = buildJsonObject {
        name?.let { put("name", it) }
        put("program", program)
        if (dynamic(program)) put("dynamic", true)
        val parsed = library.parse(program)
        val meta = parsed.meta
        putJsonObject("meta") {
            put("hasRoot", parsed.hasRoot)
            put("incomplete", meta.incomplete)
            put("errors", JsonArray(meta.errors.map { JsonPrimitive(it.code.wire) }))
            put("unresolved", JsonArray(meta.unresolved.map { JsonPrimitive(it) }))
            put("orphaned", JsonArray(meta.orphaned.map { JsonPrimitive(it) }))
        }
        when (val outcome = decide(program)) {
            is Outcome.Accepted -> put("accepted", JsonArray(outcome.children.map { value(it) }))
            is Outcome.Rejected -> put("rejected", outcome.stage)
        }
    }

    private fun largeCase(case: OpenUiCorpus.Large): JsonObject = buildJsonObject {
        put("name", case.name); put("prefix", case.prefix); put("part", case.part); put("separator", case.separator)
        put("count", case.count); put("suffix", case.suffix)
        when (val outcome = decide(case.program())) {
            is Outcome.Accepted -> putJsonObject("accepted") {
                put("children", outcome.children.size)
                put("first", outcome.children.firstOrNull()?.let { value(it, short = true) } ?: JsonNull)
                put("last", outcome.children.lastOrNull()?.let { value(it, short = true) } ?: JsonNull)
            }
            is Outcome.Rejected -> put("rejected", outcome.stage)
        }
    }

    /**
     * A value as JSON: a component is `{"component", "props"}`, an object `{"object"}`, a number that JSON can't hold
     * `{"number"}`. With [short], a string over 64 UTF-16 units is written `{"length"}`.
     */
    private fun value(v: OpenUIValue?, short: Boolean = false): JsonElement = when (v) {
        null -> JsonNull
        is OpenUIElement -> buildJsonObject {
            put("component", v.typeName)
            putJsonObject("props") { for (k in v.props.keys) put(k, value(v.props[k], short)) }
        }
        is OpenUIArray -> JsonArray(v.items.map { value(it, short) })
        is OpenUIObject -> buildJsonObject { putJsonObject("object") { for (k in v.keys) put(k, value(v[k], short)) } }
        is OpenUIValue.Str -> if (short && v.value.length > 64) buildJsonObject { put("length", v.value.length) } else JsonPrimitive(v.value)
        is OpenUIValue.Num -> if (v.value.isFinite()) JsonPrimitive(v.value) else buildJsonObject { put("number", v.value.toString()) }
        is OpenUIValue.Bool -> JsonPrimitive(v.value)
        is OpenUIValue.Null -> JsonNull
        else -> buildJsonObject { put("other", v.javaClass.simpleName) }
    }

    // ---- compose ----

    private fun composeCase(blocks: List<String>, questions: List<String>): JsonObject = buildJsonObject {
        put("blocks", JsonArray(blocks.map { JsonPrimitive(it) }))
        put("questions", JsonArray(questions.map { JsonPrimitive(it) }))
        val cards = blocks.mapIndexed { i, kind -> StudyBlock(kind, listOf(i), "block $i") }
        val quiz = questions.mapIndexed { i, kind -> Challenge(kind, "question $i", listOf("a", "b"), listOf(0), i, "why $i") }
        try {
            val (b, q) = ReadingUi.compose(cards, quiz)
            putJsonObject("order") {
                put("blocks", JsonArray(b.map { JsonPrimitive(cards.indexOfFirst { c -> c === it }) }))
                put("questions", JsonArray(q.map { JsonPrimitive(quiz.indexOfFirst { c -> c === it }) }))
            }
        } catch (e: IllegalArgumentException) {
            put("refused", true)
        }
    }

    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") { "$indent  " + Json.encodeToString(JsonElement.serializer(), it) }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }

    init {
        // The corpus names every study component the catalogue has, so a new one must be added there too.
        check(OpenUiCorpus.studyKinds == (StudyPage.components + StudyPage.quizTypes)) { "OpenUiCorpus.studyKinds is out of date" }
    }
}
