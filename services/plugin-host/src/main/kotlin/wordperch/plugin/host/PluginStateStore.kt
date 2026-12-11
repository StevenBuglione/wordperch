package wordperch.plugin.host

import java.util.concurrent.ConcurrentHashMap

/** The owner's decisions about one plugin, kept by the server across restarts and upgrades. */
data class PluginRecord(
    val id: String,
    val enabled: Boolean,
    val granted: Set<String>,
    val settings: Map<String, String>,
)

/** Where the host keeps plugin decisions and each plugin's private storage. */
interface PluginStateStore {
    fun record(id: String): PluginRecord?
    fun save(record: PluginRecord)
    fun delete(id: String)

    fun get(pluginId: String, key: String): String?
    fun put(pluginId: String, key: String, value: String)
    fun remove(pluginId: String, key: String)
    fun keys(pluginId: String, prefix: String): List<String>
}

/** For tests and for a host run without a database. */
class InMemoryPluginStateStore : PluginStateStore {
    private val records = ConcurrentHashMap<String, PluginRecord>()
    private val values = ConcurrentHashMap<Pair<String, String>, String>()

    override fun record(id: String) = records[id]
    override fun save(record: PluginRecord) { records[record.id] = record }
    override fun delete(id: String) {
        records.remove(id)
        values.keys.removeIf { it.first == id }
    }

    override fun get(pluginId: String, key: String) = values[pluginId to key]
    override fun put(pluginId: String, key: String, value: String) { values[pluginId to key] = value }
    override fun remove(pluginId: String, key: String) { values.remove(pluginId to key) }
    override fun keys(pluginId: String, prefix: String) =
        values.keys.filter { it.first == pluginId && it.second.startsWith(prefix) }.map { it.second }.sorted()
}
