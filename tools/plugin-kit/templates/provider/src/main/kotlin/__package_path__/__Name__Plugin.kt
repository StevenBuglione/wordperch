package __package__

import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. The server runs AI providers that are built in today;
 * registering one from a plugin waits for provider registration (#94, #191). Until then this plugin installs and
 * starts, and its [__Name__Provider] is proven by the provider contract suite.
 */
class __Name__Plugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.log.info("__label__ is installed; plugin AI providers register once #191 lands.")
    }
}
