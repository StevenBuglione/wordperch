package wordperch.ui.screens.setup

import androidx.compose.runtime.Composable
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.client.ApiKey
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.admin_key_ending
import wordperch.ui.screens.resources.admin_key_expired
import wordperch.ui.screens.resources.admin_key_expired_on
import wordperch.ui.screens.resources.admin_key_expires_on
import wordperch.ui.screens.resources.admin_key_last_used
import wordperch.ui.screens.resources.admin_key_no_expiry
import wordperch.ui.screens.resources.admin_key_not_used
import wordperch.ui.screens.resources.admin_key_requests
import wordperch.ui.screens.resources.admin_key_revoked_on
import wordperch.ui.screens.resources.admin_key_scope_library_read
import wordperch.ui.screens.resources.admin_key_scope_notes_read
import wordperch.ui.screens.resources.admin_key_scope_notes_write
import wordperch.ui.screens.resources.admin_key_scope_progress_read
import wordperch.ui.screens.resources.admin_server_admin

/*
 * The words for scripts' API keys (#149), shared by a reader's Settings and the owner's Admin.
 */

/** What each scope lets a key do, in the order Settings offers them. The scopes are the server's; the words are shown. */
internal val apiKeyScopes: List<Pair<String, String>> get() = listOf(
    "library:read" to tr(Res.string.admin_key_scope_library_read),
    "notes:read" to tr(Res.string.admin_key_scope_notes_read),
    "notes:write" to tr(Res.string.admin_key_scope_notes_write),
    "progress:read" to tr(Res.string.admin_key_scope_progress_read),
)

/** The scopes a key holds, in words: "Read your library, Read your notes". */
internal fun apiKeyScopeWords(scopes: List<String>): String {
    val words = apiKeyScopes
    return scopes.map { scope -> words.firstOrNull { it.first == scope }?.second ?: if (scope == "admin") tr(Res.string.admin_server_admin) else scope }
        .joinToString(", ")
}

/** A key's summary line: its ending, its state or expiry, when it was last used and how often lately. */
@Composable
internal fun apiKeyLine(key: ApiKey, date: (Long) -> String): String =
    apiKeyLine(key, date) { resource, n, args -> pluralStringResource(resource, n, *args) }

/** [apiKeyLine], with its requests counted by [count]. */
internal inline fun apiKeyLine(key: ApiKey, date: (Long) -> String, count: Counted): String {
    val state = when {
        key.revokedAt != null -> tr(Res.string.admin_key_revoked_on, date(key.revokedAt!!))
        key.expired -> key.expiresAt?.let { tr(Res.string.admin_key_expired_on, date(it)) } ?: tr(Res.string.admin_key_expired)
        key.expiresAt != null -> tr(Res.string.admin_key_expires_on, date(key.expiresAt!!))
        else -> tr(Res.string.admin_key_no_expiry)
    }
    val used = key.lastUsedAt?.let { tr(Res.string.admin_key_last_used, date(it)) } ?: tr(Res.string.admin_key_not_used)
    val uses = key.uses.takeIf { it != 0 }?.let { count(Res.plurals.admin_key_requests, it, arrayOf(shownNumber(it.toLong()))) }
    return listOfNotNull(tr(Res.string.admin_key_ending, key.hint), state, used, uses).joinToString(" · ")
}
