package wordperch.plugin.api

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/**
 * The closed catalog of view parts. Each maps to one design kit component on every client, so a
 * plugin view looks and behaves like the rest of the app. Adding a part is an API minor release
 * plus an app release that renders it.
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
}

@Serializable
enum class TextStyle { BODY, SECONDARY, FOOTNOTE }

@Serializable
enum class ButtonStyle { PRIMARY, SECONDARY }
