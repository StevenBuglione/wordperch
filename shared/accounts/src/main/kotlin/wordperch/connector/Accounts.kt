package wordperch.connector

import java.util.UUID
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.intelligence.Binding
import wordperch.intelligence.digest
import wordperch.intelligence.nonce

/** Opaque local handle. Keys from two readers, servers or device enrollments never share an item. */
internal class Account(val link: Binding, val route: Route, val handle: String = nonce()) {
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

@Serializable
internal data class Connection(
    val registration: Registration? = null,
    val session: Session? = null,
    val revision: String = nonce(),
) {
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
