package wordperch.connector

import java.io.Console
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import kotlinx.serialization.json.Json
import wordperch.intelligence.*

/** No browser, cookies, proxy account, shell, plugins or external inference in the trial. */
internal class Household(server: String) {
    val origin = checkedOrigin(server.trimEnd('/'))
    private val http = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
        .followRedirects(HttpClient.Redirect.NEVER)
        .connectTimeout(Duration.ofSeconds(4)).build()

    private inline fun <reified I, reified O> request(path: String, body: I): O {
        val uri = URI("$origin/api/v2/intelligence/runtime/$path")
        val request = HttpRequest.newBuilder(uri)
            .timeout(Duration.ofSeconds(10))
            .header("Origin", "${uri.scheme}://${uri.rawAuthority}")
            .header("Content-Type", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString(Json.encodeToString(body))).build()
        val reply = http.send(request, HttpResponse.BodyHandlers.ofInputStream())
        return reply.body().use {
            if (reply.statusCode() == 409) throw NotReady()
            require(reply.statusCode() == 200)
            val packet = it.readNBytes(8193)
            require(packet.size <= 8192)
            Json.decodeFromString<O>(packet.decodeToString(throwOnInvalidSequence = true))
        }
    }

    internal class NotReady : Exception()
    fun offer(code: String): PairOffer = request("offer", RuntimeLookup(code))
    fun enroll(input: Enrollment): RuntimeReply = request("enroll", input)
    fun challenge(device: String): RuntimeReply = request("challenge", RuntimeLookup(device))
    fun event(input: RuntimeEvent): RuntimeReply = request("events", input)
}

internal class Runtime(
    private val key: DeviceKey, val link: Binding, challenge: String,
    private val post: (RuntimeEvent) -> RuntimeReply,
    private val time: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private var current = challenge
    private val claimed = mutableSetOf<String>()
    // Closing a personal window can race a poll. Each reply rotates the next challenge.
    @Synchronized internal fun send(action: String, plan: String = "", answer: String = ""): RuntimeReply {
        require(link.key == key.publicKey)
        val event = RuntimeEvent(link.device, current, action, "", plan, answer)
        val reply = post(event.copy(signature = key.sign(event.statement(link))))
        current = reply.challenge ?: ""
        return reply
    }

    fun disconnect() { send("disconnect") }

    fun poll(approve: (PendingTask) -> Boolean, generate: (String) -> String) {
        val task = send("poll").task ?: return
        val plan = task.fingerprint()
        require(task.binding == link.fingerprint() && link.key == key.publicKey && task.initiator in setOf("TV", "Reader"))
        require(task.expires in (time() + 1)..(time() + 90) && Qualification.approved(task))
        require(plan !in claimed && claimed.size < 20)
        if (!approve(task)) {
            send("decline", plan)
            return
        }
        require(task.expires > time() && claimed.add(plan))
        val grant = send("claim", plan)
        require(grant.status == "claimed" && grant.dispatch == plan && task.expires > time())
        val result = generate(task.passage)
        require(result == Qualification.fixtureAnswer && task.expires > time())
        check(send("complete", plan, result).status == "completed")
    }
}

internal fun pairComputer(console: Console, household: Household, kind: String = "demo"): Runtime {
    require(kind == "demo" || (PlanTrial.supported(kind) && PlanTrial.origin(household.origin)))
    val code = console.readLine("Code from Settings > Intelligence  ")?.trim()?.uppercase()?.replace(" ", "") ?: error("Cancelled")
    require(Regex("[23456789BCDFGHJKMNPQRSTVWXYZ]{12}").matches(code))
    val offer = household.offer(code)
    fun now() = System.currentTimeMillis() / 1000
    require(offer.origin == household.origin && offer.code == code && offer.expires in now()..(now() + 120))
    val key = DeviceKey.generate()
    val signature = key.sign(offer.enrollment(key.publicKey, kind))
    val link = requireNotNull(household.enroll(Enrollment(code, key.publicKey, signature, kind)).binding)
    require(link == Binding(offer.origin, offer.installation, offer.reader, link.device, key.publicKey))
    console.printf("Confirm only if Settings shows this same code  %s%n", offer.confirmation(key.publicKey, kind))
    var challenge: String? = null
    while (challenge == null && now() < offer.expires) {
        Thread.sleep(2000)
        try { challenge = household.challenge(link.device).challenge } catch (_: Household.NotReady) { /* Waiting for reader. */ }
    }
    return Runtime(key, link, requireNotNull(challenge), household::event)
}

fun main(args: Array<String>) {
    if (args.size == 2 && args[0] == "--personal-preview") {
        launchPersonal(args[1].toInt())
        return
    }
    if (args.contentEquals(arrayOf("--check-storage"))) {
        try {
            checkStorage()
            println("Secret Service stored, restored, replaced and removed a disposable device key.")
        } catch (_: Exception) {
            System.err.println("Secure storage unavailable. Check your desktop keyring and libsecret installation.")
            kotlin.system.exitProcess(1)
        }
        return
    }
    val console = System.console()
    if (args.size != 2 || args[0] != "--demo" || console == null) {
        System.err.println("Open a terminal and run wordperch-connector --demo <WordPerch HTTPS address>.")
        return
    }
    try {
        val household = Household(args[1])
        console.printf("WordPerch • Synthetic trial%nServer  %s%nNo account, library content or charges.%n", household.origin)
        val runtime = pairComputer(console, household)
        console.printf("Linked for this session. Choose Try sample in WordPerch. Close the connector to stop.%n")
        try {
            repeat(300) {
                runtime.poll({ task ->
                    console.printf("%n%s • Explain • Sample provider on this device • Free%n%s%n", task.initiator, task.passage)
                    console.readLine("Allow this request once? [y/N] ")?.trim()?.lowercase() == "y"
                }) { Qualification.fixtureAnswer }
                Thread.sleep(2500)
            }
        } finally { runCatching { runtime.disconnect() } }
    } catch (_: Exception) {
        System.err.println("The trial link expired or could not be verified. Start a new link in WordPerch.")
        kotlin.system.exitProcess(1)
    }
}
