package wordperch.plugin.api

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import wordperch.plugin.testing.provider.FakeProvider

/** Declarations that would let a provider claim more than it qualified for are refused before registration. */
class ProviderDeclarationTest {
    private val valid = FakeProvider.DECLARATION
    private val recipe = HarnessRecipe(
        program = "agent", version = "1.2.3", source = "https://vendor.example/agent-1.2.3.tar.gz",
        sha256 = "0".repeat(64), baseImage = "docker.io/library/debian@sha256:" + "a".repeat(64),
        launch = LaunchMode.ACP, egress = listOf("api.vendor.example", "*.vendor.example"),
        tools = listOf("wordperch:passage", "files:/work"), signIn = SignInMethod.DEVICE_CODE,
    )
    private val harness = valid.copy(execution = Execution.HARNESS, recipe = recipe, hosts = emptyList(),
        branding = Branding("V", site = "vendor.example", via = "Agent"))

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
        // Describing an image is input; no task makes one, so image generation stays unavailable.
        refused(valid.copy(tasks = listOf(TaskCapability("explain", output = listOf(Modality.TEXT, Modality.IMAGE)))), "can't make images")
    }

    /** Each modality task takes exactly its own modalities, so speech, transcription and image input can't blur (#71). */
    @Test fun eachModalityTaskTakesExactlyItsOwnModalities() {
        val speech = TaskCapability(TaskCapability.SPEECH, input = listOf(Modality.TEXT), output = listOf(Modality.VOICE))
        val transcription = TaskCapability(TaskCapability.TRANSCRIPTION, input = listOf(Modality.VOICE), output = listOf(Modality.TEXT))
        val description = TaskCapability(TaskCapability.IMAGE_DESCRIPTION, input = listOf(Modality.TEXT, Modality.IMAGE))
        for (task in listOf(speech, transcription, description)) assertEquals(emptyList(), task.problems(), task.task)
        // Text out isn't speech, speech in isn't transcription, and a description takes the image with its context.
        assertTrue(TaskCapability(TaskCapability.SPEECH).problems().isNotEmpty())
        assertTrue(transcription.copy(output = listOf(Modality.VOICE)).problems().isNotEmpty())
        assertTrue(description.copy(input = listOf(Modality.IMAGE)).problems().isNotEmpty())
        assertTrue(description.copy(output = listOf(Modality.IMAGE)).problems().isNotEmpty())
        // Real-time voice is the conversation's alone.
        assertTrue(speech.copy(input = listOf(Modality.VOICE, Modality.TEXT), output = listOf(Modality.VOICE), live = true).problems().isNotEmpty())
        assertTrue(TaskCapability("draw", output = listOf(Modality.IMAGE)).problems().isNotEmpty())
    }

    /** A remote in-process provider names every host it contacts; a harness uses its egress and a local one its address. */
    @Test fun hostsAreDeclaredWhereTheyApply() {
        refused(valid.copy(hosts = emptyList()), "declares the hosts it contacts")
        refused(valid.copy(hosts = listOf("https://provider.example")), "is invalid")
        refused(valid.copy(hosts = listOf("provider.example", "provider.example")), "hosts repeat")
        refused(harness.copy(hosts = listOf("provider.example")), "recipe's egress")
        refused(valid.copy(destination = Destination.LOCAL, account = AccountModel.NONE, recipient = "local", payer = "local",
            disclosure = valid.disclosure.copy(signIn = null)), "configured address")
        val wildcard = valid.copy(hosts = listOf("*.provider.example"))
        assertTrue(wildcard.declares("api.provider.example") && !wildcard.declares("provider.example.evil"))
        assertTrue(valid.declares("provider.example") && !valid.declares("other.example"))
        assertTrue(harness.declares("api.vendor.example") && harness.declares("x.vendor.example") && !harness.declares("provider.example"))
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

    /** Core draws the badge from declared facts: a short monogram, a site the provider reaches, a carrier only for a harness. */
    @Test fun brandingIsDrawnByCoreFromDeclaredFacts() {
        refused(valid.copy(branding = Branding("FKX")), "monogram")
        refused(valid.copy(branding = Branding("F!")), "monogram")
        refused(valid.copy(branding = Branding("F", site = "elsewhere.example")), "not a host the provider declares")
        refused(valid.copy(branding = Branding("F", site = "provider.example.evil")), "not a host the provider declares")
        refused(valid.copy(branding = Branding("F", site = "https://provider.example")), "not a host the provider declares")
        refused(valid.copy(branding = Branding("F", via = "OpenCode")), "only a harness")
        refused(harness.copy(branding = Branding("F", via = valid.label)), "another program")
        refused(valid.copy(destination = Destination.LOCAL, account = AccountModel.NONE, recipient = "local", payer = "local",
            disclosure = valid.disclosure.copy(signIn = null), hosts = emptyList()), "no site of its own")
        // The site may be the declared host's own domain, such as an account page beside the API host.
        val api = valid.copy(hosts = listOf("api.provider.example"))
        assertTrue(api.copy(branding = Branding("P", site = "platform.provider.example")).problems().isEmpty())
        assertTrue(api.copy(branding = Branding("P", site = "provider.example")).problems().isEmpty())
        assertTrue(harness.copy(branding = Branding("V", site = "vendor.example", via = "Agent")).problems().isEmpty())
        assertEquals("OpenRouter through OpenCode", Branding("OR", via = "OpenCode").name("OpenRouter"))
        assertEquals("OpenRouter", Branding("OR").name("OpenRouter"))
    }

    /** Where models come from is declared, and only declared models are listed in the declaration itself. */
    @Test fun modelDiscoveryIsDeclaredWhereTheModelsComeFrom() {
        for (source in ModelSource.entries.filter { it != ModelSource.DECLARED })
            assertTrue(valid.copy(models = ModelDiscovery(source)).problems().isEmpty(), source.name)
        refused(valid.copy(models = ModelDiscovery(ModelSource.DECLARED)), "at least one model")
        refused(valid.copy(models = ModelDiscovery(ModelSource.CONFIGURED, listOf(ModelInfo("m-1", "M")))), "only declared models")
        refused(valid.copy(account = AccountModel.HOUSEHOLD_KEY, disclosure = valid.disclosure.copy(signIn = null),
            models = ModelDiscovery(ModelSource.ACCOUNT)), "an account for each reader")
        refused(valid.copy(models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo("has spaces", "M")))), "is invalid")
        refused(valid.copy(models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo("m-1", "")))), "label")
        refused(valid.copy(models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo("m-1", "M", tasks = listOf("recap", "conversation"))))),
            "doesn't declare")
        refused(valid.copy(models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo("m-1", "M"), ModelInfo("m-1", "N")))), "models repeat")
        // OpenRouter's ids, a namespaced free model included, are valid ids.
        assertTrue(ModelInfo("meta/muse-ember-1.1:free", "Muse Ember").problems(listOf("explain")).isEmpty())
    }

    /** Live voice is the conversation alone, and the conversation is only ever live voice both ways (#202). */
    @Test fun unknownOrConflictingVoiceIsRefused() {
        val voice = TaskCapability(TaskCapability.CONVERSATION, listOf(Modality.VOICE), listOf(Modality.VOICE), live = true)
        assertEquals(emptyList(), voice.problems())
        assertTrue(voice.copy(live = false).problems().isNotEmpty(), "a conversation that isn't live")
        assertTrue(TaskCapability(TaskCapability.CONVERSATION).problems().isNotEmpty(), "a text conversation")
        assertTrue(voice.copy(input = listOf(Modality.VOICE, Modality.TEXT)).problems().isNotEmpty(), "voice with text")
        assertTrue(voice.copy(output = listOf(Modality.VOICE, Modality.IMAGE)).problems().isNotEmpty(), "voice making images")
        assertTrue(voice.copy(task = "explain").problems().any { "only the conversation is live" in it })
        assertTrue(voice.copy(task = "duet").problems().any { "unknown task" in it })
        assertFalse(TaskCapability.CONVERSATION in TaskCapability.TASKS, "a text provider can't declare the conversation")
    }

    /** An action must be known, come from the one task that may propose it, and that task must be declared (#202). */
    @Test fun unknownOrConflictingActionsAreRefused() {
        val voice = valid.copy(tasks = listOf(TaskCapability(TaskCapability.CONVERSATION, listOf(Modality.VOICE), listOf(Modality.VOICE), live = true)),
            models = null)
        val bookmark = ActionCapability(ActionCapability.BOOKMARK, TaskCapability.CONVERSATION)
        assertEquals(emptyList(), voice.copy(actions = listOf(bookmark)).problems())
        refused(voice.copy(actions = listOf(ActionCapability("summon", TaskCapability.CONVERSATION))), "unknown action")
        refused(valid.copy(actions = listOf(ActionCapability(ActionCapability.BOOKMARK, "explain"))), "comes only from")
        refused(valid.copy(actions = listOf(bookmark)), "needs the 'conversation' task")
        refused(voice.copy(actions = listOf(bookmark, bookmark)), "actions repeat")
        // Voice alone implies no action, and an invalid declaration's gate admits none.
        val finished = { gate: ActionGate -> gate.heard("turn-1", true); gate.admit(ProposedAction(ActionCapability.BOOKMARK, "turn-1")) }
        assertFalse(finished(ActionGate(voice, listOf(ActionCapability.BOOKMARK))))
        assertFalse(finished(ActionGate(valid.copy(actions = listOf(bookmark)), listOf(ActionCapability.BOOKMARK))))
    }

    /** Core takes an action only when offered, declared, for a turn the reader finished, and once for that turn. */
    @Test fun coresGateAdmitsAnOfferedActionOnceForAFinishedTurn() {
        val voice = valid.copy(tasks = listOf(TaskCapability(TaskCapability.CONVERSATION, listOf(Modality.VOICE), listOf(Modality.VOICE), live = true)),
            models = null, actions = listOf(ActionCapability(ActionCapability.BOOKMARK, TaskCapability.CONVERSATION)))
        val gate = ActionGate(voice, listOf(ActionCapability.BOOKMARK, "summon"))
        val proposal = { turn: String -> ProposedAction(ActionCapability.BOOKMARK, turn) }
        assertFalse(gate.admit(proposal("turn-1")), "a turn not yet heard")
        gate.heard("turn-1", false)
        assertFalse(gate.admit(proposal("turn-1")), "a piece of a turn")
        gate.heard("turn-1", true)
        assertFalse(gate.admit(ProposedAction("summon", "turn-1")), "offered but not declared")
        assertTrue(gate.admit(proposal("turn-1")))
        assertFalse(gate.admit(proposal("turn-1")), "the same turn twice")
        gate.heard("turn-2", true)
        assertTrue(gate.admit(proposal("turn-2")))
        val unoffered = ActionGate(voice, emptyList()).apply { heard("turn-1", true) }
        assertFalse(unoffered.admit(proposal("turn-1")), "an action core didn't offer")
    }

    @Test fun requestsAndResultsNeverPrintTheirText() {
        val request = TaskRequest("reader-a", "explain", listOf(FakeProvider.PASSAGE))
        assertFalse("Mara" in request.toString())
        val result = TaskResult(Draft.Explanation("meaning", "Mara left"))
        assertFalse("Mara" in result.toString())
    }
}
