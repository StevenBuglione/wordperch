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
    /**
     * The minor version of plugin API [api] the plugin was built against, such as 6 for 1.6. A server older than that
     * refuses the plugin instead of failing when it calls something the server lacks. 0 for a plugin that predates it.
     */
    val apiMinor: Int = 0,
    val description: String = "",
    val author: String = "",
    val permissions: List<String> = emptyList(),
    val settings: List<SettingSpec> = emptyList(),
) {
    companion object {
        const val PATH = "META-INF/wordperch/plugin.json"
        /** The patterns below, as text, so the plugin kit's JSON Schema can be checked against them (#110). */
        const val ID_PATTERN = "[a-z][a-z0-9-]{1,39}(\\.[a-z][a-z0-9-]{0,39}){0,4}"
        const val VERSION_PATTERN = "(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)(-[0-9A-Za-z.-]+)?"
        const val MAIN_PATTERN = "[A-Za-z_][A-Za-z0-9_]*(\\.[A-Za-z_][A-Za-z0-9_]*)+"
        const val HOST_PATTERN = "(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+"
        const val SETTING_KEY_PATTERN = "[a-z][a-zA-Z0-9_]{0,39}"
        private val ID = Regex(ID_PATTERN)
        private val VERSION = Regex(VERSION_PATTERN)
        private val MAIN = Regex(MAIN_PATTERN)
        private val HOST = Regex(HOST_PATTERN)
        /** The permissions besides `network:<host>` and `events:<kind>`. */
        val KNOWN = setOf(Permission.STORAGE, Permission.LIBRARY_READ, Permission.TEXT_READ)
        /** One `events:<kind>` permission for each kind of reader event a hook can receive (#108). */
        val EVENT_PERMISSIONS: List<String> = ReaderEvents.KINDS.map(ReaderEvents::permission)
    }

    /** The reasons this manifest cannot be loaded; empty when it is valid. */
    fun problems(): List<String> = buildList {
        if (!ID.matches(id)) add("id must be lowercase words separated by dots or dashes")
        if (name.isBlank() || name.length > 60) add("name must be 1 to 60 characters")
        if (!VERSION.matches(version)) add("version must be semantic, such as 1.2.0")
        if (api != PluginApi.MAJOR) add("built for plugin API $api; this server provides ${PluginApi.MAJOR}")
        else if (apiMinor !in 0..PluginApi.MINOR) add("built for plugin API $api.$apiMinor; this server provides ${PluginApi.MAJOR}.${PluginApi.MINOR}")
        if (!MAIN.matches(main) || main.startsWith("wordperch.plugin.api.")) add("main must name the plugin class")
        if (description.length > 400) add("description is limited to 400 characters")
        for (permission in permissions) {
            val host = permission.removePrefix(Permission.NETWORK_PREFIX)
            val ok = permission in KNOWN || permission in EVENT_PERMISSIONS ||
                (permission.startsWith(Permission.NETWORK_PREFIX) && HOST.matches(host))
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
        if (!key.matches(Regex(PluginManifest.SETTING_KEY_PATTERN))) add("setting key '$key' is invalid")
        if (label.isBlank() || label.length > 60) add("setting '$key' needs a label of 1 to 60 characters")
    }
}

@Serializable
enum class SettingType { TEXT, SECRET, BOOLEAN }
