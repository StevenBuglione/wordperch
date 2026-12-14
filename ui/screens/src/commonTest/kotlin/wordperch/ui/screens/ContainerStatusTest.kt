package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.plural
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import wordperch.client.AgentRuntimeStatus
import wordperch.client.ContainerEngine
import wordperch.client.HarnessReadiness
import wordperch.ui.screens.setup.containerEngine
import wordperch.ui.screens.setup.containersNote
import wordperch.ui.screens.setup.harnessCheckNote
import wordperch.ui.screens.setup.harnessState
import wordperch.ui.screens.setup.updateSchedule
import wordperch.client.HarnessCheck
import wordperch.client.AgentImage
import wordperch.ui.screens.setup.imageLine
import wordperch.ui.screens.setup.rolledBackNote
import wordperch.client.EgressProxyStatus
import wordperch.client.EgressRefusal
import wordperch.ui.screens.setup.egressNote
import wordperch.ui.screens.setup.egressState
import wordperch.ui.screens.setup.recentRefusals
import wordperch.ui.screens.setup.recentRuns
import wordperch.ui.screens.setup.runKind
import wordperch.ui.screens.setup.runResult
import wordperch.ui.screens.setup.refusalReason
import wordperch.ui.screens.setup.refusalTarget

/** The owner's container status in words (#178). */
class ContainerStatusTest {
    private fun claude(state: String) = HarnessReadiness("claude", "Claude", "2.3.0", null, state)

    @Test fun theEngineIsNamedWithHowItRuns() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Podman (rootless)", containerEngine(AgentRuntimeStatus(ContainerEngine("podman", "5.4.0", true))))
        assertEquals("Docker (rootless)", containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "28.0.1", true))))
        assertEquals("Docker (rootful)", containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "28.0.1", false))))
        assertEquals("Not available", containerEngine(AgentRuntimeStatus()))
    }

    @Test fun anEngineInItsOwnVirtualMachineIsNeverCalledRootful() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Docker Desktop (virtual machine)",
            containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "29.3.1", rootless = false, virtualMachine = true))))
        assertEquals("Podman (virtual machine)",
            containerEngine(AgentRuntimeStatus(ContainerEngine("podman", "5.6.0", rootless = true, virtualMachine = true))))
    }

    @Test fun eachHarnessStateHasPlainWords() = runTest {
        Words.load(UiLocale("en"))
        assertEquals(listOf("Ready", "Update available", "Not installed", "Needs Docker or Podman"),
            listOf("ready", "update_available", "not_installed", "needs_engine").map { harnessState(claude(it)) })
    }

    @Test fun oneSentenceExplainsWhatStillWorksWhenNothingCanRun() = runTest {
        Words.load(UiLocale("en"))
        val engine = ContainerEngine("podman", "5.4.0", true)
        assertNull(containersNote(AgentRuntimeStatus(engine, harnesses = listOf(claude("ready")))))
        assertNull(containersNote(AgentRuntimeStatus(engine, harnesses = listOf(claude("update_available")))))
        assertEquals("Tasks that use tools need Docker or Podman on your server. Everything else still works.",
            containersNote(AgentRuntimeStatus(unavailable = "Needs Docker or Podman on your server", harnesses = listOf(claude("needs_engine")))))
        assertEquals("The container engine did not answer. Tasks that use tools need Docker or Podman on your server. Everything else still works.",
            containersNote(AgentRuntimeStatus(unavailable = "The container engine did not answer")))
        assertEquals("No agent program is installed yet, so tasks that use tools can’t run. Everything else still works.",
            containersNote(AgentRuntimeStatus(engine, harnesses = listOf(claude("not_installed")))))
    }

    @Test fun theUpdateScheduleAndAFailedCheckAreExplained() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Daily, while not in use", updateSchedule(AgentRuntimeStatus()))
        assertEquals("When you ask", updateSchedule(AgentRuntimeStatus(updates = "manual")))
        assertNull(harnessCheckNote(claude("ready")))
        assertNull(harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "unchanged"))))
        assertEquals("The last Claude update didn’t go through, so the current version stays in place. Claude did not start.",
            harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "failed", listOf("Claude did not start")))))
        assertEquals("A Claude update is waiting until no one is using it.",
            harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "waiting_for_idle"))))
    }

    private fun proxy(state: String, restarts: Int = 0, problem: String? = null, refusals: List<EgressRefusal> = emptyList()) =
        EgressProxyStatus("claude", "Claude", state, listOf("anthropic.com"), admitted = 12, refused = refusals.size.toLong(),
            restarts = restarts, problem = problem, refusals = refusals)

    private suspend fun note(proxy: EgressProxyStatus) = egressNote(proxy) { resource, n, args -> plural(resource, n, *args) }

    @Test fun eachProxyStateHasPlainWords() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Running · 12 allowed, 0 refused", egressState(proxy("running")))
        assertEquals("Starts when first needed", egressState(proxy("stopped")))
        assertEquals("Restarting", egressState(proxy("restarting")))
        assertEquals("Not running", egressState(proxy("failed")))
        assertNull(note(proxy("running")))
        assertEquals("Your server restarted the Claude proxy once. Last time: the proxy stopped.",
            note(proxy("running", restarts = 1, problem = "The proxy stopped")))
        assertEquals("Your server restarted the Claude proxy 3 times. Last time: the proxy left its networks.",
            note(proxy("running", restarts = 3, problem = "The proxy left its networks")))
        assertEquals("The Claude proxy isn’t running, so Claude can’t reach the internet. The proxy could not start: no image. Your server keeps trying.",
            note(proxy("failed", problem = "The proxy could not start: no image")))
    }

    @Test fun refusalsAreNewestFirstAndSayWhy() = runTest {
        Words.load(UiLocale("en"))
        val claude = proxy("running", refusals = listOf(EgressRefusal("2026-12-14T12:00:05Z", "CONNECT", "github.com", "443", "not-allowed")))
        val codex = proxy("running", refusals = listOf(EgressRefusal("2026-12-14T12:00:09Z", "GET", "example.com", "80", "not-connect"),
            EgressRefusal("2026-12-14T12:00:01Z", "CONNECT", "10.0.0.1", "443", "private-address"))).copy(provider = "codex", label = "Codex")
        val recent = recentRefusals(listOf(claude, codex), limit = 2)
        assertEquals(listOf("Codex" to "example.com:80", "Claude" to "github.com"), recent.map { it.first to refusalTarget(it.second) })
        assertEquals(listOf("Not a secure connection", "Not a site this program may use", "Points into your own network", "Refused: something new"),
            listOf("not-connect", "not-allowed", "private-address", "something-new").map(::refusalReason))
    }

    @Test fun eachImageSaysWhatItWasBuiltFromAndARollbackSaysWhereItWent() = runTest {
        Words.load(UiLocale("en"))
        val digest = "sha256:" + "1a2b3c4d5e6f".padEnd(64, '0')
        val image = AgentImage(digest, "2.3.0", "r2", "f".repeat(64), verified = true)
        assertEquals("2.3.0 · recipe r2 · sha256:1a2b3c4d5e6f", imageLine(image))
        assertEquals("Doesn’t match what it was built from · sha256:1a2b3c4d5e6f", imageLine(image.copy(verified = false)))
        assertEquals("sha256:1a2b3c4d5e6f", imageLine(AgentImage(digest, verified = true)))
        assertEquals("Claude is back on 2.3.0 (recipe r2). The image it ran is kept, so you can switch back.", rolledBackNote("Claude", image))
        assertEquals("Claude is back on its previous image. The image it ran is kept, so you can switch back.",
            rolledBackNote("Claude", AgentImage(digest, verified = true)))
    }

    @Test fun recentRunsAreNewestFirstAndSayHowTheyEnded() = runTest {
        Words.load(UiLocale("en"))
        fun run(kind: String, at: Long, outcome: String, seconds: Long? = null, reason: String? = null) =
            wordperch.client.AgentRun(kind, at, seconds, outcome, reason)
        val claude = HarnessReadiness("claude", "Claude", "2.3.0", "2.3.0", "ready",
            runs = listOf(run("explain", 300, "completed", 0), run("sign_in", 100, "refused", reason = "The proxy stopped.")))
        val codex = HarnessReadiness("codex", "Codex", "1.0.0", null, "ready", runs = listOf(run("status", 200, "failed", 1, "Exited with code 2")))
        val shown = recentRuns(listOf(claude, codex))
        assertEquals(listOf("Claude · Explain", "Codex · Sign-in check", "Claude · Sign-in"), shown.map { (label, it) -> runKind(label, it.kind) })
        assertEquals(listOf("Finished", "Failed: Exited with code 2", "Refused: The proxy stopped"), shown.map { runResult(it.second) })
        assertEquals("Running", runResult(run("explain", 1, "running")))
        assertEquals("Stopped", runResult(run("explain", 1, "stopped", 3)))
        assertEquals("Finished in 4 s", runResult(run("explain", 1, "completed", 4)))
        assertEquals("Claude · Start", runKind("Claude", "other"))
        // A refreshed sign-in shows only that it was saved, or why not (#175).
        assertEquals("Claude · Sign-in refresh", runKind("Claude", "credentials"))
        assertEquals("Saved", runResult(run("credentials", 1, "completed", 0)))
        assertEquals("Not needed: a newer sign-in was saved", runResult(run("credentials", 1, "discarded", 0)))
        assertEquals("Refused: The refreshed sign-in belongs to another account",
            runResult(run("credentials", 1, "refused", 0, "The refreshed sign-in belongs to another account")))
        assertEquals(1, recentRuns(listOf(claude, codex), limit = 1).size)
    }
}
