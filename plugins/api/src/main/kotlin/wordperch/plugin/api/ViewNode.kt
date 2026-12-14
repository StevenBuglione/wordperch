package wordperch.plugin.api

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/**
 * The closed catalog of view parts. Each maps to one design kit component on every client, so a
 * plugin view looks and behaves like the rest of the app. Adding a part is an API minor release
 * plus an app release that renders it; an older app skips a part it doesn't know.
 *
 * A view is data only: no code, script or web page reaches a device. The interactive parts
 * ([ActionButton], [Toggle] and [Choice]) name one of the view's own [PluginView.actions], which
 * the server runs and answers with the view's new tree (#107). See docs/v2.0/platform/plugin-ui.md
 * and the catalog's JSON Schema, tools/plugin-kit/view.schema.json.
 *
 * Every part has an accessibility label: the newer parts take an explicit [ActionButton.accessibilityLabel]
 * and the rest are read by their visible text.
 */
@Serializable
sealed class ViewNode {
    /** A titled group: a card on the TV and web, a list section on phones. */
    @Serializable @SerialName("section")
    data class Section(val title: String, val children: List<ViewNode>, val footnote: String? = null) : ViewNode()

    @Serializable @SerialName("text")
    data class Text(val text: String, val style: TextStyle = TextStyle.BODY) : ViewNode()

    /** A settings-style row: a label and its value. */
    @Serializable @SerialName("row")
    data class Row(val label: String, val value: String) : ViewNode()

    @Serializable @SerialName("chips")
    data class Chips(val labels: List<String>) : ViewNode()

    /** Opens an https address outside the app. Not shown on the TV, which has no browser. */
    @Serializable @SerialName("link")
    data class Link(val label: String, val url: String) : ViewNode()

    /** Calls one of the plugin's own endpoints, then renders the view again. */
    @Serializable @SerialName("button")
    data class Button(
        val label: String,
        val endpoint: String,
        val body: JsonElement? = null,
        val style: ButtonStyle = ButtonStyle.SECONDARY,
    ) : ViewNode()

    /** A value from 0 to 1, drawn as the kit's progress bar. */
    @Serializable @SerialName("progress")
    data class Progress(val label: String, val value: Double) : ViewNode()

    /**
     * A button that runs one of the view's own [PluginView.actions] on the server, which answers
     * with the view's new tree. Since plugin API 1.10. [accessibilityLabel] replaces [label] for
     * VoiceOver and TalkBack when the label alone doesn't say what happens.
     */
    @Serializable @SerialName("action")
    data class ActionButton(
        val label: String,
        val action: String,
        val style: ButtonStyle = ButtonStyle.SECONDARY,
        val accessibilityLabel: String? = null,
    ) : ViewNode()

    /** A switch. Turning it runs [action] with the new state as [ViewAction.on]. Since plugin API 1.10. */
    @Serializable @SerialName("toggle")
    data class Toggle(
        val label: String,
        val action: String,
        val on: Boolean,
        val description: String? = null,
        val accessibilityLabel: String? = null,
    ) : ViewNode()

    /**
     * One choice among 2 to 12 [options]. Picking one runs [action] with its value as
     * [ViewAction.value]. [selected] must be one of the options' values. Since plugin API 1.10.
     */
    @Serializable @SerialName("choice")
    data class Choice(
        val label: String,
        val action: String,
        val options: List<ChoiceOption>,
        val selected: String,
        val accessibilityLabel: String? = null,
    ) : ViewNode()
}

@Serializable
data class ChoiceOption(val value: String, val label: String)

/**
 * Why the server would drop this tree instead of showing it, or nothing when it is fine (#107). The server checks
 * every tree a view returns against these limits, and a plugin's own tests can run the same check:
 * links are https, interactive parts name only the view's declared [actions], a choice's selection is one of its
 * 2 to 12 options, and the tree stays small enough to draw on a phone or a TV.
 */
fun ViewNode.problems(actions: Set<String>): List<String> = buildList {
    var parts = 0
    fun text(where: String, value: String, limit: Int = ViewLimits.TEXT) { if (value.length > limit) add("$where is over $limit characters") }
    fun label(where: String, value: String) {
        if (value.isBlank()) add("$where is blank") else text(where, value, ViewLimits.LABEL)
    }
    fun action(where: String, name: String) { if (name !in actions) add("$where names '$name', which the view doesn't declare") }
    fun visit(node: ViewNode, depth: Int) {
        if (++parts == ViewLimits.PARTS + 1) add("the view has more than ${ViewLimits.PARTS} parts")
        if (depth > ViewLimits.DEPTH) { add("sections nest deeper than ${ViewLimits.DEPTH} levels"); return }
        when (node) {
            is ViewNode.Section -> {
                label("a section's title", node.title)
                if (node.children.size > ViewLimits.CHILDREN) add("a section has more than ${ViewLimits.CHILDREN} parts")
                node.footnote?.let { text("a footnote", it) }
                node.children.forEach { visit(it, depth + 1) }
            }
            is ViewNode.Text -> text("a text", node.text)
            is ViewNode.Row -> { label("a row's label", node.label); text("a row's value", node.value, ViewLimits.LABEL) }
            is ViewNode.Chips -> {
                if (node.labels.size > 20) add("chips are limited to 20")
                node.labels.forEach { label("a chip", it) }
            }
            is ViewNode.Link -> {
                label("a link's label", node.label)
                if (!node.url.startsWith("https://") || node.url.length > 2000) add("a link must be an https address of at most 2000 characters")
            }
            is ViewNode.Button -> {
                label("a button's label", node.label)
                if (!node.endpoint.matches(Regex("[a-z0-9-]+(/[A-Za-z0-9_-]+)*"))) add("a button's endpoint '${node.endpoint}' is not a plugin path")
            }
            is ViewNode.Progress -> {
                label("a progress bar's label", node.label)
                if (node.value !in 0.0..1.0) add("a progress value must be from 0 to 1")
            }
            is ViewNode.ActionButton -> {
                label("an action's label", node.label)
                action("an action button", node.action)
                node.accessibilityLabel?.let { label("an accessibility label", it) }
            }
            is ViewNode.Toggle -> {
                label("a switch's label", node.label)
                action("a switch", node.action)
                node.description?.let { text("a switch's description", it) }
                node.accessibilityLabel?.let { label("an accessibility label", it) }
            }
            is ViewNode.Choice -> {
                label("a choice's label", node.label)
                action("a choice", node.action)
                if (node.options.size !in 2..12) add("a choice has 2 to 12 options")
                node.options.forEach {
                    label("an option's label", it.label)
                    if (it.value.isEmpty() || it.value.length > 200) add("an option's value is 1 to 200 characters")
                }
                if (node.options.map { it.value }.toSet().size != node.options.size) add("a choice's options repeat a value")
                if (node.options.none { it.value == node.selected }) add("a choice's selected value '${node.selected}' is not one of its options")
                node.accessibilityLabel?.let { label("an accessibility label", it) }
            }
        }
    }
    visit(this@problems, 1)
}

/** The size limits [problems] applies. */
object ViewLimits {
    const val PARTS = 200
    const val DEPTH = 3
    const val CHILDREN = 50
    const val TEXT = 2000
    const val LABEL = 120
}

@Serializable
enum class TextStyle { BODY, SECONDARY, FOOTNOTE }

@Serializable
enum class ButtonStyle { PRIMARY, SECONDARY }
