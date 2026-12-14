package wordperch.ui.screens.setup

import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.client.ApiKey

class ApiKeyTextTest {
    private val date: (Long) -> String = { "day $it" }
    private val key = ApiKey("k1", "Journal sync", "Wx9z", listOf("notes:read", "notes:write"), createdAt = 1)

    @Test fun aKeySaysWhatItCanDoAndHowItWasUsed() {
        assertEquals("Read your notes, Add and change notes", apiKeyScopeWords(key.scopes))
        assertEquals("Server admin", apiKeyScopeWords(listOf("admin")))
        assertEquals("Key ending Wx9z · No expiry · not used yet", apiKeyLine(key, date))
        assertEquals("Key ending Wx9z · Expires day 9 · last used day 5 · 12 requests",
            apiKeyLine(key.copy(expiresAt = 9, lastUsedAt = 5, uses = 12), date))
        assertEquals("Key ending Wx9z · Expired day 9 · last used day 5 · 1 request",
            apiKeyLine(key.copy(expiresAt = 9, expired = true, lastUsedAt = 5, uses = 1), date))
        assertEquals("Key ending Wx9z · Revoked day 7 · not used yet", apiKeyLine(key.copy(revokedAt = 7, expiresAt = 9), date))
    }
}
