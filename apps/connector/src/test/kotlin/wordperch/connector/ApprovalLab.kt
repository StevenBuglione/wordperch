package wordperch.connector

import wordperch.study.providers.textOnly
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import wordperch.intelligence.*
import wordperch.study.providers.*

/**
 * Single-device Explain preview. The isolated launcher owns both ends of pairing on
 * a disposable server. Only the launcher can present an approval, via a private pipe.
 * Neither the account HTTP handler nor the household can answer it.
 */
internal object ApprovalLab {
    private fun link(origin: String, kind: String): Runtime {
        val server = Household(origin)
        val code = readln()
        require(code.matches(Regex("[23456789BCDFGHJKMNPQRSTVWXYZ]{12}")))
        val offer = server.offer(code)
        val now = System.currentTimeMillis() / 1000
        require(offer.origin == origin && offer.code == code && offer.expires in now + 1..now + 120)
        val key = DeviceKey.generate()
        val proof = key.sign(offer.enrollment(key.publicKey, kind))
        val binding = checkNotNull(server.enroll(Enrollment(code, key.publicKey, proof, kind)).binding)
        require(binding == Binding(origin, offer.installation, offer.reader, binding.device, key.publicKey))
        println(offer.confirmation(key.publicKey, kind))
        require(readln() == "PAIRED")
        return Runtime(key, binding, checkNotNull(server.challenge(binding.device).challenge), server::event)
    }

    private class Host(private val runtime: Runtime, reader: String, private val live: Boolean, private val kind: String) : AccountHandler {
        private val command = AccountCommand(reader, Provider.CHATGPT, AccountAction.STATUS)
        private val account = personalAccount(runtime.link, command)
        private val registration = ProviderLab.local(Route.CHATGPT)
        private val vault: Vault = if (live) LabVault(account, SecretService(registration.slot), registration) else TestVault()
        private val sample = when (kind) {
            NoteTrial.live -> AccountSample.NOTES_PLAN
            NoteTrial.fixture -> AccountSample.NOTES_PRACTICE
            PlanTrial.live -> AccountSample.PLAN
            PlanTrial.fixture -> AccountSample.PRACTICE
            else -> error("Invalid trial")
        }
        private val accountHost = if (live) PersonalRuntime(runtime.link, reader, vault, Browser(::openBrowser), ::AccountTransport)
            else AccountHandler { request ->
                vault.exclusive {
                    when (request.action) {
                        AccountAction.CONNECT -> vault.save(account, Connection(Registration("fixture", "subject"),
                            Session("fixture", Long.MAX_VALUE, plan = true)))
                        AccountAction.REVOKE -> vault.remove(account.slot)
                        else -> Unit
                    }
                    AccountResult(if (vault.connection(account) != null) AccountState.PLAN else AccountState.SIGNED_OUT)
                }
            }
        private val lock = Any()
        private val started = AtomicBoolean()
        private val closed = AtomicBoolean()
        private var finalNotice = Notice.NONE
        private val decision = LocalDecision()

        init { require(runtime.link.reader == digest("reader", runtime.link.installation, reader)) }

        fun respond(id: String, approved: Boolean) = decision.answer(id, approved)

        private fun begin() {
            val visible = if (live) {
                val chat = ChatGpt(vault, AccountTransport(Route.CHATGPT))
                val fetch: () -> List<Choice> = { chat.visible(account) }
                fetch
            } else ({ listOf(Choice("fixture-a", "Sample A", textOnly), Choice("fixture-b", "Sample B", textOnly)) })
            val trial = ReaderTrial(runtime, kind, vault, account, visible)
            trial.announce()
            thread(isDaemon = true, name = "WordPerch one-time sample") {
                try {
                    // Match the launcher's ten-minute lifetime, including an idle model picker.
                    repeat(600) {
                        if (closed.get()) return@thread
                        val done = trial.review({ model, task ->
                            val present: (LocalReview) -> Unit = { println("REVIEW " + Json.encodeToString(it)) }
                            if (NoteTrial.supported(kind)) decision.note(kind, model, task, present)
                            else decision.request(model, task, present)
                        }, { token, packet ->
                            check(!closed.get())
                            if (live) ExplainLab.exchange(token, packet) { _, _, _, _ -> }
                            else fixtureExchange(packet)
                        })
                        if (done) {
                            println("FINISHED")
                            return@thread
                        }
                        Thread.sleep(1000)
                    }
                } catch (_: Exception) {
                    println("STOPPED")
                }
            }
        }

        override fun run(command: AccountCommand): AccountResult {
            require(command.action !in setOf(AccountAction.LIST_MODELS, AccountAction.PREFER_MODEL, AccountAction.CLEAR_MODEL))
            require(command.copy(action = AccountAction.STATUS) == this.command)
            if (command.action == AccountAction.CANCEL) return accountHost.run(command).copy(sample = sample)
            if (command.action == AccountAction.REVOKE) return end()
            return synchronized(lock) {
                if (closed.get()) return@synchronized finished()
                val result = accountHost.run(command)
                if (result.notice in setOf(Notice.REVOKED, Notice.CHECK_CHATGPT)) finalNotice = result.notice
                if (closed.get()) return@synchronized end()
                if (result.state == AccountState.PLAN && started.compareAndSet(false, true)) {
                    try {
                        begin()
                    } catch (_: Exception) {
                        val cleanup = end()
                        return@synchronized if (cleanup.notice == Notice.CHECK_CHATGPT) cleanup else cleanup.copy(notice = Notice.FAILED)
                    }
                }
                result.copy(sample = sample)
            }
        }

        private fun finished() = AccountResult(AccountState.SIGNED_OUT, finalNotice, sample, ended = true)

        fun end(): AccountResult {
            if (closed.compareAndSet(false, true) && NoteTrial.supported(kind)) runCatching { runtime.disconnect() }
            decision.close()
            accountHost.run(command.copy(action = AccountAction.CANCEL))
            return synchronized(lock) {
                if (accountHost.run(command).connected) {
                    val reply = accountHost.run(command.copy(action = AccountAction.REVOKE))
                    finalNotice = when {
                        !live -> Notice.NONE
                        reply.notice == Notice.REVOKED -> Notice.REVOKED
                        else -> Notice.CHECK_CHATGPT
                    }
                    check(!reply.connected)
                }
                check(accountHost.run(command).state == AccountState.SIGNED_OUT)
                finished()
            }
        }
    }

    private fun highlight(origin: String) {
        val decision = LocalDecision()
        val practice = HighlightRuntime(link(origin, HighlightPractice.kind), decision)
        try {
            practice.announce()
            println("HIGHLIGHT")
            thread(isDaemon = true, name = "WordPerch highlight practice") {
                try {
                    repeat(600) {
                        if (practice.poll { println("REVIEW " + Json.encodeToString(it)) }) {
                            println("FINISHED")
                            return@thread
                        }
                        Thread.sleep(1000)
                    }
                } catch (_: Exception) { println("STOPPED") }
            }
            while (true) {
                val line = readlnOrNull() ?: break
                if (!line.matches(Regex("(ALLOW|DECLINE) [a-zA-Z0-9_-]{43}"))) break
                decision.answer(line.substringAfter(' '), line.startsWith("ALLOW "))
            }
        } finally {
            practice.close()
            println("CLOSED NONE")
        }
    }

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        require(args.size == 2 && PlanTrial.origin(args[0]))
        if (args[1] == "--highlight") return highlight(args[0])
        val kind = when (args[1]) {
            "--chatgpt" -> PlanTrial.live
            "--practice" -> PlanTrial.fixture
            "--notes-chatgpt" -> NoteTrial.live
            "--notes-practice" -> NoteTrial.fixture
            else -> error("Missing mode")
        }
        val live = kind == PlanTrial.live || kind == NoteTrial.live
        val runtime = link(args[0], kind)
        val owner = AtomicReference<Host>()
        PersonalDesktop(args[0]) { reader ->
            Host(runtime, reader, live, kind).also { check(owner.compareAndSet(null, it)) }
        }.use { app ->
            try {
                println(app.launch.toString() + ".sample")
                while (true) {
                    val line = readlnOrNull() ?: break
                    val id = line.substringAfter(' ')
                    if (!id.matches(Regex("[a-zA-Z0-9_-]{43}")) ||
                        line.substringBefore(' ') !in setOf("ALLOW", "DECLINE")) break
                    owner.get()?.respond(id, line.startsWith("ALLOW "))
                }
            } finally {
                val outcome = owner.get()?.end()
                runCatching { runtime.disconnect() }
                println("CLOSED " + (outcome?.notice ?: Notice.NONE))
            }
        }
    }
}
