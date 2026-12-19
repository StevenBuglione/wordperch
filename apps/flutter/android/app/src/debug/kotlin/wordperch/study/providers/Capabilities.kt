package wordperch.study.providers

import wordperch.study.ModelOption
import wordperch.study.readingTasks

enum class IntelligenceTask(val id: String) {
    EXPLAIN("explain"), ASK("ask"), RECAP("recap"), QUIZ("quiz"), XRAY("xray"), WORD("word"),
    STUDY_PROMPT("study_prompt"), CHAPTER_SUMMARY("chapter_summary"), CONVERSATION("conversation");

    companion object {
        fun from(id: String) = entries.firstOrNull { it.id == id }
    }
}

enum class ReadingAction { BOOKMARK }
enum class Distribution { HOUSEHOLD, PERSONAL_PREVIEW, VOICE_PREVIEW, FIXTURE }
enum class Permission {
    SERVER_GRANT, PAIRED_PRACTICE, CHATGPT_PLAN, REVIEWED_KEY, CODEX_SESSION, OFFLINE_SAMPLE, CLAUDE_SIGN_IN, READER_KEY,
    CHATGPT_OPERATOR,
}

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

enum class Harness {
    CLAUDE_CODE, CODEX, ANTIGRAVITY, OPENCODE;

    fun carries(provider: Provider, permission: Permission): Boolean = when (this) {
        CLAUDE_CODE -> provider == Provider.CLAUDE && permission == Permission.CLAUDE_SIGN_IN
        CODEX -> provider == Provider.CHATGPT && (permission == Permission.CHATGPT_OPERATOR || permission == Permission.CODEX_SESSION)
        ANTIGRAVITY -> false
        OPENCODE -> provider == Provider.OPENROUTER && permission == Permission.READER_KEY
    }
}

enum class InferencePath(
    val destination: String,
    val payer: String,
    val permission: Permission,
    val distribution: Distribution,
    private val maximum: Modalities,
    private val qualified: Set<Capability>,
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
    CLAUDE("anthropic", "claude-plan", Permission.CLAUDE_SIGN_IN, Distribution.HOUSEHOLD,
        textOnly, setOf(Capability.explain), Harness.CLAUDE_CODE),
    ROUTER("openrouter", "personal-credits", Permission.REVIEWED_KEY, Distribution.FIXTURE,
        Provider.OPENROUTER.maximum, setOf(Capability.explain)),
    ROUTER_KEY("openrouter", "personal-credits", Permission.READER_KEY, Distribution.HOUSEHOLD, textOnly,
        setOf(IntelligenceTask.EXPLAIN, IntelligenceTask.ASK, IntelligenceTask.QUIZ, IntelligenceTask.RECAP,
            IntelligenceTask.XRAY, IntelligenceTask.WORD).map { Capability(it) }.toSet(), Harness.OPENCODE),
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

fun ModelOption.supports(task: String): Boolean = supportsServer(task) || supportsAccount(task)

fun ModelOption.supportsServer(task: String): Boolean {
    if (task !in readingTasks || task !in tasks || status != "ready" || service != "Ollama" ||
        !id.startsWith("local:") || id.length <= 6 || !InferencePath.SERVER.matches(destination, billing)) return false
    val request = Capability(IntelligenceTask.from(task) ?: return false)
    return InferencePath.SERVER.permits(request, Permission.SERVER_GRANT, Distribution.HOUSEHOLD, textOnly,
        tasks.mapNotNull { id -> IntelligenceTask.from(id)?.let { Capability(it) } }.toSet())
}

fun ModelOption.supportsDefault() = readingTasks.all { supportsServer(it) }

private val accountPaths get() = listOf(InferencePath.ROUTER_KEY to Permission.READER_KEY,
    InferencePath.CODEX_PLAN to Permission.CHATGPT_OPERATOR)

fun ModelOption.supportsAccount(task: String): Boolean {
    if (task !in readingTasks || task !in tasks || status != "ready" || !id.startsWith("account:") || id.length <= 8) return false
    val request = Capability(IntelligenceTask.from(task) ?: return false)
    return accountPaths.any { (path, permission) ->
        path.matches(destination, billing) && path.permits(request, permission, Distribution.HOUSEHOLD, textOnly,
            tasks.mapNotNull { id -> IntelligenceTask.from(id)?.let { Capability(it) } }.toSet())
    }
}
