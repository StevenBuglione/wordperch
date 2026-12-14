package fixture.views

import wordperch.plugin.api.Access
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginView
import wordperch.plugin.api.ViewAction
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewSlot
import wordperch.plugin.api.WordPerchPlugin
import java.util.concurrent.ConcurrentHashMap

/**
 * A test fixture for plugin views (#107): a counter kept for each reader, a view that breaks the catalog's rules, an
 * owner-only view, and a reader view that shows what it was told. It asks for no permissions, so it never gets a book's
 * title.
 */
class ViewLabPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        val counts = ConcurrentHashMap<String, Int>()
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "counter"
            override val slot = ViewSlot.SETTINGS
            override val actions = setOf("add", "break")
            private fun page(request: ViewRequest) = ViewNode.Section("Counter", listOf(
                ViewNode.Row("Count", "${counts[request.caller.readerId ?: "owner"] ?: 0}"),
                ViewNode.ActionButton("Add one", "add"),
            ))
            override suspend fun render(request: ViewRequest) = page(request)
            override suspend fun act(action: ViewAction): ViewNode = when (action.action) {
                "add" -> { counts.merge(action.request.caller.readerId ?: "owner", 1, Int::plus); page(action.request) }
                // Names an action the view never declared, so the server must refuse to show it.
                else -> ViewNode.ActionButton("Fly", "fly")
            }
        })
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "unsafe"
            override val slot = ViewSlot.SETTINGS
            override suspend fun render(request: ViewRequest) = ViewNode.Link("Plain address", "http://example.test/")
        })
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "owner"
            override val slot = ViewSlot.SETTINGS
            override val access = Access.OWNER
            override val actions = setOf("go")
            override suspend fun render(request: ViewRequest) = ViewNode.Text("For the owner")
        })
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "where"
            override val slot = ViewSlot.READER
            override suspend fun render(request: ViewRequest) = ViewNode.Section("Where", listOf(
                ViewNode.Text("title=${request.book?.title ?: "withheld"}"),
                ViewNode.Text("book=${request.bookId} href=${request.href}"),
            ))
        })
    }
}
