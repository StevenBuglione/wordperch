package wordperch.ui.screens.setup

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.test.runTest
import wordperch.client.ApiKey
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.plural

class ApiKeyTextTest {
    private val date: (Long) -> String = { "day $it" }
    private val key = ApiKey("k1", "Journal sync", "Wx9z", listOf("notes:read", "notes:write"), createdAt = 1)

    private suspend fun line(key: ApiKey) = apiKeyLine(key, date) { resource, n, args -> plural(resource, n, *args) }

    @Test fun aKeySaysWhatItCanDoAndHowItWasUsed() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Read your notes, Add and change notes", apiKeyScopeWords(key.scopes))
        assertEquals("Server admin", apiKeyScopeWords(listOf("admin")))
        assertEquals("Key ending Wx9z · No expiry · not used yet", line(key))
        assertEquals("Key ending Wx9z · Expires day 9 · last used day 5 · 12 requests",
            line(key.copy(expiresAt = 9, lastUsedAt = 5, uses = 12)))
        assertEquals("Key ending Wx9z · Expired day 9 · last used day 5 · 1 request",
            line(key.copy(expiresAt = 9, expired = true, lastUsedAt = 5, uses = 1)))
        assertEquals("Key ending Wx9z · Revoked day 7 · not used yet", line(key.copy(revokedAt = 7, expiresAt = 9)))
    }
}
