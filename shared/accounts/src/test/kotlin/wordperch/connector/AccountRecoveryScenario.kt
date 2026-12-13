package wordperch.connector

import wordperch.study.providers.*

/** Test-only synthetic account. Run each phase in a fresh process using the platform vault. */
internal fun checkRecovery(vault: Vault, phase: String) {
    val origin = "https://account-recovery.invalid"
    val reader = "fixture"
    val scope = personalScope(origin, reader)
    val chat = AccountCommand(reader, Provider.CHATGPT, AccountAction.STATUS, 2)
    val key = AccountCommand(reader, Provider.OPENROUTER, AccountAction.STATUS)
    val planSlot = personalAccount(scope, chat)
    val keySlot = personalAccount(scope, key)
    var sends = 0
    val runtime = PersonalRuntime(origin, reader, vault, Browser { error("Unexpected sign-in") }) {
        Transport { call ->
            sends++
            if (phase == "choose") {
                check(call.endpoint == Endpoint.MODELS && call.body == null && call.bearer == "sample")
                """{"models":[{"slug":"sample-model","display_name":"Modèle A","visibility":"list"}]}"""
            } else {
                check(call.endpoint == Endpoint.REVOKE)
                throw ProviderFailure(Problem.SIGN_IN)
            }
        }
    }
    val missing = AccountResult(AccountState.SIGNED_OUT)
    val uncertain = AccountResult(AccountState.SIGNED_OUT, Notice.CHECK_CHATGPT)
    val removed = AccountResult(AccountState.SIGNED_OUT, Notice.LOCAL_ONLY)
    check(runtime.run(chat.copy(slot = 0)) == missing)
    when (phase) {
        "choose" -> {
            vault.exclusive {
                check(vault.connection(planSlot) == null && vault.connection(keySlot) == null)
                vault.save(planSlot, Connection(Registration("test-client", "test-user"),
                    Session("sample", Long.MAX_VALUE, "sample-refresh", plan = true)))
                vault.save(keySlot, Connection(session = Session("sample-key", Long.MAX_VALUE, limitCents = 1)))
            }
            check(runtime.run(chat).state == AccountState.PLAN)
            val menu = checkNotNull(runtime.run(chat.copy(action = AccountAction.LIST_MODELS)).models)
            val choice = menu.rows.single()
            check(choice.title == "Modèle A" && !choice.selected)
            check(runtime.run(chat.copy(action = AccountAction.PREFER_MODEL, choice = choice.choice)).notice == Notice.MODEL_SAVED)
            check(sends == 1)
        }
        "remove" -> {
            check(runtime.run(chat).preferredModel == "Modèle A" && sends == 0)
            vault.exclusive { check(vault.connection(planSlot)?.preferred?.slug == "sample-model") }
            check(runtime.run(key).state == AccountState.KEY)
            check(runtime.run(chat.copy(action = AccountAction.REVOKE)) == uncertain)
            check(runtime.run(key.copy(action = AccountAction.REMOVE)) == removed)
            check(sends == 1)
        }
        "review" -> {
            check(runtime.run(chat) == uncertain && runtime.run(key) == removed)
            check(runtime.run(key.copy(action = AccountAction.CONNECT)) == removed)
            check(runtime.run(chat.copy(action = AccountAction.CONNECT)) == uncertain)
            vault.exclusive {
                check(vault.connection(planSlot)?.session == null && vault.connection(keySlot)?.session == null)
            }
            check(runtime.run(chat.copy(action = AccountAction.ACKNOWLEDGE)) == missing)
            check(runtime.run(key) == removed)
            check(runtime.run(key.copy(action = AccountAction.ACKNOWLEDGE)) == missing)
            check(sends == 0)
        }
        "verify" -> {
            check(runtime.run(chat) == missing && runtime.run(key) == missing)
            vault.exclusive {
                check(vault.connection(planSlot)?.registration == Registration("test-client", "test-user"))
                check(vault.connection(keySlot) == null)
                vault.remove(planSlot.slot)
            }
            check(sends == 0)
        }
        else -> error("Unknown phase")
    }
}
