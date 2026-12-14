package wordperch.intelligence.sandbox

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

class RuntimeStatusTest {
    /** An engine that only lists images, and records every request. */
    private class Images(private val images: JsonArray, private val fail: Boolean = false) : EngineTransport {
        val requests = mutableListOf<String>()
        override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String): EngineReply {
            requests += "$method $path"
            if (fail) throw java.io.IOException("socket closed")
            if (method != "GET" || !path.substringBefore('?').endsWith("/images/json")) return EngineReply(500, ByteArray(0))
            return EngineReply(200, Json.encodeToString(JsonElement.serializer(), images).encodeToByteArray())
        }
        override fun upgrade(path: String): EngineStream = error("the status never attaches")
    }

    private fun image(program: String?, version: String?) = buildJsonObject {
        put("Id", "sha256:" + "c".repeat(64))
        putJsonObject("Labels") {
            program?.let { put(RuntimeStatus.PROGRAM_LABEL, it) }
            version?.let { put(RuntimeStatus.VERSION_LABEL, it) }
        }
    }

    private val claude = Harness("claude", "Claude Code", "2.3.0")
    private val opencode = Harness("opencode", "OpenCode", "2.5.1")
    private val rootless = EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true)

    @Test fun eachHarnessIsReadyOutOfDateOrMissing() {
        val engine = Images(buildJsonArray {
            add(image("claude", "2.3.0")); add(image("claude", "2.2.9"))
            add(image("opencode", "2.4.0")); add(image("other", "1")); add(image(null, null))
        })
        val report = RuntimeStatus.report(EngineStatus.Ready(rootless, EngineApi(engine), null),
            listOf(claude, opencode, Harness("codex", "Codex", "1.0.0")))
        assertEquals(rootless, report.engine)
        assertNull(report.warning)
        assertNull(report.unavailable)
        assertEquals(listOf(HarnessState.READY, HarnessState.UPDATE_AVAILABLE, HarnessState.NOT_INSTALLED), report.harnesses.map { it.state })
        assertEquals(listOf("2.3.0", "2.4.0", null), report.harnesses.map { it.installed })
        // It only lists images, filtered by the harness label.
        assertEquals(1, engine.requests.size)
        assertTrue(engine.requests.single().startsWith("GET /v1.41/images/json?filters="))
        assertTrue(java.net.URLDecoder.decode(engine.requests.single(), Charsets.UTF_8).contains(RuntimeStatus.PROGRAM_LABEL))
    }

    @Test fun aRootfulEngineCarriesItsWarning() {
        val facts = rootless.copy(kind = EngineKind.DOCKER, rootless = false)
        val report = RuntimeStatus.report(EngineStatus.Ready(facts, EngineApi(Images(JsonArray(emptyList()))), EngineDiscovery.ROOTFUL_WARNING), listOf(claude))
        assertFalse(report.engine!!.rootless)
        assertEquals(EngineDiscovery.ROOTFUL_WARNING, report.warning)
        assertEquals(HarnessState.NOT_INSTALLED, report.harnesses.single().state)
    }

    @Test fun withoutAnEngineEveryHarnessNeedsOne() {
        val report = RuntimeStatus.report(EngineStatus.Unavailable("Needs Docker or Podman on your server"), listOf(claude, opencode))
        assertNull(report.engine)
        assertEquals("Needs Docker or Podman on your server", report.unavailable)
        assertTrue(report.harnesses.all { it.state == HarnessState.NEEDS_ENGINE && it.installed == null })
    }

    @Test fun anEngineThatStopsAnsweringIsReportedAsUnavailable() {
        val report = RuntimeStatus.report(EngineStatus.Ready(rootless, EngineApi(Images(JsonArray(emptyList()), fail = true)), null), listOf(claude))
        assertNull(report.engine)
        assertEquals("The container engine did not answer", report.unavailable)
        assertEquals(HarnessState.NEEDS_ENGINE, report.harnesses.single().state)
    }

    @Test fun theReportNamesNoSocketOrImageId() {
        val engine = Images(buildJsonArray { add(image("claude", "2.3.0")) })
        val text = RuntimeStatus.report(EngineStatus.Ready(rootless, EngineApi(engine), null), listOf(claude)).toString()
        assertFalse("sha256" in text || ".sock" in text || "/run/" in text, text)
    }
}
