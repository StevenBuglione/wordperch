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
 * `claude auth login` into a profile only that reader's requests use. It is never a household-wide grant. */
enum class Permission { SERVER_GRANT, PAIRED_PRACTICE, CHATGPT_PLAN, REVIEWED_KEY, CODEX_SESSION, OFFLINE_SAMPLE, CLAUDE_SIGN_IN }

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
        textOnly, setOf(Capability.explain)),
    ROUTER("openrouter", "personal-credits", Permission.REVIEWED_KEY, Distribution.FIXTURE,
        Provider.OPENROUTER.maximum, setOf(Capability.explain)),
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

/** Old clients receive the same local option JSON. A new or malformed route cannot
 * inherit the free server disclosure by claiming to support a familiar task. */
fun ModelOption.supports(task: String): Boolean {
    if (task !in readingTasks || task !in tasks || status != "ready" || service != "Ollama" ||
        !id.startsWith("local:") || id.length <= 6 || !InferencePath.SERVER.matches(destination, billing)) return false
    val request = Capability(IntelligenceTask.from(task) ?: return false)
    return InferencePath.SERVER.permits(request, Permission.SERVER_GRANT, Distribution.HOUSEHOLD, textOnly,
        tasks.mapNotNull { id -> IntelligenceTask.from(id)?.let { Capability(it) } }.toSet())
}

fun ModelOption.supportsDefault() = readingTasks.all { supports(it) }
