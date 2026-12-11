package fixture.greeter

import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.Access
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginEndpoint
import wordperch.plugin.api.PluginResponse
import wordperch.plugin.api.PluginView
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewSlot
import wordperch.plugin.api.WordPerchPlugin
import kotlin.time.Duration.Companion.seconds

/** Version 1 greets in English and counts its calls in storage. */
class GreeterPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.Endpoints, PluginEndpoint(PluginEndpoint.Method.GET, "hello/{name}", Access.READER) { request ->
            val count = (context.storage.get("calls")?.toInt() ?: 0) + 1
            context.storage.put("calls", count.toString())
            PluginResponse.ok(buildJsonObject {
                put("greeting", "Hello, ${request.pathParameters["name"]}")
                put("version", 1)
                put("calls", count)
            })
        })
        context.contribute(ExtensionPoint.Endpoints, PluginEndpoint(PluginEndpoint.Method.GET, "slow", Access.READER) {
            kotlinx.coroutines.delay(1_500)
            PluginResponse.ok(JsonPrimitive("finished by version 1"))
        })
        context.contribute(ExtensionPoint.Views, object : PluginView {
            override val id = "greeting"
            override val slot = ViewSlot.HOME
            override suspend fun render(request: ViewRequest) = ViewNode.Section("Greeter", listOf(ViewNode.Text("Hello from version 1")))
        })
        context.schedule("tick", 1.seconds) {
            context.storage.put("ticks", ((context.storage.get("ticks")?.toInt() ?: 0) + 1).toString())
        }
    }
}
