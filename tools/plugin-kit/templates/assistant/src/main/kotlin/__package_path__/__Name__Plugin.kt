package __package__

import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. It adds __label__ to the server's reading assistants;
 * the server withdraws it when the plugin stops. Contributing it needs `text:read`, which plugin.json asks for.
 */
class __Name__Plugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.ReadingAssistants, __Name__Assistant(__Name__Model.FirstSentence()))
    }
}
