package wordperch.ui.screens.setup

import wordperch.client.ApiKey

/*
 * The words for scripts' API keys (#149), shared by a reader's Settings and the owner's Admin.
 */

/** What each scope lets a key do, in the order Settings offers them. */
internal val apiKeyScopes: List<Pair<String, String>> = listOf(
    "library:read" to "Read your library",
    "notes:read" to "Read your notes",
    "notes:write" to "Add and change notes",
    "progress:read" to "Read your progress",
)

/** The scopes a key holds, in words: "Read your library, Read your notes". */
internal fun apiKeyScopeWords(scopes: List<String>): String =
    scopes.map { scope -> apiKeyScopes.firstOrNull { it.first == scope }?.second ?: if (scope == "admin") "Server admin" else scope }
        .joinToString(", ")

/** A key's summary line: its ending, its state or expiry, when it was last used and how often lately. */
internal fun apiKeyLine(key: ApiKey, date: (Long) -> String): String {
    val state = when {
        key.revokedAt != null -> "Revoked ${date(key.revokedAt!!)}"
        key.expired -> "Expired ${key.expiresAt?.let(date) ?: ""}".trim()
        key.expiresAt != null -> "Expires ${date(key.expiresAt!!)}"
        else -> "No expiry"
    }
    val used = key.lastUsedAt?.let { "last used ${date(it)}" } ?: "not used yet"
    val uses = when (key.uses) { 0 -> null; 1 -> "1 request"; else -> "${key.uses} requests" }
    return listOfNotNull("Key ending ${key.hint}", state, used, uses).joinToString(" · ")
}
