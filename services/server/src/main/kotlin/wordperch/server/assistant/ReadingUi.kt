package wordperch.server.assistant

import wordperch.study.StudyBlock
import wordperch.study.Challenge
import wordperch.study.StudyPage
import com.openui.lang.EvaluationContext
import com.openui.lang.Library
import com.openui.lang.OpenUIArray
import com.openui.lang.OpenUIElement
import com.openui.lang.OpenUIInternalApi
import kotlinx.serialization.json.*

/**
 * The official JVM parser resolves component props once for every client. Keep the 1.3 evaluator
 * opt-in here. Only identifiers from our catalog travel to native views, never executable actions,
 * remote links, book text or model-supplied form values.
 */
@OptIn(OpenUIInternalApi::class)
internal object ReadingUi {
    private val evidence = setOf("Sources", "Trail", "Compare")
    private val blocks = evidence + setOf("Summary", "Recall", "Practice")
    private val fields = setOf("Thought", "Idea", "Reason", "Question", "Answer", "Tags")
    private val studyTypes = (StudyPage.components + StudyPage.quizTypes).mapTo(mutableSetOf()) { "Study$it" }
    private val library = Library.fromJson(buildJsonObject {
        put("root", "Stack")
        putJsonObject("schema") {
            putJsonObject("\$defs") {
                for (name in blocks + fields + studyTypes + setOf("Stack", "Entry")) putJsonObject(name) {
                    put("type", "object")
                    putJsonObject("properties") {
                        if (name in studyTypes) putJsonObject("slot") { put("type", "string") }
                        if (name == "Entry") putJsonObject("name") { put("type", "string") }
                        if (name == "Stack" || name == "Entry") putJsonObject("children") {
                            put("type", "array")
                            putJsonObject("items") {}
                        }
                    }
                }
            }
        }
    }.toString())

    private fun children(element: OpenUIElement) = (element.props["children"] as? OpenUIArray)?.items
        ?.map { it as? OpenUIElement ?: error("Expected component") }.orEmpty()

    private fun tree(program: String): List<OpenUIElement> {
        val parsed = library.parse(program)
        require(parsed.hasRoot && !parsed.meta.incomplete && parsed.meta.errors.isEmpty() &&
            parsed.meta.unresolved.isEmpty() && parsed.meta.orphaned.isEmpty())
        val root = requireNotNull(parsed.evaluateRoot(EvaluationContext(reportError = { error(it.code.wire) })))
        require(root.typeName == "Stack" && !root.partial)
        return children(root)
    }

    // Keep model input bounded before parsing. A dynamic layout can reorder components, but a
    // recall prompt always precedes the answer and its source can never be removed.
    private val program = Regex("""root\s*=\s*Stack\(\[\s*[A-Za-z]+\(\)(?:\s*,\s*[A-Za-z]+\(\)){1,3}\s*]\)""")
    fun answer(source: String?): List<String> {
        if (source == null || source.length > 160 || !program.matches(source)) return emptyList()
        val names = try { tree(source).map { it.typeName } } catch (_: Exception) { return emptyList() }
        if (names.any { it !in blocks } || names.distinct() != names || "Summary" !in names ||
            names.count { it in evidence } != 1 || "Recall" in names && names.first() != "Recall" ||
            "Practice" in names && (names.last() != "Practice" || "Recall" in names)) return emptyList()
        return names
    }

    /**
     * Compile a bounded study program from approved component calls. Each call binds to an
     * immutable evidence/quiz slot. Text, actions and locators never enter the language.
     */
    fun compose(blocks: List<StudyBlock>, questions: List<Challenge>): Pair<List<StudyBlock>, List<Challenge>> {
        val kinds = blocks.map { it.kind } + questions.map { it.kind }
        require(kinds.size <= 46 && blocks.all { it.kind in StudyPage.components } && questions.all { it.kind in StudyPage.quizTypes })
        if (kinds.isEmpty()) return emptyList<StudyBlock>() to emptyList()
        val refs = kinds.indices.joinToString(", ") { "part$it" }
        val program = buildString {
            appendLine("root = Stack([$refs])")
            kinds.forEachIndexed { i, name -> appendLine("""part$i = Study$name("$i")""") }
        }
        val slots = tree(program).map { node ->
            val i = requireNotNull(node.props["slot"]?.stringOrNull()?.toIntOrNull())
            require(i in kinds.indices && node.typeName == "Study${kinds[i]}")
            i
        }
        require(slots.sorted() == kinds.indices.toList())
        return slots.filter { it < blocks.size }.map { blocks[it] } to
            slots.filter { it >= blocks.size }.map { questions[it - blocks.size] }
    }

    /** Forms are authored here and compiled with the same library as explanations. No model call
     * is needed to write, switch formats, revise or review a card. Field state stays on the device. */
    val forms: Map<String, List<String>> by lazy {
        val source = """
            root = Stack([note, reflection, card])
            note = Entry("note", [Thought(), Tags()])
            reflection = Entry("reflection", [Idea(), Reason(), Tags()])
            card = Entry("card", [Question(), Answer(), Tags()])
        """.trimIndent()
        tree(source).associate { form ->
            require(form.typeName == "Entry")
            val name = requireNotNull(form.props["name"]?.stringOrNull())
            val slots = children(form).map { it.typeName }
            require(slots.isNotEmpty() && slots.all { it in fields })
            name to slots
        }
    }
}
