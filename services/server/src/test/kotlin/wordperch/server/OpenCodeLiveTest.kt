package wordperch.server

import java.math.BigDecimal
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.security.SecureRandom
import java.time.Duration
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assume.assumeTrue
import wordperch.intelligence.opencode.OpenCodeContainers
import wordperch.intelligence.opencode.OpenCodeImage
import wordperch.intelligence.opencode.buildRelayImage
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineSocket
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.HarnessPlan
import wordperch.intelligence.sandbox.ImageRecipe
import wordperch.intelligence.sandbox.LocalProgram
import wordperch.intelligence.sandbox.MemoryImageLedger
import wordperch.intelligence.sandbox.RecipeImages
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.UpdateRecord
import wordperch.intelligence.sandbox.buildEgressImage
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Draft
import wordperch.plugin.api.TaskRequest
import wordperch.server.providers.AgentEgress
import wordperch.server.providers.AgentImages
import wordperch.server.providers.AgentRuns
import wordperch.server.providers.EgressPlans
import wordperch.server.providers.OpenCodeProvider
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.Retention
import wordperch.server.providers.RouterRoute
import wordperch.server.providers.VaultKeys
import wordperch.server.providers.openCodeQualification

/**
 * #157 on a live rootless engine: OpenCode's image built from the unmodified program and qualified, the key relay,
 * the egress proxy, and one synthetic Explain on a free model through the server's own path, with its receipt matched
 * to OpenRouter's record. It runs only when every part is named:
 *
 * - `-Pwordperch.test.engines`, `.egress` and `.relay` (static builds of tools/dev/opencode's proxy and relay),
 * - `.opencode` (OpenCode 2.5.1's release archive, as the owner placed it: checked against the pin before unpacking)
 *   and `.glibc` (a folder with the loader and the libraries it links),
 * - `.openrouterKey`, a lab key record for free models only. The model is the lab's free one, re-checked at $0 by the
 *   provider before anything is sent. The text is synthetic.
 */
class OpenCodeLiveTest {
    private fun named(name: String) = System.getProperty("wordperch.test.$name")?.takeIf { it.isNotBlank() }?.let { Path.of(it) }
    private val sockets = System.getProperty("wordperch.test.engines").orEmpty().split(',').filter { it.isNotBlank() }

    @Test fun oneFreeExplainThroughOpenCodeOnLiveEngines() {
        val egressBinary = named("egress"); val relayBinary = named("relay"); val program = named("opencode")
        val glibc = named("glibc"); val keyFile = named("openrouterKey")
        assumeTrue("set -Pwordperch.test.engines, .egress, .relay, .opencode, .glibc and .openrouterKey for the live OpenCode check",
            sockets.isNotEmpty() && listOf(egressBinary, relayBinary, program, glibc, keyFile).all { it != null })
        val trust = Path.of("/etc/ssl/certs/ca-certificates.crt")
        // The key record is read here only to go into the vault; it is never printed.
        fun bearer(value: kotlinx.serialization.json.JsonElement): String? = (value as? kotlinx.serialization.json.JsonObject)?.let { o ->
            o["bearer"]?.jsonPrimitive?.content ?: o.values.firstNotNullOfOrNull(::bearer)
        }
        val key = requireNotNull(bearer(Json.parseToJsonElement(Files.readString(keyFile!!)))) { "the key record has no bearer" }
        for (path in sockets) {
            val kind = if ("podman" in path) EngineKind.PODMAN else EngineKind.DOCKER
            val status = EngineDiscovery.detect(listOf(EngineSocket(kind, Path.of(path), rootless = true)), allowRootful = false)
            assertIs<EngineStatus.Ready>(status, "$kind")
            val runtime = AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
            val egress = AgentEgress.Supervised(runtime, EgressPlans({ listOf(OpenCodeProvider.DECLARATION) }),
                AgentEgress.lazyImage { runtime.buildEgressImage(Files.readAllBytes(egressBinary!!)) }).also { it.start() }
            // The server's own plan, from the archive as the household places it.
            val plan = AgentImages.openCodePlan(runtime, mapOf("WORDPERCH_OPENCODE_ARCHIVE" to program!!.toString(),
                "WORDPERCH_OPENCODE_GLIBC" to glibc!!.toString(), "WORDPERCH_OPENCODE_TRUST_STORE" to trust.toString()))
            val images = AgentImages.Managed(runtime, RecipeImages(runtime, MemoryImageLedger()), { listOf(plan) }, AgentImages.MANUAL)
            val relay = runtime.buildRelayImage(Files.readAllBytes(relayBinary!!), trust)
            val bench = RouterBench()
            try {
                assertTrue(images.request("opencode"))
                images.settle()
                val record = images.last().getValue("opencode")
                assertEquals(UpdateRecord.Outcome.UPDATED, record.outcome, "$kind: ${record.reasons}")
                val image = images.verified("opencode").image
                // The lab's free model on its own endpoint (#17's FREE_SAMPLE: synthetic text only, every price zero).
                val route = RouterRoute("meta/muse-ember-1.1:free", "meta", BigDecimal("0.01"), Retention.FREE_SAMPLE)
                val keys = OpenRouterProvider(VaultKeys(bench.vault), route, reconciliation = Reconciliation(13, Duration.ofSeconds(5)), freeOnly = true)
                val runs = AgentRuns()
                val provider = OpenCodeProvider(keys, { OpenCodeContainers(runtime, image, relay, { egress.url("openrouter") }) }, runs)
                runBlocking {
                    val signIn = keys.beginSignIn("reader-a")
                    assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(key)))
                }
                val result = runBlocking { provider.run(TaskRequest("reader-a", "explain", listOf(StandInRouter.PASSAGE))) }
                val draft = assertIs<Draft.Explanation>(result.draft)
                assertTrue(draft.evidence in StandInRouter.PASSAGE, "$kind: the evidence is quoted from the passage")
                assertEquals(0L, result.usage.cost, "$kind: a free model costs nothing")
                assertTrue(result.usage.reference!!.startsWith("gen-"))
                assertEquals("completed", runs.last("opencode").first().outcome)
                println("live $kind: ${result.usage.reference} in=${result.usage.inputUnits} out=${result.usage.outputUnits} cost=${result.usage.cost}")
                val until = System.nanoTime() + 30_000_000_000L
                while (runtime.count("openrouter", SandboxRole.AGENT) > 0 && System.nanoTime() < until) Thread.sleep(250)
                assertEquals(0, runtime.count("openrouter", SandboxRole.AGENT), "$kind: no OpenCode or relay container is left")
            } finally {
                bench.close()
                images.close()
                egress.close()
                images.images()["opencode"]?.current?.image?.let { runCatching { runtime.removeImage(it) } }
                runCatching { runtime.removeImage(relay) }
            }
        }
    }
}
