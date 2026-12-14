package wordperch.plugins.helloassistant

import wordperch.plugin.api.Caller
import wordperch.plugin.api.ChoiceOption
import wordperch.plugin.api.PluginStorage
import wordperch.plugin.api.PluginView
import wordperch.plugin.api.TextStyle
import wordperch.plugin.api.ViewAction
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewSlot

/**
 * What Hello Assistant adds to WordPerch's screens: a page in Settings → Plugins, a card on a book's Details, and a row in the
 * reader's More menu. Each is data from the plugin API's view catalog, which the apps draw with their own components, so
 * no plugin code runs on a reader's device. A switch, choice or button names one of its view's `actions`; the server
 * runs that action here, for the reader who asked, and shows the view this returns. Each reader's choices are kept
 * apart under their id, in the plugin's storage (the `storage` permission).
 */
internal class HelloAssistantViews(private val storage: PluginStorage) {
    /** Settings → Plugins → Study style: two choices that are this reader's alone. */
    val settings: PluginView = object : PluginView {
        override val id = "study-style"
        override val slot = ViewSlot.SETTINGS
        override val actions = setOf("summaries", "depth")

        override suspend fun render(request: ViewRequest) = page(request.caller)

        override suspend fun act(action: ViewAction): ViewNode {
            val caller = action.request.caller
            when (action.action) {
                "summaries" -> storage.put(key(caller, "summaries"), (action.on == true).toString())
                "depth" -> action.value?.takeIf { value -> DEPTHS.any { it.value == value } }?.let { storage.put(key(caller, "depth"), it) }
            }
            return page(caller)
        }

        private fun page(caller: Caller) = ViewNode.Section(
            "Study style",
            listOf(
                ViewNode.Toggle("Chapter summaries", "summaries", storage.get(key(caller, "summaries")) == "true",
                    "A short summary of each chapter you finish."),
                ViewNode.Choice("Questions", "depth", DEPTHS, storage.get(key(caller, "depth")) ?: DEPTHS[1].value,
                    accessibilityLabel = "How searching study questions are"),
            ),
            footnote = "Kept on your server, for you alone.",
        )
    }

    /** A book's Details: whether this reader studies the book. */
    val book: PluginView = object : PluginView {
        override val id = "book-study"
        override val slot = ViewSlot.BOOK_DETAIL
        override val actions = setOf("study")

        override suspend fun render(request: ViewRequest) = card(request)

        override suspend fun act(action: ViewAction): ViewNode? {
            val book = action.request.bookId ?: return null
            storage.put(key(action.request.caller, "study/$book"), (action.on == true).toString())
            return card(action.request)
        }

        private fun card(request: ViewRequest): ViewNode? {
            val book = request.bookId ?: return null
            return ViewNode.Section("Hello Assistant", listOf(
                ViewNode.Toggle("Study this book", "study", storage.get(key(request.caller, "study/$book")) == "true",
                    "Questions from each chapter as you finish it."),
            ))
        }
    }

    /** The reader's More menu: mark the chapter that's open to come back to. */
    val reader: PluginView = object : PluginView {
        override val id = "chapter-review"
        override val slot = ViewSlot.READER
        override val actions = setOf("review")

        override suspend fun render(request: ViewRequest) = sheet(request)

        override suspend fun act(action: ViewAction): ViewNode? {
            val place = place(action.request) ?: return null
            val marked = storage.get(key(action.request.caller, place)) == "true"
            if (marked) storage.delete(key(action.request.caller, place)) else storage.put(key(action.request.caller, place), "true")
            return sheet(action.request)
        }

        private fun sheet(request: ViewRequest): ViewNode? {
            val place = place(request) ?: return null
            val marked = storage.get(key(request.caller, place)) == "true"
            return ViewNode.Section("Review later", listOf(
                ViewNode.Text(if (marked) "This chapter is marked for review." else "Mark this chapter to come back to it.", TextStyle.SECONDARY),
                ViewNode.ActionButton(if (marked) "Unmark" else "Mark for review", "review",
                    accessibilityLabel = if (marked) "Unmark this chapter" else "Mark this chapter for review"),
            ))
        }

        private fun place(request: ViewRequest): String? {
            val book = request.bookId ?: return null
            val chapter = request.href ?: return null
            return "review/$book/${chapter.hashCode().toUInt().toString(16)}"
        }
    }

    /** A reader's own key. The owner, who has no reader id, gets a key of their own. */
    private fun key(caller: Caller, name: String) = "reader/${caller.readerId ?: "owner"}/$name"

    companion object {
        val DEPTHS = listOf(ChoiceOption("gentle", "Gentle"), ChoiceOption("standard", "Standard"), ChoiceOption("searching", "Searching"))
    }
}
