package wordperch.plugin.testing.provider

import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Destination
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelSource

/** The fake provider passes the same contract every provider runs, and drives every steered check. */
class FakeProviderContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        override val provider = FakeProvider()
        override val passage = FakeProvider.PASSAGE
        override val goodCode = FakeProvider.GOOD_CODE
        override val refusedCode = FakeProvider.REFUSED_CODE
        override fun stallNextRun() = provider.stallNextRun()
        override val sent get() = provider.ran.size
        override fun ungroundNextAnswer() = provider.ungroundNextAnswer()
        override fun limitUpstream() { provider.limited = true }
        override fun interruptNextAnswer() = provider.interruptNextAnswer()
        override fun revoke(reader: String) = provider.revoke(reader)
    }
}

/** A household model with no accounts passes the contract too: the per-reader checks don't apply. */
class HouseholdFakeContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        override val provider = FakeProvider(FakeProvider.DECLARATION.copy(
            destination = Destination.LOCAL, recipient = "local", payer = "local", account = AccountModel.NONE,
            disclosure = FakeProvider.DECLARATION.disclosure.copy(signIn = null), hosts = emptyList(),
            branding = FakeProvider.DECLARATION.branding!!.copy(site = null)))
        override val passage = FakeProvider.PASSAGE
        override val goodCode = null
        override val refusedCode = null
        override fun stallNextRun() = provider.stallNextRun()
        override val sent get() = provider.ran.size
        override fun ungroundNextAnswer() = provider.ungroundNextAnswer()
        override fun limitUpstream() { provider.limited = true }
        override fun interruptNextAnswer() = provider.interruptNextAnswer()
        override val configuredHosts = listOf(FakeProvider.LOCAL_HOST)
    }
}

/** A provider whose models come from each reader's own account lists them only for a reader who is signed in (#202). */
class AccountModelsFakeContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        override val provider = FakeProvider(FakeProvider.DECLARATION.copy(models = ModelDiscovery(ModelSource.ACCOUNT)))
        override val passage = FakeProvider.PASSAGE
        override val goodCode = FakeProvider.GOOD_CODE
        override val refusedCode = FakeProvider.REFUSED_CODE
        override fun stallNextRun() = provider.stallNextRun()
        override val sent get() = provider.ran.size
        override fun ungroundNextAnswer() = provider.ungroundNextAnswer()
        override fun limitUpstream() { provider.limited = true }
        override fun interruptNextAnswer() = provider.interruptNextAnswer()
        override fun revoke(reader: String) = provider.revoke(reader)
    }
}
