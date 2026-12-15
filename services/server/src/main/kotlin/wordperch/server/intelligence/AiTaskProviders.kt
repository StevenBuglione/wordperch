package wordperch.server.intelligence

import wordperch.plugin.api.ProviderDeclaration
import wordperch.server.providers.AccountRoute
import wordperch.server.providers.LocalChoice
import wordperch.server.providers.LocalReadingProvider
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskProvider

/**
 * Who answers a task, as Activity and the chat show it (#211): the provider's #202 branding, and a plain account line.
 * AI in the apps means the reader's own Claude, ChatGPT or OpenRouter account, so only those are named. A run on a
 * model this server runs itself names no provider: Activity and the answer line never offer or mention one.
 */
internal object AiTaskProviders {
    fun of(choice: LocalChoice): AiTaskProvider? = choice.account?.let { route ->
        of(route.connections.declaration, route.choiceId, choice.model, account(route.charge))
    }

    fun of(route: AccountRoute): AiTaskProvider {
        val declared = route.connections.declaration
        return of(declared, route.choiceId, route.model, account(route.charge))
    }

    /**
     * A free model shows as "Free · OpenRouter" (#211): the reader sees that it is free and may keep what it is sent
     * before they see which provider runs it. This label is the server's, so the wording can change in one place.
     */
    fun of(declared: ProviderDeclaration, id: String, model: String?, account: String?): AiTaskProvider {
        val free = model?.endsWith(":free") == true
        return AiTaskProvider(
            id = id,
            label = if (free) "Free · ${declared.label}" else declared.label,
            monogram = declared.branding?.monogram ?: declared.label.take(1).uppercase(),
            account = account,
            model = model,
            via = declared.branding?.via,
            free = free,
        )
    }

    /** Whom a choice sends to, by name, for "6 passages sent to Anthropic". */
    fun destination(choice: LocalChoice): String =
        choice.account?.connections?.declaration?.recipient?.let(::destination) ?: "your server"

    fun destination(recipient: String): String = when (recipient.lowercase()) {
        "anthropic" -> "Anthropic"
        "openai" -> "OpenAI"
        "openrouter" -> "OpenRouter"
        "local" -> "your server"
        else -> recipient.replaceFirstChar { it.uppercase() }
    }

    /** The thread preset a kind runs in (#211); null for background work. */
    fun mode(kind: AiTaskKind): String? = when (kind) {
        AiTaskKind.ASK -> "ask"
        AiTaskKind.EXPLAIN -> "explain"
        AiTaskKind.WORD -> "words"
        AiTaskKind.DESCRIBE -> "xray"
        AiTaskKind.RECAP -> "recap"
        AiTaskKind.QUIZ, AiTaskKind.COMPARE, AiTaskKind.STUDY_PROMPT -> "study"
        AiTaskKind.TALK -> "talk"
        else -> null
    }

    /** The plain account line: a plan's allowance, a metered key, or an account that costs the reader nothing. */
    fun account(charge: String) = when (charge) {
        "allowance" -> "your plan"
        "none" -> "your account"
        else -> "your key"
    }

    /** The kind of a task from the reading task it runs, and the study mode or comparison where there is one. */
    fun kind(task: String, compares: Boolean = false): AiTaskKind = when {
        compares -> AiTaskKind.COMPARE
        else -> when (task) {
            "ask" -> AiTaskKind.ASK
            "explain" -> AiTaskKind.EXPLAIN
            "recap" -> AiTaskKind.RECAP
            "quiz" -> AiTaskKind.QUIZ
            "word" -> AiTaskKind.WORD
            "xray" -> AiTaskKind.DESCRIBE
            "study_prompt" -> AiTaskKind.STUDY_PROMPT
            "chapter_summary" -> AiTaskKind.PREPARE_BOOKS
            else -> AiTaskKind.OTHER
        }
    }

    /** What a task is called when nothing more specific is known. */
    fun title(kind: AiTaskKind): String = when (kind) {
        AiTaskKind.ASK -> "Question"
        AiTaskKind.EXPLAIN -> "Explain"
        AiTaskKind.RECAP -> "Recap"
        AiTaskKind.QUIZ -> "Quiz"
        AiTaskKind.COMPARE -> "Compare with a second model"
        AiTaskKind.WORD -> "Word"
        AiTaskKind.DESCRIBE -> "Describe"
        AiTaskKind.TALK -> "Talk"
        AiTaskKind.PREPARE_BOOKS -> "Chapter summaries"
        AiTaskKind.HOME_EDITION -> "Home edition"
        AiTaskKind.STUDY_PROMPT -> "Study question"
        AiTaskKind.PREVIEW -> "Preview"
        AiTaskKind.OTHER -> "AI task"
    }
}
