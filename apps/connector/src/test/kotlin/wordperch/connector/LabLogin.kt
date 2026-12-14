package wordperch.connector

import java.net.URI
import java.util.concurrent.TimeUnit
import wordperch.intelligence.PlanTrial
import wordperch.intelligence.Binding
import wordperch.intelligence.digest

internal typealias LoginTransport = AccountTransport

/** Persist only the stable host ID and the verified ChatGPT registration. Never write a
 * renewable session, bearer or OpenRouter key, including during an interrupted lab run. */
internal class LabVault(
    private val account: Account, private val store: Vault, private val registration: Account = account,
) : Vault {
    private var transient: String? = null

    init {
        require(account.route == registration.route)
        require(account == registration || account.route == Route.CHATGPT && PlanTrial.origin(account.link.origin))
    }

    override fun <T> exclusive(block: () -> T) = store.exclusive(block)
    override fun read(slot: String): String? = when {
        slot != account.slot -> {
            require(slot == digest("chatgpt-host-v1") && account.route == Route.CHATGPT)
            store.read(slot)
        }
        transient != null -> transient
        account.route == Route.OPENROUTER -> null
        else -> store.read(registration.slot)?.also {
            // Never resume an unexpected credential left in a registration-only slot.
            require(kotlinx.serialization.json.Json.decodeFromString<Connection>(it).session == null)
        }
    }
    override fun replace(slot: String, value: String) {
        if (slot != account.slot) {
            require(slot == digest("chatgpt-host-v1") && account.route == Route.CHATGPT)
            store.replace(slot, value)
        } else {
            val state = kotlinx.serialization.json.Json.decodeFromString<Connection>(value)
            if (account.route == Route.CHATGPT && state.recovery == null) {
                require(state.registration != null)
                store.save(registration, state.copy(session = null, preferred = null))
            }
            transient = value
        }
    }
    override fun remove(slot: String) {
        check(slot == account.slot)
        if (account.route == Route.CHATGPT) {
            val saved = kotlinx.serialization.json.Json.decodeFromString<Connection>(checkNotNull(transient))
            check(saved.recovery == Recovery.CHECK_PROVIDER && saved.session == null && saved.registration == null)
        }
        transient = null
    }
}

internal fun openBrowser(target: URI) {
    require(target.scheme == "https" && target.host in setOf("auth.openai.com", "openrouter.ai"))
    // The authorization URL has only public OAuth parameters. Never print it or the callback.
    val child = ProcessBuilder("xdg-open", target.toASCIIString())
        .redirectOutput(ProcessBuilder.Redirect.DISCARD).redirectError(ProcessBuilder.Redirect.DISCARD).start()
    child.outputStream.close()
    if (child.waitFor(1, TimeUnit.SECONDS)) check(child.exitValue() == 0)
}

/** The lab's local account binding and its sign-in confirmation, shared by every live lab and its tests. */
internal object LabLogin {
    private val lab = Binding("https://local.invalid", "linux-lab-v1", "owner", "self", "local-only")
    internal fun local(route: Route) = Account(lab, route, digest("login-check-v1", route.name))

    // Navigation and other CLI prompts also accept Enter. Do not let a stray key
    // silently skip a provider or grant a login. A closed terminal always cancels.
    internal fun confirmLogin(read: () -> String?): Boolean {
        while (true) {
            when (read()?.trim()?.uppercase()) {
                "CONNECT" -> return true
                null, "SKIP" -> return false
                else -> continue
            }
        }
    }
}
