package wordperch.study.providers

import wordperch.study.ModelOption
import wordperch.study.readingTasks

/** Wire names are stable. The last three are never choices in the reading preferences. */
enum class IntelligenceTask(val id: String) {
    EXPLAIN("explain"), ASK("ask"), RECAP("recap"), QUIZ("quiz"), XRAY("xray"), WORD("word"),
    STUDY_PROMPT("study_prompt"), CHAPTER_SUMMARY("chapter_summary"), CONVERSATION("conversation");

    companion object {
        fun from(id: String) = entries.firstOrNull { it.id == id }
    }
}

enum class ReadingAction { BOOKMARK }
enum class Distribution { HOUSEHOLD, PERSONAL_PREVIEW, VOICE_PREVIEW, FIXTURE }
/** CLAUDE_SIGN_IN: one reader's own sign-in to Anthropic's unmodified Claude binary, made through Claude's own
 * `claude auth login` into a profile only that reader's requests use. It is never a household-wide grant.
 * READER_KEY: one reader's own API key, kept in that reader's server vault (#91) and used only for their requests.
 * Like CLAUDE_SIGN_IN, it is never a household-wide grant. */
enum class Permission {
    SERVER_GRANT, PAIRED_PRACTICE, CHATGPT_PLAN, REVIEWED_KEY, CODEX_SESSION, OFFLINE_SAMPLE, CLAUDE_SIGN_IN, READER_KEY,
    /** #170: the reader who operates the server, with their own ChatGPT sign-in, after the owner's switch. */
    CHATGPT_OPERATOR,
}

/** Keep the complete combination together. Image-to-text plus text-to-image never
 * establishes image-to-image, and accepting recorded audio never permits actions. */
data class Capability(
    val task: IntelligenceTask,
    val input: Modality = Modality.TEXT,
    val output: Modality = Modality.TEXT,
    val live: Boolean = false,
    val action: ReadingAction? = null,
) {
    companion object {
        val explain = Capability(IntelligenceTask.EXPLAIN)
        val bookmark = Capability(IntelligenceTask.CONVERSATION, Modality.VOICE, Modality.VOICE,
            live = true, action = ReadingAction.BOOKMARK)
    }
}

val textOnly = Modalities(setOf(Modality.TEXT), setOf(Modality.TEXT))

/**
 * The unmodified program a household path runs in for a reader (#157). A subscription runs only in its own dedicated,
 * qualified harness. OpenCode is additive: it carries readers' API keys only, and today only OpenRouter's. Decision of
 * December 14, 2026: a subscription with no dedicated harness, such as Copilot, is not eligible through OpenCode,
 * which keeps every route within its provider's terms. It is reopened per provider only if that provider publishes an
 * approved third-party route.
 */
enum class Harness {
    CLAUDE_CODE, CODEX, ANTIGRAVITY, OPENCODE;

    /** Whether this harness may carry a reader's [permission] for [provider]. Anything unreviewed carries nothing. */
    fun carries(provider: Provider, permission: Permission): Boolean = when (this) {
        CLAUDE_CODE -> provider == Provider.CLAUDE && permission == Permission.CLAUDE_SIGN_IN
        CODEX -> provider == Provider.CHATGPT && (permission == Permission.CHATGPT_OPERATOR || permission == Permission.CODEX_SESSION)
        // #156: until its route is qualified.
        ANTIGRAVITY -> false
        OPENCODE -> provider == Provider.OPENROUTER && permission == Permission.READER_KEY
    }
}

/** The route is selected locally. An identity, label or model catalog cannot choose it.
 * These are ceilings. Applications must still authenticate, bind the exact model and
 * revision, check reader consent and re-evaluate before releasing any content. */
enum class InferencePath(
    val destination: String,
    val payer: String,
    val permission: Permission,
    val distribution: Distribution,
    private val maximum: Modalities,
    private val qualified: Set<Capability>,
    /** The harness this path runs in for a reader's own account, or null for a path that runs none (#157). */
    val harness: Harness? = null,
) {
    SERVER("local", "local", Permission.SERVER_GRANT, Distribution.HOUSEHOLD, textOnly,
        setOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.RECAP, IntelligenceTask.QUIZ,
            IntelligenceTask.XRAY, IntelligenceTask.WORD, IntelligenceTask.STUDY_PROMPT,
            IntelligenceTask.CHAPTER_SUMMARY).map { Capability(it) }.toSet()),
    PRACTICE("companion-practice", "none", Permission.PAIRED_PRACTICE, Distribution.FIXTURE, textOnly, setOf(Capability.explain)),
    SAMPLE("notes-sample", "none", Permission.PAIRED_PRACTICE, Distribution.FIXTURE, textOnly, setOf(Capability.explain)),
    SIMULATED_PLAN("synthetic", "none", Permission.PAIRED_PRACTICE, Distribution.FIXTURE, textOnly, setOf(Capability.explain)),
    PLAN("openai", "chatgpt-plan", Permission.CHATGPT_PLAN, Distribution.PERSONAL_PREVIEW,
        Provider.CHATGPT.maximum, setOf(Capability.explain)),
    /** Decision of December 13, 2026 (#69): the household server hosts Anthropic's unmodified Claude binary with a
     * separate profile per reader, every tool off. One text Explain, only for the reader who signed in.
     * [ReaderConnection] binds the profile. Off unless the operator enables it. */
    CLAUDE("anthropic", "claude-plan", Permission.CLAUDE_SIGN_IN, Distribution.HOUSEHOLD,
        textOnly, setOf(Capability.explain), Harness.CLAUDE_CODE),
    ROUTER("openrouter", "personal-credits", Permission.REVIEWED_KEY, Distribution.FIXTURE,
        Provider.OPENROUTER.maximum, setOf(Capability.explain)),
    /** #172, #157: tool-free text tasks on OpenRouter with the reader's own key from their vault (#91), run only through
     * OpenCode in the agent runtime, on the one route the server names: no fallback, rerouting or retry, and a receipt
     * checked against OpenRouter's own generation record. [ReaderConnection] binds the key to its reader. Personal
     * credits reach the household only this way. Off until the server registers the provider (#155). */
    ROUTER_KEY("openrouter", "personal-credits", Permission.READER_KEY, Distribution.HOUSEHOLD, textOnly,
        setOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.QUIZ, IntelligenceTask.RECAP,
            IntelligenceTask.XRAY, IntelligenceTask.WORD).map { Capability(it) }.toSet(), Harness.OPENCODE),
    /** #170: the operator's own ChatGPT plan through OpenAI's unmodified Codex CLI in the agent sandbox, one text
     * Explain at a time. Only the reader who operates the server, and only after the owner's switch: that is the
     * documented case of a user's own headless machine. Any other reader waits for OpenAI's answer. [ReaderConnection]
     * grants it only to the operator. Never Sign in with ChatGPT, App Server or voice. */
    CODEX_PLAN("openai", "chatgpt-plan", Permission.CHATGPT_OPERATOR, Distribution.HOUSEHOLD, textOnly, setOf(Capability.explain),
        Harness.CODEX),
    VOICE_SAMPLE("offline", "none", Permission.OFFLINE_SAMPLE, Distribution.VOICE_PREVIEW,
        Modalities(setOf(Modality.VOICE), setOf(Modality.VOICE), true), setOf(Capability.bookmark)),
    CODEX("codex", "chatgpt-plan", Permission.CODEX_SESSION, Distribution.VOICE_PREVIEW,
        Modalities(setOf(Modality.VOICE), setOf(Modality.VOICE), true), setOf(Capability.bookmark));

    fun permits(request: Capability, grant: Permission?, deployment: Distribution?, model: Modalities?,
                available: Set<Capability>): Boolean =
        permission == grant && distribution == deployment && request in qualified && request in available &&
            maximum.accepts(request.input, request.output, request.live) &&
            model?.accepts(request.input, request.output, request.live) == true

    fun matches(destination: String, billing: String) = this.destination == destination && payer == billing
}

/**
 * Whether a reader may choose this option for [task]: a model on this server, or their own connected account
 * (#191). Each keeps its own disclosure: an account option names its provider and payer.
 */
fun ModelOption.supports(task: String): Boolean = supportsServer(task) || supportsAccount(task)

/** Old clients receive the same local option JSON. A new or malformed route cannot
 * inherit the free server disclosure by claiming to support a familiar task. */
fun ModelOption.supportsServer(task: String): Boolean {
    if (task !in readingTasks || task !in tasks || status != "ready" || service != "Ollama" ||
        !id.startsWith("local:") || id.length <= 6 || !InferencePath.SERVER.matches(destination, billing)) return false
    val request = Capability(IntelligenceTask.from(task) ?: return false)
    return InferencePath.SERVER.permits(request, Permission.SERVER_GRANT, Distribution.HOUSEHOLD, textOnly,
        tasks.mapNotNull { id -> IntelligenceTask.from(id)?.let { Capability(it) } }.toSet())
}

/** The default and Automatic stay on this server's models: an account runs only where the reader chose it. */
fun ModelOption.supportsDefault() = readingTasks.all { supportsServer(it) }

/**
 * The household paths a reader's own server-held account may take (#191). Each is the reader's own, never shared.
 * A getter, not a stored list: [InferencePath]'s entries read this file's [textOnly], so when the enum loads first this
 * file initializes in the middle of it, and a stored list would hold null entries.
 */
private val accountPaths get() = listOf(InferencePath.ROUTER_KEY to Permission.READER_KEY,
    InferencePath.CODEX_PLAN to Permission.CHATGPT_OPERATOR)

/**
 * A reader's own provider account, offered as `account:<provider>` (#191). It may serve a feature it declares, only
 * on a household path for the reader's own account, and never as the default: "auto" stays on this server's models.
 */
fun ModelOption.supportsAccount(task: String): Boolean {
    if (task !in readingTasks || task !in tasks || status != "ready" || !id.startsWith("account:") || id.length <= 8) return false
    val request = Capability(IntelligenceTask.from(task) ?: return false)
    return accountPaths.any { (path, permission) ->
        path.matches(destination, billing) && path.permits(request, permission, Distribution.HOUSEHOLD, textOnly,
            tasks.mapNotNull { id -> IntelligenceTask.from(id)?.let { Capability(it) } }.toSet())
    }
}
