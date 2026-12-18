package wordperch.connector

import java.math.BigDecimal
import java.time.Instant
import kotlinx.serialization.json.*

/** Suggested limits are editable in the provider's browser. Accept only a confirmed,
 * non-resetting personal key at the selected ceiling. Recheck before each use. */
internal class OpenRouter(
    private val vault: Vault, private val http: Transport,
    private val now: () -> Long = { Instant.now().epochSecond },
) {
    class Balance(val remaining: BigDecimal, val expires: Long) {
        override fun toString() = "Balance(redacted)"
    }

    fun connect(account: Account, login: BrowserLogin, limitCents: Long): Balance = checked(Problem.STORAGE) {
        require(account.route == Route.OPENROUTER)
        // A real key may have been created even if the browser never returns.
        val reserved = vault.beginExchange(account, null)
        if (!account.personal) vault.exclusive { check(vault.connection(account) == null) }
        val auth = login.openRouter(limitCents)
        val body = buildJsonObject {
            put("code", auth.code)
            put("code_verifier", auth.verifier)
            put("code_challenge_method", "S256")
        }
        val key = checked(Problem.SIGN_IN) {
            http.json(Call(Endpoint.ROUTER_EXCHANGE, body.toString())).string("key").opaque(1024)
        }
        val balance = inspect(key, limitCents)
        vault.exclusive {
            if (vault.connection(account)?.revision != reserved?.revision) throw ProviderFailure(Problem.STALE)
            vault.save(account, Connection(session = Session(key, balance.expires, limitCents = limitCents)))
        }
        balance
    }

    private fun inspect(key: String, limitCents: Long): Balance = checked(Problem.LIMIT) {
        val data = http.json(Call(Endpoint.ROUTER_KEY, bearer = key)).getValue("data").jsonObject
        require(data["is_management_key"] == JsonPrimitive(false))
        require(data["is_provisioning_key"] == JsonPrimitive(false))
        require(data["organization_id"] == JsonNull && data["limit_reset"] == JsonNull)
        val limit = data.number("limit")
        require(limit.compareTo(BigDecimal.valueOf(limitCents, 2)) == 0)
        val expires = if (data["expires_at"] == JsonNull) Long.MAX_VALUE
            else Instant.parse(data.string("expires_at")).epochSecond
        if (expires <= now() + 60) throw ProviderFailure(Problem.SIGN_IN)
        val keyBalance = data.number("limit_remaining")
        require(keyBalance > BigDecimal.ZERO && keyBalance <= limit)
        val effective = data["effective_budget"]?.takeUnless { it == JsonNull }?.jsonObject
        val available = effective?.number("remaining_usd")?.min(keyBalance) ?: keyBalance
        require(available > BigDecimal.ZERO)
        Balance(available, expires)
    }

    fun balance(account: Account): Balance = checked(Problem.STORAGE) {
        require(account.route == Route.OPENROUTER)
        vault.exclusive {
            val session = vault.connection(account)?.usableSession ?: throw ProviderFailure(Problem.SIGN_IN)
            try {
                inspect(session.bearer, requireNotNull(session.limitCents))
            } catch (failure: ProviderFailure) {
                if (failure.problem == Problem.SIGN_IN || failure.problem == Problem.LIMIT) {
                    if (account.personal) vault.save(account, Connection(recovery = Recovery.CHECK_PROVIDER))
                    else vault.remove(account.slot)
                }
                throw failure
            }
        }
    }

    fun catalog(account: Account, qualified: Set<String>): List<Choice> {
        balance(account)
        return checked(Problem.INCOMPATIBLE) {
            http.json(Call(Endpoint.ROUTER_MODELS)).getValue("data").jsonArray.mapNotNull {
                val model = it.jsonObject
                val slug = model.string("id")
                if (slug !in qualified || slug.startsWith("openrouter/") || ':' in slug) return@mapNotNull null
                val architecture = model.getValue("architecture").jsonObject
                if (listOf("input_modalities", "output_modalities").any { field ->
                    JsonPrimitive("text") !in architecture.getValue(field).jsonArray
                }) return@mapNotNull null
                val pricing = model.getValue("pricing").jsonObject
                if (listOf("prompt", "completion").any { field ->
                    val price = pricing.string(field).takeIf { it.length <= 32 }?.toBigDecimalOrNull()
                    price == null || price < BigDecimal.ZERO || price.scale() !in -10..18
                }) return@mapNotNull null
                Choice(slug, model.string("name"), architecture.modalities())
            }
        }
    }

    /** Local erase only. The reader retains exclusive control of provider-side key removal. */
    fun disconnect(account: Account) = checked(Problem.STORAGE) {
        require(account.route == Route.OPENROUTER)
        vault.exclusive {
            if (vault.connection(account)?.session == null) return@exclusive
            if (account.personal) vault.save(account, Connection(recovery = Recovery.LOCAL_ONLY))
            else vault.remove(account.slot)
        }
    }
}
