package wordperch.server.plugins

import kotlinx.serialization.json.Json
import wordperch.plugin.host.PluginRecord
import wordperch.plugin.host.PluginStateStore
import wordperch.server.install.Store
import java.time.Instant

/** Keeps plugin decisions and storage in the server's SQLite database. */
internal class SqlitePluginStateStore(private val store: Store) : PluginStateStore {
    private val now get() = Instant.now().epochSecond

    override fun record(id: String): PluginRecord? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT enabled, granted_json, settings_json FROM plugin_installation WHERE id = ?").use { statement ->
            statement.setString(1, id)
            statement.executeQuery().use { row ->
                if (!row.next()) null else PluginRecord(
                    id, row.getInt(1) == 1,
                    Json.decodeFromString<List<String>>(row.getString(2)).toSet(),
                    Json.decodeFromString<Map<String, String>>(row.getString(3)),
                )
            }
        }
    }

    override fun save(record: PluginRecord) = store.transaction { db ->
        db.prepareStatement(
            """INSERT INTO plugin_installation(id, enabled, granted_json, settings_json, updated_at) VALUES (?,?,?,?,?)
               ON CONFLICT(id) DO UPDATE SET enabled = excluded.enabled, granted_json = excluded.granted_json,
               settings_json = excluded.settings_json, updated_at = excluded.updated_at""",
        ).use {
            it.setString(1, record.id)
            it.setInt(2, if (record.enabled) 1 else 0)
            it.setString(3, Json.encodeToString(record.granted.sorted()))
            it.setString(4, Json.encodeToString(record.settings))
            it.setLong(5, now)
            it.executeUpdate()
        }
        Unit
    }

    override fun delete(id: String) = store.transaction { db ->
        for (sql in listOf("DELETE FROM plugin_installation WHERE id = ?", "DELETE FROM plugin_storage WHERE plugin_id = ?")) {
            db.prepareStatement(sql).use { it.setString(1, id); it.executeUpdate() }
        }
    }

    override fun get(pluginId: String, key: String): String? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT value FROM plugin_storage WHERE plugin_id = ? AND key = ?").use { statement ->
            statement.setString(1, pluginId)
            statement.setString(2, key)
            statement.executeQuery().use { if (it.next()) it.getString(1) else null }
        }
    }

    override fun put(pluginId: String, key: String, value: String) = store.transaction { db ->
        db.prepareStatement(
            """INSERT INTO plugin_storage(plugin_id, key, value, updated_at) VALUES (?,?,?,?)
               ON CONFLICT(plugin_id, key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at""",
        ).use {
            it.setString(1, pluginId)
            it.setString(2, key)
            it.setString(3, value)
            it.setLong(4, now)
            it.executeUpdate()
        }
        Unit
    }

    override fun remove(pluginId: String, key: String) = store.transaction { db ->
        db.prepareStatement("DELETE FROM plugin_storage WHERE plugin_id = ? AND key = ?").use {
            it.setString(1, pluginId)
            it.setString(2, key)
            it.executeUpdate()
        }
        Unit
    }

    override fun keys(pluginId: String, prefix: String): List<String> = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT key FROM plugin_storage WHERE plugin_id = ? AND substr(key, 1, ?) = ? ORDER BY key").use { statement ->
            statement.setString(1, pluginId)
            statement.setInt(2, prefix.length)
            statement.setString(3, prefix)
            statement.executeQuery().use { row -> buildList { while (row.next()) add(row.getString(1)) } }
        }
    }
}
