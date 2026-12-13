package wordperch.connector

import wordperch.study.providers.*

/** Synthetic Chromium loopback test. No provider client, real browser sign-in or OS storage. */
internal object PersonalFixture {
    @JvmStatic fun main(args: Array<String>) {
        PersonalDesktop(args.single()) {
            var state = AccountState.SIGNED_OUT
            AccountHandler { request ->
                check(request.provider == Provider.CHATGPT)
                val notice = when (request.action) {
                    AccountAction.STATUS -> Notice.NONE
                    AccountAction.CONNECT -> {
                        check(state == AccountState.SIGNED_OUT)
                        state = AccountState.PLAN
                        Notice.FIRST_PLAN
                    }
                    AccountAction.REVOKE -> {
                        check(state == AccountState.PLAN)
                        state = AccountState.SIGNED_OUT
                        Notice.REVOKED
                    }
                    else -> error("Unexpected action")
                }
                AccountResult(state, notice)
            }
        }.use { desktop ->
            println(desktop.launch)
            readlnOrNull()
        }
    }
}
