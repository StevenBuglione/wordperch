package wordperch.ui.catalog

import wordperch.study.AiQueue
import wordperch.study.AiStep
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.ai.FixedAiActivity

/**
 * The Activity scenes' tasks (#211), as the design's second moment has them: one answer just finished, a recap still
 * being written on the free model, and an X-Ray waiting behind it. Synthetic questions about the fixture book only.
 */
internal fun aiActivityFixture(now: Long = System.currentTimeMillis()): List<AiTask> {
    val claude = AiTaskProvider("claude", "Claude", "C", "your Claude plan", "Opus 5.5")
    val free = AiTaskProvider("openrouter-free", "Free · OpenRouter", "O", "free · may keep text", "a free model", "OpenCode", free = true)
    fun ago(s: Int) = now - s * 1000L
    return listOf(
        AiTask("recap", AiTaskKind.RECAP, AiTaskStatus.RUNNING, title = "Recap before Chapter 8", book = "75", provider = free,
            steps = listOf(AiStep(AiStepKind.READING, "Reading Chapters 1 to 7", ago(21), ago(9)), AiStep(AiStepKind.WRITING, "Writing the recap", ago(9))),
            startedAt = ago(21), thread = "t-recap", cancellable = true),
        AiTask("jory", AiTaskKind.DESCRIBE, AiTaskStatus.QUEUED, title = "Jory", book = "75", provider = free,
            steps = listOf(AiStep(AiStepKind.WAITING, "Waiting for the free model", ago(6))), startedAt = ago(6), cancellable = true,
            mode = "xray", queue = AiQueue(1, "model_busy", "recap")),
        AiTask("key", AiTaskKind.ASK, AiTaskStatus.DONE, title = "Why Mara left her key", book = "75", provider = claude,
            startedAt = ago(40), finishedAt = ago(26), thread = "t-key"),
        AiTask("loyal", AiTaskKind.DESCRIBE, AiTaskStatus.DONE, title = "Who answers to whom", book = "75", provider = free,
            startedAt = ago(3600), finishedAt = ago(3408), thread = "t-loyal"),
        AiTask("harbour", AiTaskKind.ASK, AiTaskStatus.FAILED, title = "The harbour map", book = "75", provider = free,
            startedAt = ago(4000), finishedAt = ago(3970), problem = "openrouter_free_busy", thread = "t-harbour"),
        AiTask("private", AiTaskKind.ASK, AiTaskStatus.REFUSED, title = "A question about a private book", provider = claude,
            startedAt = ago(5000), finishedAt = ago(5000), problem = "intelligence_book_private", book = "75"),
    )
}

/** Connects the Activity fixture, with Open going nowhere but offered, as it will be once conversations exist. */
internal fun AppModel.withAiActivity(open: Boolean = false) {
    aiActivity = FixedAiActivity(aiActivityFixture())
    openAiThread = { }
    aiActivityOpen = open
}

/** The composer chip's accounts, as a reader with a Claude plan, a ChatGPT plan and the free route would see them. */
internal val chatModels = wordperch.study.AiModels(
    accounts = listOf(
        wordperch.study.AiModelAccount("claude", "anthropic", "Claude", "CL", "your plan", "Uses your Claude plan’s limits",
            "Sent to Anthropic under your plan’s settings", models = listOf(
                wordperch.study.AiModel("opus-5.5", "Opus 5.5", "Best for long, careful answers"),
                wordperch.study.AiModel("sonnet-5.5", "Sonnet 5.5", "Fast and thorough"),
                wordperch.study.AiModel("haiku-5.5", "Haiku 5.5", "Quickest"))),
        wordperch.study.AiModelAccount("chatgpt", "openai", "ChatGPT", "CG", "your plan", "Uses your ChatGPT plan’s limits",
            "Sent to OpenAI under your plan’s settings", models = listOf(
                wordperch.study.AiModel("gpt-5.5", "GPT-5.5", "Best for long answers"),
                wordperch.study.AiModel("gpt-5.5-mini", "GPT-5.5 mini", "Quicker"))),
        wordperch.study.AiModelAccount("openrouter-free", "openrouter", "Free · OpenRouter", "OR", null, "No cost. Answers one request at a time",
            "Free models may keep what’s sent", free = true, models = listOf(wordperch.study.AiModel("free", "Any free model"))),
    ),
    defaults = mapOf("ask" to wordperch.study.AiModelChoice("claude", "opus-5.5")),
)

/**
 * Two chats about the fixture book: one answered, one being written. Synthetic questions and answers only; the
 * answer's line comes from its task, as the server's would.
 */
internal fun AppModel.withChats(streaming: Boolean = false) {
    val now = System.currentTimeMillis()
    fun ago(s: Int) = now - s * 1000L
    val claude = AiTaskProvider("claude", "Claude", "C", "your Claude plan", "Opus 5.5")
    val keyThread = wordperch.study.AiThread("t-key", "Why Mara left her key", "ask", "75", "The River Gate",
        choice = wordperch.study.AiModelChoice("claude", "opus-5.5"), createdAt = ago(60), updatedAt = ago(26),
        preview = "Ask · Mara trusts Jory with the key because he kept the river gate.", liveTask = if (streaming) "live" else null)
    val book = wordperch.study.AiContext("book", "The River Gate · up to Chapter 7", "75", 7)
    val turns = buildList {
        add(wordperch.study.AiMessage("m1", "t-key", wordperch.study.AiRole.READER,
            listOf(wordperch.study.AiPart.Text("Why does Mara leave her key with Jory and not her brother?")), listOf(book), createdAt = ago(40)))
        add(wordperch.study.AiMessage("m2", "t-key", wordperch.study.AiRole.ASSISTANT, listOf(
            wordperch.study.AiPart.Text("Mara trusts Jory with the key because he has already kept the river gate for her once, " +
                "in Chapter 6, when nobody asked him to. Her brother is loyal too, but to the family's old rules, " +
                "and those rules would have him hand the key to their father."),
            wordperch.study.AiPart.Citation("Ch. 6 · The river gate", 6),
            wordperch.study.AiPart.Citation("Ch. 3 · The old rules", 3),
            wordperch.study.AiPart.FollowUps(listOf("Quiz me on Chapter 6", "Compare Jory and her brother")),
        ), task = "key", createdAt = ago(26)))
        if (streaming) add(wordperch.study.AiMessage("m3", "t-key", wordperch.study.AiRole.READER,
            listOf(wordperch.study.AiPart.Text("Does Jory know what the key opens?")), createdAt = ago(5)))
    }
    val tasks = buildList {
        add(AiTask("key", AiTaskKind.ASK, AiTaskStatus.DONE, title = "Why Mara left her key", book = "75", provider = claude,
            startedAt = ago(40), finishedAt = ago(26), thread = "t-key", mode = "ask", summary = "Read 6 passages and 3 notes",
            sent = wordperch.study.AiSent(passages = 6, notes = 3, destination = "Anthropic")))
        if (streaming) add(AiTask("live", AiTaskKind.ASK, AiTaskStatus.RUNNING, title = "Does Jory know what the key opens", book = "75",
            provider = claude, thread = "t-key", mode = "ask", startedAt = ago(4), cancellable = true, steps = listOf(
                AiStep(AiStepKind.FINDING, "Found the passage and 2 earlier mentions", ago(4), ago(3)),
                AiStep(AiStepKind.SENDING, "Sent 3 passages to Opus 5.5", ago(3), ago(2)),
                AiStep(AiStepKind.WRITING, "Writing the answer", ago(2)))))
    }
    val day = 86_400_000L
    fun thread(id: String, title: String, mode: String, at: Long, preview: String?, pinned: Boolean = false, live: String? = null) =
        wordperch.study.AiThread(id, title, mode, "75", "The River Gate", pinned = pinned, createdAt = at, updatedAt = at, preview = preview, liveTask = live)
    // Other chats for the list: one pinned, one being written by the free model, and older ones.
    val others = listOf(
        thread("t-whom", "Who answers to whom", "xray", ago(3 * 86_400), "X-Ray · Jory answers to the harbour master, not to Mara’s family.", pinned = true),
        thread("t-recap", "Recap before Chapter 8", "recap", ago(30), null, live = "recap"),
        thread("t-word", "“Tideward”", "words", ago(90 * 60), "Words · Toward the incoming tide; in the harbour, the side boats wait on."),
        thread("t-gate", "What the river gate stands for", "ask", now - day - 3_600_000, "Ask · Trust kept without being asked for."),
        thread("t-map", "The harbour map", "explain", now - 9 * day, "Explain · The map marks the tide lines Mara learned as a child."),
    )
    aiActivity = FixedAiActivity(tasks + AiTask("recap", AiTaskKind.RECAP, AiTaskStatus.RUNNING, title = "Recap before Chapter 8", book = "75",
        provider = AiTaskProvider("openrouter-free", "Free · OpenRouter", "O", null, null, free = true), thread = "t-recap", mode = "recap",
        startedAt = ago(30), cancellable = true), texts = mapOf("live" to "Not yet. In Chapter 7 Jory only knows the key matters to Mara; " +
        "he has never seen the door it opens"))
    // A new chat in the Playground is answered at once with a fixed, synthetic answer.
    val canned = wordperch.ui.screens.ai.AiResponder { thread, _, _, _ ->
        if (thread.mode == "explain") listOf(
            wordperch.study.AiPart.Text("Mara is counting the tide lines on the map the way her mother taught her: " +
                "each line is an hour the harbour stays open. She knows exactly how long Jory has to reach the gate."),
            wordperch.study.AiPart.Citation("Ch. 2 · Her mother’s lessons", 2),
            wordperch.study.AiPart.FollowUps(listOf("Why does the gate close?", "Who else reads the map?")))
        else listOf(wordperch.study.AiPart.Text("Jory hasn’t been told yet; up to Chapter 7 he only guesses."))
    }
    aiChats = wordperch.ui.screens.ai.MemoryAiChats(chatModels, canned,
        mapOf(keyThread to turns) + others.associateWith { emptyList() })
}
