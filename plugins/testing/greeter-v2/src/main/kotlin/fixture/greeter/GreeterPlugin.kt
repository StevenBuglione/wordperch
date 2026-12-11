package fixture.greeter

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.Access
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginEndpoint
import wordperch.plugin.api.PluginResponse
import wordperch.plugin.api.WordPerchPlugin

/** Version 2 greets in Spanish: new code under the same id, loaded without a restart. */
class GreeterPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.Endpoints, PluginEndpoint(PluginEndpoint.Method.GET, "hello/{name}", Access.READER) { request ->
            val count = (context.storage.get("calls")?.toInt() ?: 0) + 1
            context.storage.put("calls", count.toString())
            PluginResponse.ok(buildJsonObject {
                put("greeting", "Hola, ${request.pathParameters["name"]}")
                put("version", 2)
                put("calls", count)
            })
        })
    }
}
