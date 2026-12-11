package fixture.broken

import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.WordPerchPlugin

/** Fails while starting, and tries to reach the server's internals, which it must not see. */
class BrokenPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        Class.forName("wordperch.plugin.host.PluginHost")
        error("unreachable")
    }
}
