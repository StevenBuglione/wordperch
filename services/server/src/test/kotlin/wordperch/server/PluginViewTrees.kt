package wordperch.server

import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.ButtonStyle
import wordperch.plugin.api.ChoiceOption
import wordperch.plugin.api.TextStyle
import wordperch.plugin.api.ViewNode

/**
 * The view trees of `tests/fixtures/plugins/views.json` (#269): every part with its defaults and with every field set,
 * and each limit of [wordperch.plugin.api.problems] just inside and just past its edge.
 */
internal object PluginViewTrees {
    private val ACTIONS = setOf("add", "flip", "pick")

    fun cases(): List<Triple<String, Set<String>, ViewNode>> = parts() + limits() + interactive()

    private fun parts(): List<Triple<String, Set<String>, ViewNode>> = listOf(
        Triple("section with defaults", emptySet(), ViewNode.Section("Greeter", emptyList())),
        Triple("section with a footnote", emptySet(), ViewNode.Section("Greeter", listOf(ViewNode.Text("Hi")), footnote = "As of today.")),
        Triple("text with defaults", emptySet(), ViewNode.Text("Hello, \"reader\" é 📚\n</script>")),
        Triple("text styles", emptySet(), ViewNode.Section("Styles", TextStyle.entries.map { ViewNode.Text(it.name.lowercase(), it) })),
        Triple("row", emptySet(), ViewNode.Row("Pages", "321")),
        Triple("chips", emptySet(), ViewNode.Chips(listOf("Fiction", "History"))),
        Triple("empty chips", emptySet(), ViewNode.Chips(emptyList())),
        Triple("link", emptySet(), ViewNode.Link("Open Library", "https://openlibrary.org/works/OL1W")),
        Triple("button with defaults", emptySet(), ViewNode.Button("Say hello", "hello/reader")),
        Triple("button with a body", emptySet(), ViewNode.Button("Count", "count", buildJsonObject {
            put("by", 2); put("note", "x"); put("nested", buildJsonObject { put("ok", true) }); put("nothing", kotlinx.serialization.json.JsonNull)
        }, ButtonStyle.PRIMARY)),
        Triple("button with a string body", emptySet(), ViewNode.Button("Echo", "echo/Back_2", JsonPrimitive("text"))),
        Triple("progress values", emptySet(), ViewNode.Section("Progress", listOf(0.0, 0.5, 1.0, 1.0 / 3, 0.1 + 0.2, 1e-7).map {
            ViewNode.Progress("At $it", it)
        })),
    )

    private fun limits(): List<Triple<String, Set<String>, ViewNode>> {
        val label120 = "l".repeat(120)
        fun texts(n: Int) = List(n) { ViewNode.Text("t$it") }
        return listOf(
            Triple("labels at their limits", emptySet(), ViewNode.Section(label120, listOf(ViewNode.Text("t".repeat(2000)),
                ViewNode.Row(label120, "v".repeat(120))), footnote = "f".repeat(2000))),
            Triple("labels past their limits", emptySet(), ViewNode.Section("s".repeat(121), listOf(ViewNode.Text("t".repeat(2001)),
                ViewNode.Row("r".repeat(121), "v".repeat(121))), footnote = "f".repeat(2001))),
            Triple("blank labels", emptySet(), ViewNode.Section(" ", listOf(ViewNode.Row("", "value"), ViewNode.Chips(listOf("ok", "\t")),
                ViewNode.Link(" ", "https://example.org"), ViewNode.Button("", "go"), ViewNode.Progress("  ", 0.5)))),
            Triple("sections three deep", emptySet(), ViewNode.Section("1", listOf(ViewNode.Section("2", listOf(ViewNode.Section("3", texts(1))))))),
            Triple("sections four deep", emptySet(),
                ViewNode.Section("1", listOf(ViewNode.Section("2", listOf(ViewNode.Section("3", listOf(ViewNode.Section("4", texts(1))))))))),
            Triple("fifty children", emptySet(), ViewNode.Section("Many", texts(50))),
            Triple("fifty-one children", emptySet(), ViewNode.Section("Many", texts(51))),
            Triple("two hundred parts", emptySet(), ViewNode.Section("Big", List(4) { s -> ViewNode.Section("s$s", texts(if (s == 3) 45 else 50)) })),
            Triple("two hundred and one parts", emptySet(), ViewNode.Section("Big", List(5) { s -> ViewNode.Section("s$s", texts(50)) })),
            Triple("twenty chips", emptySet(), ViewNode.Chips(List(20) { "c$it" })),
            Triple("twenty-one chips", emptySet(), ViewNode.Chips(List(21) { "c$it" })),
            Triple("links that aren't https", emptySet(), ViewNode.Section("Links", listOf(ViewNode.Link("Plain", "http://example.org"),
                ViewNode.Link("Long", "https://example.org/" + "a".repeat(1981)), ViewNode.Link("Edge", "https://example.org/" + "a".repeat(1980)),
                ViewNode.Link("Script", "javascript:alert(1)")))),
            Triple("button endpoints", emptySet(), ViewNode.Section("Buttons", listOf("hello", "a/B_c-1", "Hello", "a//b", "/a", "a/", "a/{b}", "")
                .map { ViewNode.Button("Go", it) })),
            Triple("progress past its range", emptySet(), ViewNode.Section("Progress", listOf(-0.01, 1.01).map { ViewNode.Progress("p", it) })),
        )
    }

    private fun interactive(): List<Triple<String, Set<String>, ViewNode>> {
        val options = listOf(ChoiceOption("short", "Short"), ChoiceOption("long", "Long"))
        return listOf(
            Triple("action with defaults", ACTIONS, ViewNode.ActionButton("Add one", "add")),
            Triple("action with every field", ACTIONS, ViewNode.ActionButton("Add", "add", ButtonStyle.PRIMARY, "Add one to the count")),
            Triple("toggle with defaults", ACTIONS, ViewNode.Toggle("Summaries", "flip", on = false)),
            Triple("toggle with every field", ACTIONS, ViewNode.Toggle("Summaries", "flip", true, "Show chapter summaries.", "Chapter summaries")),
            Triple("choice with defaults", ACTIONS, ViewNode.Choice("Depth", "pick", options, "short")),
            Triple("choice with every field", ACTIONS, ViewNode.Choice("Depth", "pick", options, "long", "Study depth")),
            Triple("undeclared actions", setOf("add"), ViewNode.Section("Actions", listOf(ViewNode.ActionButton("Go", "go"),
                ViewNode.Toggle("T", "flip", true), ViewNode.Choice("C", "pick", options, "short")))),
            Triple("no actions declared", emptySet(), ViewNode.ActionButton("Add", "add")),
            Triple("choice limits", ACTIONS, ViewNode.Section("Choices", listOf(
                ViewNode.Choice("One option", "pick", options.take(1), "short"),
                ViewNode.Choice("Twelve", "pick", List(12) { ChoiceOption("v$it", "V$it") }, "v11"),
                ViewNode.Choice("Thirteen", "pick", List(13) { ChoiceOption("v$it", "V$it") }, "v0"),
                ViewNode.Choice("Repeated", "pick", listOf(ChoiceOption("a", "A"), ChoiceOption("a", "Again")), "a"),
                ViewNode.Choice("Missing", "pick", options, "medium"),
                ViewNode.Choice("Values", "pick", listOf(ChoiceOption("", "Empty"), ChoiceOption("x".repeat(201), "Long"),
                    ChoiceOption("y".repeat(200), " ")), "y".repeat(200)),
            ))),
            Triple("blank accessibility labels", ACTIONS, ViewNode.Section("Labels", listOf(ViewNode.ActionButton("Add", "add", accessibilityLabel = ""),
                ViewNode.Toggle("T", "flip", false, description = "d".repeat(2001), accessibilityLabel = "a".repeat(121)),
                ViewNode.Choice("C", "pick", options, "short", accessibilityLabel = " ")))),
        )
    }
}
