package wordperch.server.admin

import kotlinx.serialization.Serializable
import wordperch.server.install.Store

/** The owner's server-wide choices. Each has a default, so a fresh server needs no rows. */
@Serializable
internal data class ServerSettingsBody(
    /** Covers readers have already opened fill the sign-in wall, with no titles. Off shows plain cards. */
    val signInCovers: Boolean = true,
    /** What every device calls this server, as the owner named it. */
    val name: String = DEFAULT_SERVER_NAME,
    /** The most the server keeps of prepared books for reading while the library is down (#93), in GB. */
    val offlineCacheGb: Int = DEFAULT_OFFLINE_CACHE_GB,
    /** Bytes of prepared books kept now; read only. */
    val offlineCacheUsed: Long = 0,
    /** Readers may lend books to each other (#100). Turning it off ends every loan. */
    val lending: Boolean = true,
    /**
     * Readers may connect their own Claude plan (#155). Off until the owner turns it on, after reviewing the open
     * questions in `providers.md#claude-subscription`, Anthropic's terms for their own use among them.
     */
    val claudeReaders: Boolean = false,
    /** Whether this server can run Claude for readers at all: its agent runtime and Claude's image (#175). Read only. */
    val claudeOffered: Boolean = false,
    /**
     * The operator's own ChatGPT plan through Codex (#170), off until the owner turns it on. Only the reader who turned
     * it on, from their own reader session, may use it: the documented case of their own headless machine.
     */
    val codexOperator: Boolean = false,
    /** The name of that reader, while it is on; read only. */
    val codexOperatorName: String? = null,
    /** Whether this server lists ChatGPT through Codex at all (`WORDPERCH_AI_PROVIDERS`); read only. */
    val codexOffered: Boolean = false,
    /** Whether readers may connect OpenCode, with OpenRouter as its first service, and its free model (#207). */
    val readerOpenCode: ReaderOpenCode = ReaderOpenCode(),
    /**
     * The operator's ChatGPT voice through Codex (#170), off until the owner turns it on, and only while the operator's
     * plan is on. Turning the plan off turns this off too.
     */
    val codexVoice: Boolean = false,
)

/**
 * Readers' own OpenCode (#207), off by default. OpenCode runs each reader's requests in the agent runtime with the
 * service the reader connects; OpenRouter, with the reader's own key, is the first. [freeModel] is what a reader's key
 * uses while "Free models only" is on, unless they chose another. [fixed] is set when the server's environment lists
 * OpenRouter, which then decides; Admin only shows it.
 */
@Serializable
internal data class ReaderOpenCode(
    val on: Boolean = false,
    val freeModel: String = DEFAULT_FREE_MODEL,
    val fixed: Boolean = false,
) {
    /**
     * The free model a reader's requests use while their Free models only is on: theirs when it is a `:free` model,
     * else the server's. Null while it is off: no free model is then chosen for them here.
     */
    fun freeModelFor(settings: wordperch.study.IntelligencePreferences): String? = if (!settings.openRouterFreeOnly) null
        else settings.openRouterFreeModel?.takeIf(::isFreeModel) ?: freeModel.takeIf(::isFreeModel)

    /**
     * Why a reader's OpenRouter key can't run a task through OpenCode now, or null when it can (#207): while Free models
     * only is on, the reader must first accept that free models may keep what they send. The harness checks this
     * before every run (#157).
     */
    fun refusal(settings: wordperch.study.IntelligencePreferences): String? = when {
        !settings.openRouterFreeOnly -> null
        settings.openRouterFreeAcceptedAt == null -> FREE_TERMS_REQUIRED
        freeModelFor(settings) == null -> "openrouter_free_busy"
        else -> null
    }

    companion object {
        /** The reader hasn't accepted free models' terms, or withdrew it. */
        const val FREE_TERMS_REQUIRED = "openrouter_free_consent_required"
        /** Free models only is off, so the key may spend: it waits for the reader's spending limits (#17, #157). */
        const val SPEND_LIMITS_REQUIRED = "openrouter_spend_limits_required"
        private val FREE = Regex("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*:free")
        /** A model's exact OpenRouter name with the `:free` variant, such as `meta/muse-ember-1.1:free`. */
        fun isFreeModel(id: String) = FREE.matches(id)
    }
}

/** A change to [ReaderOpenCode]: each value left out stays as it is. */
@Serializable
internal data class ReaderOpenCodeChange(
    val on: Boolean? = null, val freeModel: String? = null,
    /** Read only; a client may send it back unchanged. */
    val fixed: Boolean? = null,
)

/** The free model #17 verified live; the free recap quality run may name a better one. */
internal const val DEFAULT_FREE_MODEL = "meta/muse-ember-1.1:free"

/** A change to the owner's choices: each one left out stays as it is. */
@Serializable
internal data class ServerSettingsChange(
    val signInCovers: Boolean? = null, val name: String? = null, val offlineCacheGb: Int? = null, val lending: Boolean? = null,
    val claudeReaders: Boolean? = null, val codexOperator: Boolean? = null,
    val readerOpenCode: ReaderOpenCodeChange? = null,
    val codexVoice: Boolean? = null,
)

internal const val DEFAULT_SERVER_NAME = "Home Library"
internal const val DEFAULT_OFFLINE_CACHE_GB = 5
/** The sizes the owner can choose for the offline cache, in GB. */
internal val OFFLINE_CACHE_CHOICES = listOf(1, 2, 5, 10, 20, 50, 100)

internal object ServerSettings {
    private const val SIGN_IN_COVERS = "sign_in_covers"
    private const val CATALOG_TOTAL = "catalog_total"
    private const val NAME = "server_name"
    private const val OFFLINE_CACHE = "offline_cache_gb"
    private const val LENDING = "lending"
    private const val CLAUDE_READERS = "ai.claude_readers"
    private const val CODEX_OPERATOR = "ai.codex_operator"
    private const val READER_OPENCODE = "ai.reader_opencode"
    private const val CODEX_VOICE = "ai.codex_voice"

    fun read(store: Store): ServerSettingsBody = ServerSettingsBody(
        signInCovers = value(store, SIGN_IN_COVERS)?.toBooleanStrictOrNull() ?: true,
        name = name(store),
        offlineCacheGb = offlineCacheGb(store),
        offlineCacheUsed = store.dataSource.connection.use { wordperch.server.library.OfflineCopies.used(it) },
        lending = lending(store),
        claudeReaders = claudeReaders(store),
        codexOperator = codexOperator(store) != null,
        codexOperatorName = codexOperator(store)?.let { readerName(store, it) },
        readerOpenCode = readerOpenCode(store),
        codexVoice = codexVoice(store) != null,
    )

    /**
     * Applies [change], or returns false when a value in it isn't allowed. [reader] is the reader session the owner
     * made the change from, if any: turning ChatGPT through Codex on records that reader as the operator, and needs one.
     */
    fun write(store: Store, change: ServerSettingsChange, reader: String? = null): Boolean {
        val name = change.name?.let(::cleanName)
        if (change.name != null && name == null) return false
        if (change.codexOperator == true && reader == null) return false
        // Voice is only ever the operator's, so it needs the operator's plan on, now or in this same change.
        if (change.codexVoice == true && change.codexOperator != true && (change.codexOperator == false || codexOperator(store) == null)) return false
        when (change.codexOperator) {
            true -> put(store, CODEX_OPERATOR, reader!!)
            false -> store.transaction { db ->
                db.prepareStatement("DELETE FROM server_setting WHERE name IN (?,?)").use {
                    it.setString(1, CODEX_OPERATOR); it.setString(2, CODEX_VOICE); it.executeUpdate()
                }
            }
            null -> {}
        }
        change.codexVoice?.let { put(store, CODEX_VOICE, it.toString()) }
        if (change.offlineCacheGb != null && change.offlineCacheGb !in OFFLINE_CACHE_CHOICES) return false
        // The free model is checked before anything is kept: it must be a `:free` one (#207).
        val openCode = change.readerOpenCode?.let { asked ->
            val now = readerOpenCode(store)
            val next = now.copy(on = asked.on ?: now.on, freeModel = asked.freeModel?.trim()?.ifEmpty { DEFAULT_FREE_MODEL } ?: now.freeModel)
            if (!ReaderOpenCode.isFreeModel(next.freeModel)) return false
            next
        }
        change.offlineCacheGb?.let { put(store, OFFLINE_CACHE, it.toString()) }
        change.signInCovers?.let { put(store, SIGN_IN_COVERS, it.toString()) }
        name?.let { put(store, NAME, it) }
        change.claudeReaders?.let { put(store, CLAUDE_READERS, it.toString()) }
        openCode?.let {
            put(store, "$READER_OPENCODE.free_model", it.freeModel)
            put(store, READER_OPENCODE, it.on.toString())
        }
        change.lending?.let { on ->
            put(store, LENDING, on.toString())
            // Turning lending off ends every loan; the borrowers keep their own notes and places.
            if (!on) store.transaction { wordperch.server.library.Loans.endAll(it, java.time.Instant.now().epochSecond) }
        }
        return true
    }

    fun name(store: Store): String = value(store, NAME) ?: DEFAULT_SERVER_NAME

    fun lending(store: Store): Boolean = value(store, LENDING)?.toBooleanStrictOrNull() ?: true

    /** Whether readers may connect their own Claude plan (#155): off unless the owner turned it on. */
    fun claudeReaders(store: Store): Boolean = value(store, CLAUDE_READERS)?.toBooleanStrictOrNull() ?: false

    /**
     * Whether readers may use the AI provider [id] now. Only Claude has an owner's switch of its own; the others are
     * offered as the operator listed them.
     */
    fun aiAllowed(store: Store, id: String): Boolean = when (id) {
        "claude" -> claudeReaders(store)
        "codex" -> codexOperator(store) != null
        else -> true
    }

    /** The reader who operates this server, for ChatGPT through Codex (#170), or null while the owner has it off. */
    fun codexOperator(store: Store): String? = value(store, CODEX_OPERATOR)

    /** The operator, while the owner also has their ChatGPT voice through Codex on (#170); otherwise null. */
    fun codexVoice(store: Store): String? =
        codexOperator(store)?.takeIf { value(store, CODEX_VOICE)?.toBooleanStrictOrNull() == true }

    private fun readerName(store: Store, reader: String): String? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT name FROM library_reader WHERE id=?").use { q ->
            q.setString(1, reader)
            q.executeQuery().use { if (it.next()) it.getString(1) else null }
        }
    }

    /** The owner's choice for readers' own OpenCode (#207). Off, on the default free model, on a fresh server. */
    fun readerOpenCode(store: Store): ReaderOpenCode = ReaderOpenCode(
        on = value(store, READER_OPENCODE)?.toBooleanStrictOrNull() ?: false,
        freeModel = value(store, "$READER_OPENCODE.free_model") ?: DEFAULT_FREE_MODEL,
    )

    /** A name of 1 to 60 characters with no control characters, its spaces tidied; null when there's nothing left. */
    fun cleanName(raw: String): String? = raw.replace(Regex("\\s+"), " ").trim()
        .takeIf { it.isNotEmpty() && it.length <= 60 && it.none { c -> c.isISOControl() } }

    fun offlineCacheGb(store: Store): Int = value(store, OFFLINE_CACHE)?.toIntOrNull()?.takeIf { it in OFFLINE_CACHE_CHOICES } ?: DEFAULT_OFFLINE_CACHE_GB

    /** The cap in bytes, counting a GB as 10^9 bytes as storage is sold. */
    fun offlineCacheBytes(store: Store): Long = offlineCacheGb(store) * 1_000_000_000L

    fun signInCovers(store: Store): Boolean = value(store, SIGN_IN_COVERS)?.toBooleanStrictOrNull() ?: true

    /** The library's size the last time a reader opened the whole catalogue. The server keeps no key of its own to count it. */
    fun catalogTotal(store: Store): Int? = value(store, CATALOG_TOTAL)?.toIntOrNull()

    fun rememberCatalogTotal(store: Store, total: Int) {
        if (catalogTotal(store) != total) put(store, CATALOG_TOTAL, total.toString())
    }

    /** The client id core registered for this household with an AI provider's device sign-in (#101); not a secret. */
    fun aiClient(store: Store, provider: String): String? = value(store, "ai_client.$provider")

    fun rememberAiClient(store: Store, provider: String, clientId: String) = put(store, "ai_client.$provider", clientId)

    private fun value(store: Store, name: String): String? = store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT value FROM server_setting WHERE name=?").use { query ->
            query.setString(1, name)
            query.executeQuery().use { if (it.next()) it.getString(1) else null }
        }
    }

    private fun put(store: Store, name: String, value: String) = store.dataSource.connection.use { db ->
        db.prepareStatement("INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value").use {
            it.setString(1, name)
            it.setString(2, value)
            it.executeUpdate()
        }
    }
}
