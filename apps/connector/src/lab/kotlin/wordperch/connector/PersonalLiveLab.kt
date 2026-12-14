package wordperch.connector

import java.time.Instant
import java.util.concurrent.atomic.AtomicReference
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.CountDownLatch
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.*
import wordperch.intelligence.PassagePlan
import wordperch.intelligence.PlanTrial
import wordperch.study.providers.*

/** Lab sources only (src/lab, never on a test classpath). The KMP account bridge cannot request work. A separate local pipe can
 * release one fixed sample on the selected account. No model, prompt or secret in the pipe. */
internal object PersonalLiveLab {
    private class Trial(origin: String, reader: String, provider: Provider, private val passage: Boolean = false) : AccountHandler {
        private val command = AccountCommand(reader, provider, AccountAction.STATUS)
        private val account = personalAccount(personalScope(origin, reader), command)
        private val registration = if (provider == Provider.CHATGPT) LabLogin.local(Route.CHATGPT) else account
        val vault = LabVault(account, SecretService(registration.slot), registration)
        private val accounts = PersonalRuntime(origin, reader, vault, Browser(::openBrowser), ::AccountTransport)
        private val cleanup = if (provider == Provider.CHATGPT) AccountAction.REVOKE else AccountAction.REMOVE

        override fun run(command: AccountCommand): AccountResult {
            require(passage || command.action !in setOf(AccountAction.LIST_MODELS, AccountAction.PREFER_MODEL, AccountAction.CLEAR_MODEL))
            // Dashboard status checks must never read a different real profile.
            if (command.action == AccountAction.STATUS && command != this.command)
                return AccountResult(AccountState.SIGNED_OUT)
            require(command.copy(action = AccountAction.STATUS, choice = null) == this.command)
            return accounts.run(command)
        }

        fun cleanup() {
            if (run(command).state != AccountState.SIGNED_OUT) println("Cleanup " + run(command.copy(action = cleanup)).notice)
            check(run(command).state == AccountState.SIGNED_OUT)
        }

        fun explain() {
            check(run(command).state == AccountState.PLAN)
            val chat = ChatGpt(vault, AccountTransport(Route.CHATGPT))
            val catalog = chat.visible(account)
            val model = catalog.single { it.title.equals("GPT-6.1-Sol", ignoreCase = true) ||
                it.slug.equals("gpt-6.1-sol", ignoreCase = true) }
            fun now() = Instant.now().epochSecond
            val task = PlanExplain.prepare(vault, account, model, now())
            val result = task.runOnce(vault, account, true, ::now, { chat.visible(account) }) { token, packet ->
                ExplainLab.exchange(token, packet) { _, _, _, _ -> }
            }
            check(PlanTrial.validAnswer(result))
            println("Verified GPT-6.1-Sol Explain and fixture facts. Visible models " + catalog.size)
        }
    }

    /** One synthetic passage, exactly one possible POST. Never enabled in a distribution. */
    private fun passage(origin: String, reader: String) {
        require(PlanTrial.origin(origin))
        val quote = "Elin handed the blue atlas to Rowan before the ferry sailed."
        val trial = Trial(origin, reader, Provider.CHATGPT, passage = true)
        val used = AtomicBoolean()
        val ended = CountDownLatch(1)
        val approval = ArrayBlockingQueue<String>(1)
        kotlin.concurrent.thread(isDaemon = true) {
            try {
                while (true) {
                    val choice = readlnOrNull() ?: break
                    if (choice != "allow" || !approval.offer(choice)) break
                }
            } finally {
                ended.countDown()
            }
        }
        val host = PassageHost(origin, trial.vault, PassageReview { slot, title, text, _ ->
            check(slot == 1 && title.equals("GPT-6.1-Sol", true) && text == quote && !used.get())
            println("review")
            approval.poll(30, TimeUnit.SECONDS) == "allow"
        }, catalog = { account ->
            ChatGpt(trial.vault, AccountTransport(Route.CHATGPT)).visible(account).also { catalog ->
                val selected = catalog.singleOrNull { it.title.equals("GPT-6.1-Sol", true) }
                System.err.println("Plan text support " + (selected?.supportsPlanExplain(true) == true))
            }
        }, exchange = { token, packet ->
            val body = Json.parseToJsonElement(packet).jsonObject
            check(body.keys == setOf("model", "input", "stream", "store", "instructions"))
            check(body["model"] == JsonPrimitive("gpt-6.1-sol"))
            check(body["input"] == Json.parseToJsonElement("""[{"role":"user","content":"$quote"}]"""))
            check(body["instructions"] == JsonPrimitive(PassagePlan.instructions))
            check(body["store"] == JsonPrimitive(false) && body["stream"] == JsonPrimitive(true))
            check(used.compareAndSet(false, true))
            PlanResponses.exchange(token, packet) { status, _, _, _ -> System.err.println("Provider HTTP $status") }
        })
        PersonalDesktop(origin, host) { id ->
            require(id == reader)
            AccountHandler { command ->
                trial.run(command).also {
                    if (it.notice == Notice.REVOKED) {
                        println("revoked")
                    }
                }
            }
        }.use { desktop ->
            try {
                println(desktop.launch)
                ended.await(360, TimeUnit.SECONDS)
            } finally {
                host.close()
                trial.cleanup()
            }
        }
    }

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        if (args.size == 3 && args[1] == "--one-saved-passage") return passage(args[0], args[2])
        require(args.size == 2 && PlanTrial.origin(args[0]))
        val origin = args[0]
        val provider = when (args[1]) {
            "--one-chatgpt-explain" -> Provider.CHATGPT
            "--openrouter-account" -> Provider.OPENROUTER
            else -> error("Unknown trial")
        }
        val active = AtomicReference<Trial>()
        PersonalDesktop(origin) { reader -> Trial(origin, reader, provider).also { check(active.compareAndSet(null, it)) } }
            .use { desktop ->
                println(desktop.launch)
                try {
                    if (readlnOrNull() == "EXPLAIN" && provider == Provider.CHATGPT) {
                        try {
                            checkNotNull(active.get()).explain()
                        } catch (e: Exception) {
                            println("Stopped " + ((e as? ProviderFailure)?.problem ?: "validation"))
                        }
                        readlnOrNull()
                    }
                } finally {
                    active.get()?.cleanup()
                }
            }
    }
}
