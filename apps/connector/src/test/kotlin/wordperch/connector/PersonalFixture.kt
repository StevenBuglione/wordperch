package wordperch.connector

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import wordperch.study.providers.*

/** Synthetic Chromium loopback test. No provider client, real browser sign-in or OS storage. */
internal object PersonalFixture {
    @JvmStatic fun main(args: Array<String>) {
        PersonalDesktop(args.single()) { reader ->
            val waiting = AtomicReference<CountDownLatch?>()
            val slots = Array(3) { AccountState.SIGNED_OUT }
            val vault = TestVault()
            val command = AccountCommand(reader, Provider.OPENROUTER, AccountAction.STATUS)
            val account = personalAccount(personalScope(args.single(), reader), command)
            vault.save(account, Connection(session = Session("fixture-local-key", Long.MAX_VALUE, limitCents = 1)))
            val keys = PersonalRuntime(args.single(), reader, vault, Browser { error("No browser") }) {
                Transport { error("No external request") }
            }
            AccountHandler { request ->
                if (request.provider == Provider.OPENROUTER) {
                    check(request.action in setOf(AccountAction.STATUS, AccountAction.REMOVE, AccountAction.ACKNOWLEDGE))
                    return@AccountHandler keys.run(request)
                }
                check(request.provider == Provider.CHATGPT)
                val state = slots[request.slot]
                // The second account waits for a simulated browser callback until
                // the user cancels or leaves. It must never become authorized.
                if (request.slot == 1 && request.action == AccountAction.CONNECT) {
                    val latch = CountDownLatch(1)
                    check(waiting.compareAndSet(null, latch))
                    check(latch.await(12, TimeUnit.SECONDS))
                    return@AccountHandler AccountResult(AccountState.SIGNED_OUT, Notice.CANCELLED)
                }
                if (request.action == AccountAction.CANCEL) {
                    check(request.slot == 1)
                    checkNotNull(waiting.getAndSet(null)).countDown()
                    return@AccountHandler AccountResult(AccountState.SIGNED_OUT, Notice.CANCELLED)
                }
                val notice = when (request.action) {
                    AccountAction.STATUS -> Notice.NONE
                    AccountAction.CONNECT -> {
                        check(state == AccountState.SIGNED_OUT)
                        slots[request.slot] = AccountState.PLAN
                        Notice.FIRST_PLAN
                    }
                    AccountAction.REVOKE -> {
                        check(state == AccountState.PLAN)
                        slots[request.slot] = AccountState.SIGNED_OUT
                        Notice.REVOKED
                    }
                    else -> error("Unexpected action")
                }
                AccountResult(slots[request.slot], notice)
            }
        }.use { desktop ->
            println(desktop.launch)
            readlnOrNull()
        }
    }
}
