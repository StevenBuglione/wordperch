package wordperch.plugins.helloprovider

import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. The server runs AI providers that are built in today;
 * registering one from a plugin waits for provider registration (#94, #191). Until then this plugin installs and
 * starts, and its [HelloProviderProvider] is proven by the provider contract suite.
 */
class HelloProviderPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.log.info("Hello Provider is installed; plugin AI providers register once #191 lands.")
    }
}
