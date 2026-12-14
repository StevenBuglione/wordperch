package wordperch.server

import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.math.BigDecimal
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URI
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.server.providers.RouterRoute

/**
 * A stand-in for OpenRouter's API on this machine (#172): `/key`, the endpoint listing, chat completions and the
 * generation record, with switches for every failure the provider must handle. It speaks plain HTTP/1.1 on a raw
 * socket, one request per connection, so a test can see the client close a connection it is waiting on.
 *
 * Every key here is synthetic and made for the test. No real account, key or kept lab profile is used.
 */
internal class StandInRouter : AutoCloseable {
    enum class Completion {
        ANSWER, STALL, DROP, SERVER_ERROR, TIMEOUT, NO_CREDIT, KEY_REFUSED, RATE_LIMITED, NO_ENDPOINT, BAD_REQUEST,
        UNFINISHED, OTHER_PROVIDER, OTHER_MODEL, TOOL_CALL, NO_ID, UNGROUNDED, NOT_JSON,
    }

    enum class Record { MATCHING, LATE, MISSING, OTHER_COST, OTHER_TOKENS, CANCELLED, OTHER_PROVIDER }

    val good = "sk-or-v1-" + "5e".repeat(32)
    val other = "sk-or-v1-" + "a7".repeat(32)
    val refused = "sk-or-v1-" + "0d".repeat(32)
    val base: URI

    /** Keys OpenRouter answers 401 for, as for an expired or disabled key. */
    val expired: MutableSet<String> = ConcurrentHashMap.newKeySet<String>().apply { add(refused) }
    /** The key's remaining limit as a JSON literal, or `null` for a key without a limit. */
    @Volatile var limitRemaining = "0.5"
    @Volatile var managementKey = false
    /** The endpoint listing's body, or null to answer 404. */
    @Volatile var listing: String? = listing()
    @Volatile var completion = Completion.ANSWER
    @Volatile var record = Record.MATCHING
    /** What an Explain answers. */
    @Volatile var meaning = "Mara gave Jory the old key by the river."
    private val stallNext = AtomicBoolean()

    /** Every request line, such as `GET /api/v1/key`. */
    val requests = CopyOnWriteArrayList<String>()
    /** Each completion body as sent. */
    val sent = CopyOnWriteArrayList<JsonObject>()
    /** Counts down when the client closes a connection the stand-in held open without answering. */
    @Volatile var closed = CountDownLatch(1)
        private set
    private val generations = ConcurrentHashMap<String, JsonObject>()
    private val reads = ConcurrentHashMap<String, AtomicInteger>()
    private val serial = AtomicInteger()

    private val server = ServerSocket(0, 50, InetAddress.getLoopbackAddress())
    private val pool = Executors.newCachedThreadPool { Thread(it, "stand-in-router").apply { isDaemon = true } }

    init {
        base = URI("http://127.0.0.1:${server.localPort}/api/v1")
        pool.execute {
            while (!server.isClosed) {
                val socket = runCatching { server.accept() }.getOrNull() ?: break
                pool.execute { runCatching { serve(socket) } }
            }
        }
    }

    fun stallNextCompletion() {
        closed = CountDownLatch(1)
        stallNext.set(true)
    }

    fun posts() = requests.count { it.startsWith("POST ") }

    override fun close() {
        server.close()
        pool.shutdownNow()
    }

    private fun serve(socket: Socket): Unit = socket.use {
        socket.soTimeout = 20_000
        val input = BufferedInputStream(socket.getInputStream())
        val head = head(input) ?: return
        val lines = head.split("\r\n")
        val (method, target) = lines.first().split(" ").let { it[0] to it[1] }
        val headers = lines.drop(1).filter { ':' in it }.associate { it.substringBefore(':').trim().lowercase() to it.substringAfter(':').trim() }
        val body = input.readNBytes(headers["content-length"]?.toInt() ?: 0).decodeToString()
        val path = target.substringBefore('?')
        requests += "$method $path"
        val key = headers["authorization"]?.removePrefix("Bearer ")
        val (status, reply) = when {
            key == null || key in expired -> 401 to """{"error":{"code":401,"message":"User not found."}}"""
            method == "GET" && path == "/api/v1/key" -> 200 to key()
            method == "GET" && path == "/api/v1/models/$MODEL/endpoints" -> listing?.let { 200 to it } ?: (404 to """{"error":{"code":404}}""")
            method == "GET" && path == "/api/v1/generation" -> generation(target.substringAfter("id=", ""))
            method == "POST" && path == "/api/v1/chat/completions" -> {
                val packet = Json.parseToJsonElement(body).jsonObject
                sent += packet
                if (stallNext.getAndSet(false)) return hold(input)
                when (completion) {
                    Completion.STALL -> return hold(input)
                    Completion.DROP -> return
                    Completion.SERVER_ERROR -> 502 to """{"error":{"code":502}}"""
                    Completion.TIMEOUT -> 408 to """{"error":{"code":408}}"""
                    Completion.NO_CREDIT -> 402 to """{"error":{"code":402,"message":"Insufficient credits"}}"""
                    Completion.KEY_REFUSED -> 401 to """{"error":{"code":401}}"""
                    Completion.RATE_LIMITED -> 429 to """{"error":{"code":429}}"""
                    Completion.NO_ENDPOINT -> 503 to """{"error":{"code":503}}"""
                    Completion.BAD_REQUEST -> 400 to """{"error":{"code":400}}"""
                    else -> 200 to answer(packet)
                }
            }
            else -> 404 to """{"error":{"code":404}}"""
        }
        val bytes = reply.encodeToByteArray()
        socket.getOutputStream().apply {
            write(("HTTP/1.1 $status X\r\nContent-Type: application/json\r\nContent-Length: ${bytes.size}\r\n" +
                "Connection: close\r\n\r\n").encodeToByteArray())
            write(bytes)
            flush()
        }
        Unit
    }

    /** Holds the request open without answering until the client closes the connection. */
    private fun hold(input: InputStream) {
        try { while (input.read() >= 0) Unit } catch (_: Exception) { }
        closed.countDown()
    }

    private fun head(input: InputStream): String? {
        val out = ByteArrayOutputStream()
        while (true) {
            val byte = input.read()
            if (byte < 0) return null
            out.write(byte)
            val size = out.size()
            if (size >= 4 && out.toByteArray().takeLast(4) == listOf<Byte>(13, 10, 13, 10)) return out.toString(Charsets.US_ASCII).trimEnd()
        }
    }

    private fun key() = """{"data":{"label":"synthetic","limit":1,"usage":0.5,"limit_remaining":$limitRemaining,""" +
        """"is_free_tier":false,"is_management_key":$managementKey,"is_provisioning_key":false,"rate_limit":{"requests":10,"interval":"10s"}}}"""

    private fun answer(packet: JsonObject): String {
        val id = if (completion == Completion.NO_ID) "" else "gen-standin-${serial.incrementAndGet()}"
        val schema = packet.getValue("response_format").jsonObject.getValue("json_schema").jsonObject.getValue("name").jsonPrimitive.content
        val quote = if (completion == Completion.UNGROUNDED) "a sentence nowhere in the passage" else EVIDENCE
        val content = when {
            completion == Completion.NOT_JSON -> "Mara left a key."
            schema == "explanation" -> buildJsonObject { put("meaning", meaning); put("evidence", quote) }
            schema == "question" -> buildJsonObject { put("question", "Who did Mara leave the key with?"); put("quote", quote) }
            else -> buildJsonObject { put("summary", "Mara leaves the key with Jory, then walks home."); put("quote", quote) }
        }.toString()
        val cost = PROMPT_PRICE * INPUT.toBigDecimal() + COMPLETION_PRICE * OUTPUT.toBigDecimal()
        val provider = if (completion == Completion.OTHER_PROVIDER) "Elsewhere" else PROVIDER
        val model = if (completion == Completion.OTHER_MODEL) "synthetic/other" else MODEL
        val finish = if (completion == Completion.UNFINISHED) "length" else "stop"
        val toolCalls = if (completion == Completion.TOOL_CALL) ""","tool_calls":[{"id":"t","type":"function"}]""" else ""
        if (id.isNotEmpty()) generations[id] = recordFor(id, cost)
        return """{"id":"$id","provider":"$provider","model":"$model","object":"chat.completion","created":1,""" +
            """"choices":[{"index":0,"finish_reason":"$finish","native_finish_reason":"$finish",""" +
            """"message":{"role":"assistant","content":${JsonPrimitive(content)}$toolCalls}}],""" +
            """"usage":{"prompt_tokens":$INPUT,"completion_tokens":$OUTPUT,"total_tokens":${INPUT + OUTPUT},"cost":${cost.toPlainString()},"is_byok":false}}"""
    }

    private fun recordFor(id: String, cost: BigDecimal): JsonObject {
        val total = if (record == Record.OTHER_COST) cost + BigDecimal("0.000001") else cost
        val prompt = if (record == Record.OTHER_TOKENS) INPUT + 7 else INPUT
        val provider = if (record == Record.OTHER_PROVIDER) "Elsewhere" else PROVIDER
        return Json.parseToJsonElement("""{"id":"$id","model":"$MODEL","provider_name":"$provider","streamed":false,""" +
            """"cancelled":${record == Record.CANCELLED},"is_byok":false,"finish_reason":"stop","native_tokens_prompt":$prompt,""" +
            """"native_tokens_completion":$OUTPUT,"tokens_prompt":$prompt,"tokens_completion":$OUTPUT,"total_cost":${total.toPlainString()}}""").jsonObject
    }

    private fun generation(id: String): Pair<Int, String> {
        val found = generations[id] ?: return 404 to """{"error":{"code":404}}"""
        val read = reads.computeIfAbsent(id) { AtomicInteger() }.incrementAndGet()
        if (record == Record.MISSING || record == Record.LATE && read < 3) return 404 to """{"error":{"code":404}}"""
        return 200 to """{"data":$found}"""
    }

    companion object {
        const val MODEL = "synthetic/reader-1"
        const val TAG = "stand-in"
        const val PROVIDER = "Stand-in"
        const val INPUT = 120L
        const val OUTPUT = 30L
        val PROMPT_PRICE = BigDecimal("0.0000001")
        val COMPLETION_PRICE = BigDecimal("0.0000004")
        val ROUTE = RouterRoute(MODEL, TAG, BigDecimal("0.01"))
        const val PASSAGE = "Mara left the old iron key with Jory beside the river. Then she walked home before the rain."
        const val EVIDENCE = "left the old iron key with Jory"

        /** OpenRouter's endpoint listing for the stand-in model, with [endpoints] as its JSON array. */
        fun listing(endpoints: String = endpoint()) =
            """{"data":{"id":"$MODEL","name":"Synthetic reader","architecture":{"input_modalities":["text"],"output_modalities":["text"]},""" +
                """"endpoints":[$endpoints]}}"""

        fun endpoint(tag: String = TAG, pricing: String = """"prompt":"0.0000001","completion":"0.0000004","request":"0","image":"0"""",
                     parameters: String = """"max_tokens","temperature","response_format","structured_outputs"""") =
            """{"name":"Stand-in | $MODEL","model_name":"Synthetic reader","context_length":32000,"provider_name":"$PROVIDER",""" +
                """"tag":"$tag","quantization":null,"max_completion_tokens":4096,"max_prompt_tokens":null,"status":0,""" +
                """"supported_parameters":[$parameters],"pricing":{$pricing}}"""
    }
}
