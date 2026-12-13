package wordperch.connector

import java.util.concurrent.atomic.AtomicReference
import wordperch.intelligence.Binding
import wordperch.intelligence.checkedOrigin
import wordperch.intelligence.digest
import wordperch.study.providers.*

/** Account management only. A capability here does not authorize any inference transport. */
internal fun interface AccountHandler { fun run(command: AccountCommand): AccountResult }

internal fun personalScope(origin: String, reader: String) =
    Binding(checkedOrigin(origin.trimEnd('/')), "personal-v1", reader, "local", "accounts")

internal fun personalAccount(scope: Binding, command: AccountCommand): Account {
    val route = when (command.provider) {
        Provider.CHATGPT -> Route.CHATGPT
        Provider.OPENROUTER -> Route.OPENROUTER
        else -> error("Not supported")
    }
    return Account(scope, route, digest("personal-account-v1", route.name, command.slot.toString()), personal = true)
}

internal class PersonalRuntime(
    private val scope: Binding, private val reader: String, private val vault: Vault,
    private val browser: Browser, private val transport: (Route) -> Transport,
) : AccountHandler {
    constructor(origin: String, reader: String, vault: Vault, browser: Browser, transport: (Route) -> Transport) :
        this(personalScope(origin, reader), reader, vault, browser, transport)

    init {
        require(scope == personalScope(scope.origin, reader) ||
            scope.reader == digest("reader", scope.installation, reader))
    }
    private class Attempt(val request: AccountCommand, val login: BrowserLogin) {
        @Volatile var cancelled = false
    }
    private val current = AtomicReference<Attempt?>()

    // Only a warning already reported by this local manager can be dismissed. Never
    // put its revision or any other storage handle into the browser protocol.
    private val reported = mutableMapOf<String, String>()
    private val models = PersonalModels(vault)

    private fun status(account: Account, notice: Notice): AccountResult = vault.exclusive {
        val connection = vault.connection(account)
        val session = connection?.session
        val state = when {
            connection?.recovery == Recovery.CLOSING -> AccountState.EXPIRED
            session == null -> AccountState.SIGNED_OUT
            // Status never refreshes, exchanges credentials or spends allowance.
            session.expires <= System.currentTimeMillis() / 1000 -> AccountState.EXPIRED
            account.route == Route.OPENROUTER -> AccountState.KEY
            session.plan -> AccountState.PLAN
            else -> AccountState.IDENTITY
        }
        val warning = when (connection?.recovery) {
            null -> null
            Recovery.CLOSING -> Notice.CHECK_CHATGPT
            Recovery.LOCAL_ONLY -> Notice.LOCAL_ONLY
            Recovery.CHECK_PROVIDER -> if (account.route == Route.CHATGPT) Notice.CHECK_CHATGPT else Notice.CHECK_KEYS
        }
        if (warning != null) reported[account.slot] = checkNotNull(connection).revision else reported.remove(account.slot)
        models.observed(account, connection.takeIf { state == AccountState.PLAN })
        AccountResult(state, warning ?: notice, preferredModel =
            if (state == AccountState.PLAN) connection?.preferred?.title else null)
    }

    override fun run(command: AccountCommand): AccountResult {
        require(command.reader == reader)
        val account = personalAccount(scope, command)
        val action = command.action
        fun result(notice: Notice) = try { status(account, notice) }
            catch (_: Exception) { AccountResult(AccountState.UNKNOWN, Notice.FAILED) }
        if (action == AccountAction.STATUS) return result(Notice.NONE)
        if (action == AccountAction.CANCEL) {
            current.get()?.takeIf { it.request == command.copy(action = AccountAction.CONNECT) }?.apply {
                cancelled = true
                login.close()
            }
            return result(Notice.CANCELLED)
        }
        val attempt = Attempt(command, BrowserLogin(browser, keyLabel = "WordPerch"))
        if (!current.compareAndSet(null, attempt)) return result(Notice.BUSY)
        val chat = account.route == Route.CHATGPT
        return try {
            val previous = vault.exclusive {
                val saved = vault.connection(account)
                if (action == AccountAction.ACKNOWLEDGE && saved?.recovery != null &&
                    saved.session == null && saved.revision == reported[account.slot]) {
                    vault.clearReview(account, saved)
                }
                saved
            }
            if (action == AccountAction.ACKNOWLEDGE || (previous?.recovery != null &&
                    !(previous.recovery == Recovery.CLOSING && action == AccountAction.REVOKE))) {
                return result(Notice.NONE)
            }
            if (action in setOf(AccountAction.LIST_MODELS, AccountAction.PREFER_MODEL, AccountAction.CLEAR_MODEL)) {
                return try {
                    when (action) {
                        AccountAction.CLEAR_MODEL -> models.clear(account)
                        AccountAction.LIST_MODELS -> models.list(account, ChatGpt(vault, transport(account.route)))
                        else -> models.prefer(account, requireNotNull(command.choice))
                    }
                } catch (e: Exception) {
                    result(when ((e as? ProviderFailure)?.problem) {
                        Problem.STALE -> Notice.MODEL_LIST_CHANGED
                        Problem.LIMIT -> Notice.MODEL_LIMIT
                        Problem.PLAN -> Notice.MODEL_ACCESS
                        else -> Notice.MODEL_LIST_FAILED
                    })
                }
            }
            if (action == AccountAction.REVOKE || action == AccountAction.CONNECT) models.forget()
            val http = transport(account.route)
            val notice = when {
                action == AccountAction.CONNECT && previous?.session != null -> Notice.NONE
                action == AccountAction.CONNECT && chat -> {
                    val grant = ChatGpt(vault, http).connect(account, attempt.login)
                    if (grant == ChatGpt.Grant.PLAN && previous == null) Notice.FIRST_PLAN else Notice.NONE
                }
                action == AccountAction.CONNECT -> {
                    OpenRouter(vault, http).connect(account, attempt.login, limitCents = 1)
                    Notice.NONE
                }
                action == AccountAction.REVOKE && chat && previous?.session != null ->
                    if (ChatGpt(vault, http).disconnect(account)) Notice.REVOKED else Notice.CHECK_CHATGPT
                action == AccountAction.REMOVE && !chat && previous?.session != null -> {
                    OpenRouter(vault, http).disconnect(account)
                    Notice.LOCAL_ONLY
                }
                else -> Notice.FAILED
            }
            // Cancel can race an exchange already in flight. Undo only the new grant.
            if (action == AccountAction.CONNECT && previous?.session == null && attempt.cancelled) {
                if (chat) result(if (ChatGpt(vault, http).disconnect(account)) Notice.REVOKED else Notice.CHECK_CHATGPT)
                else {
                    OpenRouter(vault, http).disconnect(account)
                    result(Notice.LOCAL_ONLY)
                }
            } else result(notice)
        } catch (e: Exception) {
            result(when {
                !chat && action == AccountAction.CONNECT -> Notice.CHECK_KEYS
                (e as? ProviderFailure)?.problem == Problem.REVOKE -> Notice.CHECK_CHATGPT
                attempt.cancelled -> Notice.CANCELLED
                else -> Notice.FAILED
            })
        } finally {
            attempt.login.close()
            current.compareAndSet(attempt, null)
        }
    }
}
