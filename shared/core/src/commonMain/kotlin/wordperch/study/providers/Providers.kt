package wordperch.study.providers

import kotlinx.serialization.Serializable

/** A connector is a specific authorization route. A product name alone never grants a modality. */
enum class Modality { TEXT, IMAGE, VOICE }
enum class Access { PLAN, PERSONAL_KEY, EXTERNAL, HARNESS }
enum class Removal { REVOKE_SESSION, LOCAL_KEY, NOT_CONNECTED }

data class Modalities(
    val input: Set<Modality> = emptySet(),
    val output: Set<Modality> = emptySet(),
    val liveVoice: Boolean = false,
) {
    init { require(!liveVoice || (Modality.VOICE in input && Modality.VOICE in output)) }

    fun intersect(other: Modalities) = Modalities(input intersect other.input, output intersect other.output,
        liveVoice && other.liveVoice)

    /** Recorded audio support does not imply a streaming conversation. */
    fun accepts(from: Modality, to: Modality, live: Boolean = false) =
        from in input && to in output && (!live || liveVoice && from == Modality.VOICE && to == Modality.VOICE)
}

private val vision = Modalities(setOf(Modality.TEXT, Modality.IMAGE), setOf(Modality.TEXT))
private val routed = Modalities(Modality.entries.toSet(), Modality.entries.toSet())

enum class Provider(
    val title: String, val access: Access, val removal: Removal,
    val maximum: Modalities, val summary: String, val details: String,
) {
    CHATGPT("ChatGPT", Access.PLAN, Removal.REVOKE_SESSION, vision, "ChatGPT plan",
        "Eligible models can read images and reply in text. Live voice and image generation are unavailable through this sign-in."),
    OPENROUTER("OpenRouter", Access.PERSONAL_KEY, Removal.LOCAL_KEY, routed, "Personal credits",
        "Text, images and recorded audio depend on the model and route. Live conversation requires separate support."),
    CLAUDE("Claude", Access.EXTERNAL, Removal.NOT_CONNECTED, Modalities(), "Claude subscription",
        "Use your plan directly in Claude. WordPerch won’t share your book or notes, connect to your subscription or use API credits."),
    ANTIGRAVITY("Antigravity", Access.HARNESS, Removal.NOT_CONNECTED, Modalities(), "Google",
        "Account discovery has been tested separately. Reading features and in-app sign-in are still under review.");

    /** Unknown or unreviewed combinations always resolve to no available features. */
    fun available(model: Modalities?, authorized: Modalities?, qualified: Modalities?): Modalities {
        if (removal == Removal.NOT_CONNECTED || model == null || authorized == null || qualified == null)
            return Modalities()
        return maximum.intersect(model).intersect(authorized).intersect(qualified)
    }
}

/** Where a reader is when they act on a server-held provider connection. */
enum class SignInSurface { WEB, PHONE, TABLET, DESKTOP, TV }

/** The parts of a server-run sign-in. The provider's own page and its one-time code never involve the TV. */
enum class SignInStep {
    /** Show a single-use QR reference that the same reader's phone can redeem. Any surface. */
    SHOW_HANDOFF,
    /** Open the provider's own sign-in page. Never on a TV. */
    OPEN_PROVIDER,
    /** Pass the provider's one-time code to that reader's own sign-in process. Never on a TV. */
    RELAY_CODE;

    fun allowedOn(surface: SignInSurface) = this == SHOW_HANDOFF || surface != SignInSurface.TV
}

/**
 * A provider connection the server holds for exactly one reader (#69, #101). It runs only that reader's requests,
 * from any of their devices. No other reader, administrator, household default or fallback can use it.
 */
/**
 * A reader's own account on this server. [operator] says the reader operates the server, the only reader the ChatGPT
 * plan path serves (#170); the server sets it from the owner's switch, never from a request.
 */
data class ReaderConnection(val provider: Provider, val owner: String, val operator: Boolean = false) {
    init { require(owner.matches(Regex("[A-Za-z0-9_-]{1,128}"))) }

    fun serves(requester: String) = requester == owner

    /**
     * The only path this connection may take, and only for its owner: a reader's Claude plan on [InferencePath.CLAUDE],
     * a reader's own OpenRouter key on [InferencePath.ROUTER_KEY], and the operator's own ChatGPT plan through Codex on
     * [InferencePath.CODEX_PLAN] (#170). Any other provider, or ChatGPT for any other reader, has no server-held path.
     */
    fun permits(requester: String, request: Capability, model: Modalities?, available: Set<Capability>): Boolean {
        val (path, grant) = when (provider) {
            Provider.CLAUDE -> InferencePath.CLAUDE to Permission.CLAUDE_SIGN_IN
            Provider.OPENROUTER -> InferencePath.ROUTER_KEY to Permission.READER_KEY
            Provider.CHATGPT -> if (operator) InferencePath.CODEX_PLAN to Permission.CHATGPT_OPERATOR else return false
            else -> return false
        }
        // Its harness must carry this grant for this provider (#157): OpenCode never carries a subscription.
        return serves(requester) && path.harness?.carries(provider, grant) != false &&
            path.permits(request, grant, Distribution.HOUSEHOLD, model, available)
    }

    override fun toString() = "ReaderConnection($provider)"
}

enum class AccountAction { STATUS, CONNECT, REVOKE, REMOVE, CANCEL, ACKNOWLEDGE, LIST_MODELS, PREFER_MODEL, CLEAR_MODEL }
enum class AccountState { SIGNED_OUT, PLAN, IDENTITY, KEY, EXPIRED, UNKNOWN }
/** Display only. The signed pairing and a separate local decision authorize the sample. */
enum class AccountSample { NONE, PRACTICE, PLAN, NOTES_PRACTICE, NOTES_PLAN }
enum class Notice {
    NONE, FIRST_PLAN, REVOKED, LOCAL_ONLY, CHECK_CHATGPT, CHECK_KEYS, FAILED, BUSY, CANCELLED, UNAVAILABLE,
    MODEL_LIST_FAILED, MODEL_LIST_CHANGED, MODEL_LIMIT, MODEL_ACCESS, MODEL_SAVED, MODEL_CLEARED,
}

/** Display names and temporary menu choices only. A choice cannot authorize a request. */
@Serializable
data class PlanModelRow(val title: String, val choice: String, val selected: Boolean = false) {
    init {
        require(choice.matches(choicePattern))
        require(title.isNotBlank() && title.length <= 140 && title == title.trim() && title.none {
            it.isISOControl() || it.category in setOf(CharCategory.FORMAT, CharCategory.LINE_SEPARATOR,
                CharCategory.PARAGRAPH_SEPARATOR, CharCategory.SURROGATE) || it in "@<>:/\\"
        })
    }
    override fun toString() = "PlanModelRow(redacted)"
}

private val choicePattern = Regex("[A-Za-z0-9_-]{43}")

@Serializable
data class PlanModelMenu(val rows: List<PlanModelRow>) {
    init {
        require(rows.size <= 64 && rows.count { it.selected } <= 1)
        require(rows.distinctBy { it.choice }.size == rows.size)
        require(rows.distinctBy { it.title.lowercase() }.size == rows.size)
    }
    override fun toString() = "PlanModelMenu(${rows.size})"
}

@Serializable
data class AccountResult(
    val state: AccountState, val notice: Notice = Notice.NONE,
    val sample: AccountSample = AccountSample.NONE, val ended: Boolean = false,
    val preferredModel: String? = null, val models: PlanModelMenu? = null,
) {
    init {
        require((preferredModel == null && models == null) || (state == AccountState.PLAN && sample == AccountSample.NONE))
    }
    val connected get() = state == AccountState.PLAN || state == AccountState.IDENTITY || state == AccountState.KEY
    override fun toString() = "AccountResult($state, $notice, $sample)"
}

/** This boundary deliberately cannot carry URLs, tokens, free-form errors or reading content. */
interface PersonalAccounts {
    val passages: PersonalPassages? get() = null
    val supported: Set<Provider>
    val sampleOnly: Boolean get() = false
    val supportsPlanModels: Boolean get() = false
    suspend fun perform(provider: Provider, action: AccountAction, slot: Int = 0): AccountResult
    suspend fun preferPlanModel(slot: Int, choice: String): AccountResult =
        AccountResult(AccountState.UNKNOWN, Notice.UNAVAILABLE)

    /** Only an explicit dismissal may clear a persistent warning. This never confirms a provider action. */
    suspend fun acknowledgeRevocationWarning(provider: Provider, slot: Int): AccountResult =
        perform(provider, AccountAction.ACKNOWLEDGE, slot)
}

@Serializable
data class AccountCommand(val reader: String, val provider: Provider, val action: AccountAction, val slot: Int = 0,
                          val choice: String? = null) {
    init {
        require(reader.matches(Regex("[A-Za-z0-9_-]{1,128}")))
        require(slot in 0..2 && (slot == 0 || provider == Provider.CHATGPT))
        require((choice != null) == (action == AccountAction.PREFER_MODEL))
        if (choice != null) require(choice.matches(choicePattern))
        if (choice != null || action == AccountAction.LIST_MODELS || action == AccountAction.CLEAR_MODEL)
            require(provider == Provider.CHATGPT)
    }
    override fun toString() = "AccountCommand($provider, $action)"
}
