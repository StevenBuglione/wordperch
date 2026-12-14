package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.ChapterDebrief
import wordperch.client.DebriefMoment
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.notebook.Page
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_save
import wordperch.ui.screens.resources.study_ask
import wordperch.ui.screens.resources.study_chapter
import wordperch.ui.screens.resources.study_chapter_complete
import wordperch.ui.screens.resources.study_chapter_complete_n
import wordperch.ui.screens.resources.study_debrief_met
import wordperch.ui.screens.resources.study_debrief_save_failed
import wordperch.ui.screens.resources.study_debrief_saved
import wordperch.ui.screens.resources.study_keep_reading
import wordperch.ui.screens.resources.study_quiz
import wordperch.ui.screens.resources.study_read_it
import wordperch.ui.screens.resources.study_recap
import wordperch.ui.screens.resources.study_saved
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr

/**
 * The chapter debrief (F-17): moments from the chapter just read, each with Save and Ask, then Quiz me or Keep
 * reading. The server builds it from the text and the reader's notes up to their place, so it holds nothing past it.
 */
@Composable
fun DebriefScreen(model: AppModel, route: Route.Debrief) {
    val c = wp.colors
    val phone = wp.isPhone
    // A TV reads the chapter through its display session, at ten feet, with the remote.
    val tv = wp.isTv
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var debrief by remember { mutableStateOf<ChapterDebrief?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var tries by remember { mutableIntStateOf(0) }
    val saved = remember { mutableStateListOf<String>() }
    LaunchedEffect(client, tries) {
        runCatching { client.chapterDebrief(route.bookId, route.chapter, display = tv) }
            .onSuccess { debrief = it; failed = null }
            .onFailure { failed = failure(it) }
    }
    fun key(m: DebriefMoment) = "${m.href}#${m.start}"
    // One id per moment: a second tap or a retry after a lost reply keeps a single note.
    fun save(m: DebriefMoment) {
        val input = ReaderNoteInput(m.href, m.start, m.end, m.quote.removeSuffix("…"), "", route.chapter)
        val saves = model.noteSaves
        scope.launch {
            val id = saves.key(model.noteOwner(), route.bookId, input)
            runCatching { saves.save(client, id, route.bookId, input, display = tv) }
                .onSuccess {
                    if (it || id in saves.saved) saved += key(m)
                    if (it) model.notice = tr(Res.string.study_debrief_saved)
                }
                .onFailure { model.notice = tr(Res.string.study_debrief_save_failed, failure(it).message) }
        }
    }
    val keepReading = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(debrief != null) { if (tv && debrief != null) runCatching { keepReading.requestFocus() } }
    // Recap, Quiz and Ask are Intelligence: the review keeps only saving and reading when it's off.
    val study: @Composable () -> Unit = {
        // The request is matched by studyIntent in English, whatever the interface's language.
        if (model.canAsk) WpButton(stringResource(Res.string.study_recap), { model.ask("Recap chapter ${route.chapter}", route.bookId, route.title) }, // i18n-ignore: matched by studyIntent
            kind = ButtonKind.SECONDARY, compact = !tv)
        if (model.canAsk) WpButton(stringResource(Res.string.study_quiz), { model.ask("Quiz me on chapter ${route.chapter}", route.bookId, route.title) }, // i18n-ignore: matched by studyIntent
            kind = ButtonKind.SECONDARY, compact = !tv)
    }
    val ready = debrief
    if (ready != null && ready.moments.isEmpty() && ready.met.isEmpty()) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(if (tv) 32.dp else 18.dp, Alignment.CenterVertically)) {
            if (route.title.isNotBlank()) WpText(route.title, if (tv) 26f else 16f, c.text2)
            WpText(stringResource(Res.string.study_chapter_complete_n, route.chapter), if (tv) 64f else if (phone) 30f else 42f,
                c.text1, Modifier.semantics { heading() }, book = true)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { study() }
            WpButton(stringResource(Res.string.study_keep_reading), { model.back() }, Modifier.focusRequester(keepReading))
        }
        return
    }
    DebriefFrame(model, tv, footer = {
        if (ready != null) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally)) {
            study()
            WpButton(stringResource(Res.string.study_keep_reading), { model.back() }, compact = phone)
        }
    }) {
        WpText(stringResource(Res.string.study_chapter, route.chapter), if (tv) 48f else if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        if (route.title.isNotBlank()) WpText(route.title, 16f, c.text2, book = true)
        val d = debrief
        when {
            failed != null && d == null -> Failed(model, failed!!, { tries++ })
            d == null -> Skeletons(3)
            else -> {
                if (d.met.isNotEmpty()) WpText(stringResource(Res.string.study_debrief_met, d.met.joinToString(", ")), if (tv) 24f else 16f, c.text2, lineHeight = 1.45f)
                if (d.moments.isEmpty()) WpText(stringResource(Res.string.study_chapter_complete), if (tv) 40f else 24f, c.text1, book = true)
                for (m in d.moments) Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(if (tv) 32.dp else 20.dp),
                    verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp),
                ) {
                    WpText(m.title, if (tv) 22f else 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                    WpText(m.quote, if (tv) 28f else 18f, c.text1, book = true, lineHeight = 1.45f, maxLines = 6)
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (m.kind != "note") {
                            val done = key(m) in saved
                            WpButton(if (done) stringResource(Res.string.study_saved) else stringResource(Res.string.common_save), { if (!done) save(m) }, kind = ButtonKind.SECONDARY,
                                icon = WpIcons.notebookPen, compact = !tv, enabled = !done)
                        }
                        if (model.canAsk) WpButton(stringResource(Res.string.study_ask), {
                            val who = m.names.take(3).joinToString(" and ") // i18n-ignore: sent to the model
                            model.ask(if (who.isNotEmpty()) "What's happening with $who in Chapter ${route.chapter}?" // i18n-ignore: sent to the model
                                else "What does this passage in Chapter ${route.chapter} mean: “${m.quote.take(160)}”", route.bookId, route.title) // i18n-ignore: sent to the model
                        }, kind = ButtonKind.SECONDARY, compact = !tv)
                        WpButton(stringResource(Res.string.study_read_it), { model.openPassage(route.bookId, route.title, "${m.href}#${m.start}", m.quote, m.end) },
                            kind = ButtonKind.DIMMED, compact = !tv)
                    }
                }
                if (tv) Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    study()
                    WpButton(stringResource(Res.string.study_keep_reading), { model.back() }, Modifier.focusRequester(keepReading))
                }
            }
        }
    }
}

/** The debrief's page: the shared one on touch screens and the web; on TV, wider margins and no back row, as Back is on the remote. */
@Composable
private fun DebriefFrame(model: AppModel, tv: Boolean, footer: @Composable () -> Unit, content: @Composable () -> Unit) {
    if (!tv) return Page(model, footer = footer, content = content)
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 90.dp, vertical = 64.dp),
        verticalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) { Column(Modifier.widthIn(max = 1200.dp), verticalArrangement = Arrangement.spacedBy(24.dp)) { content() } }
}
