package wordperch.connector

import java.util.concurrent.TimeUnit
import wordperch.intelligence.nonce
import wordperch.study.providers.*

/** One local menu per manager. Only this class resolves a temporary choice to a provider slug.
 * PersonalRuntime serializes changes. The vault lock also covers other running processes. */
internal class PersonalModels(private val vault: Vault, private val clock: () -> Long = System::nanoTime) {
    private class Menu(val slot: String, val revision: String, val opened: Long,
                       val choices: Map<String, Choice>)
    private var active: Menu? = null
    private val displayed = mutableMapOf<String, String>()

    // Called under the vault lock. A stale display must never clear a replacement preference.
    fun observed(account: Account, saved: Connection?) {
        if (saved?.preferred != null) displayed[account.slot] = saved.revision else displayed.remove(account.slot)
    }

    fun forget() { active = null }

    private fun plan(account: Account): Connection {
        require(account.personal && account.route == Route.CHATGPT)
        val saved = vault.connection(account) ?: throw ProviderFailure(Problem.STALE)
        val session = saved.usableSession ?: throw ProviderFailure(Problem.STALE)
        if (!session.plan || session.expires <= System.currentTimeMillis() / 1000) throw ProviderFailure(Problem.PLAN)
        return saved
    }

    fun list(account: Account, chat: ChatGpt): AccountResult = vault.exclusive {
        forget()
        plan(account)
        val entries = chat.visibleLocked(account)
        val saved = plan(account) // A refresh may have rotated the credential and revision.
        val session = requireNotNull(saved.usableSession)
        require(entries.size <= 64)
        val choices = entries.associateBy { nonce() }
        val menu = PlanModelMenu(choices.map { (key, model) ->
            require(model.title != session.bearer && model.title != session.refresh)
            PlanModelRow(model.title, key, model.slug == saved.preferred?.slug)
        })
        observed(account, saved)
        active = Menu(account.slot, saved.revision, clock(), choices)
        AccountResult(AccountState.PLAN, preferredModel = saved.preferred?.title, models = menu)
    }

    fun prefer(account: Account, key: String): AccountResult = vault.exclusive {
        val menu = active ?: throw ProviderFailure(Problem.STALE)
        forget()
        val saved = plan(account)
        if (account.slot != menu.slot || saved.revision != menu.revision ||
            clock() - menu.opened !in 0 until TimeUnit.MINUTES.toNanos(5)) throw ProviderFailure(Problem.STALE)
        val preferred = PreferredModel(menu.choices[key] ?: throw ProviderFailure(Problem.STALE))
        val next = saved.copy(revision = nonce(), preferred = preferred)
        vault.save(account, next)
        observed(account, next)
        AccountResult(AccountState.PLAN, Notice.MODEL_SAVED, preferredModel = preferred.title)
    }

    fun clear(account: Account): AccountResult = vault.exclusive {
        forget()
        val saved = plan(account)
        if (saved.preferred == null || saved.revision != displayed.remove(account.slot))
            throw ProviderFailure(Problem.STALE)
        vault.save(account, saved.copy(revision = nonce(), preferred = null))
        AccountResult(AccountState.PLAN, Notice.MODEL_CLEARED)
    }
}
