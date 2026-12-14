package wordperch.plugins.kavita

import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugin.testing.library.LibraryProviderContract

/** Kavita passes the library contract against a fake Kavita that serves the contract's synthetic library. */
class KavitaLibraryProviderTest : LibraryProviderContract() {
    override fun provider(): LibraryProvider {
        val fake = FakeKavita()
        val provider = KavitaLibraryProvider(fake.base)
        return object : LibraryProvider by provider {
            override fun close() { provider.close(); fake.close() }
        }
    }
}
