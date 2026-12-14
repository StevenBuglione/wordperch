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
        Triple(InferencePath.CLAUDE, Permission.CLAUDE_SIGN_IN, Distribution.HOUSEHOLD),
        Triple(InferencePath.ROUTER, Permission.REVIEWED_KEY, Distribution.FIXTURE),
        Triple(InferencePath.ROUTER_KEY, Permission.READER_KEY, Distribution.HOUSEHOLD),
        Triple(InferencePath.CODEX_PLAN, Permission.CHATGPT_OPERATOR, Distribution.HOUSEHOLD),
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

    /** The household serves server-granted text and, since #69, a reader's own Claude Explain, and since #172 a reader's
     * own OpenRouter key for tool-free text, and since #170 the operator's own ChatGPT plan through Codex. Never Sign in
     * with ChatGPT or Codex voice. */
    @Test fun theHouseholdServesOnlyServerGrantedTextAndEachReadersOwnClaudeOrKey() {
        val household = InferencePath.entries.filter { path ->
            Permission.entries.any { grant -> tasks.any { path.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) } }
        }
        assertEquals(listOf(InferencePath.SERVER, InferencePath.CLAUDE, InferencePath.ROUTER_KEY, InferencePath.CODEX_PLAN), household)
        assertEquals("local", InferencePath.SERVER.payer)
        for (task in tasks.filter { InferencePath.SERVER.permits(it, Permission.SERVER_GRANT, Distribution.HOUSEHOLD, everything, tasks) }) {
            assertEquals(TEXT, task.input)
            assertEquals(TEXT, task.output)
            assertFalse(task.live)
            assertNull(task.action)
            assertNotEquals(IntelligenceTask.CONVERSATION, task.task)
        }
        for (grant in Permission.entries - Permission.CLAUDE_SIGN_IN)
            assertTrue(tasks.none { InferencePath.CLAUDE.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) })
        for (grant in Permission.entries) assertTrue(tasks.none {
            InferencePath.PLAN.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) ||
                InferencePath.CODEX.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks)
        })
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

    /** #69: a reader's own Claude sign-in runs one text Explain and never substitutes for, or is substituted by,
     * a ChatGPT grant, even though both are personal plans. */
    @Test fun claudeSignInRunsOnlyExplainAndNeverSubstitutes() {
        assertEquals(setOf(Capability.explain),
            tasks.filter { InferencePath.CLAUDE.permits(it, Permission.CLAUDE_SIGN_IN, Distribution.HOUSEHOLD, everything, tasks) }.toSet())
        for (capability in tasks) {
            assertFalse(InferencePath.CLAUDE.permits(capability, Permission.CHATGPT_PLAN, Distribution.HOUSEHOLD, everything, tasks))
            assertFalse(InferencePath.PLAN.permits(capability, Permission.CLAUDE_SIGN_IN, Distribution.PERSONAL_PREVIEW, everything, tasks))
            for (deployment in listOf(Distribution.PERSONAL_PREVIEW, Distribution.VOICE_PREVIEW, Distribution.FIXTURE))
                assertFalse(InferencePath.CLAUDE.permits(capability, Permission.CLAUDE_SIGN_IN, deployment, everything, tasks))
        }
        assertNotEquals(InferencePath.PLAN.payer, InferencePath.CLAUDE.payer)
        assertNotEquals(InferencePath.PLAN.destination, InferencePath.CLAUDE.destination)
    }

    /** #170: the operator's ChatGPT plan reaches the household only through Codex, for one text Explain, and its grant
     * opens no other path, nor does any other grant open it. */
    @Test fun theOperatorsChatGptPlanRunsOnlyExplainThroughCodexOnTheHousehold() {
        assertEquals(setOf(Capability.explain), tasks.filter {
            InferencePath.CODEX_PLAN.permits(it, Permission.CHATGPT_OPERATOR, Distribution.HOUSEHOLD, everything, tasks) }.toSet())
        for (grant in Permission.entries - Permission.CHATGPT_OPERATOR)
            assertTrue(tasks.none { InferencePath.CODEX_PLAN.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) }, "$grant")
        for (deployment in Distribution.entries - Distribution.HOUSEHOLD)
            assertTrue(tasks.none { InferencePath.CODEX_PLAN.permits(it, Permission.CHATGPT_OPERATOR, deployment, everything, tasks) }, "$deployment")
        for (path in InferencePath.entries - InferencePath.CODEX_PLAN) for (deployment in Distribution.entries)
            assertTrue(tasks.none { path.permits(it, Permission.CHATGPT_OPERATOR, deployment, everything, tasks) }, "$path $deployment")
        // The same payer as the desktop plan and voice, through a grant of its own.
        assertEquals(InferencePath.PLAN.payer, InferencePath.CODEX_PLAN.payer)
        assertEquals(3, InferencePath.entries.map { it.permission }.filter { it in setOf(Permission.CHATGPT_PLAN, Permission.CODEX_SESSION, Permission.CHATGPT_OPERATOR) }.distinct().size)
    }

    /** #172: personal credits reach the household only through the reader's own key, for tool-free text tasks. */
    @Test fun aReadersOwnKeyRunsOnlyToolFreeTextOnTheHousehold() {
        assertEquals(setOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.QUIZ, IntelligenceTask.RECAP,
            IntelligenceTask.XRAY, IntelligenceTask.WORD).map { Capability(it) }.toSet(),
            tasks.filter { InferencePath.ROUTER_KEY.permits(it, Permission.READER_KEY, Distribution.HOUSEHOLD, everything, tasks) }.toSet())
        for (grant in Permission.entries - Permission.READER_KEY)
            assertTrue(tasks.none { InferencePath.ROUTER_KEY.permits(it, grant, Distribution.HOUSEHOLD, everything, tasks) }, "$grant")
        for (deployment in Distribution.entries - Distribution.HOUSEHOLD)
            assertTrue(tasks.none { InferencePath.ROUTER_KEY.permits(it, Permission.READER_KEY, deployment, everything, tasks) }, "$deployment")
        // The key opens no other path, and both OpenRouter paths bill the same personal credits.
        for (path in InferencePath.entries - InferencePath.ROUTER_KEY)
            for (deployment in Distribution.entries)
                assertTrue(tasks.none { path.permits(it, Permission.READER_KEY, deployment, everything, tasks) }, "$path $deployment")
        assertTrue(InferencePath.ROUTER_KEY.matches(InferencePath.ROUTER.destination, InferencePath.ROUTER.payer))
        val personal = InferencePath.entries.filter { it.payer == "personal-credits" }
        assertEquals(listOf(InferencePath.ROUTER, InferencePath.ROUTER_KEY), personal)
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
