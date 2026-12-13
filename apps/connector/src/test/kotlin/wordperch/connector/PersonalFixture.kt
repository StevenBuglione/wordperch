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
            val vault = TestVault()
            val command = AccountCommand(reader, Provider.OPENROUTER, AccountAction.STATUS)
            val account = personalAccount(personalScope(args.single(), reader), command)
            vault.save(account, Connection(session = Session("fixture-local-key", Long.MAX_VALUE, limitCents = 1)))
            var checks = 0
            val runtime = PersonalRuntime(args.single(), reader, vault, Browser { error("No browser") }) {
                Transport { call ->
                    when (call.endpoint) {
                        Endpoint.MODELS -> {
                            check(call.body == null && call.bearer == "fixture-plan-access")
                            val atlas = """{"visibility":"list","slug":"internal-atlas","display_name":"Atlas"}"""
                            val birch = """{"visibility":"list","slug":"internal-birch","display_name":"Birch"}"""
                            val hidden = """{"visibility":"hide","slug":"private-model","display_name":"Hidden"}"""
                            when (++checks) {
                                1 -> """{"models":[$atlas,$hidden,$birch]}"""
                                2, 3 -> """{"models":[$atlas]}"""
                                else -> throw ProviderFailure(Problem.LIMIT)
                            }
                        }
                        Endpoint.REVOKE -> ""
                        else -> error("No other provider actions")
                    }
                }
            }
            AccountHandler { request ->
                if (request.provider == Provider.OPENROUTER) {
                    check(request.action in setOf(AccountAction.STATUS, AccountAction.REMOVE, AccountAction.ACKNOWLEDGE))
                    return@AccountHandler runtime.run(request)
                }
                check(request.provider == Provider.CHATGPT)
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
                if (request.action == AccountAction.CONNECT) {
                    val plan = personalAccount(personalScope(args.single(), reader), request)
                    check(request.slot == 0 && vault.connection(plan) == null)
                    vault.save(plan, Connection(Registration("test-client", "test-user"),
                        Session("fixture-plan-access", Long.MAX_VALUE, "fixture-plan-refresh", plan = true)))
                    return@AccountHandler AccountResult(AccountState.PLAN, Notice.FIRST_PLAN)
                }
                runtime.run(request)
            }
        }.use { desktop ->
            println(desktop.launch)
            readlnOrNull()
        }
    }
}
