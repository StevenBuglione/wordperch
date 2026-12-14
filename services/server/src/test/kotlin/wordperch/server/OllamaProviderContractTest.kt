package wordperch.server

import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.URI
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.testing.provider.ProviderContract
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ContractTasks
import wordperch.server.providers.LocalReadingProvider
import wordperch.server.providers.OllamaProvider

/**
 * A stand-in Ollama on the loopback address: `/api/tags` lists the pinned model and `/api/chat` answers each structured
 * task from the synthetic passage. Nothing is downloaded and no real model runs.
 */
internal class StandInOllama : AutoCloseable {
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val origin = URI("http://127.0.0.1:${server.address.port}")
    val digest = "c".repeat(64)
    /** The digest `/api/tags` reports, so a test can replace the model. */
    @Volatile var installed = digest
    /** Replaces the model after the next answer, as if it were pulled again mid-task. */
    @Volatile var replaceAfterChat = false
    @Volatile var evidence: String? = null
    val chats = java.util.concurrent.atomic.AtomicInteger()
    private val stall = AtomicBoolean()
    private val unground = AtomicBoolean()
    private val drop = AtomicBoolean()
    private val released = CountDownLatch(1)

    fun stallNextChat() = stall.set(true)
    /** The next answer quotes text that isn't in the passage. */
    fun ungroundNextChat() = unground.set(true)
    /** The next chat is read and then dropped without an answer, as when Ollama stops mid-reply. */
    fun dropNextChat() = drop.set(true)

    init {
        // A stalled answer holds its own thread, so the next request is still served.
        server.executor = Executors.newCachedThreadPool()
        server.createContext("/") { exchange ->
            val body = when (exchange.requestURI.path) {
                "/api/tags" -> """{"models":[{"name":"$MODEL","digest":"$installed"},{"name":"other:1b","digest":"${"d".repeat(64)}"}]}"""
                "/api/chat" -> {
                    val request = Json.parseToJsonElement(exchange.requestBody.readBytes().decodeToString()).jsonObject
                    chats.incrementAndGet()
                    if (drop.getAndSet(false)) return@createContext exchange.close()
                    if (stall.getAndSet(false)) released.await(10, TimeUnit.SECONDS)
                    val reply = answer(request, unground.getAndSet(false))
                    if (replaceAfterChat) installed = "e".repeat(64)
                    """{"model":"$MODEL","done":true,"done_reason":"stop","prompt_eval_count":42,"eval_count":17,""" +
                        """"message":{"role":"assistant","content":${Json.encodeToString(reply)}}}"""
                }
                else -> "{}"
            }.encodeToByteArray()
            exchange.responseHeaders.add("Content-Type", "application/json")
            try {
                exchange.sendResponseHeaders(200, body.size.toLong())
                exchange.responseBody.use { it.write(body) }
            } catch (_: java.io.IOException) {
                // The caller cancelled and closed the connection.
            }
        }
        server.start()
    }

    private fun answer(request: JsonObject, ungrounded: Boolean): String {
        val passage = request["messages"]!!.jsonArray[1].jsonObject["content"]!!.jsonPrimitive.content
        val required = request["format"]!!.jsonObject["required"]!!.jsonArray.map { it.jsonPrimitive.content }
        val first = passage.substringBefore(". ") + "."
        val quote = if (ungrounded) "a key nobody found" else evidence ?: "the old iron key"
        return when {
            "moments" in required -> """{"title":"Mara","subtitle":"Leaves the key","facts":["Mara left the key with Jory."],""" +
                """"because":"Mara leaves the old iron key with Jory.","moments":[{"excerpt":0,"label":"Mara hands over the key"}],""" +
                """"followUps":["Why the lantern?"],"openUi":"root = Stack([Summary(), Sources()])"}"""
            "partOfSpeech" in required -> """{"partOfSpeech":"noun","definition":"A metal tool that opens a lock."}"""
            "translation" in required -> """{"translation":"llave","sentence":"Mara dejó la vieja llave de hierro con Jory."}"""
            "items" in required -> """{"items":[{"source":0,"component":"Recap","point":"Mara leaves the key with Jory.",""" +
                """"prompt":"Who keeps the key?","answer":"$quote"}]}"""
            "meaning" in required -> Json.encodeToString(mapOf("meaning" to "Mara gives Jory the iron key.", "evidence" to quote))
            "question" in required -> Json.encodeToString(mapOf("question" to "Who has the iron key?", "quote" to first))
            else -> Json.encodeToString(mapOf("summary" to "Mara leaves the key with Jory by the river.", "quote" to first))
        }
    }

    override fun close() {
        released.countDown()
        server.stop(0)
    }

    companion object {
        const val MODEL = "fixture:3b"
        /** Synthetic text, written for these tests. */
        const val PASSAGE = "Mara left the old iron key with Jory by the river. Jory promised to keep the lantern lit until morning."
    }
}

/** Ollama passes the checks every provider passes (#96), against the stand-in. */
class OllamaProviderContractTest : ProviderContract() {
    override fun subject(): Subject {
        val ollama = StandInOllama()
        val provider = OllamaProvider(ollama.origin, StandInOllama.MODEL, ollama.digest)
        return object : Subject {
            override val provider = provider
            override val passage = StandInOllama.PASSAGE
            override val goodCode: String? = null
            override val refusedCode: String? = null
            override fun stallNextRun() = ollama.stallNextChat()
            override val sent get() = ollama.chats.get()
            override fun ungroundNextAnswer() = ollama.ungroundNextChat()
            // Another model under the pinned name: the provider checks the digest before every chat.
            override fun limitUpstream() { ollama.installed = "e".repeat(64) }
            override fun interruptNextAnswer() = ollama.dropNextChat()
            override val configuredHosts = listOf("127.0.0.1")
            override fun close() = ollama.close()
        }
    }
}

/** What only Ollama promises: its pin, its loopback rule, a clear unreachable state and local usage at no cost. */
class OllamaProviderTest {
    private fun request(task: String) = TaskRequest("reader-a", task, listOf(StandInOllama.PASSAGE))

    private fun failure(action: suspend () -> Unit) = assertFailsWith<ProviderFailure> { runBlocking { action() } }

    @Test fun itIsALocalToolFreeProviderWithNoAccount() {
        val declaration = OllamaProvider.DECLARATION
        assertEquals(emptyList(), declaration.problems())
        assertEquals(Execution.IN_PROCESS, declaration.execution)
        assertEquals(Destination.LOCAL, declaration.destination)
        assertEquals(AccountModel.NONE, declaration.account)
        assertEquals("local" to "local", declaration.recipient to declaration.payer)
        assertEquals(null, declaration.recipe)
    }

    @Test fun onlyAPinnedModelOnThisMachineIsAccepted() {
        for (origin in listOf("http://example.com:11434", "https://127.0.0.1:11434", "http://127.0.0.1:11434/api", "http://user@127.0.0.1:11434"))
            assertFailsWith<IllegalArgumentException> { OllamaProvider(URI(origin), StandInOllama.MODEL, "c".repeat(64)) }
        assertFailsWith<IllegalArgumentException> { OllamaProvider(URI("http://127.0.0.1:11434"), "gpt-oss:cloud", "c".repeat(64)) }
        assertFailsWith<IllegalArgumentException> { OllamaProvider(URI("http://127.0.0.1:11434"), StandInOllama.MODEL, "latest") }
    }

    @Test fun usageIsLocalAndCostsNothing(): Unit = StandInOllama().use { ollama ->
        val provider = OllamaProvider(ollama.origin, StandInOllama.MODEL, ollama.digest)
        for (task in listOf("explain", "study_prompt", "chapter_summary")) {
            val result: TaskResult = runBlocking { provider.run(request(task)) }
            val usage = result.usage
            assertEquals(0L, usage.cost, task)
            assertEquals("${StandInOllama.MODEL}@${ollama.digest}", usage.model)
            assertEquals(42L to 17L, usage.inputUnits to usage.outputUnits)
            assertEquals(listOf("127.0.0.1"), usage.destinations)
        }
        val question = runBlocking { provider.run(request("study_prompt")) }.draft as Draft.Question
        assertTrue(question.quote in StandInOllama.PASSAGE)
        val summary = runBlocking { provider.run(request("chapter_summary")) }.draft as Draft.Summary
        assertTrue(summary.quote in StandInOllama.PASSAGE)
    }

    @Test fun aStoppedOllamaIsNotReachable() {
        val port = ServerSocket(0, 1, java.net.InetAddress.getLoopbackAddress()).use { it.localPort }
        val origin = URI("http://127.0.0.1:$port")
        val provider = OllamaProvider(origin, StandInOllama.MODEL, "c".repeat(64))
        assertEquals(OllamaProvider.Reach.NOT_REACHABLE, runBlocking { provider.reach() })
        val refused = failure { provider.run(request("explain")) }
        assertEquals(ProviderProblem.UNAVAILABLE to OllamaProvider.NOT_REACHABLE, refused.problem to refused.detail)
        val local = LocalReadingProvider(origin, StandInOllama.MODEL, "c".repeat(64))
        val status = runBlocking { local.status() }
        assertEquals(false to LocalReadingProvider.UNREACHABLE, status.ready to status.reason)
        assertEquals(LocalReadingProvider.UNREACHABLE, runBlocking { local.probe() }.reason)
    }

    @Test fun aMissingOrReplacedModelIsRefused(): Unit = StandInOllama().use { ollama ->
        val provider = OllamaProvider(ollama.origin, StandInOllama.MODEL, ollama.digest)
        ollama.installed = "e".repeat(64)
        assertEquals(OllamaProvider.Reach.MODEL_MISSING, runBlocking { provider.reach() })
        assertEquals(OllamaProvider.MODEL_MISSING, failure { provider.run(request("explain")) }.detail)
        assertEquals(0, ollama.chats.get(), "nothing is sent to an unpinned model")
        assertEquals(LocalReadingProvider.MODEL_MISSING,
            runBlocking { LocalReadingProvider(ollama.origin, StandInOllama.MODEL, ollama.digest).status() }.reason)

        // A model pulled again while it answered: the answer is not used.
        ollama.installed = ollama.digest
        ollama.replaceAfterChat = true
        assertEquals(ProviderProblem.UNAVAILABLE, failure { provider.run(request("explain")) }.problem)
        // Another pinned model on the same Ollama is not this provider's.
        assertEquals(ProviderProblem.UNSUPPORTED,
            failure { provider.run(TaskRequest("reader-a", "explain", listOf(StandInOllama.PASSAGE), model = "other:1b")) }.problem)
    }

    @Test fun evidenceMustComeFromThePassage(): Unit = StandInOllama().use { ollama ->
        val provider = OllamaProvider(ollama.origin, StandInOllama.MODEL, ollama.digest)
        ollama.evidence = "a brass key"
        val refused = failure { provider.run(request("explain")) }
        assertEquals(ProviderProblem.FAILED, refused.problem)
        assertFalse(StandInOllama.PASSAGE in refused.message.orEmpty() + refused.detail.orEmpty())
    }

    @Test fun oneTaskAtATime(): Unit = StandInOllama().use { ollama ->
        val provider = OllamaProvider(ollama.origin, StandInOllama.MODEL, ollama.digest)
        ollama.stallNextChat()
        runBlocking {
            val first = async(kotlinx.coroutines.Dispatchers.Default) { provider.run(request("explain")) }
            while (ollama.chats.get() == 0) delay(20)
            assertEquals(OllamaProvider.BUSY, failure { provider.run(request("explain")) }.detail)
            first.cancel()
            first.join()
        }
        runBlocking { provider.run(request("explain")) }
    }

    @Test fun coreNamesEachFailureTheWayReaderRoutesDo() {
        fun named(problem: ProviderProblem, detail: String?) = assertFailsWith<ReaderFailure> {
            runBlocking { ContractTasks.studyPrompt("a.xhtml", StandInOllama.PASSAGE, "local_provider_unavailable") { throw ProviderFailure(problem, detail) } }
        }.reason
        assertEquals("ungrounded_study_prompt", named(ProviderProblem.FAILED, null))
        assertEquals("local_provider_busy", named(ProviderProblem.UNAVAILABLE, OllamaProvider.BUSY))
        assertEquals("local_provider_unavailable", named(ProviderProblem.UNAVAILABLE, OllamaProvider.NOT_REACHABLE))
        assertEquals("provider_not_found", named(ProviderProblem.UNAVAILABLE, ContractTasks.PLUGIN_GONE))
        // A quote the passage does not hold is refused by core, whatever the provider says.
        assertEquals("ungrounded_study_prompt", assertFailsWith<ReaderFailure> {
            runBlocking { ContractTasks.studyPrompt("a.xhtml", StandInOllama.PASSAGE, "x") { TaskResult(Draft.Question("Who?", "a brass key")) } }
        }.reason)
        val prompt = runBlocking {
            ContractTasks.studyPrompt("a.xhtml", StandInOllama.PASSAGE, "x") { request ->
                assertEquals("a.xhtml", request.locator)
                TaskResult(Draft.Question("Who has the key?", "Jory promised to keep the lantern lit until morning."))
            }
        }
        assertEquals("Jory promised to keep the lantern lit until morning.", StandInOllama.PASSAGE.substring(prompt.start, prompt.end))
    }
}
