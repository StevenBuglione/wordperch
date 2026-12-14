package wordperch.client

import kotlin.test.*
import wordperch.study.providers.*
import wordperch.study.providers.Modality.*

/**
 * The route decision for #47 (docs/v2.0/intelligence/personal-routes.md) as an exhaustive matrix.
 * Every combination of path, grant and distribution outside the listed set must be denied, even when the model,
 * the account and the advertised task list claim every capability.
 */
class PersonalRouteTest {
    private val everything = Modalities(Modality.entries.toSet(), Modality.entries.toSet(), liveVoice = true)
    private val tasks = IntelligenceTask.entries.flatMap { task ->
        listOf(Capability(task), Capability(task, IMAGE), Capability(task, VOICE, VOICE),
            Capability(task, TEXT, IMAGE), Capability(task, action = ReadingAction.BOOKMARK))
    }.toSet() + Capability.bookmark

    /** The only permitted triples. A household, web or TV surface never appears with a personal payer. */
    private val permitted = setOf(
        Triple(InferencePath.SERVER, Permission.SERVER_GRANT, Distribution.HOUSEHOLD),
        Triple(InferencePath.PRACTICE, Permission.PAIRED_PRACTICE, Distribution.FIXTURE),
        Triple(InferencePath.SAMPLE, Permission.PAIRED_PRACTICE, Distribution.FIXTURE),
        Triple(InferencePath.SIMULATED_PLAN, Permission.PAIRED_PRACTICE, Distribution.FIXTURE),
        Triple(InferencePath.PLAN, Permission.CHATGPT_PLAN, Distribution.PERSONAL_PREVIEW),
        Triple(InferencePath.ROUTER, Permission.REVIEWED_KEY, Distribution.FIXTURE),
        Triple(InferencePath.VOICE_SAMPLE, Permission.OFFLINE_SAMPLE, Distribution.VOICE_PREVIEW),
        Triple(InferencePath.CODEX, Permission.CODEX_SESSION, Distribution.VOICE_PREVIEW),
    )

    @Test fun onlyTheListedPathGrantAndDistributionCombinationsCanRun() {
        for (path in InferencePath.entries) for (grant in Permission.entries + listOf(null))
            for (deployment in Distribution.entries + listOf(null)) {
                val allowed = tasks.filter { path.permits(it, grant, deployment, everything, tasks) }
                if (Triple(path, grant, deployment) !in permitted)
                    assertTrue(allowed.isEmpty(), "$path $grant $deployment allowed $allowed")
                else assertTrue(allowed.isNotEmpty(), "$path $grant $deployment")
            }
    }

    @Test fun theHouseholdServesOnlyServerGrantedTextAndNeverAPersonalPayer() {
        val household = InferencePath.entries.filter { path ->
            Permission.entries.any { grant -> tasks.any { path.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) } }
        }
        assertEquals(listOf(InferencePath.SERVER), household)
        assertEquals("local", InferencePath.SERVER.payer)
        for (task in tasks.filter { InferencePath.SERVER.permits(it, Permission.SERVER_GRANT, Distribution.HOUSEHOLD, everything, tasks) }) {
            assertEquals(TEXT, task.input)
            assertEquals(TEXT, task.output)
            assertFalse(task.live)
            assertNull(task.action)
            assertNotEquals(IntelligenceTask.CONVERSATION, task.task)
        }
    }

    @Test fun textSignInAndManagedVoiceStaySeparate() {
        // The plan grant cannot start voice, and the Codex session cannot run a text task.
        for (capability in tasks) {
            assertFalse(InferencePath.CODEX.permits(capability, Permission.CHATGPT_PLAN, Distribution.VOICE_PREVIEW, everything, tasks))
            assertFalse(InferencePath.PLAN.permits(capability, Permission.CODEX_SESSION, Distribution.PERSONAL_PREVIEW, everything, tasks))
            assertFalse(InferencePath.CODEX.permits(capability, Permission.CODEX_SESSION, Distribution.PERSONAL_PREVIEW, everything, tasks))
            assertFalse(InferencePath.PLAN.permits(capability, Permission.CHATGPT_PLAN, Distribution.VOICE_PREVIEW, everything, tasks))
        }
        assertEquals(setOf(Capability.explain),
            tasks.filter { InferencePath.PLAN.permits(it, Permission.CHATGPT_PLAN, Distribution.PERSONAL_PREVIEW, everything, tasks) }.toSet())
        assertEquals(setOf(Capability.bookmark),
            tasks.filter { InferencePath.CODEX.permits(it, Permission.CODEX_SESSION, Distribution.VOICE_PREVIEW, everything, tasks) }.toSet())
        // Both bill the reader's ChatGPT plan, but through different grants that never substitute for each other.
        assertEquals(InferencePath.PLAN.payer, InferencePath.CODEX.payer)
        assertNotEquals(InferencePath.PLAN.permission, InferencePath.CODEX.permission)
        assertNotEquals(InferencePath.PLAN.distribution, InferencePath.CODEX.distribution)
    }

    @Test fun personalCreditsAndPracticeNeverReachAReaderDistribution() {
        for (path in listOf(InferencePath.ROUTER, InferencePath.PRACTICE, InferencePath.SAMPLE, InferencePath.SIMULATED_PLAN))
            for (deployment in listOf(Distribution.HOUSEHOLD, Distribution.PERSONAL_PREVIEW, Distribution.VOICE_PREVIEW))
                for (grant in Permission.entries)
                    assertTrue(tasks.none { path.permits(it, grant, deployment, everything, tasks) }, "$path $deployment $grant")
        for (path in listOf(InferencePath.PRACTICE, InferencePath.SAMPLE, InferencePath.SIMULATED_PLAN))
            assertEquals("none", path.payer)
    }

    @Test fun externalAndHarnessAccountsHaveNoRouteAtAll() {
        for (provider in listOf(Provider.CLAUDE, Provider.ANTIGRAVITY))
            assertEquals(Modalities(), provider.available(everything, everything, everything))
        assertEquals(Modalities(), Provider.CHATGPT.available(everything, everything, Modalities()))
        assertFalse(Provider.CHATGPT.available(everything, everything, everything).liveVoice)
    }
}
