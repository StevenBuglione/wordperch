package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.NotePlace
import wordperch.client.NoteReview
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_place_all_placed
import wordperch.ui.screens.resources.reader_place_before
import wordperch.ui.screens.resources.reader_place_change_failed
import wordperch.ui.screens.resources.reader_place_chapter
import wordperch.ui.screens.resources.reader_place_chapter_and_note
import wordperch.ui.screens.resources.reader_place_highlight
import wordperch.ui.screens.resources.reader_place_in_new_file
import wordperch.ui.screens.resources.reader_place_in_new_file_chapter
import wordperch.ui.screens.resources.reader_place_intro
import wordperch.ui.screens.resources.reader_place_intro_untitled
import wordperch.ui.screens.resources.reader_place_leave
import wordperch.ui.screens.resources.reader_place_left
import wordperch.ui.screens.resources.reader_place_note
import wordperch.ui.screens.resources.reader_place_nothing_close
import wordperch.ui.screens.resources.reader_place_pick_another
import wordperch.ui.screens.resources.reader_place_placed
import wordperch.ui.screens.resources.reader_place_title
import wordperch.ui.screens.resources.reader_place_use_spot

/**
 * Edition changed (F-14): the notes in a book whose passage the book's new file no longer has word for word.
 * Each shows the old passage and the closest spot in the new text side by side (stacked on a phone), with
 * Use this spot, Pick another spot (press and hold a paragraph in the book) and Leave it unplaced.
 * Notes whose passage was unchanged already moved by themselves and are not listed.
 */
@Composable
fun PlaceNotesScreen(model: AppModel, route: Route.PlaceNotes) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val reviews = remember { mutableStateListOf<NoteReview>() }
    var loaded by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var tries by remember { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf<String?>(null) }
    // Coming back from picking a spot in the book loads the list again.
    LaunchedEffect(client, route.bookId, tries, model.route) {
        if (model.route != route) return@LaunchedEffect
        runCatching { client.noteReviews(route.bookId) }
            .onSuccess { reviews.clear(); reviews.addAll(it); loaded = true; failed = null }
            .onFailure { failed = failure(it) }
    }
    fun act(id: String, done: String, call: suspend () -> Unit) {
        busy = id
        scope.launch {
            runCatching { call() }
                .onSuccess { reviews.removeAll { it.note.id == id }; model.notice = done }
                .onFailure { model.notice = tr(Res.string.reader_place_change_failed, failure(it).message) }
            busy = null
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(start = if (phone) 20.dp else 40.dp, end = if (phone) 20.dp else 40.dp, top = if (phone) 2.dp else 40.dp, bottom = 30.dp),
        verticalArrangement = Arrangement.spacedBy(if (LocalShortPhone.current) 6.dp else 18.dp),
    ) {
        val back = rememberInteraction()
        Row(Modifier.height(44.dp).wpTap(back, { model.back() }), horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.chevronLeft, 20f, c.text1)
            WpText(model.backLabel, 17f, c.text1)
        }
        Column(Modifier.widthIn(max = 900.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            WpText(stringResource(Res.string.reader_place_title), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
            // The explanation is for notes still to place; with none left it would describe passages that aren't there.
            if (!loaded || reviews.isNotEmpty()) WpText(route.title.takeIf { it.isNotBlank() }?.let { stringResource(Res.string.reader_place_intro, it) }
                ?: stringResource(Res.string.reader_place_intro_untitled), 16f, c.text2, lineHeight = 1.45f)
            when {
                failed != null && !loaded -> Failed(model, failed!!, { tries++ })
                !loaded -> Skeletons(3)
                reviews.isEmpty() -> WpText(stringResource(Res.string.reader_place_all_placed), 17f, c.text2, lineHeight = 1.45f)
                else -> for (r in reviews) {
                    val n = r.note
                    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        val chapter = n.chapter?.let { stringResource(Res.string.reader_place_chapter, number(it)) }
                        val body = n.body.takeIf { it.isNotBlank() }?.take(120)
                        WpText(when {
                            chapter != null && body != null -> stringResource(Res.string.reader_place_chapter_and_note, chapter, body)
                            body != null -> stringResource(Res.string.reader_place_note, body)
                            else -> chapter ?: stringResource(Res.string.reader_place_highlight)
                        }, 15f, c.text1, weight = FontWeight.Medium, maxLines = 2)
                        if (phone && !LocalShortPhone.current) {
                            NotePassage(stringResource(Res.string.reader_place_before), n.quote, true, Modifier.fillMaxWidth())
                            NotePassage(stringResource(Res.string.reader_place_in_new_file), r.spot?.text, false, Modifier.fillMaxWidth())
                        } else Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                            NotePassage(stringResource(Res.string.reader_place_before), n.quote, true, Modifier.weight(1f))
                            NotePassage(r.spot?.chapter?.let { stringResource(Res.string.reader_place_in_new_file_chapter, number(it)) }
                                ?: stringResource(Res.string.reader_place_in_new_file), r.spot?.text, false, Modifier.weight(1f))
                        }
                        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            val spot = r.spot
                            if (spot != null) WpButton(stringResource(Res.string.reader_place_use_spot), {
                                act(n.id, tr(Res.string.reader_place_placed)) { client.placeNote(n.id, NotePlace(spot.href, spot.start, spot.end)) }
                            }, enabled = busy == null, compact = true)
                            WpButton(stringResource(Res.string.reader_place_pick_another), {
                                model.open(Route.Reader(route.bookId, route.title, spot?.let { "${it.href}#${it.start}" } ?: n.href, placing = n.id))
                            }, kind = ButtonKind.SECONDARY, enabled = busy == null, compact = true)
                        }
                        WpButton(stringResource(Res.string.reader_place_leave), { act(n.id, tr(Res.string.reader_place_left)) { client.leaveNote(n.id) } },
                            kind = ButtonKind.DIMMED, enabled = busy == null, compact = true)
                    }
                }
            }
        }
    }
}

/** One side of the comparison: the old passage, or the closest one in the new file. */
@Composable
private fun NotePassage(label: String, text: String?, muted: Boolean, modifier: Modifier) {
    val c = wp.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, 13f, c.text3, weight = FontWeight.Medium)
        if (text == null) WpText(stringResource(Res.string.reader_place_nothing_close), 15f, c.text3)
        else WpText(text, 17f, if (muted) c.text3 else c.text1, book = true, maxLines = 6, lineHeight = 1.45f)
    }
}
