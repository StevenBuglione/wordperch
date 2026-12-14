package wordperch.plugins.helloassistant

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.Access
import wordperch.plugin.api.Caller
import wordperch.plugin.api.PluginStorage
import wordperch.plugin.api.ViewAction
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.problems
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * The views keep to the catalog's limits, which the server checks before a reader sees them, and each reader's
 * choices stay theirs. Synthetic readers only.
 */
class HelloAssistantViewsTest {
    private val storage = object : PluginStorage {
        val values = mutableMapOf<String, String>()
        override fun get(key: String) = values[key]
        override fun put(key: String, value: String) { values[key] = value }
        override fun delete(key: String) { values.remove(key) }
        override fun keys(prefix: String) = values.keys.filter { it.startsWith(prefix) }
    }
    private val views = HelloAssistantViews(storage)
    private val ada = ViewRequest(Caller(Access.READER, "ada"), null, "book-1", "chapter-2.xhtml")
    private val ben = ViewRequest(Caller(Access.READER, "ben"), null, "book-1", "chapter-2.xhtml")

    private fun section(node: ViewNode?) = assertIs<ViewNode.Section>(assertNotNull(node)).children

    @Test fun everyViewKeepsToTheCatalogsLimits() = runBlocking {
        for (view in listOf(views.settings, views.book, views.reader)) {
            val node = assertNotNull(view.render(ada), view.id)
            assertEquals(emptyList(), node.problems(view.actions), view.id)
        }
    }

    @Test fun eachReadersChoicesStayTheirs() = runBlocking {
        val after = views.settings.act(ViewAction("summaries", ada, on = true))
        assertEquals(true, assertIs<ViewNode.Toggle>(section(after)[0]).on)
        assertEquals(false, assertIs<ViewNode.Toggle>(section(views.settings.render(ben))[0]).on, "another reader's switch is untouched")

        views.settings.act(ViewAction("depth", ada, value = "searching"))
        assertEquals("searching", assertIs<ViewNode.Choice>(section(views.settings.render(ada))[1]).selected)
        views.settings.act(ViewAction("depth", ada, value = "not-an-option"))
        assertEquals("searching", assertIs<ViewNode.Choice>(section(views.settings.render(ada))[1]).selected, "an unknown value changes nothing")
    }

    @Test fun aChapterMarkedForReviewIsMarkedOnlyForItsReader() = runBlocking {
        val marked = section(views.reader.act(ViewAction("review", ada)))
        assertEquals("Unmark", assertIs<ViewNode.ActionButton>(marked[1]).label)
        assertEquals("Mark for review", assertIs<ViewNode.ActionButton>(section(views.reader.render(ben))[1]).label)
        assertTrue(views.reader.render(ada.copy(href = null)) == null, "without a chapter there is nothing to mark")
    }
}
