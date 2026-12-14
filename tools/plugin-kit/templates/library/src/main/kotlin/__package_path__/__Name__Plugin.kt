package __package__

import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/**
 * The plugin's entry point, named by `main` in plugin.json. The server loads library plugins as JARs, but setup
 * connects a library only through a built-in kind until the library connection model lands (#90). Until then this
 * plugin installs and starts, and its [__Name__Provider] is proven by the library contract suite.
 */
class __Name__Plugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.log.info("__label__ is installed; libraries connect through setup once #90 lands.")
    }
}
