package wordperch.plugin.testing.library

import wordperch.plugin.api.library.LibraryCapability

/** The in-memory fake passes the contract with every optional capability... */
class InMemoryLibraryProviderTest : LibraryProviderContract() {
    override fun provider() = InMemoryLibraryProvider()
}

/** ...and with none, when every optional operation must fail as unsupported. */
class MinimalLibraryProviderTest : LibraryProviderContract() {
    override fun provider() = InMemoryLibraryProvider(capabilities = emptySet<LibraryCapability>())
}
