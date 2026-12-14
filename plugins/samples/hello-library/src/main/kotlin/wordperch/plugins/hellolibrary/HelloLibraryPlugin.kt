package wordperch.plugins.hellolibrary

import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. The server loads library plugins as JARs, but setup
 * connects a library only through a built-in kind until the library connection model lands (#90). Until then this
 * plugin installs and starts, and its [HelloLibraryProvider] is proven by the library contract suite.
 */
class HelloLibraryPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.log.info("Hello Library is installed; libraries connect through setup once #90 lands.")
    }
}
