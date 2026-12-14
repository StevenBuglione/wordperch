package fixture.boundary

import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.plugin.api.Access
import wordperch.plugin.api.BookQuery
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.MetadataCandidate
import wordperch.plugin.api.MetadataSource
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginEndpoint
import wordperch.plugin.api.PluginResponse
import wordperch.plugin.api.WordPerchPlugin

/**
 * A test fixture for the extension points' limits (#106). It holds only `network:127.0.0.1`, tries what it may not do,
 * and reports each outcome: the exception's class name, or the status an allowed request got.
 */
class BoundaryLabPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        // A metadata source needs library:read, which this plugin was never granted.
        val metadata = runCatching {
            context.contribute(ExtensionPoint.MetadataSources, object : MetadataSource {
                override val id = "lab"
                override val label = "Lab"
                override suspend fun lookup(query: BookQuery) = emptyList<MetadataCandidate>()
            })
        }.exceptionOrNull()?.javaClass?.simpleName ?: "contributed"

        context.contribute(ExtensionPoint.Endpoints, PluginEndpoint(PluginEndpoint.Method.GET, "probe/{port}", Access.READER) { request ->
            val base = "http://127.0.0.1:${request.pathParameters["port"]}"
            suspend fun outcome(call: suspend () -> Int) = try { "status ${call()}" } catch (error: Exception) { error.javaClass.simpleName }
            PluginResponse.ok(buildJsonObject {
                put("metadata", metadata)
                put("storage", outcome { context.storage.get("anything"); 0 })
                put("allowed", outcome { context.http.get("$base/ok").status })
                put("plainHttpElsewhere", outcome { context.http.get("http://books.example/").status })
                put("unlistedHost", outcome { context.http.get("https://books.example/").status })
                put("localhostByName", outcome { context.http.get("http://localhost:${request.pathParameters["port"]}/ok").status })
                put("credentials", outcome { context.http.get("http://user:secret@127.0.0.1:${request.pathParameters["port"]}/ok").status })
                put("redirect", outcome { context.http.get("$base/redirect").status })
                put("largeAnswer", outcome { context.http.get("$base/large").status })
                put("largeRequest", outcome { context.http.post("$base/ok", "x".repeat(1024 * 1024 + 1)).status })
            })
        })
        context.contribute(ExtensionPoint.Endpoints, PluginEndpoint(PluginEndpoint.Method.GET, "owner", Access.OWNER) {
            PluginResponse.ok(JsonPrimitive("for the owner"))
        })
    }
}
