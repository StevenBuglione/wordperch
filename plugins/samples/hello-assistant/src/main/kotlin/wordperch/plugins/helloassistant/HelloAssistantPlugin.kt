package wordperch.plugins.helloassistant

import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. It adds Hello Assistant to the server's reading assistants,
 * and its views to Settings, a book's Details and the reader's More menu; the server withdraws them when the plugin
 * stops. The assistant needs `text:read` and the views keep each reader's choices with `storage`, as plugin.json asks.
 */
class HelloAssistantPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.ReadingAssistants, HelloAssistantAssistant(HelloAssistantModel.FirstSentence()))
        val views = HelloAssistantViews(context.storage)
        for (view in listOf(views.settings, views.book, views.reader)) context.contribute(ExtensionPoint.Views, view)
    }
}
