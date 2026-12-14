package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import wordperch.study.AiModelAccount
import wordperch.study.AiModel
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiSent
import wordperch.study.AiStep
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.study.AiThread
import wordperch.ui.screens.ai.AiResponder
import wordperch.ui.screens.ai.MemoryAiChats
import wordperch.ui.screens.ai.answerLine
import wordperch.ui.screens.ai.bookScope
import wordperch.ui.screens.ai.chipLabel
import wordperch.ui.screens.ai.grouped
import wordperch.ui.screens.ai.line
import wordperch.ui.screens.ai.ordered
import wordperch.ui.screens.ai.stepsLine
import wordperch.ui.screens.ai.titleFrom
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class ChatTextTest {
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private val models = AiModels(
        listOf(
            AiModelAccount("claude", "anthropic", "Claude", "C", "your plan", "Uses your plan’s limits", "Sent to Anthropic",
                models = listOf(AiModel("opus", "Opus 5.5"), AiModel("sonnet", "Sonnet 5.5"))),
            AiModelAccount("free", "openrouter", "Free · OpenRouter", "O", null, "No cost", "Free models may keep what’s sent",
                free = true, models = listOf(AiModel("any", "Any free model"))),
        ),
        defaults = mapOf("ask" to AiModelChoice("claude", "opus")),
    )
    private val claude = AiTaskProvider("claude", "Claude", "C", "your Claude plan", "Opus 5.5")
    private val free = AiTaskProvider("free", "Free · OpenRouter", "O", "free", "a free model", free = true)

    @Test fun theChipNamesTheAccountAndModelAndTheFreeRouteAlone() {
        assertEquals("Claude · Sonnet 5.5", models.chipLabel(AiModelChoice("claude", "sonnet")))
        assertEquals("Free · OpenRouter", models.chipLabel(AiModelChoice("free", "any")))
        // Nothing chosen yet: the first account's first model.
        assertEquals("Claude · Opus 5.5", models.chipLabel(null))
        assertEquals("Choose a model", AiModels(emptyList()).chipLabel(null))
    }

    @Test fun theAnswerLineSaysWhatWentWhere() {
        assertEquals("6 passages and 3 notes sent to Anthropic", AiSent(6, 3, "Anthropic").line())
        assertEquals("1 passage sent to OpenRouter", AiSent(1, 0, "OpenRouter").line())
        assertEquals("Your question sent to OpenAI", AiSent(0, 0, "OpenAI").line())
        // The TV's one-line form counts passages and notes together; one kind alone is already short.
        assertEquals("9 items sent to Anthropic", AiSent(6, 3, "Anthropic").line(short = true))
        assertEquals("6 passages sent to Anthropic", AiSent(6, 0, "Anthropic").line(short = true))
        val done = AiTask("a", AiTaskKind.ASK, AiTaskStatus.DONE, title = "a", provider = claude, startedAt = 0, finishedAt = 14_000,
            sent = AiSent(6, 0, "Anthropic"))
        assertEquals("Opus 5.5 · your Claude plan · 14 s · 6 passages sent to Anthropic", done.answerLine())
        // The free route names no account and no particular model.
        assertEquals("free model · 3 s · 2 passages sent to OpenRouter",
            done.copy(provider = free, finishedAt = 3_000, sent = AiSent(2, 0, "OpenRouter")).answerLine())
    }

    @Test fun theAnswerLineOutlivesItsTask() {
        val m = wordperch.study.AiMessage("m", "t", AiRole.ASSISTANT, provider = claude, sent = AiSent(6, 3, "Anthropic"),
            elapsedMs = 14_000, createdAt = 0)
        assertEquals("Opus 5.5 · your Claude plan · 14 s · 6 passages and 3 notes sent to Anthropic", m.answerLine(task = null))
        assertEquals("Opus 5.5 · your Claude plan · 14 s · 9 items sent to Anthropic", m.answerLine(task = null, short = true))
    }

    @Test fun theStepsLineShowsTheStepUnderWayThenTheSummary() {
        val running = AiTask("a", AiTaskKind.ASK, AiTaskStatus.RUNNING, title = "a", provider = claude, startedAt = 0, steps = listOf(
            AiStep(AiStepKind.FINDING, "Found 3 passages", 0, 1_000), AiStep(AiStepKind.WRITING, "Writing the answer", 1_000)))
        assertEquals("Writing the answer · 0:04", running.stepsLine(4_000))
        val done = running.copy(status = AiTaskStatus.DONE, finishedAt = 14_000, summary = "Read 6 passages and 3 notes")
        assertEquals("Read 6 passages and 3 notes · 14 s", done.stepsLine(20_000))
        val waiting = running.copy(status = AiTaskStatus.QUEUED, provider = free, queue = wordperch.study.AiQueue(2, "model_busy"))
        assertEquals("Waiting for the free model, 2 ahead", waiting.stepsLine(0))
        assertNull(running.copy(status = AiTaskStatus.FAILED, finishedAt = 2_000).stepsLine(3_000))
    }

    @Test fun theBookChipSaysHowFarTheAnswerMayRead() {
        assertEquals("The River Gate · up to Chapter 7", bookScope("The River Gate", 7, tv = false))
        assertEquals("The River Gate · up to Ch. 7", bookScope("The River Gate", 7, tv = true))
        assertEquals("The River Gate", bookScope("The River Gate", null, tv = false))
    }

    @Test fun aThreadIsTitledFromItsFirstQuestion() {
        assertEquals("Why does Mara leave her key", titleFrom("why does Mara leave her key?"))
        assertEquals("Why does Mara leave her key…", titleFrom("Why does Mara leave her key with Jory and not her brother?"))
        assertEquals("New chat", titleFrom("  "))
    }

    @Test fun chatsListPinnedFirstThenNewestByDay() {
        val day = 86_400_000L
        val now = 10 * day + 3_600_000
        fun t(id: String, at: Long, pinned: Boolean = false) = AiThread(id, id, "ask", pinned = pinned, createdAt = at, updatedAt = at)
        val groups = listOf(t("old", now - 9 * day), t("today", now - 60_000), t("pin", now - 3 * day, pinned = true),
            t("yday", now - day), t("gone", now).copy(archived = true)).ordered().grouped(now)
        assertEquals(listOf("Pinned" to listOf("pin"), "Today" to listOf("today"), "Yesterday" to listOf("yday"), "Earlier" to listOf("old")),
            groups.map { (k, v) -> k to v.map { it.id } })
    }

    @Test fun memoryChatsKeepTurnsTitleTheThreadAndRememberTheModel() = runTest {
        var clock = 1_000L
        var n = 0
        val chats = MemoryAiChats(models, AiResponder { _, history, q, _ ->
            listOf(AiPart.Text("Because he kept the gate. ${history.size} before ${(q.parts.first() as AiPart.Text).text}."))
        }, now = { clock++ }, newId = { "id${n++}" })
        val t = chats.create("ask", "75", "The River Gate")
        assertEquals(AiModelChoice("claude", "opus"), t.choice)
        chats.send(t.id, "Why does Mara leave her key?")
        val first = chats.threads.value.single()
        assertEquals("Why does Mara leave her key", first.title)
        assertEquals("Ask · Because he kept the gate.", first.preview)
        assertNull(first.liveTask)
        assertEquals(listOf(AiRole.READER, AiRole.ASSISTANT), chats.messages(t.id).value.map { it.role })
        chats.send(t.id, "And her brother?", choice = AiModelChoice("free", "any"))
        assertEquals("Why does Mara leave her key", chats.threads.value.single().title)
        assertEquals(AiModelChoice("free", "any"), chats.threads.value.single().choice)
        // The choice becomes the default for new chats of the same kind.
        assertEquals(AiModelChoice("free", "any"), chats.models.value.defaults["ask"])
        chats.pin(t.id, true)
        assertEquals(true, chats.threads.value.single().pinned)
        chats.delete(t.id)
        assertEquals(emptyList(), chats.threads.value)
    }

    @Test fun aFailedAnswerStillLeavesItsTurnAndEndsTheLiveTask() = runTest {
        val chats = MemoryAiChats(models, AiResponder { _, _, _, _ -> error("offline") })
        val t = chats.create("ask", null, null)
        val answer = chats.send(t.id, "Who is Jory?")
        assertEquals(emptyList(), answer.parts)
        assertNull(chats.threads.value.single().liveTask)
    }
}
