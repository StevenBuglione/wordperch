package wordperch.connector

import java.time.Instant
import java.util.concurrent.atomic.AtomicReference
import wordperch.intelligence.PlanTrial
import wordperch.study.providers.*

/** Test sources only. The KMP account bridge cannot request work. A separate local pipe can
 * release one fixed sample on the selected account. No model, prompt or secret in the pipe. */
internal object PersonalLiveLab {
    private class Trial(origin: String, reader: String, provider: Provider) : AccountHandler {
        private val command = AccountCommand(reader, provider, AccountAction.STATUS)
        private val account = personalAccount(personalScope(origin, reader), command)
        private val registration = if (provider == Provider.CHATGPT) ProviderLab.local(Route.CHATGPT) else account
        private val vault = LabVault(account, SecretService(registration.slot), registration)
        private val accounts = PersonalRuntime(origin, reader, vault, Browser(::openBrowser), ::AccountTransport)
        private val cleanup = if (provider == Provider.CHATGPT) AccountAction.REVOKE else AccountAction.REMOVE

        override fun run(command: AccountCommand): AccountResult {
            require(command.action !in setOf(AccountAction.LIST_MODELS, AccountAction.PREFER_MODEL, AccountAction.CLEAR_MODEL))
            // Dashboard status checks must never read a different real profile.
            if (command.action == AccountAction.STATUS && command != this.command)
                return AccountResult(AccountState.SIGNED_OUT)
            require(command.copy(action = AccountAction.STATUS) == this.command)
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

    @JvmStatic fun main(args: Array<String>) {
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
