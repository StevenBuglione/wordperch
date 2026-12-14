package __package__

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.library.LibraryFailure
import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.api.library.ReaderLink
import wordperch.plugin.testing.library.ContractLibrary
import wordperch.plugin.testing.library.LibraryProviderContract
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

/** __label__ passes the library contract against the stand-in. Every library plugin runs this suite unchanged. */
class __Name__ContractTest : LibraryProviderContract() {
    override fun provider(): LibraryProvider = __Name__Provider(StandInUpstream())
}

/** What the contract can't see from outside: how this provider reports its upstream failing. */
class __Name__FailureTest {
    @Test fun anUnreachableServiceIsUnavailableAndRepeatsNoCredential() {
        val upstream = StandInUpstream().apply { offline = true }
        val failure = assertFailsWith<LibraryFailure> { runBlocking { __Name__Provider(upstream).account(ReaderLink(ContractLibrary.reader.secret)) } }
        assertEquals(LibraryFailure.UNAVAILABLE, failure.reason)
        assertFalse(ContractLibrary.reader.secret in failure.toString())
    }
}
