package fixture.hooks

import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.Hook
import wordperch.plugin.api.HookFailure
import wordperch.plugin.api.PermissionDenied
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.ReaderEvent
import wordperch.plugin.api.ReaderEvents
import wordperch.plugin.api.WordPerchPlugin

/**
 * Records each event id it receives, once, and refuses the first delivery of a highlight whose quote says "busy", so a
 * test can see a retry. It also tries to take an event it was not granted, and records that the host refused.
 */
class HookRecorderPlugin : WordPerchPlugin {
    override fun start(context: PluginContext) {
        context.contribute(ExtensionPoint.Hooks, object : Hook {
            override val id = "recorder"
            override val label = "Record events"
            override val events = setOf(ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.BOOK_FINISHED)

            override suspend fun deliver(event: ReaderEvent) {
                val storage = context.storage
                if (event.highlight?.quote?.contains("busy") == true && storage.get("tried:${event.id}") == null) {
                    storage.put("tried:${event.id}", "1")
                    throw HookFailure("The recorder is busy.", retryAfterSeconds = 5)
                }
                if (storage.get("seen:${event.id}") == null) {
                    storage.put("seen:${event.id}", event.kind)
                    storage.put("count", ((storage.get("count")?.toInt() ?: 0) + 1).toString())
                }
            }
        })
        val refused = try {
            context.contribute(ExtensionPoint.Hooks, object : Hook {
                override val id = "greedy"
                override val label = "Take more"
                override val events = setOf(ReaderEvents.BOOK_ADDED)
                override suspend fun deliver(event: ReaderEvent) = Unit
            })
            false
        } catch (_: PermissionDenied) {
            true
        }
        context.storage.put("greedy-refused", refused.toString())
    }
}
