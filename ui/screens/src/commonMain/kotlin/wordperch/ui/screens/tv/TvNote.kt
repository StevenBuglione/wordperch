package wordperch.ui.screens.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.client.ReaderNoteInput
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_note_again
import wordperch.ui.screens.resources.tv_note_back
import wordperch.ui.screens.resources.tv_note_closing
import wordperch.ui.screens.resources.tv_note_listening
import wordperch.ui.screens.resources.tv_note_missed
import wordperch.ui.screens.resources.tv_note_on_phone
import wordperch.ui.screens.resources.tv_note_save
import wordperch.ui.screens.resources.tv_note_save_failed
import wordperch.ui.screens.resources.tv_note_saved
import wordperch.ui.screens.resources.tv_note_send_failed
import wordperch.ui.screens.resources.tv_note_sending
import wordperch.ui.screens.resources.tv_note_sent
import wordperch.ui.screens.resources.tv_note_title
import wordperch.ui.screens.resources.tv_note_title_chapter
import wordperch.ui.screens.resources.tv_note_typed
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/*
 * A spoken note on TV (F-13): the TV listens, shows what it heard under the passage it is pinned to, and offers
 * Save note, Say it again and Finish on my phone. The note's id is chosen once, when the panel opens, so a save
 * retried after a lost reply, or a draft sent twice, is still one note (A3). No audio leaves the TV: the system's
 * speech recognizer turns it into words, and only the words are sent.
 */

/** The passage a TV note is pinned to: the paragraph at the top of the page. */
internal class TvPassage(val href: String, val start: Int, val text: String, val chapter: Int?)

@Composable
internal fun TvSpokenNote(
    model: AppModel, client: WordPerchClient, bookId: String, passage: TvPassage, modifier: Modifier, onDone: (String) -> Unit,
) {
    val c = wp.colors
    val scope = rememberCoroutineScope()
    val canListen = model.platform.canListen
    val id = remember { operationUuid() }
    // listening, heard, missed (nothing heard), saving, failed
    var state by remember { mutableStateOf(if (canListen) "listening" else "typed") }
    var words by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    var attempt by remember { mutableIntStateOf(0) }
    val first = remember { FocusRequester() }
    // Back while the note is on its way never cancels it: the panel closes once the server has it.
    var closing by remember { mutableStateOf(false) }
    wordperch.ui.kit.BackLayer(active = state == "saving") { closing = true }

    LaunchedEffect(attempt) {
        if (!canListen) return@LaunchedEffect
        state = "listening"; problem = null
        val heard = runCatching { model.platform.listen() }.getOrNull()?.trim()?.take(2000).orEmpty()
        words = heard
        state = if (heard.isBlank()) "missed" else "heard"
    }
    // While the note is on its way every button is off, so the status line holds the remote's focus and keys
    // (Back, Escape in a browser) still reach the app.
    val sending = remember { FocusRequester() }
    LaunchedEffect(state) {
        if (state == "saving") runCatching { sending.requestFocus() }
        else if (state != "listening") runCatching { delay(80); first.requestFocus() }
    }

    // The passage as stored with the note: its first 600 characters at most, ending on a whole word.
    val quote = remember(passage) {
        val t = passage.text
        if (t.length <= 600) t else t.substring(0, t.lastIndexOf(' ', 600).takeIf { it > 0 } ?: 600)
    }
    fun input(body: String) = ReaderNoteInput(passage.href, passage.start, passage.start + quote.length, quote, body, passage.chapter, id)

    fun save() {
        state = "saving"; problem = null
        scope.launch {
            runCatching { client.addNote(bookId, input(words), display = true) }
                .onSuccess { onDone(tr(Res.string.tv_note_saved)) }
                .onFailure { closing = false; state = "failed"; problem = tr(Res.string.tv_note_save_failed, failure(it).message) }
        }
    }
    fun finishOnPhone() {
        val before = state
        state = "saving"; problem = null
        scope.launch {
            runCatching { client.addNoteDraft(bookId, input(words)) }
                .onSuccess { onDone(tr(Res.string.tv_note_sent)) }
                .onFailure { closing = false; state = before; problem = tr(Res.string.tv_note_send_failed, failure(it).message) }
        }
    }

    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, bottom = 60.dp).width(1040.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(36.dp),
        verticalArrangement = Arrangement.spacedBy(22.dp)) {
        WpText(passage.chapter?.let { stringResource(Res.string.tv_note_title_chapter, number(it)) } ?: stringResource(Res.string.tv_note_title), wp.sizes.typeSmallSize, c.text3, maxLines = 1)
        WpText(quote, 26f, c.text2, book = true, maxLines = 3, lineHeight = 38f / 26f)
        when (state) {
            "listening" -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                wordperch.ui.kit.WpIconView(WpIcons.mic, 30f, c.text1)
                WpText(stringResource(Res.string.tv_note_listening), 32f, c.text1, weight = FontWeight.Medium)
            }
            "missed" -> WpText(stringResource(Res.string.tv_note_missed), 30f, c.text1, lineHeight = 42f / 30f)
            "typed" -> WpText(stringResource(Res.string.tv_note_typed), 30f, c.text1, lineHeight = 42f / 30f)
            else -> if (words.isNotBlank()) WpText(words, 32f, c.text1, maxLines = 5, lineHeight = 44f / 32f)
        }
        problem?.let { WpText(it, 24f, c.text2, lineHeight = 34f / 24f) }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            val busy = state == "saving" || state == "listening"
            val canSave = words.isNotBlank() && (state == "heard" || state == "failed")
            if (canSave) WpButton(stringResource(Res.string.tv_note_save), ::save, Modifier.focusRequester(first), icon = WpIcons.check)
            if (canListen) WpButton(stringResource(Res.string.tv_note_again), { attempt++ }, if (canSave) Modifier else Modifier.focusRequester(first),
                kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, enabled = !busy)
            WpButton(stringResource(Res.string.tv_note_on_phone), ::finishOnPhone, if (canSave || canListen) Modifier else Modifier.focusRequester(first),
                kind = ButtonKind.SECONDARY, icon = WpIcons.smartphone, enabled = !busy)
        }
        WpText(stringResource(when {
            closing -> Res.string.tv_note_closing
            state == "saving" -> Res.string.tv_note_sending
            else -> Res.string.tv_note_back
        }), wp.sizes.typeFootnoteSize, c.text4, Modifier.semantics { liveRegion = LiveRegionMode.Polite }
            .focusRequester(sending).focusable(enabled = state == "saving"), maxLines = 1)
    }
}
