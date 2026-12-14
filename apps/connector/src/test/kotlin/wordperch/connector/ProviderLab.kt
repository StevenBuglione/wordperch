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

internal object ProviderLab {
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

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        val screen = System.console() ?: error("Use an interactive terminal.")
        val paired = args.size == 2 && args[0] == "chatgpt-reader"
        if (paired && !PlanTrial.origin(args[1])) {
            screen.printf("Use the private desktop trial at http://127.0.0.1 with its explicit port.%n")
            return
        }
        val explain = args.singleOrNull() == "chatgpt-explain"
        val route = when (if (paired) "chatgpt" else args.singleOrNull()) {
            "chatgpt", "chatgpt-explain" -> Route.CHATGPT
            "openrouter" -> Route.OPENROUTER
            else -> error("Choose chatgpt or openrouter.")
        }
        screen.printf("""
            WordPerch  •  Personal connection check

            Use your own eligible adult account on your private Linux desktop.
            This local check uses your browser. No library, notes, device links or
            WordPerch credentials are sent. Sign-in alone never starts generation.
            The provider processes your sign-in under its own terms and privacy policy.
            Credentials stay in this process and are discarded when the check ends.
            Close the browser tab and press Ctrl+C to cancel. If interrupted, check
            your provider settings for a connection or key you may need to remove.

        """.trimIndent() + "%n")
        if (paired) screen.printf("""
            Private WordPerch reader trial • %s
            Only use your own disposable desktop server and your own signed-in reader.
            The pairing shares model display names and one approved response with
            that server in memory. Only this browser session can request the sample.
            The server cannot choose a book or supply text. Your plan or credits
            may be used once, only after you type EXPLAIN on this computer.
            Manage usage • https://chatgpt.com/settings/usage
        """.trimIndent() + "%n", args[1])
        else if (explain) screen.printf("Separate optional test • One fictional sentence uses your ChatGPT plan or credits.%n")
        else screen.printf("Sign-in only • No inference will run.%n")
        when (route) {
            Route.CHATGPT -> screen.printf("""
                Continue with ChatGPT
                This requests identity and ChatGPT plan access to check permission
                and count visible models. Future eligible requests use that plan.
                This check ends by revoking the session where possible.
                WordPerch keeps only a random host ID and the verified registration
                (client ID and subject) in your desktop keyring for repeat sign-in.
                No email is saved. To forget it, remove the WordPerch lab registration
                in your keyring. Manage connected apps and usage in ChatGPT settings.
                https://openai.com/policies/privacy-policy/
                https://openai.com/policies/sign-in-with-chatgpt-terms/
            """.trimIndent() + "%n")
            Route.OPENROUTER -> screen.printf("""
                Connect OpenRouter
                Approval creates a real API key. Keep the suggested USD 0.01 limit
                with no reset. Only the key permissions and balance are checked.
                This is a key ceiling. No model request is made. Remove the key at
                https://openrouter.ai/settings/keys after this check, even on failure.
                https://openrouter.ai/terms
                https://openrouter.ai/privacy
            """.trimIndent() + "%n")
        }
        screen.printf("%nType CONNECT to open your browser or SKIP to leave this check.%n")
        if (!confirmLogin { screen.readLine("I am eligible and agree to this check  [CONNECT / SKIP]  ") }) {
            screen.printf("Cancelled before sign-in.%n")
            kotlin.system.exitProcess(2)
        }
        var runtime: Runtime? = null
        var finished = false
        var failed = false
        try {
            val registration = local(route)
            runtime = if (paired) pairComputer(screen, Household(args[1]), PlanTrial.live) else null
            val account = runtime?.let { Account(it.link, Route.CHATGPT) } ?: registration
            val vault = LabVault(account, SecretService(registration.slot), registration)
            val transport = LoginTransport(route)
            if (route == Route.CHATGPT) checked(Problem.STORAGE) { checkStorage() }
            val browser = BrowserLogin(::openBrowser)
            screen.printf("Complete sign-in in your system browser within three minutes.%n")
            when (route) {
                Route.CHATGPT -> {
                    val provider = ChatGpt(vault, transport)
                    val grant = provider.connect(account, browser)
                    try {
                        if (grant == ChatGpt.Grant.IDENTITY_ONLY) {
                            screen.printf("Identity verified. Plan permission unavailable. No models requested.%n")
                        } else if (runtime != null) {
                            val trial = ReaderTrial(runtime, PlanTrial.live, vault, account, { provider.visible(account) })
                            finished = conductTrial(screen, trial, live = true) { token, packet ->
                                ExplainLab.exchange(token, packet) { _, _, _, _ -> }
                            }
                        } else if (explain) {
                            ExplainLab.run(screen, vault, account, provider)
                        } else {
                            screen.printf("Identity and ChatGPT plan permission verified. Visible models  %d%n",
                                provider.visibleCount(account))
                        }
                    } finally {
                        if (provider.disconnect(account)) screen.printf("Session revocation confirmed.%n")
                        else screen.printf("Remote revocation unconfirmed. Check your connected apps in ChatGPT settings.%n")
                    }
                }
                Route.OPENROUTER -> {
                    val provider = OpenRouter(vault, transport)
                    try {
                        provider.connect(account, browser, 1)
                        screen.printf("OpenRouter verified a limited personal key with available credit.%n")
                    } finally {
                        provider.disconnect(account)
                        screen.printf("Remove any key created for this check at https://openrouter.ai/settings/keys%n")
                    }
                }
            }
        } catch (failure: Exception) {
            val message = when ((failure as? ProviderFailure)?.problem) {
                Problem.CALLBACK -> "Sign-in was cancelled, timed out or returned an invalid callback."
                Problem.STORAGE -> "Check your desktop keyring. No file-based fallback is used."
                Problem.IDENTITY -> "Identity check failed. Use the original account and workspace."
                Problem.SIGN_IN -> "The provider declined the credential. Reconnect only after checking the account."
                Problem.REVOKE -> "Session revocation was not confirmed."
                Problem.PLAN -> "Access is unavailable under this account or policy."
                Problem.LIMIT -> "Check your usage limit, credit or key restrictions."
                Problem.ORDER -> "The stream had missing or unordered sequence numbers."
                Problem.RESPONSE -> "The provider did not return a matching completed response."
                Problem.MODEL -> "The returned model did not match the selected model."
                Problem.OUTPUT -> "The final text did not match the stream or exceeded the sample limit."
                Problem.EVIDENCE -> "The response failed a check against the fictional passage."
                Problem.EVENT -> "The stream contained an unsupported event."
                Problem.INCOMPATIBLE -> "Unexpected provider response. Nothing was published. Do not retry automatically."
                Problem.STALE -> "Confirmation expired or the selected model changed. No answer published."
                Problem.NETWORK -> "The provider did not respond successfully. The request was not repeated."
                else -> "The local connection could not be verified."
            }
            screen.printf("%s%n", message)
            if (route == Route.CHATGPT) screen.printf("Check connected apps in ChatGPT settings if you approved access.%n")
            failed = true
        } finally {
            if (!finished) runCatching { runtime?.disconnect() }
        }
        if (failed) kotlin.system.exitProcess(1)
    }
}
