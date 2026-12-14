package wordperch.ui.screens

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

/** The owner's container status in words (#178). */
class ContainerStatusTest {
    private fun claude(state: String) = HarnessReadiness("claude", "Claude", "2.3.0", null, state)

    @Test fun theEngineIsNamedWithHowItRuns() {
        assertEquals("Podman (rootless)", containerEngine(AgentRuntimeStatus(ContainerEngine("podman", "5.4.0", true))))
        assertEquals("Docker (rootless)", containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "28.0.1", true))))
        assertEquals("Docker (rootful)", containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "28.0.1", false))))
        assertEquals("Not available", containerEngine(AgentRuntimeStatus()))
    }

    @Test fun anEngineInItsOwnVirtualMachineIsNeverCalledRootful() {
        assertEquals("Docker Desktop (virtual machine)",
            containerEngine(AgentRuntimeStatus(ContainerEngine("docker", "29.3.1", rootless = false, virtualMachine = true))))
        assertEquals("Podman (virtual machine)",
            containerEngine(AgentRuntimeStatus(ContainerEngine("podman", "5.6.0", rootless = true, virtualMachine = true))))
    }

    @Test fun eachHarnessStateHasPlainWords() {
        assertEquals(listOf("Ready", "Update available", "Not installed", "Needs Docker or Podman"),
            listOf("ready", "update_available", "not_installed", "needs_engine").map { harnessState(claude(it)) })
    }

    @Test fun oneSentenceExplainsWhatStillWorksWhenNothingCanRun() {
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

    @Test fun theUpdateScheduleAndAFailedCheckAreExplained() {
        assertEquals("Daily, while not in use", updateSchedule(AgentRuntimeStatus()))
        assertEquals("When you ask", updateSchedule(AgentRuntimeStatus(updates = "manual")))
        assertNull(harnessCheckNote(claude("ready")))
        assertNull(harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "unchanged"))))
        assertEquals("The last Claude update didn’t go through, so the current version stays in place. Claude did not start.",
            harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "failed", listOf("Claude did not start")))))
        assertEquals("A Claude update is waiting until no one is using it.",
            harnessCheckNote(claude("ready").copy(lastCheck = HarnessCheck(1, "waiting_for_idle"))))
    }
}
