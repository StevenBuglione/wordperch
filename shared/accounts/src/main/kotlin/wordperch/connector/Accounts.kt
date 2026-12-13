package wordperch.connector

import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.intelligence.Binding
import wordperch.intelligence.digest
import wordperch.intelligence.nonce

/** Opaque local handle. Keys from two readers, servers or device enrollments never share an item. */
internal class Account(val link: Binding, val route: Route, val handle: String = nonce(), val personal: Boolean = false) {
    init { require(handle.matches(Regex("[a-zA-Z0-9_-]{43}"))) }
    val slot = digest("account", link.fingerprint(), route.name, handle)
}

internal enum class Route { CHATGPT, OPENROUTER }

@Serializable
internal data class Registration(val client: String, val subject: String) {
    override fun toString() = "Registration(redacted)"
}

@Serializable
internal data class Session(
    val bearer: String,
    val expires: Long,
    val refresh: String? = null,
    val plan: Boolean = false,
    val limitCents: Long? = null,
) {
    override fun toString() = "Session(redacted)"
}

/** Only a closing record retains credentials, solely so the user can retry revocation. */
internal enum class Recovery { CHECK_PROVIDER, CLOSING, LOCAL_ONLY }

@Serializable
internal class PreferredModel(val slug: String, private val label: ByteArray) {
    // Secret Service records are ASCII. Keep the provider's UTF-8 display name intact.
    constructor(choice: Choice) : this(choice.slug, choice.title.encodeToByteArray())
    val title get() = label.decodeToString(throwOnInvalidSequence = true)
    override fun toString() = "PreferredModel(redacted)"
}

@Serializable
internal data class Connection(
    val registration: Registration? = null,
    val session: Session? = null,
    val revision: String = nonce(),
    val recovery: Recovery? = null,
    val preferred: PreferredModel? = null,
) {
    init {
        require(recovery == null || (recovery == Recovery.CLOSING) == (session != null))
        require(preferred == null || (recovery == null && session?.plan == true))
    }
    val usableSession get() = session.takeIf { recovery == null }
    override fun toString() = "Connection(redacted)"
}

internal interface Vault {
    fun <T> exclusive(block: () -> T): T
    fun read(slot: String): String?
    fun replace(slot: String, value: String)
    fun remove(slot: String)
}

internal fun Vault.connection(account: Account) = read(account.slot)?.let { Json.decodeFromString<Connection>(it) }
internal fun Vault.save(account: Account, connection: Connection) = replace(account.slot, Json.encodeToString(connection))

/** Reserve this exact slot before a single-use exchange. No credentials in the marker.
 * Compare revisions again on completion, including after another app instance dismissed it. */
internal fun Vault.beginExchange(account: Account, previous: Connection?): Connection? {
    if (!account.personal) return previous
    return exclusive {
        check(previous?.session == null && previous?.recovery == null)
        if (connection(account)?.revision != previous?.revision) throw ProviderFailure(Problem.STALE)
        Connection(previous?.registration, recovery = Recovery.CHECK_PROVIDER).also { save(account, it) }
    }
}

/** Called inside the vault lock. Preserve only a verified registration for returning sign-in. */
internal fun Vault.clearReview(account: Account, saved: Connection) {
    check(saved.recovery != null && saved.session == null)
    if (saved.registration == null) remove(account.slot) else save(account, Connection(saved.registration))
}

// Independent of the installation, device enrollment, account and registration.
internal fun Vault.hostId(): String = exclusive {
    val slot = digest("chatgpt-host-v1")
    val saved = read(slot)
    val id = saved?.let { UUID.fromString(it.removePrefix("urn:uuid:")) } ?: UUID.randomUUID()
    require(id.version() == 4 && id.variant() == 2)
    val urn = "urn:uuid:$id"
    if (saved != urn) replace(slot, urn)
    urn
}
