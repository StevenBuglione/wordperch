package wordperch.server

import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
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
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.server.providers.RouterRoute

/**
 * A stand-in for OpenRouter's API on this machine (#172, #17): `/key`, the account's model filter, the endpoint
 * listing, streamed chat completions and the generation record, with switches for every failure the provider must
 * handle. It speaks plain HTTP/1.1 on a raw socket, one request per connection, so a test can see the client close a
 * connection it is holding open.
 *
 * It follows what #68's live run showed: generation records name the dated slug, report `streamed: true` and the
 * `default` tier, and a cancelled stream leaves a record with partial tokens, no finish reason and `cancelled: false`.
 *
 * Every key here is synthetic and made for the test. No real account, key or kept lab profile is used.
 */
internal class StandInRouter : AutoCloseable {
    enum class Completion {
        ANSWER, DROP, DROP_MID_STREAM, SERVER_ERROR, TIMEOUT, NO_CREDIT, KEY_REFUSED, RATE_LIMITED, NO_ENDPOINT,
        BAD_REQUEST, UNFINISHED, OTHER_PROVIDER, OTHER_MODEL, TOOL_CALL, NO_ID, STREAM_ERROR, NO_DONE, UNGROUNDED,
        NOT_JSON, DATED_MODEL,
        /** An answer in the right shape that says nothing: no facts, no reason, as a weak free model may send. */
        EMPTY_ANSWER,
    }

    enum class Record { MATCHING, LATE, MISSING, OTHER_COST, OTHER_TOKENS, CANCELLED, OTHER_PROVIDER, OTHER_MODEL, ROUTER }

    val good = "sk-or-v1-" + "5e".repeat(32)
    val other = "sk-or-v1-" + "a7".repeat(32)
    val refused = "sk-or-v1-" + "0d".repeat(32)
    val base: URI

    /** Keys OpenRouter answers 401 for, as for an expired or disabled key. */
    val expired: MutableSet<String> = ConcurrentHashMap.newKeySet<String>().apply { add(refused) }
    /** The key's remaining limit as a JSON literal, or `null` for a key without a limit. */
    @Volatile var limitRemaining = "0.5"
    @Volatile var managementKey = false
    @Volatile var organizationKey = false
    /** Whether the account's privacy settings still list the model. */
    @Volatile var permitted = true
    /** The endpoint listing's body, or null to answer 404. */
    @Volatile var listing: String? = listing()
    @Volatile var completion = Completion.ANSWER
    /** The model the stand-in serves; its records name the dated slug with the same variant. */
    @Volatile var model = MODEL
    /** Whether the served endpoint costs nothing, as a `:free` variant does. */
    @Volatile var free = false
    private val dated get() = model.substringBefore(':') + "-20261208" + model.removePrefix(model.substringBefore(':'))
    @Volatile var record = Record.MATCHING
    /** What an Explain answers. */
    @Volatile var meaning = "Mara gave Jory the old key by the river."
    private val stallNext = AtomicBoolean()

    /** Every request line, such as `GET /api/v1/key`. */
    val requests = CopyOnWriteArrayList<String>()
    /** Each completion body as sent. */
    val sent = CopyOnWriteArrayList<JsonObject>()
    /** Counts down when the client closes a stream the stand-in held open after its first event. */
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

    /** The next completion only answers as [mode]; the ones after it follow [completion] again. */
    fun nextCompletion(mode: Completion) { once = mode }

    @Volatile private var once: Completion? = null

    /** The next completion sends its first event, naming its generation, then waits for the client to close. */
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
        val out = socket.getOutputStream()
        val (status, reply) = when {
            key == null || key in expired -> 401 to """{"error":{"code":401,"message":"User not found."}}"""
            method == "GET" && path == "/api/v1/key" -> 200 to key()
            method == "GET" && path == "/api/v1/models/user" -> 200 to userModels()
            method == "GET" && path == "/api/v1/models/$model/endpoints" -> listing?.let { 200 to it } ?: (404 to """{"error":{"code":404}}""")
            method == "GET" && path == "/api/v1/generation" -> generation(target.substringAfter("id=", ""))
            method == "POST" && path == "/api/v1/chat/completions" -> {
                val packet = Json.parseToJsonElement(body).jsonObject
                sent += packet
                once?.let { mode ->
                    once = null
                    val usual = completion
                    completion = mode
                    try { return serveCompletion(packet, input, out) } finally { completion = usual }
                }
                return serveCompletion(packet, input, out)
            }
            else -> 404 to """{"error":{"code":404}}"""
        }
        reply(out, status, reply)
    }

    private fun serveCompletion(packet: JsonObject, input: InputStream, out: OutputStream) {
        val (status, reply) = when (completion) {
            Completion.DROP -> return
            Completion.SERVER_ERROR -> 502 to """{"error":{"code":502}}"""
            Completion.TIMEOUT -> 408 to """{"error":{"code":408}}"""
            Completion.NO_CREDIT -> 402 to """{"error":{"code":402,"message":"Insufficient credits"}}"""
            Completion.KEY_REFUSED -> 401 to """{"error":{"code":401}}"""
            Completion.RATE_LIMITED -> 429 to """{"error":{"code":429}}"""
            Completion.NO_ENDPOINT -> 503 to """{"error":{"code":503}}"""
            Completion.BAD_REQUEST -> 400 to """{"error":{"code":400}}"""
            else -> return stream(packet, input, out)
        }
        reply(out, status, reply)
    }

    private fun reply(out: OutputStream, status: Int, reply: String) {
        val bytes = reply.encodeToByteArray()
        out.write(("HTTP/1.1 $status X\r\nContent-Type: application/json\r\nContent-Length: ${bytes.size}\r\n" +
            "Connection: close\r\n\r\n").encodeToByteArray())
        out.write(bytes)
        out.flush()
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
        """"limit_reset":null,"is_free_tier":false,"is_management_key":$managementKey,"is_provisioning_key":false,""" +
        """"organization_id":${if (organizationKey) "\"org-synthetic\"" else "null"},"rate_limit":{"requests":10,"interval":"10s"}}}"""

    private fun userModels() = """{"data":[${if (permitted) """{"id":"$model"},""" else ""}{"id":"synthetic/other"}]}"""

    /** Each format the provider asks for (#172, #183), answered from the passage and the schema's own choices. */
    private fun formatted(name: String, schema: JsonObject, packet: JsonObject, quote: String): JsonObject {
        val user = packet.getValue("messages").jsonArray.last().jsonObject.getValue("content").jsonPrimitive.content
        val citation = buildJsonArray { add(buildJsonObject { put("passage", 1); put("label", "the key by the river") }) }
        return when (name) {
            "answer" -> if (completion == Completion.EMPTY_ANSWER) buildJsonObject {
                put("title", ""); put("subtitle", ""); put("facts", buildJsonArray {}); put("because", "")
                put("citations", citation); put("followUps", buildJsonArray {})
            } else buildJsonObject {
                put("title", "The old iron key"); put("subtitle", "What Mara left"); put("facts", buildJsonArray { add("Jory has it.") })
                put("because", "Mara left it with Jory beside the river."); put("citations", citation)
                put("followUps", buildJsonArray { add("Why did Mara walk home?") })
            }
            "entity" -> buildJsonObject {
                put("name", user.substringAfter("Subject: ").lines().first()); put("role", "A traveller")
                put("description", "Mara left the old iron key with Jory and walked home."); put("facts", buildJsonArray {})
                put("citations", citation)
            }
            "definition" -> buildJsonObject {
                val target = user.substringAfter("Translate into: ", "").lines().first()
                put("partOfSpeech", "verb"); put("definition", "Put something somewhere and went away.")
                put("translation", if (target.isEmpty()) "" else "dejó"); put("sentence", if (target.isEmpty()) "" else "Mara dejó la llave.")
            }
            else -> {
                val item = schema.getValue("properties").jsonObject.getValue("items").jsonObject.getValue("items").jsonObject
                    .getValue("properties").jsonObject
                val passage = item.getValue("passage").jsonObject.getValue("enum").jsonArray.last().jsonPrimitive.content.toInt()
                val kind = item.getValue("kind").jsonObject.getValue("enum").jsonArray.first().jsonPrimitive.content
                buildJsonObject {
                    put("items", buildJsonArray {
                        add(buildJsonObject {
                            put("passage", passage); put("kind", kind); put("point", "Mara left the iron key with Jory.")
                            put("prompt", "Who has the key?"); put("quote", quote)
                        })
                    })
                }
            }
        }
    }

    /** A streamed answer in OpenRouter's server-sent events, following [completion]. */
    private fun stream(packet: JsonObject, input: InputStream, out: OutputStream) {
        val id = if (completion == Completion.NO_ID) null else "gen-standin-${serial.incrementAndGet()}"
        // A prose answer (#215) asks for no schema: plain Markdown that cites passages as [1].
        val format = (packet["response_format"] as? JsonObject)?.getValue("json_schema")?.jsonObject
        val schema = format?.getValue("name")?.jsonPrimitive?.content
        val quote = if (completion == Completion.UNGROUNDED) "a sentence nowhere in the passage" else EVIDENCE
        val thinking = if (schema == null && (packet["reasoning"] as? JsonObject)?.get("exclude")?.jsonPrimitive?.content == "false")
            "Passage 1 says who has the key." else null
        val content = when {
            schema == null -> when (completion) {
                Completion.EMPTY_ANSWER -> "   "
                Completion.UNGROUNDED -> "Jory has the key [7], as the river shows [12]."
                else -> "**Jory** has it. Mara left the old iron key with him beside the river [1], then walked home before the rain [1]."
            }
            completion == Completion.NOT_JSON -> "Mara left a key."
            schema == "explanation" -> buildJsonObject { put("meaning", meaning); put("evidence", quote) }.toString()
            schema == "question" -> buildJsonObject { put("question", "Who did Mara leave the key with?"); put("quote", quote) }.toString()
            schema == "summary" -> buildJsonObject { put("summary", "Mara leaves the key with Jory, then walks home."); put("quote", quote) }.toString()
            else -> formatted(schema, format!!.getValue("schema").jsonObject, packet, quote).toString()
        }
        val cost = cost(INPUT, OUTPUT)
        val provider = if (completion == Completion.OTHER_PROVIDER) "Elsewhere" else PROVIDER
        val named = when (completion) { Completion.OTHER_MODEL -> "synthetic/other"; Completion.DATED_MODEL -> dated; else -> model }
        val finish = if (completion == Completion.UNFINISHED) "length" else "stop"
        fun event(json: String) = "data: $json\n\n".encodeToByteArray()
        fun chunk(delta: String, finish: String?) = """{${id?.let { "\"id\":\"$it\"," } ?: ""}"provider":"$provider","model":"$named",""" +
            """"object":"chat.completion.chunk","created":1,"choices":[{"index":0,"delta":$delta,"finish_reason":${finish?.let { "\"$it\"" } ?: "null"}}]}"""

        out.write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n".encodeToByteArray())
        out.write(": OPENROUTER PROCESSING\n\n".encodeToByteArray())
        val half = content.length / 2
        // As OpenRouter sends it: the text in `reasoning`, and its details saying it is a summary.
        thinking?.let {
            out.write(event(chunk("""{"role":"assistant","content":"","reasoning":${JsonPrimitive(it)},""" +
                """"reasoning_details":[{"type":"reasoning.summary","summary":${JsonPrimitive(it)}}]}""", null)))
        }
        out.write(event(chunk("""{"role":"assistant","content":${JsonPrimitive(content.take(half))}}""", null)))
        out.flush()
        if (stallNext.getAndSet(false)) {
            // Held open after naming the generation. When the client closes, OpenRouter keeps what ran so far.
            try { while (input.read() >= 0) Unit } catch (_: Exception) { }
            if (id != null) generations[id] = recordFor(id, PARTIAL, cost(INPUT, PARTIAL), finish = null)
            closed.countDown()
            return
        }
        if (completion == Completion.DROP_MID_STREAM) return
        if (completion == Completion.STREAM_ERROR) {
            out.write(event("""{${id?.let { "\"id\":\"$it\"," } ?: ""}"error":{"code":502,"message":"upstream"},"choices":[{"index":0,"delta":{},"finish_reason":"error"}]}"""))
            out.flush()
            return
        }
        val rest = if (completion == Completion.TOOL_CALL) """{"tool_calls":[{"index":0,"id":"t","type":"function"}]}"""
            else """{"content":${JsonPrimitive(content.drop(half))}}"""
        out.write(event(chunk(rest, finish)))
        out.write(event("""{${id?.let { "\"id\":\"$it\"," } ?: ""}"provider":"$provider","model":"$named","object":"chat.completion.chunk",""" +
            """"created":1,"choices":[],"usage":{"prompt_tokens":$INPUT,"completion_tokens":$OUTPUT,"total_tokens":${INPUT + OUTPUT},""" +
            """"cost":${cost.toPlainString()},"is_byok":false}}"""))
        if (id != null) generations[id] = recordFor(id, OUTPUT, cost, finish)
        if (completion != Completion.NO_DONE) out.write("data: [DONE]\n\n".encodeToByteArray())
        out.flush()
    }

    private fun cost(input: Long, output: Long) =
        if (free) BigDecimal.ZERO else PROMPT_PRICE * input.toBigDecimal() + COMPLETION_PRICE * output.toBigDecimal()

    private fun recordFor(id: String, output: Long, cost: BigDecimal, finish: String?): JsonObject {
        val total = if (record == Record.OTHER_COST) cost + BigDecimal("0.000001") else cost
        val prompt = if (record == Record.OTHER_TOKENS) INPUT + 7 else INPUT
        val provider = if (record == Record.OTHER_PROVIDER) "Elsewhere" else PROVIDER
        val slug = if (record == Record.OTHER_MODEL) "synthetic/other-20261208" else dated
        val router = if (record == Record.ROUTER) ""","router":"openrouter/auto"""" else ""
        return Json.parseToJsonElement("""{"id":"$id","model":"$slug","provider_name":"$provider","streamed":true,""" +
            """"service_tier":"default","cancelled":${record == Record.CANCELLED},"is_byok":false,""" +
            """"finish_reason":${finish?.let { "\"$it\"" } ?: "null"},"native_tokens_prompt":$prompt,""" +
            """"native_tokens_completion":$output,"tokens_prompt":$prompt,"tokens_completion":$output,""" +
            """"total_cost":${total.toPlainString()},"usage":${total.toPlainString()}$router}""").jsonObject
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
        /** Completion tokens a cancelled stream had produced. */
        const val PARTIAL = 9L
        val PROMPT_PRICE = BigDecimal("0.0000001")
        val COMPLETION_PRICE = BigDecimal("0.0000004")
        val ROUTE = RouterRoute(MODEL, TAG, BigDecimal("0.01"))
        const val PASSAGE = "Mara left the old iron key with Jory beside the river. Then she walked home before the rain."
        const val EVIDENCE = "left the old iron key with Jory"

        /** OpenRouter's endpoint listing for the stand-in model, with [endpoints] as its JSON array. */
        fun listing(endpoints: String = endpoint(), model: String = MODEL) =
            """{"data":{"id":"$model","name":"Synthetic reader","architecture":{"input_modalities":["text"],"output_modalities":["text"]},""" +
                """"endpoints":[$endpoints]}}"""

        fun endpoint(tag: String = TAG, pricing: String = """"prompt":"0.0000001","completion":"0.0000004","request":"0","image":"0"""",
                     parameters: String = """"max_tokens","temperature","response_format","structured_outputs"""",
                     maxCompletion: Int = 4096) =
            """{"name":"Stand-in | $MODEL","model_name":"Synthetic reader","context_length":32000,"provider_name":"$PROVIDER",""" +
                """"tag":"$tag","quantization":null,"max_completion_tokens":$maxCompletion,"max_prompt_tokens":null,"status":0,""" +
                """"supported_parameters":[$parameters],"pricing":{$pricing}}"""
    }
}
