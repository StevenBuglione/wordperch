package wordperch.ui.screens.study

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.missingStudyRoute
import wordperch.study.*
import wordperch.client.PersonalModel
import wordperch.ui.kit.*
import wordperch.ui.screens.KeepAwake
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.notebook.HighlightReview
import wordperch.ui.screens.notebook.SaveParagraphButton
import wordperch.ui.screens.notebook.SaveStudyCard
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.rememberCover
import wordperch.ui.screens.settings.ModelPicker
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.study_about_answer
import wordperch.ui.screens.resources.study_ahead_message
import wordperch.ui.screens.resources.study_card_passage_prompt
import wordperch.ui.screens.resources.study_card_passage_title
import wordperch.ui.screens.resources.study_ch_short
import wordperch.ui.screens.resources.study_chapter
import wordperch.ui.screens.resources.study_chapters_range
import wordperch.ui.screens.resources.study_checking_answer
import wordperch.ui.screens.resources.study_continue
import wordperch.ui.screens.resources.study_continue_reading
import wordperch.ui.screens.resources.study_count_to_place
import wordperch.ui.screens.resources.study_depth_deep
import wordperch.ui.screens.resources.study_depth_quick
import wordperch.ui.screens.resources.study_depth_standard
import wordperch.ui.screens.resources.study_error_confirmation
import wordperch.ui.screens.resources.study_error_conflict
import wordperch.ui.screens.resources.study_error_grant
import wordperch.ui.screens.resources.study_error_unchecked
import wordperch.ui.screens.resources.study_explore_question
import wordperch.ui.screens.resources.study_finding_place
import wordperch.ui.screens.resources.study_from_your_reading
import wordperch.ui.screens.resources.study_history_failed
import wordperch.ui.screens.resources.study_lens_analogy
import wordperch.ui.screens.resources.study_lens_context
import wordperch.ui.screens.resources.study_lens_meaning
import wordperch.ui.screens.resources.study_lens_people
import wordperch.ui.screens.resources.study_lens_reason
import wordperch.ui.screens.resources.study_lens_simple
import wordperch.ui.screens.resources.study_lens_terms
import wordperch.ui.screens.resources.study_make_flashcard
import wordperch.ui.screens.resources.study_more_to_read
import wordperch.ui.screens.resources.study_n_of_m
import wordperch.ui.screens.resources.study_new_quiz
import wordperch.ui.screens.resources.study_passages
import wordperch.ui.screens.resources.study_withheld
import wordperch.ui.screens.resources.study_preparing_ai
import wordperch.ui.screens.resources.study_preparing_questions
import wordperch.ui.screens.resources.study_previously_in
import wordperch.ui.screens.resources.study_recap_scope_since
import wordperch.ui.screens.resources.study_progress_local
import wordperch.ui.screens.resources.study_progress_ollama
import wordperch.ui.screens.resources.study_quiz_gone
import wordperch.ui.screens.resources.study_quiz_me
import wordperch.ui.screens.resources.study_quiz_unavailable
import wordperch.ui.screens.resources.study_read_ahead
import wordperch.ui.screens.resources.study_read_passage_in_chapter
import wordperch.ui.screens.resources.study_reading_passage
import wordperch.ui.screens.resources.study_restore_review
import wordperch.ui.screens.resources.study_resume_progress
import wordperch.ui.screens.resources.study_resume_title
import wordperch.ui.screens.resources.study_review_paused
import wordperch.ui.screens.resources.study_save_explanation
import wordperch.ui.screens.resources.study_save_moment
import wordperch.ui.screens.resources.study_status_ai_explanation
import wordperch.ui.screens.resources.study_status_ai_recap
import wordperch.ui.screens.resources.study_status_detail
import wordperch.ui.screens.resources.study_status_source
import wordperch.ui.screens.resources.study_stop
import wordperch.ui.screens.resources.study_stop_description
import wordperch.ui.screens.resources.study_test_myself
import wordperch.ui.screens.resources.study_think_about
import wordperch.ui.screens.resources.study_through_chapter
import wordperch.ui.screens.resources.study_unable_finish
import wordperch.ui.screens.resources.study_unavailable_expired
import wordperch.ui.screens.resources.study_unavailable_outage
import wordperch.ui.screens.resources.study_updating
import wordperch.ui.screens.resources.study_use_passages
import wordperch.ui.screens.resources.study_your_reading
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.study_route_model
import wordperch.ui.screens.resources.study_route_explain_with
import wordperch.ui.screens.resources.study_route_uses_plan
import wordperch.ui.screens.resources.study_route_account

internal fun resumeQuiz() = StudyRequest("quiz", choice = "source", resumeOnly = true)

internal fun studyIntent(question: String?): StudyRequest? {
    val q = question?.trim()?.lowercase() ?: return null
    if (q == wordperch.ui.screens.library.CatchUpAsk.RESUME.lowercase()) return resumeQuiz()
    val chapter = Regex("""\bchapter\s+(\d{1,5})\b""").find(q)?.groupValues?.get(1)?.toIntOrNull()
    return when {
        Regex("""^(?:please )?(?:quiz me|test me|quick quiz|give me a quiz|quiz on|quiz$)\b""").containsMatchIn(q) ->
            StudyRequest("quiz", chapter, count = when {
                chapter != null -> 3
                "ten " in q || "10 " in q -> 10
                "three " in q || "3 " in q -> 3
                else -> 5
            })
        Regex("""^(?:(?:please )?(?:catch me up|recap|summari[sz]e (?:chapter|the book|what i)|give me a (?:two-minute |quick |deep )?recap))\b""").containsMatchIn(q) ->
            StudyRequest("recap", chapter, depth = when { "quick" in q -> "quick"; "deep" in q -> "deep"; else -> "standard" })
        else -> null
    }
}

internal fun StudySource.moment() = AskMoment(chapter, tr(Res.string.study_chapter, chapter), quote, href, start, end)

/**
 * The study components a result shows and reads aloud one at a time. With [EvidenceKind] and "Question" they
 * cover the whole component catalog, so no approved component is dropped without a spoken equivalent (#64).
 */
internal val STORY_KINDS = setOf("Recap", "Detail", "Meaning", "Evidence", "Definition", "Reasoning", "TurningPoint", "Motivation", "Context", "Analogy") // i18n-ignore: component kinds the code matches

/** What each of a result's [STORY_KINDS] says aloud, as plain text: a detail reads its whole passage. */
internal fun StudyPage.storyLines(): List<String> = blocks.filter { it.kind in STORY_KINDS }
    .map { if (it.kind == "Detail") sources[it.sources.first()].quote else it.text }

@Composable
internal fun StudyMotion(model: AppModel, identity: Any, content: @Composable () -> Unit) {
    val still = model.reduceMotion
    val entry = remember(identity, still) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(entry) { if (!still) entry.animateTo(1f, tween(Motion.STANDARD)) }
    Box(Modifier.fillMaxWidth().graphicsLayer {
        alpha = entry.value
        translationY = (1f - entry.value) * 9.dp.toPx()
    }) { content() }
}

@Composable
internal fun StudySurface(
    model: AppModel, book: AskBook, initial: StudyRequest, refresh: () -> Unit = {},
    resetScroll: () -> Unit = {}, ask: ((String) -> Unit)? = null, restored: StudyReturn? = null,
    revision: Int? = null, legacy: @Composable () -> Unit,
) {
    val api = model.client ?: return
    var request by remember(api, book.id, initial) { mutableStateOf(restored?.request ?: initial) }
    var attempt by remember(api, book.id, initial) { mutableIntStateOf(0) }
    var returning by remember(api, book.id, initial) { mutableStateOf(restored) }
    var parent by remember(api, book.id, initial) { mutableStateOf(restored?.parent) }
    val previous = returning
    var plan by remember(api, book.id, request, attempt) { mutableStateOf<PreparedStudy?>(null) }
    var unavailable by remember(api, book.id, request, attempt) { mutableStateOf<String?>(null) }
    var checkAgain by remember(api, book.id, request, attempt) { mutableStateOf(false) }
    var result by remember(api, book.id, request, attempt) { mutableStateOf<StudyPage?>(null) }
    var failed by remember(api, book.id, request, attempt) { mutableStateOf(false) }
    var oldServer by remember(api) { mutableStateOf(false) }
    // A recap starts with the reader's own choices (#61): nothing is prepared or sent until they choose Recap.
    var setup by remember(api, book.id, initial) { mutableStateOf(restored == null && initial.needsRecapSetup()) }
    if (setup) return RecapSetup(model, book, initial) { chosen ->
        request = chosen
        setup = false
    }
    val c = wp.colors
    val tv = wp.isTv
    val scale = if (tv) 1.55f else 1f
    fun change(next: StudyRequest) {
        returning = null
        if (next.mode != "quiz") parent = null
        request = next
        attempt++
        resetScroll()
    }
    val actionId = remember(api, book.id, request, attempt) { previous?.plan?.operationId ?: operationUuid() }
    LaunchedEffect(api, book.id, request, attempt) {
        if (previous != null) {
            try {
                check(previous.book == book.id && previous.origin.noteId == initial.noteId &&
                    previous.origin.mode == initial.mode && previous.revision == revision)
                val restoredPage = api.restoreStudy(book.id, previous.plan, model.isTv, previous.quizSession)
                if (request.mode == "quiz") check(previous.cursor in restoredPage.results.indices ||
                    previous.cursor == restoredPage.questions.size && previous.cursor == restoredPage.results.size)
                result = restoredPage
                plan = previous.plan
            } catch (e: CancellationException) { throw e }
            catch (e: Exception) {
                checkAgain = e.temporaryStudyOutage()
                unavailable = if (checkAgain) tr(Res.string.study_unavailable_outage)
                    else tr(Res.string.study_unavailable_expired)
                failed = true
            }
            return@LaunchedEffect
        }
        try {
            result = api.study(book.id, request.copy(operationId = actionId), model.isTv,
                onPrepared = { plan = it }) { result = it }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            if (request.resumeOnly && e is wordperch.client.ApiException &&
                (e.missingStudyRoute() || e.code in setOf("intelligence_conflict", "invalid_question"))) {
                unavailable = tr(Res.string.study_quiz_gone)
                failed = true
            } else if (e is wordperch.client.ApiException && e.missingStudyRoute()) oldServer = true
            else {
                unavailable = when ((e as? wordperch.client.ApiException)?.code) {
                    "provider_grant_required" -> tr(Res.string.study_error_grant)
                    "intelligence_confirmation_required" -> tr(Res.string.study_error_confirmation)
                    "intelligence_conflict" -> tr(Res.string.study_error_conflict)
                    "study_unchecked" -> tr(Res.string.study_error_unchecked)
                    "intelligence_limit_daily", "intelligence_limit_monthly", "intelligence_limit_spend", "remote_provider_consent_required" -> wordperch.ui.screens.settings.limitMessage((e as wordperch.client.ApiException).code)
                    else -> wordperch.ui.screens.settings.accountMessage((e as? wordperch.client.ApiException)?.code)
                }
                failed = true
            }
        }
    }
    if (oldServer) return legacy()
    val page = result
    val note = initial.noteId != null
    if (failed || page?.message != null) {
        val ahead = page?.mode == "catchUp"
        val scope = rememberCoroutineScope()
        val focus = remember { FocusRequester() }
        var counting by remember { mutableStateOf(false) }
        var problem by remember { mutableStateOf(false) }
        val ended = request.resumeOnly && unavailable != null && previous == null
        val needsChoice = previous != null || unavailable != null && request.choice != "source"
        val retry = failed || page?.mode == "error" || page?.mode == "progress"
        StudyBand(model, book, Modifier.widthIn(max = if (tv) 1120.dp else 680.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                val width = if (tv) 108.dp else 64.dp
                WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 8.dp) { CoverArt(model, book.id) }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(book.title, 16f * scale, c.text2, maxLines = 2)
                    val title = when {
                        ended -> stringResource(Res.string.study_quiz_unavailable)
                        retry -> stringResource(Res.string.study_review_paused)
                        ahead -> stringResource(Res.string.study_read_ahead)
                        else -> stringResource(Res.string.study_more_to_read)
                    }
                    WpText(title, 26f * scale, c.text1, Modifier.semantics { heading() }, book = true)
                }
            }
            val message = when {
                unavailable != null -> unavailable.orEmpty()
                problem -> stringResource(Res.string.study_history_failed)
                ahead -> stringResource(Res.string.study_ahead_message)
                else -> page?.message ?: stringResource(Res.string.study_unable_finish)
            }
            WpText(message, 17f * scale, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val action = when {
                    ended -> stringResource(Res.string.common_done)
                    checkAgain -> stringResource(Res.string.study_restore_review)
                    needsChoice -> stringResource(Res.string.study_use_passages)
                    retry -> stringResource(Res.string.common_try_again)
                    else -> stringResource(Res.string.study_continue_reading)
                }
                WpButton(action, {
                    when {
                        ended -> model.back()
                        checkAgain -> attempt++ // Keep returning, so this can only call restoreStudy.
                        needsChoice -> change(request.copy(choice = "source", restart = false))
                        retry -> attempt++
                        model.askPane != null -> model.askPane = null
                        else -> model.open(Route.Reader(book.id, book.title))
                    }
                }, Modifier.focusRequester(focus), compact = !tv)
                if (retry && !needsChoice && request.choice != "source") WpButton(stringResource(Res.string.study_use_passages), {
                    change(request.copy(choice = "source"))
                }, kind = ButtonKind.SECONDARY, compact = !tv)
                if (ahead) WpButton(if (counting) stringResource(Res.string.study_updating) else stringResource(Res.string.study_count_to_place), {
                    if (!counting) {
                        counting = true
                        scope.launch {
                            try {
                                api.countReadToPlace(book.id, tv)
                                attempt++
                            } catch (e: CancellationException) { throw e }
                            catch (_: Exception) { problem = true }
                            finally { counting = false }
                        }
                    }
                }, kind = ButtonKind.SECONDARY, enabled = !counting, compact = !tv)
            }
        }
        LaunchedEffect(Unit) { if (tv) focus.requestFocus() }
        return
    }
    if (page == null || page.preparing && request.mode == "quiz") {
        StudyBand(model, book, Modifier.widthIn(max = if (tv) 1120.dp else 680.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                val width = if (tv) 98.dp else if (LocalShortPhone.current) 42.dp else 58.dp
                WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 7.dp) { CoverArt(model, book.id) }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    val scope = request.chapter?.let { stringResource(Res.string.study_chapter, it) } ?: page?.upTo?.let { stringResource(Res.string.study_through_chapter, it) }
                    WpText(listOfNotNull(book.title.takeIf { it.isNotBlank() }, scope).joinToString(" · "),
                        15f * scale, c.text2, maxLines = 2)
                    WpText(if (previous != null) stringResource(Res.string.study_checking_answer) else when (request.mode) {
                        "quiz" -> stringResource(Res.string.study_preparing_questions)
                        "explain" -> stringResource(Res.string.study_reading_passage)
                        else -> stringResource(Res.string.study_finding_place)
                    }, 24f * scale, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true)
                }
            }
            if (page != null) StudyProgress(plan, page) { change(request.copy(choice = "source")) }
        }
        return
    }
    // The quality bar (#64) runs on every finished result, including a restored one. The client cannot
    // see the book, so the server checks the fence and the edition. Anything else fails here as well.
    // A page still being prepared is not a result yet: it keeps its progress row and Stop (#184).
    val verdict = remember(page) {
        if (!page.preparing && page.mode in setOf("explain", "recap", "quiz")) page.quality() else null
    }
    if (verdict?.outcome == QualityOutcome.Rejected) {
        key(request, attempt) {
            StudyFallback(model, book, page, request, verdict,
                usePassages = if (request.choice == "source") null else ({
                    change(request.copy(choice = "source", restart = request.mode == "quiz", resumeOnly = false))
                }),
                read = { source ->
                    val back = plan?.takeIf { request.mode != "quiz" }?.let { StudyReturn(book.id, revision, request, it, 0, emptyList()) }
                    model.showCitation(book, source, back)
                }) {
                when {
                    note || initial.mode != request.mode -> change(initial.copy(choice = "source"))
                    model.askPane != null -> model.askPane = null
                    else -> model.back()
                }
            }
        }
        return
    }
    key(request, attempt) {
        if (page.mode == "resume") {
            val resume = remember { FocusRequester() }
            StudyBand(model, book) {
                WpText(stringResource(Res.string.study_resume_title), 23f * scale, c.text1, book = true)
                WpText(stringResource(Res.string.study_resume_progress, page.results.size, page.questions.size), 16f * scale, c.text2)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(stringResource(Res.string.study_continue), { change(resumeQuiz()) }, Modifier.focusRequester(resume))
                    WpButton(stringResource(Res.string.study_new_quiz), { change(request.copy(restart = true)) }, kind = ButtonKind.SECONDARY)
                }
            }
            LaunchedEffect(Unit) { if (tv) resume.requestFocus() }
        } else if (page.mode == "quiz" && page.questions.isNotEmpty()) {
            val round = if (request.resumeOnly) request.copy(resumeOnly = false, choice = null) else request
            QuizSession(model, book, page, round, ::change, resetScroll, refresh, previous?.cursor,
                read = { source, cursor ->
                    val back = plan?.let { StudyReturn(book.id, revision, request, it, cursor, emptyList(),
                        quizSession = page.session, parent = parent) }
                    model.showCitation(book, source, back)
                }) {
                val story = parent
                when {
                    story != null -> {
                        change(story.request)
                        returning = story
                    }
                    note || initial.mode != "quiz" -> change(initial.copy(choice = "source"))
                    model.askPane != null -> model.askPane = null
                    else -> model.back()
                }
            }
        } else if (page.blocks.isNotEmpty()) {
            val kept = remember { previous?.saved.orEmpty().toMutableStateList() }
            CompositionLocalProvider(LocalSavedParagraphs provides kept) {
                StudyStory(model, book, page, request, ::change, ask, refresh, plan, resetScroll, previous, revision,
                    beforeQuiz = { parent = it })
            }
        } else legacy()
    }
}

@Composable
internal fun StudyBand(
    model: AppModel, book: AskBook, modifier: Modifier = Modifier, compact: Boolean = false,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val art = rememberAmbient(rememberCover(model, book.id))
    val tint = if (model.style.value.ambient && !wp.a11y.solid) art?.tint else null
    val short = LocalShortPhone.current
    val inset = if (tv) 38.dp else if (compact) 12.dp else if (short) 16.dp else 22.dp
    val gap = when {
        tv && compact -> 12.dp
        tv -> 22.dp
        compact -> 7.dp
        short -> 10.dp
        else -> 14.dp
    }
    Column(modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 36.dp else 24.dp)).background(c.raised)
        .background(Brush.linearGradient(listOf(tint?.copy(alpha = 0.32f) ?: c.fill1, Color.Transparent)))
        .padding(horizontal = inset, vertical = if (tv && compact) 20.dp else inset),
        verticalArrangement = Arrangement.spacedBy(gap), content = content)
}

@Composable
internal fun StudyColumns(main: @Composable ColumnScope.() -> Unit, side: @Composable ColumnScope.() -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val gap = if (wp.isTv) 32.dp else 18.dp
        if (maxWidth >= (if (wp.isTv) 1080.dp else 650.dp)) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
            Column(Modifier.weight(1.2f), verticalArrangement = Arrangement.spacedBy(gap), content = main)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(gap), content = side)
        } else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) { main(); side() }
    }
}

@Composable
internal fun StudyMeter(index: Int, count: Int) {
    val place = stringResource(Res.string.study_n_of_m, index, count)
    Row(Modifier.fillMaxWidth().semantics { stateDescription = place }, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        repeat(count) { n ->
            Box(Modifier.weight(1f).height(if (wp.isTv) 6.dp else 4.dp).clip(CircleShape)
                .background(if (n < index) wp.colors.text1 else wp.colors.fill2))
        }
    }
}

/**
 * What a request runs on while it runs, with Stop beside it: the server's own model, or the reader's own plan, such as
 * "Explain with Claude" and "Uses your Claude plan" (#155). [scope] is "1 passage" or "3 passages".
 */
internal fun studyRoute(plan: PreparedStudy?, scope: String): Pair<String, String> {
    // "Claude · haiku": the provider and, when known, its model; both are names.
    fun named(p: PreparedStudy) = p.model?.let { tr(Res.string.study_route_model, p.recipient, it) } ?: p.recipient
    return when {
        plan == null -> tr(Res.string.study_preparing_ai) to scope
        plan.billing.endsWith("-plan") ->
            (if (plan.task == "explain") tr(Res.string.study_route_explain_with, plan.recipient) else named(plan)) to
                tr(Res.string.study_route_uses_plan, plan.recipient, scope)
        plan.destination in setOf("local", "source") ->
            (plan.model?.let { tr(Res.string.study_progress_ollama, it) } ?: tr(Res.string.study_preparing_ai)) to tr(Res.string.study_progress_local, scope)
        else -> named(plan) to tr(Res.string.study_route_account, plan.recipient, scope)
    }
}

@Composable
private fun StudyProgress(plan: PreparedStudy?, page: StudyPage, stop: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    val focus = remember { FocusRequester() }
    val count = plan?.excerpts ?: page.sources.size
    val scope = pluralStringResource(Res.plurals.study_passages, count, count)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.weight(1f).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalArrangement = Arrangement.spacedBy(3.dp)) {
            val (title, detail) = studyRoute(plan, scope)
            WpText(title, 16f * k, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
            WpText(detail, 14f * k, c.text2)
        }
        val stopping = stringResource(Res.string.study_stop_description)
        WpButton(stringResource(Res.string.study_stop), stop, Modifier.focusRequester(focus).heightIn(min = 44.dp)
            .semantics { contentDescription = stopping },
            kind = ButtonKind.SECONDARY, compact = !tv)
    }
    LaunchedEffect(Unit) { if (tv) focus.requestFocus() }
}

@Composable
private fun StudyStory(
    model: AppModel, book: AskBook, page: StudyPage, request: StudyRequest, change: (StudyRequest) -> Unit,
    ask: ((String) -> Unit)?, refresh: () -> Unit, plan: PreparedStudy?, resetScroll: () -> Unit,
    previous: StudyReturn?, revision: Int?, beforeQuiz: (StudyReturn?) -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val short = LocalShortPhone.current
    val k = if (tv) 1.55f else 1f
    val explain = request.mode == "explain"
    val paragraphs = page.blocks.filter { it.kind in STORY_KINDS }
    if (paragraphs.isEmpty()) return
    val scope = rememberCoroutineScope()
    val speaker = model.platform.speaker?.takeUnless { it.unavailable }
    val audio = remember(page, plan?.operationId, model.session) {
        val store = model.platform.store
        val lines = page.storyLines()
        StudyNarration(scope, speaker, lines, previous?.cursor ?: 0, previous?.listening,
            store.get("listen.rate")?.toFloatOrNull(), store.get("listen.voice"))
    }
    DisposableEffect(audio) { onDispose { audio.pause() } }
    KeepAwake(model, audio.playing)
    val cursor = audio.cursor
    val current = paragraphs[cursor]
    val source = page.sources[current.sources.first()]
    val detail = current.kind == "Detail"
    val passage = if (detail) source.quote else current.text
    val selection = if (detail) passage.indexOf(current.text, ignoreCase = true).takeIf { it >= 0 }
        ?.let { it until it + current.text.length } else null
    val focus = remember { FocusRequester() }
    val kept = LocalSavedParagraphs.current
    val evidence = remember(page, plan?.operationId) { StudyEvidenceState(page, previous?.evidence) }
    fun returnPoint(highlight: PreparedStudy? = null, other: ComparisonReturn? = null, fromEvidence: Boolean = false): StudyReturn? {
        audio.pause()
        return plan?.let { StudyReturn(book.id, revision, request, it, cursor, kept.toList(), highlight, other,
            listening = audio.point, bookTitle = book.title, evidence = evidence.position?.copy(fromPassage = fromEvidence)) }
    }
    fun read(item: StudySource, highlight: PreparedStudy? = null, other: ComparisonReturn? = null) {
        model.showCitation(book, item, returnPoint(highlight, other))
    }
    fun settings(highlight: PreparedStudy?) {
        returnPoint(highlight)?.let(model::openExplanationSettings)
    }
    var priorHighlight by remember(plan) { mutableStateOf(previous?.highlight) }
    var priorComparison by remember(plan) { mutableStateOf(previous?.comparison) }
    var companion by remember(plan) { mutableStateOf(priorHighlight?.answerModel()?.let { listOf(it) }) }
    var finishedPractice by remember(plan) { mutableStateOf(false) }
    var personal by remember(plan) { mutableStateOf<PersonalModel?>(null) }
    var comparison by remember(plan) { mutableStateOf(priorComparison?.selected) }
    var returning by remember { mutableStateOf(false) }
    val practice = companion
    val noteId = request.noteId
    if ((practice != null || personal != null) && noteId != null) {
        HighlightReview(model, book, noteId, page.sources.last(), practice.orEmpty(), refresh, resetScroll,
            priorHighlight, { item, completed -> read(item, highlight = completed) }, ::settings, personal) { attempted ->
            priorHighlight = null
            finishedPractice = attempted && personal == null && HighlightTarget.from(practice?.firstOrNull()?.id) != HighlightTarget.PERSONAL
            personal = null
            companion = null
            returning = true
            resetScroll()
        }
        return
    }
    val second = comparison
    if (second != null && plan != null) {
        StudyComparison(model, book, request, page, plan, second, refresh, priorComparison,
            { item, completed -> read(item, other = completed) }) {
            priorComparison = null
            comparison = null
            returning = true
            resetScroll()
        }
        return
    }
    val lenses = listOf("meaning" to Res.string.study_lens_meaning, "simple" to Res.string.study_lens_simple,
        "context" to Res.string.study_lens_context, "people" to Res.string.study_lens_people,
        "reason" to Res.string.study_lens_reason, "analogy" to Res.string.study_lens_analogy, "terms" to Res.string.study_lens_terms)
    if (explain) {
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            lenses.forEach { (id, label) ->
                WpChip(stringResource(label), id == request.lens, { if (id != request.lens) change(request.copy(lens = id)) },
                    if (id == request.lens) Modifier.focusRequester(focus) else Modifier, fullTouch = true)
            }
        }
    } else {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            if (!short) {
                val width = if (tv) 82.dp else 48.dp
                WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 6.dp) { CoverArt(model, book.id) }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(recapEyebrow(request, page.upTo), 15f * k, c.text2, weight = FontWeight.Medium)
                WpText(book.title.ifBlank { stringResource(Res.string.study_your_reading) }, (if (short) 24f else 32f) * k, c.text1,
                    Modifier.semantics { heading() }, book = true, maxLines = 2, lineHeight = 1.1f)
            }
            if (!wp.isPhone || short) DepthOptions(request, focus, change)
        }
        if (wp.isPhone && !short) DepthOptions(request, focus, change)
    }
    LaunchedEffect(focus, page.preparing) {
        if ((tv || returning) && !page.preparing && !evidence.restoreFocus) focus.requestFocus()
        returning = false
    }
    StudyColumns(main = {
        StudyBand(model, book, compact = tv && explain) {
            if (page.preparing) StudyProgress(plan, page) { change(request.copy(choice = "source")) }
            else Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                val status = when {
                    detail -> stringResource(Res.string.study_status_detail)
                    current.ai -> if (explain) stringResource(Res.string.study_status_ai_explanation) else stringResource(Res.string.study_status_ai_recap)
                    explain -> stringResource(Res.string.study_status_source)
                    else -> stringResource(Res.string.study_from_your_reading)
                }
                WpText(status, 14f * k, c.text2, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite }, weight = FontWeight.SemiBold)
                if (paragraphs.size > 1) WpText("${cursor + 1} / ${paragraphs.size}", 14f * k, c.text2)
                // The receipt behind this answer: provider, model, tokens and cost. Only the reader who asked sees it.
                val receipt = plan?.operationId?.takeIf { !tv && paragraphs.any { it.ai } && model.session is Session.Reader }
                if (receipt != null) WpIconButton(WpIcons.info, stringResource(Res.string.study_about_answer), { audio.pause(); model.aboutAnswer = receipt })
            }
            if (!page.preparing) ModelPicker(model, request.mode, request.choice, { id -> change(request.copy(choice = id)) },
                plan?.takeIf { paragraphs.any { it.ai } }, request.excerptCount(page),
                highlightBook = book.id.takeIf { !tv && explain && noteId != null && !finishedPractice && request.lens == "meaning" },
                highlightQuote = page.sources.lastOrNull()?.quote,
                onSettings = if (plan != null) ({ settings(null) }) else null,
                onPersonal = {
                    audio.pause()
                    personal = it
                    resetScroll()
                },
                onHighlight = {
                    audio.pause()
                    companion = it
                    resetScroll()
                }) {
                audio.pause()
                comparison = it
                resetScroll()
            }
            if (!page.preparing && paragraphs.size > 1) StudyMeter(cursor + 1, paragraphs.size)
            StudyMotion(model, current) {
                WpText(passage, (if (short || passage.length > 210) 19f else if (explain) 22f else 26f) * k,
                    c.text1, book = true, lineHeight = 1.32f, marks = listOfNotNull(audio.word ?: selection), mark = c.selected)
            }
            if (!page.preparing) {
                StudyTransport(audio, paragraphs.size, explain, source.chapter) { read(source) }
            } else {
                val described = stringResource(Res.string.study_read_passage_in_chapter, source.chapter)
                WpButton(stringResource(Res.string.study_ch_short, source.chapter), { read(source) }, Modifier.semantics {
                    contentDescription = described
                }, icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
        if (!page.preparing) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (plan?.supportsSaving == true && current.canSave(page.mode)) {
                val save = StudySave(plan.operationId, page.blocks.indexOf(current), "note")
                SaveParagraphButton(model, book.id, save, if (explain) stringResource(Res.string.study_save_explanation) else stringResource(Res.string.study_save_moment), refresh)
                if (explain) SaveParagraphButton(model, book.id, save.copy(format = "card"), stringResource(Res.string.study_make_flashcard), refresh)
            } else if (explain && current.ai && !detail && !tv) key(current) {
                SaveStudyCard(model, book.id, AskAnswer("", title = stringResource(Res.string.study_card_passage_title), facts = listOf(current.text), moments = listOf(source.moment())),
                    stringResource(Res.string.study_card_passage_prompt, source.quote.clipped(130)), refresh)
            }
            WpButton(if (explain) stringResource(Res.string.study_test_myself) else stringResource(Res.string.study_quiz_me), {
                beforeQuiz(returnPoint())
                change(StudyRequest("quiz", request.chapter, count = if (explain || request.chapter != null) 3 else 5, noteId = request.noteId))
            }, kind = ButtonKind.SECONDARY, icon = WpIcons.circleQuestionMark, compact = true)
        }
        // What a model wrote that no passage supports is left out, and only counted (#61).
        if (!page.preparing && page.withheld > 0) WpText(
            pluralStringResource(Res.plurals.study_withheld, page.withheld, page.withheld),
            14f * k, c.text3)
    }, side = {
        StudyEvidence(model, page, source, evidence, current.ai && !detail) {
            model.showCitation(book, it, returnPoint(fromEvidence = true))
        }
        if (!page.preparing) page.blocks.firstOrNull { it.kind == "Question" }?.let { prompt ->
            WpText(stringResource(Res.string.study_think_about), 14f * k, c.text3, weight = FontWeight.Medium)
            WpText(prompt.text, 19f * k, c.text1, book = true)
            if (prompt.ai) WpButton(stringResource(Res.string.study_explore_question), {
                if (ask != null) ask(prompt.text) else model.ask(prompt.text, book.id, book.title)
            }, compact = true, kind = ButtonKind.SECONDARY)
        }
    })
}

/** Above a recap: its scope as chosen, as in "Since you last read · Chapters 3–5 · Mara" (#61). */
internal fun recapEyebrow(request: StudyRequest, upTo: Int?): String {
    val from = request.from
    val chapter = request.chapter
    val scope = when {
        from != null -> tr(Res.string.study_recap_scope_since) +
            (upTo?.takeIf { it > from }?.let { " · " + tr(Res.string.study_chapters_range, from, it) } ?: "")
        chapter != null -> tr(Res.string.study_chapter, chapter)
        request.person != null -> null
        else -> tr(Res.string.study_previously_in)
    }
    return listOfNotNull(scope, request.person).joinToString(" · ")
}

@Composable
private fun DepthOptions(request: StudyRequest, focus: FocusRequester, change: (StudyRequest) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("quick" to Res.string.study_depth_quick, "standard" to Res.string.study_depth_standard,
            "deep" to Res.string.study_depth_deep).forEach { (id, title) ->
            WpChip(stringResource(title), request.depth == id, { if (request.depth != id) change(request.copy(depth = id)) },
                if (id == request.depth) Modifier.focusRequester(focus) else Modifier, fullTouch = true)
        }
    }
}
