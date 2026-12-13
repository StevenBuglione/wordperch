package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.DisplayNote
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Loaded
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.study.AnswerBlock
import wordperch.ui.screens.study.AnswerFacts
import wordperch.ui.screens.study.CompareEvidence
import wordperch.ui.screens.study.EvidenceTrail
import wordperch.ui.screens.study.LocalSavedParagraphs
import wordperch.ui.screens.study.PracticeAnswer
import wordperch.ui.screens.study.Sources
import wordperch.ui.screens.study.StudyDraft
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.answerLayout

internal const val passageQuestion = "Explain the first passage in plain language. Why does it matter?"

@Composable
internal fun NoteExplanation(model: AppModel, note: DisplayNote, result: Loaded<AskAnswer>, refresh: () -> Unit) {
    val book = note.bookId ?: return
    val c = wp.colors
    val k = if (wp.isTv) 1.5f else 1f
    val read = { m: AskMoment -> model.open(Route.Reader(book, note.bookTitle, "${m.href}#${m.start}")) }
    when (val state = result.state) {
        Load.Loading -> {
            WpText("Reading your passage…", 18f * k, c.text2)
            Skeletons(2)
        }
        is Load.Failed -> Failed(model, state, result.retry, Modifier.fillMaxWidth())
        is Load.Ready -> {
            val a = state.value
            if (a.empty != null || a.components.isEmpty()) {
                WpText(a.empty ?: "This server doesn’t support passage explanations yet.", 18f * k, c.text2, lineHeight = 1.45f)
                passageOf(model, note)?.let { WpButton("Read passage", it, icon = WpIcons.bookOpen, compact = true) }
                return
            }
            val layout = remember(a) { answerLayout(a) }
            for (block in layout) when (block) {
                AnswerBlock.Summary -> {
                    WpText(if (a.written) "In plain language" else "In the author’s words", 25f * k, c.text1,
                        Modifier.semantics { heading() }, book = true, weight = FontWeight.SemiBold)
                    if (a.written) AnswerFacts(a)
                    else WpText("Only the source passage is available for this note.", 16f * k, c.text2)
                    if (!model.isTv && a.written) {
                        val front = note.headline.takeIf { it.endsWith("?") && it.length <= 300 }
                            ?: "What does this passage mean?\n“${note.quote.orEmpty().take(150).trim('“', '”')}”"
                        SaveStudyCard(model, book, a, front, refresh)
                    }
                }
                AnswerBlock.Compare -> CompareEvidence(a, read)
                AnswerBlock.Trail, AnswerBlock.Sources -> if (a.moments.isNotEmpty()) EvidenceTrail(a, latest = true, read = read)
                AnswerBlock.Practice -> PracticeAnswer(a)
                AnswerBlock.Recall -> Unit
            }
            Sources(a)
            a.followUps.firstOrNull()?.let { next ->
                WpButton(next, { model.ask(next, book, note.bookTitle) }, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
    }
}

/** Saving is an explicit native action. The model has no write tool and cannot choose the book. */
@Composable
internal fun SaveStudyCard(model: AppModel, book: String, a: AskAnswer, prompt: String, refresh: () -> Unit = {}) {
    if (model.isTv || model.session !is Session.Reader) return
    val m = a.moments.lastOrNull() ?: return
    val answer = (listOfNotNull(a.because) + a.facts).distinct().joinToString(" ").ifBlank { return }
    val body = StudyDraft(StudyForm.Card, prompt, answer).body
    val scope = rememberCoroutineScope()
    var working by remember(a) { mutableStateOf(false) }
    var saved by remember(a) { mutableStateOf(false) }
    val id = remember(book, a) { operationUuid() }
    WpButton(when { saved -> "Flashcard saved"; working -> "Saving…"; else -> "Make flashcard" }, {
        if (working || saved) return@WpButton
        working = true
        scope.launch {
            try {
                checkNotNull(model.client).addNote(book, ReaderNoteInput(m.href, m.start, m.end,
                    m.quote.removeSuffix("…"), body, chapter = m.chapter, id = id))
                saved = true
                refresh()
            } catch (e: CancellationException) { throw e }
            catch (e: Throwable) { model.notice = failure(e).message }
            finally { working = false }
        }
    }, kind = ButtonKind.SECONDARY, icon = if (saved) WpIcons.check else WpIcons.plus, compact = true, enabled = !saved && !working)
}

@Composable
internal fun NotePractice(note: DisplayNote) {
    val (prompt, answer) = remember(note) { recallPrompt(note) }
    var reveal by remember(note) { mutableStateOf(false) }
    val k = if (wp.isTv) 1.55f else 1f
    val c = wp.colors
    WpText(if (prompt.contains("_____")) "Fill in the missing word" else "From memory", 16f * k, c.text2, weight = FontWeight.SemiBold)
    WpText(prompt, 25f * k, c.text1, Modifier.semantics { heading() }, book = true, lineHeight = 1.32f)
    if (reveal) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(c.fill1).padding(18.dp)) {
        WpText(answer, 21f * k, c.text1, book = true, lineHeight = 1.42f)
    }
    WpButton(if (reveal) "Try again" else "Reveal answer", { reveal = !reveal },
        icon = if (reveal) WpIcons.refreshCw else WpIcons.eye, compact = true)
}

/** WordPerch chooses the action, and the server recovers the approved answer and its citation. */
@Composable
internal fun SaveParagraphButton(
    model: AppModel, book: String, input: wordperch.study.StudySave, label: String, refresh: () -> Unit,
) {
    val api = model.client ?: return
    val scope = rememberCoroutineScope()
    var working by remember(input) { mutableStateOf(false) }
    val kept = LocalSavedParagraphs.current
    val saved = input in kept
    val card = input.format == "card"
    val text = when {
        working -> "Saving…"
        saved -> if (card) "Flashcard saved" else "Saved to Notes"
        else -> label
    }
    WpButton(text, {
        if (working || saved) return@WpButton
        working = true
        scope.launch {
            try {
                api.saveParagraph(book, input, model.isTv)
                kept.add(input)
                refresh()
            } catch (e: CancellationException) { throw e }
            catch (e: Exception) {
                model.notice = when ((e as? wordperch.client.ApiException)?.code) {
                    "intelligence_conflict" -> "This result has expired or changed. Reopen the passage to save a new answer."
                    "provider_grant_required" -> "This model is no longer available. Your existing notes are safe."
                    else -> failure(e).message
                }
            } finally { working = false }
        }
    }, kind = ButtonKind.SECONDARY, icon = if (saved) WpIcons.check else if (card) WpIcons.plus else WpIcons.notebookPen,
        compact = true, enabled = !saved && !working)
}
