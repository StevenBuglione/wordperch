package wordperch.plugins.helloassistant

import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. It adds Hello Assistant to the server's reading assistants;
 * the server withdraws it when the plugin stops. Contributing it needs `text:read`, which plugin.json asks for.
 */
class HelloAssistantPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.ReadingAssistants, HelloAssistantAssistant(HelloAssistantModel.FirstSentence()))
    }
}
