package wordperch.plugin.api

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import wordperch.plugin.api.testing.FakeProvider
import wordperch.plugin.api.testing.ProviderContract

/** The fake provider passes the same contract every provider runs. */
class FakeProviderContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        override val provider = FakeProvider()
        override val passage = FakeProvider.PASSAGE
        override val goodCode = FakeProvider.GOOD_CODE
        override val refusedCode = FakeProvider.REFUSED_CODE
        override fun stallNextRun() = provider.stallNextRun()
    }
}

/** A household model with no accounts passes the contract too: the per-reader checks don't apply. */
class HouseholdFakeContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        override val provider = FakeProvider(FakeProvider.DECLARATION.copy(
            destination = Destination.LOCAL, recipient = "local", payer = "local", account = AccountModel.NONE,
            disclosure = FakeProvider.DECLARATION.disclosure.copy(signIn = null)))
        override val passage = FakeProvider.PASSAGE
        override val goodCode = null
        override val refusedCode = null
        override fun stallNextRun() = provider.stallNextRun()
    }
}

/** Declarations that would let a provider claim more than it qualified for are refused before registration. */
class ProviderDeclarationTest {
    private val valid = FakeProvider.DECLARATION
    private val recipe = HarnessRecipe(
        program = "agent", version = "1.2.3", source = "https://vendor.example/agent-1.2.3.tar.gz",
        sha256 = "0".repeat(64), baseImage = "docker.io/library/debian@sha256:" + "a".repeat(64),
        launch = LaunchMode.ACP, egress = listOf("api.vendor.example", "*.vendor.example"),
        tools = listOf("wordperch:passage", "files:/work"), signIn = SignInMethod.DEVICE_CODE,
    )
    private val harness = valid.copy(execution = Execution.HARNESS, recipe = recipe)

    private fun refused(declaration: ProviderDeclaration, because: String) =
        assertTrue(declaration.problems().any { because in it }, "${declaration.problems()} should mention '$because'")

    @Test fun validDeclarationsHaveNoProblems() {
        assertEquals(emptyList(), valid.problems())
        assertEquals(emptyList(), harness.problems())
    }

    @Test fun aHarnessAndOnlyAHarnessHasARecipe() {
        refused(valid.copy(execution = Execution.HARNESS), "needs a recipe")
        refused(valid.copy(recipe = recipe), "only a harness")
    }

    @Test fun unknownOrConflictingCapabilitiesAreRefused() {
        refused(valid.copy(tasks = listOf(TaskCapability("summon"))), "unknown task")
        refused(valid.copy(tasks = emptyList()), "at least one task")
        refused(valid.copy(tasks = listOf(TaskCapability("explain"), TaskCapability("explain"))), "repeat")
        refused(valid.copy(tasks = listOf(TaskCapability("conversation", live = true))), "voice both ways")
        refused(valid.copy(tasks = listOf(TaskCapability("explain", input = emptyList()))), "input and an output")
    }

    @Test fun eachReadersAccountNeedsADescribedSignIn() {
        refused(valid.copy(disclosure = valid.disclosure.copy(signIn = null)), "signs in")
        refused(valid.copy(destination = Destination.LOCAL), "local model has no reader sign-in")
        refused(harness.copy(recipe = recipe.copy(signIn = SignInMethod.NONE)), "needs a method")
    }

    @Test fun deviceSignInStaysOnTheDeclaredHost() {
        val endpoints = DeviceSignInEndpoints(host = "provider.example", deviceEndpoint = "https://auth.provider.example/device",
            tokenEndpoint = "https://auth.provider.example/token", verificationHost = "provider.example", clientId = "wordperch")
        assertTrue(endpoints.problems().isEmpty(), endpoints.problems().toString())
        assertTrue(valid.copy(deviceSignIn = endpoints).problems().isEmpty())
        val registered = endpoints.copy(clientId = null, registrationEndpoint = "https://auth.provider.example/register")
        assertTrue(registered.problems().isEmpty(), registered.problems().toString())
        for (wrong in listOf(
            endpoints.copy(tokenEndpoint = "https://provider.example.evil.test/token"),
            endpoints.copy(tokenEndpoint = "https://evilprovider.example/token"),
            endpoints.copy(deviceEndpoint = "http://auth.provider.example/device"),
            endpoints.copy(deviceEndpoint = "https://user@auth.provider.example/device"),
            endpoints.copy(deviceEndpoint = "https://auth.provider.example:8443/device"),
            endpoints.copy(verificationHost = "elsewhere.example"),
            registered.copy(registrationEndpoint = "https://elsewhere.example/register"),
            endpoints.copy(clientId = null),
            registered.copy(clientId = "wordperch"),
            endpoints.copy(clientId = "has spaces"),
            endpoints.copy(host = "localhost"),
        )) assertFalse(wrong.problems().isEmpty(), wrong.toString())
        // Only a reader's own sign-in has device endpoints.
        assertFalse(valid.copy(account = AccountModel.READER_KEY, deviceSignIn = endpoints).problems().isEmpty())
    }

    @Test fun aRecipeIsPinnedAndNarrow() {
        refused(harness.copy(recipe = recipe.copy(source = "http://vendor.example/agent")), "https")
        refused(harness.copy(recipe = recipe.copy(sha256 = null)), "exactly one")
        refused(harness.copy(recipe = recipe.copy(signature = "https://vendor.example/agent.sig")), "exactly one")
        refused(harness.copy(recipe = recipe.copy(sha256 = "ABC")), "64 lowercase")
        refused(harness.copy(recipe = recipe.copy(baseImage = "debian:stable")), "pinned by digest")
        refused(harness.copy(recipe = recipe.copy(egress = emptyList())), "egress hosts")
        refused(harness.copy(recipe = recipe.copy(egress = listOf("10.0.0.1:443"))), "egress host")
        refused(harness.copy(recipe = recipe.copy(tools = listOf("shell"))), "not allowed")
        refused(harness.copy(recipe = recipe.copy(tools = listOf("files:/"))), "not allowed")
        refused(harness.copy(recipe = recipe.copy(memoryMiB = 64_000)), "limits")
    }

    @Test fun requestsAndResultsNeverPrintTheirText() {
        val request = TaskRequest("reader-a", "explain", listOf(FakeProvider.PASSAGE))
        assertFalse("Mara" in request.toString())
        val result = TaskResult(Draft.Explanation("meaning", "Mara left"))
        assertFalse("Mara" in result.toString())
    }
}
