package wordperch.ui.screens.study

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.DisplayNote
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.notebook.location
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.notebook.readingCopy
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.study_again_10_min
import wordperch.ui.screens.resources.study_all_caught_up
import wordperch.ui.screens.resources.study_answer
import wordperch.ui.screens.resources.study_cards_conflict
import wordperch.ui.screens.resources.study_cards_none_due
import wordperch.ui.screens.resources.study_cards_reviewed
import wordperch.ui.screens.resources.study_cards_waiting
import wordperch.ui.screens.resources.study_got_it_days
import wordperch.ui.screens.resources.study_n_of_m
import wordperch.ui.screens.resources.study_open_note
import wordperch.ui.screens.resources.study_reveal_answer
import wordperch.ui.screens.resources.study_review_unsaved
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource

/** A round contains revision-specific handles. An edit can remove a turn, never substitute its answer. */
@Composable
internal fun DueCards(model: AppModel, entries: List<DisplayNote>, close: () -> Unit, open: (DisplayNote) -> Unit) {
    val tv = wp.isTv
    val short = LocalShortPhone.current
    val c = wp.colors
    val k = if (tv) 1.5f else 1f
    val queue = model.cardQueue
    val focus = remember { FocusRequester() }
    fun handle(note: DisplayNote) = note.review?.let { "${it.id}.${it.revision}" }
    val deck = rememberSaveable { queue.dueCards(entries).mapNotNull(::handle) }
    val cards = remember(entries) { entries.filter { it.review != null }.associateBy(::handle) }
    val index = deck.indexOfFirst { key -> cards[key]?.review?.let(queue::available) == true }
    val card = deck.getOrNull(index)?.let(cards::get)
    val state = card?.review
    val conflicts = rememberSaveable { queue.conflicts }
    if (card == null || state == null) {
        val pending = queue.waiting.size
        val summary = when {
            pending > 0 -> stringResource(Res.string.study_cards_waiting)
            queue.conflicts != conflicts -> stringResource(Res.string.study_cards_conflict)
            deck.isEmpty() -> stringResource(Res.string.study_cards_none_due)
            else -> pluralStringResource(Res.plurals.study_cards_reviewed, deck.size, deck.size)
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.CenterVertically)) {
            WpIconView(WpIcons.circleCheck, 40f * k, c.text1)
            WpText(stringResource(Res.string.study_all_caught_up), 32f * k, c.text1, Modifier.semantics { heading() }, book = true)
            WpText(summary, 18f * k, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, align = TextAlign.Center)
            WpButton(stringResource(Res.string.common_done), close, Modifier.focusRequester(focus))
        }
        LaunchedEffect(Unit) { if (tv) focus.requestFocus() }
        return
    }

    val draft = remember(card) { studyDraft(card.body) }
    var revealed by rememberSaveable(state.id, state.revision) { mutableStateOf(false) }
    val progress by animateFloatAsState((index + 1f) / deck.size, if (model.reduceMotion) snap() else tween(Motion.STANDARD))
    val answerAlpha by animateFloatAsState(if (revealed) 1f else 0f, if (model.reduceMotion) snap() else tween(Motion.FADE))
    val scroll = rememberScrollState()
    LaunchedEffect(state.id, revealed) {
        if (!revealed) scroll.scrollTo(0)
        if (tv) focus.requestFocus()
    }
    val scope = rememberCoroutineScope()
    var recording by remember(state.id, state.revision) { mutableStateOf(false) }
    var storageFailed by remember(state.id, state.revision) { mutableStateOf(false) }
    fun grade(recalled: Boolean) {
        if (recording || model.noteOwner() != queue.owner || !queue.available(state)) return
        recording = true
        scope.launch {
            val saved = try { queue.record(state, recalled) } finally { recording = false }
            if (model.noteOwner() == queue.owner) {
                if (saved || !queue.available(state)) model.syncReviews()
                else storageFailed = true
            }
        }
    }

    val compact = wp.isPhone || short
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(if (short) 10.dp else 20.dp, Alignment.CenterVertically)) {
        Box(Modifier.weight(1f, fill = compact).fillMaxWidth().verticalScroll(scroll), contentAlignment = Alignment.Center) {
            StudyBand(model, AskBook(card.bookId.orEmpty(), card.bookTitle)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 12.dp)) {
                    val w = if (tv) 58.dp else if (short) 32.dp else 44.dp
                    card.bookId?.let { book ->
                        WpCover(card.bookTitle, dimensions = DpSize(w, w * 1.5f), radius = 5.dp, lifted = true) { CoverArt(model, book) }
                    }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        WpText(card.bookTitle, 17f * k, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                        WpText(listOfNotNull(card.location, stringResource(Res.string.study_n_of_m, index + 1, deck.size)).joinToString("  ·  "), 14f * k, c.text2, maxLines = 1)
                    }
                    WpIconButton(WpIcons.notebookPen, stringResource(Res.string.study_open_note), { open(card) })
                }
                if (deck.size > 1) Box(Modifier.fillMaxWidth().height(if (tv) 5.dp else 3.dp).clip(CircleShape).background(c.fill2)) {
                    Box(Modifier.fillMaxWidth(progress).fillMaxHeight().background(c.text1, CircleShape))
                }
                WpText(draft.front.readingCopy(), (if (short) 23f else 28f) * k, c.text1, Modifier.semantics { heading() },
                    book = true, lineHeight = 1.3f)
                if (revealed) Column(Modifier.fillMaxWidth().graphicsLayer {
                    alpha = answerAlpha
                    translationY = (1f - answerAlpha) * 8.dp.toPx()
                }.semantics { liveRegion = LiveRegionMode.Polite }, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpText(stringResource(Res.string.study_answer), 15f * k, c.text2, weight = FontWeight.Medium)
                    WpText(draft.back.readingCopy(), (if (short) 19f else 22f) * k, c.text1, book = true, lineHeight = 1.38f)
                    if (!short) card.quote?.trim()?.takeIf { it.isNotEmpty() && it !in draft.front && it != draft.back }?.let { quote ->
                        WpText("“$quote”", 17f * k, c.text2, Modifier.padding(top = 6.dp), book = true,
                            maxLines = 4, italic = true, lineHeight = 1.35f)
                    }
                }
            }
        }
        if (storageFailed) {
            WpText(stringResource(Res.string.study_review_unsaved), 15f * k, c.error,
                Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
                align = TextAlign.Center, lineHeight = 1.35f)
        }
        if (!revealed) WpButton(stringResource(Res.string.study_reveal_answer), { revealed = true }, Modifier.fillMaxWidth().focusRequester(focus), icon = WpIcons.eye)
        else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 12.dp)) {
            val days = state.daysIfRecalled()
            WpButton(stringResource(Res.string.study_again_10_min), { grade(false) }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, compact = true)
            WpButton(pluralStringResource(Res.plurals.study_got_it_days, days, days), { grade(true) },
                Modifier.weight(1f).focusRequester(focus), compact = true)
        }
    }
}
