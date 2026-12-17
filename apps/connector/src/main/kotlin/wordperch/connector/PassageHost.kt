package wordperch.connector

import java.time.Instant
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.TimeUnit
import wordperch.intelligence.*
import wordperch.study.providers.*

/** Runs in the local desktop window. Browser requests cannot answer the prompt. */
fun interface PassageReview {
    fun allowOnce(accountNumber: Int, model: String, passage: String, expires: Long): Boolean
}

internal class PersonalSelection(
    val reader: String, val slot: String, val operation: String, val revision: String, val model: PreferredModel,
)

/** One signed link for one operation. Neither account credentials nor selection text
 * are accepted from the desktop tab. Only the local app can grant the final approval. */
internal class PassageHost(
    private val origin: String,
    private val vault: Vault,
    private val review: PassageReview,
    private val catalog: (Account) -> List<Choice> = { ChatGpt(vault, AccountTransport(Route.CHATGPT)).visible(it) },
    private val exchange: (String, String) -> String = { token, packet ->
        PlanResponses.exchange(token, packet) { _, _, _, _ -> }
    },
) : AutoCloseable {
    private val server = Household(origin)
    private val worker = Executors.newSingleThreadScheduledExecutor { r ->
        Thread(r, "WordPerch personal passage").apply { isDaemon = true }
    }
    private var pending: Permit? = null
    private var closed = false
    private fun now() = Instant.now().epochSecond
    init { require(PlanTrial.origin(origin)) }

    private class Permit(
        val request: PassageCommand, val key: DeviceKey, val link: Binding, val account: Account,
        val selection: PersonalSelection, val expires: Long,
    ) {
        @Volatile var stopped = false
        var job: Future<*>? = null
        fun checkActive() = check(!stopped && !Thread.currentThread().isInterrupted)
        fun matches(input: PassageCommand) = request.reader == input.reader && request.slot == input.slot &&
            request.operation == input.operation
    }

    @Synchronized fun perform(input: PassageCommand): PassageReply {
        check(!closed)
        val existing = pending
        if (input.step == PassageStep.STOP) {
            if (existing != null && existing.matches(input)) stop(existing)
            return PassageReply("")
        }
        if (input.step == PassageStep.ENROLL) {
            if (existing != null && now() >= existing.expires) stop(existing)
            check(pending == null)
            val code = checkNotNull(input.code)
            val offer = server.offer(code)
            require(offer.origin == origin && offer.code == code && offer.expires in now() + 1..now() + 120 &&
                offer.reader == digest("reader", offer.installation, input.reader))
            val account = personalAccount(personalScope(origin, input.reader),
                AccountCommand(input.reader, Provider.CHATGPT, AccountAction.STATUS, input.slot))
            val saved = vault.exclusive { checkNotNull(vault.connection(account)) }
            val session = checkNotNull(saved.usableSession)
            require(saved.registration != null && session.plan && session.expires > now() + 90)
            val selection = PersonalSelection(input.reader, account.slot, input.operation, saved.revision, checkNotNull(saved.preferred))
            val key = DeviceKey.generate()
            val signature = key.sign(offer.enrollment(key.publicKey, PassagePlan.kind))
            val link = checkNotNull(server.enroll(Enrollment(code, key.publicKey, signature, PassagePlan.kind)).binding)
            require(link == Binding(origin, offer.installation, offer.reader, link.device, key.publicKey))
            pending = Permit(input, key, link, account, selection, offer.expires)
            return PassageReply(link.device, offer.confirmation(key.publicKey, PassagePlan.kind))
        }
        val permit = checkNotNull(existing)
        require(permit.matches(input) && permit.job == null && now() < permit.expires)
        val challenge = checkNotNull(server.challenge(permit.link.device).challenge)
        val runtime = Runtime(permit.key, permit.link, challenge, server::event)
        val trial = ReaderTrial(runtime, PassagePlan.kind, vault, permit.account, { catalog(permit.account) }, permit.selection)
        trial.announce()
        permit.job = worker.submit {
            try {
                val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(18)
                while (System.nanoTime() < deadline) {
                    permit.checkActive()
                    if (trial.review({ model, task ->
                            permit.checkActive()
                            review.allowOnce(input.slot + 1, model.title, task.passage, task.expires)
                                .also { permit.checkActive() }
                        }, { token, packet ->
                            permit.checkActive()
                            exchange(token, packet).also { permit.checkActive() }
                        })) break
                    Thread.sleep(200)
                }
            } finally {
                synchronized(this) { if (pending === permit) pending = null }
            }
        }
        return PassageReply(permit.link.device)
    }

    private fun stop(permit: Permit) {
        permit.stopped = true
        permit.job?.cancel(true)
        pending = null
    }

    @Synchronized override fun close() {
        closed = true
        pending?.let(::stop)
        worker.shutdownNow()
    }
}
