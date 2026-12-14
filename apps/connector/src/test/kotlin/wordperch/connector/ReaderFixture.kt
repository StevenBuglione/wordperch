package wordperch.connector

import wordperch.study.providers.textOnly
import java.io.Console
import java.util.concurrent.TimeUnit
import wordperch.intelligence.PlanTrial
import wordperch.intelligence.Qualification

/** The desktop lab uses a canonical POSIX terminal. Stop waiting for input on an
 * abandoned prompt so the caller can revoke its temporary provider session. */
internal fun Console.confirmExplanation(): Boolean {
    printf("Type EXPLAIN to approve once within 90 seconds, or Enter to decline  ")
    flush()
    val start = System.nanoTime()
    while (!reader().ready()) {
        if (System.nanoTime() - start >= TimeUnit.SECONDS.toNanos(90)) {
            printf("%nApproval timed out.%n")
            return false
        }
        Thread.sleep(100)
    }
    return readLine() == "EXPLAIN"
}

/** This runner and every live transport are excluded from both shipping distributions. */
internal fun conductTrial(
    console: Console, trial: ReaderTrial, live: Boolean, exchange: (String, String) -> String,
): Boolean {
    trial.announce()
    console.printf("Models ready. Choose a model in the paired WordPerch reader within five minutes.%n")
    repeat(150) {
        val finished = trial.poll({ model ->
            console.printf("%n%s • %s%n%s%n", if (live) "Using ChatGPT plan" else "Simulation • No account",
                model.title, Qualification.fixtureText)
            if (live) console.printf("One prompt to OpenAI. Plan allowance or credits may be used even on failure.%n" +
                "Return the checked answer to the paired reader. No retries. Manage usage at https://chatgpt.com/settings/usage%n")
            console.confirmExplanation()
        }, exchange)
        if (finished) {
            console.printf("Trial finished. Check the paired reader.%n")
            return true
        }
        Thread.sleep(2000)
    }
    console.printf("No request received. Ending this link.%n")
    return false
}

/** Network-free provider fixture. No credentials, browser, provider transport or command-line
 * prompt. Its enrollment, catalog and task are signed under a different kind from the live lab. */
internal object ReaderFixture {
    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        val console = checkNotNull(System.console())
        require(args.size == 1 || (args.size == 2 && args[1] == "--full"))
        val home = args[0]
        require(PlanTrial.origin(home))
        val runtime = pairComputer(console, Household(home), PlanTrial.fixture)
        val vault = TestVault()
        val account = Account(runtime.link, Route.CHATGPT)
        // The packaged recovery rehearsal checks for these synthetic markers in the server's artifacts.
        val marker = "wp-fixture-credential-"
        vault.save(account, Connection(Registration(marker + "client", marker + "subject"),
            Session(marker + "bearer", Long.MAX_VALUE, plan = true)))
        val trial = ReaderTrial(runtime, PlanTrial.fixture, vault, account, {
            val pair = listOf(Choice("fixture-a", "Sample A", textOnly), Choice("fixture-b", "Sample B", textOnly))
            if (args.size == 1) pair else pair + (3..32).map {
                Choice("fixture-$it", "書".repeat(98) + it.toString().padStart(2, '0'), textOnly)
            }
        })
        var done = false
        try {
            done = conductTrial(console, trial, live = false) { token, packet ->
                check(token == marker + "bearer" && marker !in packet)
                fixtureExchange(packet)
            }
        } finally {
            if (!done) runCatching { runtime.disconnect() }
        }
    }
}

internal fun fixtureExchange(packet: String): String {
    val model = kotlinx.serialization.json.Json.decodeFromString<kotlinx.serialization.json.JsonObject>(packet).string("model")
    require(model in setOf("fixture-a", "fixture-b"))
    val answer = if (model == "fixture-a") Qualification.fixtureAnswer
        else "Mara left the key in Jory’s care by the river."
    return """data: {"type":"response.created","sequence_number":0,"response":{"id":"sample"}}

data: {"type":"response.output_text.delta","sequence_number":1,"delta":"$answer"}

data: {"type":"response.completed","sequence_number":2,"response":{"id":"sample","model":"$model","status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"$answer"}]}]}}

data: [DONE]"""
}
