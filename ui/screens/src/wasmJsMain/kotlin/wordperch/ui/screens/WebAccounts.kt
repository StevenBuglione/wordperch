package wordperch.ui.screens

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.json.Json
import wordperch.study.providers.*
import kotlin.coroutines.resume

/** Only the tab opened by the local desktop app can reach its personal account manager. */
internal fun attachAccounts(): WebAccounts? {
    val offer = takeOffer() ?: return null
    val port = offer.substringBefore('.').toIntOrNull()?.takeIf { it in 1..65535 } ?: return null
    return WebAccounts(port, offer.substringAfter('.').substringBefore('.'), offer.endsWith(".sample"), offer.endsWith(".reader"))
}

internal class WebAccounts(private val port: Int, ticket: String, private val sample: Boolean = false,
                           private val personal: Boolean = false) {
    private val access = CompletableDeferred<String?>()
    init {
        sendLocal(port, "attach", ticket, "{}") { value ->
            access.complete(value?.takeIf { it.matches(Regex("[A-Za-z0-9_-]{43}")) })
        }
    }
    fun forReader(reader: String) = object : PersonalAccounts {
        override val passages = if (personal && !sample) PersonalPassages { command ->
            require(command.reader == reader)
            val tab = checkNotNull(access.await())
            val result = suspendCancellableCoroutine<String?> { pending ->
                sendLocal(port, "passage", tab, Json.encodeToString(command)) { value ->
                    if (pending.isActive) pending.resume(value)
                }
            }
            Json.decodeFromString<PassageReply>(checkNotNull(result))
        } else null
        override val sampleOnly = sample
        override val supportsPlanModels = !sample
        override val supported = if (sample) setOf(Provider.CHATGPT) else setOf(Provider.CHATGPT, Provider.OPENROUTER)
        override suspend fun perform(provider: Provider, action: AccountAction, slot: Int) =
            send(AccountCommand(reader, provider, action, slot))
        override suspend fun preferPlanModel(slot: Int, choice: String) =
            send(AccountCommand(reader, Provider.CHATGPT, AccountAction.PREFER_MODEL, slot, choice))

        private suspend fun send(command: AccountCommand): AccountResult {
            val unavailable = AccountResult(AccountState.UNKNOWN, Notice.UNAVAILABLE)
            if (sample && command.action in setOf(AccountAction.LIST_MODELS, AccountAction.PREFER_MODEL, AccountAction.CLEAR_MODEL)) return unavailable
            val tab = access.await() ?: return unavailable
            val body = Json.encodeToString(command)
            return suspendCancellableCoroutine { pending ->
                sendLocal(port, "account", tab, body) { response ->
                    val result = runCatching { Json.decodeFromString<AccountResult>(requireNotNull(response)) }
                    if (pending.isActive) pending.resume(result.getOrDefault(unavailable))
                }
            }
        }
    }
}

private fun takeOffer(): String? = js("""{
    const prefix = '#/settings/intelligence?personal=';
    if (!location.hash.startsWith(prefix)) return null;
    const offer = location.hash.slice(prefix.length);
    history.replaceState(history.state, '', location.pathname + '#/settings/intelligence');
    if (window !== window.top || location.hostname !== '127.0.0.1' || location.protocol !== 'http:') return null;
    return /^[0-9]{1,5}[.][A-Za-z0-9_-]{43}([.](sample|reader))?$/.test(offer) ? offer : null;
}""")

private fun sendLocal(port: Int, path: String, ticket: String, body: String, done: (String?) -> Unit): Unit = js("""{
    const stop = new AbortController();
    const timeout = setTimeout(() => stop.abort(), path === 'attach' ? 6000 : 240000);
    fetch('http://127.0.0.1:' + port + '/' + path, {
        method: 'POST', body, credentials: 'omit', cache: 'no-store', signal: stop.signal,
        referrerPolicy: 'no-referrer', redirect: 'error',
        headers: { 'Content-Type': 'application/json', 'X-WordPerch-Tab': ticket }
    }).then(r => r.ok ? r.text() : null).then(done, () => done(null)).finally(() => clearTimeout(timeout));
}""")
