package wordperch.plugin.api

import kotlinx.serialization.Serializable

/**
 * The manifest a plugin JAR carries at [PATH]. The host reads it before loading any code, so an
 * owner sees the permissions a plugin wants before it runs.
 */
@Serializable
data class PluginManifest(
    val id: String,
    val name: String,
    val version: String,
    val api: Int,
    val main: String,
    val description: String = "",
    val author: String = "",
    val permissions: List<String> = emptyList(),
    val settings: List<SettingSpec> = emptyList(),
) {
    companion object {
        const val PATH = "META-INF/wordperch/plugin.json"
        private val ID = Regex("[a-z][a-z0-9-]{1,39}(\\.[a-z][a-z0-9-]{0,39}){0,4}")
        private val VERSION = Regex("(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)(-[0-9A-Za-z.-]+)?")
        private val MAIN = Regex("[A-Za-z_][A-Za-z0-9_]*(\\.[A-Za-z_][A-Za-z0-9_]*)+")
        private val HOST = Regex("(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")
        private val KNOWN = setOf(Permission.STORAGE, Permission.LIBRARY_READ, Permission.TEXT_READ)
    }

    /** The reasons this manifest cannot be loaded; empty when it is valid. */
    fun problems(): List<String> = buildList {
        if (!ID.matches(id)) add("id must be lowercase words separated by dots or dashes")
        if (name.isBlank() || name.length > 60) add("name must be 1 to 60 characters")
        if (!VERSION.matches(version)) add("version must be semantic, such as 1.2.0")
        if (api != PluginApi.MAJOR) add("built for plugin API $api; this server provides ${PluginApi.MAJOR}")
        if (!MAIN.matches(main) || main.startsWith("wordperch.plugin.api.")) add("main must name the plugin class")
        if (description.length > 400) add("description is limited to 400 characters")
        for (permission in permissions) {
            val host = permission.removePrefix(Permission.NETWORK_PREFIX)
            val ok = permission in KNOWN || (permission.startsWith(Permission.NETWORK_PREFIX) && HOST.matches(host))
            if (!ok) add("unknown permission '$permission'")
        }
        if (permissions.toSet().size != permissions.size) add("permissions repeat")
        for (setting in settings) addAll(setting.problems())
        if (settings.map { it.key }.toSet().size != settings.size) add("setting keys repeat")
    }
}

@Serializable
data class SettingSpec(
    val key: String,
    val label: String,
    val type: SettingType = SettingType.TEXT,
    val required: Boolean = false,
    val help: String = "",
) {
    fun problems(): List<String> = buildList {
        if (!key.matches(Regex("[a-z][a-zA-Z0-9_]{0,39}"))) add("setting key '$key' is invalid")
        if (label.isBlank() || label.length > 60) add("setting '$key' needs a label of 1 to 60 characters")
    }
}

@Serializable
enum class SettingType { TEXT, SECRET, BOOLEAN }
