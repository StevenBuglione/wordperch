package wordperch.ui.screens

import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.json.Json
import wordperch.study.providers.*
import kotlin.coroutines.resume

/** The native authorization session owns its secrets. Only these account commands cross into Compose. */
interface IosAccountHost {
    fun command(server: String, reader: String, slot: Int, action: String, choice: String?, reply: IosAccountReply)
}

fun interface IosAccountReply {
    fun finish(state: String, notice: String, preferredModel: String?, models: String?)
}

private var personalHost: IosAccountHost? = null

/** Installed exactly once by the opt-in Swift debug host before the first scene is created. */
@OptIn(kotlin.experimental.ExperimentalNativeApi::class)
fun installAccountPreview(host: IosAccountHost) {
    if (kotlin.native.Platform.isDebugBinary && personalHost == null) personalHost = host
}

internal fun iosAccounts(server: String, reader: String): PersonalAccounts? {
    val host = personalHost ?: return null
    if (!reader.matches(Regex("[a-zA-Z0-9_-]{1,128}"))) return null
    return object : PersonalAccounts {
        override val supported = setOf(Provider.CHATGPT)
        override val supportsPlanModels = true

        override suspend fun preferPlanModel(slot: Int, choice: String) =
            invokeHost(Provider.CHATGPT, AccountAction.PREFER_MODEL.name, slot, choice)

        override suspend fun perform(provider: Provider, action: AccountAction, slot: Int) =
            invokeHost(provider, action.name, slot)

        override suspend fun acknowledgeRevocationWarning(provider: Provider, slot: Int) =
            invokeHost(provider, "ACKNOWLEDGE", slot)

        private suspend fun invokeHost(provider: Provider, action: String, slot: Int, choice: String? = null): AccountResult {
            if (provider !in supported || slot !in 0..2 || action == AccountAction.REMOVE.name)
                return AccountResult(AccountState.UNKNOWN, Notice.FAILED)
            return suspendCancellableCoroutine { continuation ->
                host.command(server, reader, slot, action, choice) { state, notice, preferred, models ->
                    if (continuation.isActive) {
                        val status = AccountState.entries.find { it.name == state && it != AccountState.KEY }
                        val message = Notice.entries.find { it.name == notice }
                        continuation.resume(runCatching {
                            val menu = models?.let {
                                require(action == AccountAction.LIST_MODELS.name && it.length <= 65536)
                                Json.decodeFromString<PlanModelMenu>(it)
                            }
                            AccountResult(requireNotNull(status), requireNotNull(message), preferredModel = preferred, models = menu)
                        }.getOrElse { AccountResult(AccountState.UNKNOWN, Notice.FAILED) })
                    }
                }
            }
        }
    }
}
