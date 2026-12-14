package wordperch.server.library

import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink

/**
 * A library beside the one readers sign in to (#186). Without [readerAccounts], every reader reaches it through the
 * owner's [link], and the owner's per-reader permissions decide which of its sections each one sees. With them, a reader
 * sees it only once they link their own account there, which then decides what they see and read, narrowed by the
 * owner's permissions as well; [credential] is what that library calls the key. Its IDs reach clients qualified by its
 * [key], as [LibraryIds] writes them.
 */
internal class MemberLibrary(
    val connection: String,
    val key: String,
    val name: String,
    val provider: LibraryProvider,
    val link: ReaderLink,
    val readerAccounts: Boolean = false,
    val credential: String = "Access key",
)

/**
 * How the IDs of several libraries share one API. The library readers sign in to keeps its IDs as they are, so apps
 * and links from before #186 still work. Another library's section, series and writer IDs are written `@<key>/<id>`,
 * where the key is that library's own and never changes. A first library's ID that itself starts with `@` is written
 * `@/<id>`, so every ID reads back to exactly one library.
 */
internal class LibraryIds(private val home: String, members: Map<String, String> = emptyMap()) {
    /** A library's key to its connection. */
    @Volatile private var byKey: Map<String, String> = members
    @Volatile private var byConnection: Map<String, String> = members.entries.associate { (key, connection) -> connection to key }

    fun update(members: Map<String, String>) {
        byKey = members
        byConnection = members.entries.associate { (key, connection) -> connection to key }
    }

    /** The connections of the other libraries, by key. */
    val members: Map<String, String> get() = byKey

    fun qualify(connection: String, id: String): String = when (connection) {
        home -> if (id.startsWith('@')) "@/$id" else id
        else -> "@" + (byConnection[connection] ?: error("No library has connection $connection")) + "/" + id
    }

    /** The connection and the library's own ID, or null for an ID no connected library has. */
    fun parse(id: String): Pair<String, String>? {
        if (!id.startsWith('@')) return home to id
        if (id.startsWith("@/")) return id.substring(2).takeIf(String::isNotEmpty)?.let { home to it }
        val slash = id.indexOf('/')
        if (slash < 2 || slash == id.length - 1) return null
        val connection = byKey[id.substring(1, slash)] ?: return null
        return connection to id.substring(slash + 1)
    }

    /** [ids] grouped by connection, each with the library's own IDs; IDs of no connected library are dropped. */
    fun byConnection(ids: Collection<String>): Map<String, Set<String>> =
        ids.mapNotNull(::parse).groupBy({ it.first }, { it.second }).mapValues { it.value.toSet() }

    companion object {
        /** The longest qualified ID: a library's own ID, its key and the three characters around the key. */
        const val MAX = MAX_UPSTREAM_ID + 19
    }
}
