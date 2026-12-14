package wordperch.intelligence.codex

import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.util.Base64
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** A stand-in App Server over pipes, scripted per test. No Codex program, account or network (#170). */
class CodexRealtimeTest {
    private class StandIn(private val account: String? = "chatgpt") {
        val toClient = PipedOutputStream()
        val clientReads = PipedInputStream(toClient, 1 shl 20)
        val fromClient = PipedInputStream(1 shl 20)
        val clientWrites = PipedOutputStream(fromClient)
        val requests = LinkedBlockingQueue<JsonObject>()
        val events = CopyOnWriteArrayList<RealtimeEvent>()

        init {
            thread(isDaemon = true) {
                fromClient.bufferedReader().forEachLine { line ->
                    val packet = Json.parseToJsonElement(line).jsonObject
                    requests += packet
                    val id = packet["id"]?.jsonPrimitive?.content ?: return@forEachLine
                    val result = when (packet["method"]!!.jsonPrimitive.content) {
                        "account/read" -> """{"account":${account?.let { """{"type":"$it"}""" } ?: "null"}}"""
                        "thread/start" -> """{"thread":{"id":"thread-1"}}"""
                        else -> "{}"
                    }
                    say("""{"id":$id,"result":$result}""")
                    if (packet["method"]!!.jsonPrimitive.content == "thread/realtime/start")
                        say("""{"method":"thread/realtime/started","params":{"threadId":"thread-1","realtimeSessionId":null,"version":"v3"}}""")
                }
            }
        }

        fun say(line: String) = synchronized(toClient) { toClient.write((line + "\n").encodeToByteArray()); toClient.flush() }
        fun client() = CodexRealtime(clientReads, clientWrites, { events += it }, replySeconds = 5)
        fun request(method: String): JsonObject {
            while (true) {
                val next = requests.poll(5, TimeUnit.SECONDS) ?: error("no $method")
                if (next["method"]?.jsonPrimitive?.content == method) return next
            }
        }
        fun waitFor(predicate: (RealtimeEvent) -> Boolean): RealtimeEvent {
            repeat(500) { events.firstOrNull(predicate)?.let { return it }; Thread.sleep(10) }
            error("no event in $events")
        }
    }

    @Test fun theSessionStartsReadOnlyWithThePassageAsItsOnlyContext() {
        val app = StandIn()
        app.client().open("The River Book", "Mara left the old iron key with Jory by the river.")
        val thread = app.request("thread/start")["params"]!!.jsonObject
        assertEquals("true", thread["ephemeral"]!!.jsonPrimitive.content)
        assertEquals("read-only", thread["sandbox"]!!.jsonPrimitive.content)
        assertEquals("never", thread["approvalPolicy"]!!.jsonPrimitive.content)
        assertEquals("false", thread["allowProviderModelFallback"]!!.jsonPrimitive.content)
        assertTrue(thread["dynamicTools"]!!.jsonArray.isEmpty())
        val start = app.request("thread/realtime/start")["params"]!!.jsonObject
        assertEquals("websocket", start["transport"]!!.jsonObject["type"]!!.jsonPrimitive.content)
        assertEquals("false", start["includeStartupContext"]!!.jsonPrimitive.content)
        assertEquals("true", start["clientManagedHandoffs"]!!.jsonPrimitive.content)
        assertEquals("audio", start["outputModality"]!!.jsonPrimitive.content)
        val context = start["initialItems"]!!.jsonArray.single().jsonObject
        assertEquals("developer", context["role"]!!.jsonPrimitive.content)
        assertTrue("Mara left the old iron key" in context["text"]!!.jsonPrimitive.content)
        assertEquals(RealtimeEvent.Started, app.waitFor { it == RealtimeEvent.Started })
    }

    @Test fun onlyAChatGptSignInMayTalk() {
        assertEquals(CodexProblem.ACCOUNT, assertFailsWith<CodexFailure> { StandIn("apikey").client().open("Book", "Text") }.problem)
        assertEquals(CodexProblem.SIGNED_OUT, assertFailsWith<CodexFailure> { StandIn(null).client().open("Book", "Text") }.problem)
    }

    @Test fun speechGoesInAsPcmAndTheVoiceComesBackAsWordsAndAudio() {
        val app = StandIn()
        val voice = app.client().also { it.open("Book", "Text") }
        voice.audio(ByteArray(960) { it.toByte() })
        val audio = app.request("thread/realtime/appendAudio")["params"]!!.jsonObject["audio"]!!.jsonObject
        assertEquals(24_000, audio["sampleRate"]!!.jsonPrimitive.content.toInt())
        assertEquals(1, audio["numChannels"]!!.jsonPrimitive.content.toInt())
        assertEquals(480, audio["samplesPerChannel"]!!.jsonPrimitive.content.toInt())
        assertEquals(ByteArray(960) { it.toByte() }.toList(), Base64.getDecoder().decode(audio["data"]!!.jsonPrimitive.content).toList())
        assertFailsWith<IllegalArgumentException> { voice.audio(ByteArray(CodexRealtime.MAX_CHUNK + 2)) }
        voice.text("Who keeps the key?")
        assertEquals("user", app.request("thread/realtime/appendText")["params"]!!.jsonObject["role"]!!.jsonPrimitive.content)

        app.say("""{"method":"thread/realtime/transcript/delta","params":{"threadId":"thread-1","role":"user","delta":"Who keeps"}}""")
        app.say("""{"method":"thread/realtime/transcript/done","params":{"threadId":"thread-1","role":"user","text":"Who keeps the key?"}}""")
        // Another thread's words never reach this reader.
        app.say("""{"method":"thread/realtime/transcript/done","params":{"threadId":"thread-2","role":"assistant","text":"Someone else"}}""")
        app.say("""{"method":"thread/realtime/transcript/done","params":{"threadId":"thread-1","role":"assistant","text":"Jory keeps it."}}""")
        val pcm = Base64.getEncoder().encodeToString(ByteArray(1024) { 7 })
        app.say("""{"method":"thread/realtime/outputAudio/delta","params":{"threadId":"thread-1","audio":{"data":"$pcm","sampleRate":24000,"numChannels":1,"samplesPerChannel":512,"itemId":null}}}""")
        // Audio in any other format is dropped rather than played wrongly.
        app.say("""{"method":"thread/realtime/outputAudio/delta","params":{"threadId":"thread-1","audio":{"data":"$pcm","sampleRate":48000,"numChannels":1,"samplesPerChannel":512,"itemId":null}}}""")
        app.waitFor { it is RealtimeEvent.Audio }
        Thread.sleep(100)
        assertEquals(listOf<RealtimeEvent>(RealtimeEvent.Heard("Who keeps", false), RealtimeEvent.Heard("Who keeps the key?", true),
            RealtimeEvent.Answer("Jory keeps it.", true)), app.events.filter { it is RealtimeEvent.Heard || it is RealtimeEvent.Answer })
        assertEquals(listOf(1024), app.events.filterIsInstance<RealtimeEvent.Audio>().map { it.pcm.size })
    }

    @Test fun aRefusedSignInEndsTheSessionOnceAsSignedOut() {
        val app = StandIn()
        app.client().open("Book", "Text")
        app.say("""{"method":"thread/realtime/error","params":{"threadId":"thread-1","message":"unexpected status 401 Unauthorized"}}""")
        app.say("""{"method":"thread/realtime/closed","params":{"threadId":"thread-1","reason":"error"}}""")
        assertEquals(CodexProblem.SIGNED_OUT, (app.waitFor { it is RealtimeEvent.Failed } as RealtimeEvent.Failed).problem)
        Thread.sleep(100)
        assertEquals(1, app.events.count { it is RealtimeEvent.Failed || it is RealtimeEvent.Closed })
    }

    @Test fun stoppingAndAppServerExitingEachCloseTheSession() {
        val app = StandIn()
        val voice = app.client().also { it.open("Book", "Text") }
        voice.stop()
        assertEquals("thread-1", app.request("thread/realtime/stop")["params"]!!.jsonObject["threadId"]!!.jsonPrimitive.content)
        app.say("""{"method":"thread/realtime/closed","params":{"threadId":"thread-1","reason":null}}""")
        app.waitFor { it is RealtimeEvent.Closed }
        val other = StandIn()
        other.client().open("Book", "Text")
        other.toClient.close()
        other.waitFor { it is RealtimeEvent.Closed }
    }
}
