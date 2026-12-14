package wordperch.ui.screens.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.client.ReaderNoteInput
import wordperch.client.RemoteNow
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Platform
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.notebook.noteNotSaved
import wordperch.ui.screens.notebook.worthRetrying
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_remote_ask
import wordperch.ui.screens.resources.tv_remote_focus
import wordperch.ui.screens.resources.tv_remote_focus_paused
import wordperch.ui.screens.resources.tv_remote_home
import wordperch.ui.screens.resources.tv_remote_listening
import wordperch.ui.screens.resources.tv_remote_listening_paused
import wordperch.ui.screens.resources.tv_remote_next_page
import wordperch.ui.screens.resources.tv_remote_not_reading
import wordperch.ui.screens.resources.tv_remote_note_failed
import wordperch.ui.screens.resources.tv_remote_note_hint
import wordperch.ui.screens.resources.tv_remote_note_kept
import wordperch.ui.screens.resources.tv_remote_note_pinned
import wordperch.ui.screens.resources.tv_remote_note_save
import wordperch.ui.screens.resources.tv_remote_note_saved
import wordperch.ui.screens.resources.tv_remote_off
import wordperch.ui.screens.resources.tv_remote_on_tv_now
import wordperch.ui.screens.resources.tv_remote_pause
import wordperch.ui.screens.resources.tv_remote_picks_up
import wordperch.ui.screens.resources.tv_remote_play
import wordperch.ui.screens.resources.tv_remote_previous_page
import wordperch.ui.screens.resources.tv_remote_read_on_device
import wordperch.ui.screens.resources.tv_remote_read_on_phone
import wordperch.ui.screens.resources.tv_remote_read_on_tablet
import wordperch.ui.screens.resources.tv_remote_reading
import wordperch.ui.screens.resources.tv_remote_reading_on
import wordperch.ui.screens.resources.tv_remote_remote
import wordperch.ui.screens.resources.tv_remote_save_note
import wordperch.ui.screens.resources.tv_remote_the_tv
import wordperch.ui.screens.resources.tv_remote_tv
import wordperch.ui.screens.resources.tv_remote_unreachable
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr

/**
 * The phone as the TV's remote (F-12): what one of the reader's TVs shows now, with the passage on its
 * screen; pause and play Focus or Listen, or turn its page; ask about it or save a note there from the
 * phone; or carry on reading here. It asks the server every two seconds while it is open.
 */
@Composable
fun RemoteScreen(model: AppModel, route: Route.Remote) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    var now by remember { mutableStateOf<RemoteNow?>(null) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var writing by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(client, route.deviceId) {
        while (true) {
            runCatching { client.remoteNow(route.deviceId) }
                .onSuccess { now = it; failed = null }
                .onFailure { e -> if (e is kotlinx.coroutines.CancellationException) throw e; if (now == null) failed = failure(e) }
            delay(2_000)
        }
    }
    fun send(action: String) = scope.launch {
        message = null
        runCatching { client.remoteCommand(route.deviceId, action) }
            .onSuccess {
                // Shown at once; the TV confirms on its next report.
                if (action == "pause" || action == "play") now = now?.copy(playing = action == "play")
            }
            .onFailure { e ->
                message = if (e is ApiException && e.code == "display_not_reading") tr(Res.string.tv_remote_not_reading, now?.device ?: tr(Res.string.tv_remote_the_tv))
                    else tr(Res.string.tv_remote_unreachable, failure(e).message)
            }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(start = if (phone) 20.dp else 40.dp, end = if (phone) 20.dp else 40.dp, top = if (phone) 2.dp else 40.dp, bottom = 120.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        val back = rememberInteraction()
        Row(Modifier.height(44.dp).wpTap(back, { model.back() }), horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.chevronLeft, 20f, c.text1)
            WpText(model.backLabel, 17f, c.text1)
        }
        val shown = now
        Column(Modifier.widthIn(max = if (LocalShortPhone.current) 800.dp else 560.dp), verticalArrangement = Arrangement.spacedBy(if (LocalShortPhone.current) 8.dp else 18.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(WpIcons.tv, 26f, c.text1)
                WpText(shown?.device ?: route.name.ifEmpty { stringResource(Res.string.tv_remote_tv) }, if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() },
                    weight = FontWeight.Bold, maxLines = 1)
            }
            when {
                failed != null && shown == null -> Failed(model, failed!!, { failed = null })
                shown == null -> Skeletons(3)
                else -> {
                    val reading = shown.live && shown.mode != null && shown.mode != "home" && shown.bookId != null
                    WpText(stringResource(when {
                        !shown.live -> Res.string.tv_remote_off
                        !reading -> Res.string.tv_remote_home
                        shown.mode == "focus" -> if (shown.playing == false) Res.string.tv_remote_focus_paused else Res.string.tv_remote_focus
                        shown.mode == "listen" -> if (shown.playing == false) Res.string.tv_remote_listening_paused else Res.string.tv_remote_listening
                        else -> Res.string.tv_remote_reading
                    }), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                    if (reading && LocalShortPhone.current) {
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) { Reading(model, shown) }
                            Column(Modifier.weight(1f)) { Controls(shown, ::send) }
                        }
                    } else if (reading) {
                        Reading(model, shown)
                        Controls(shown, ::send)
                    }
                    message?.let { WpText(it, 14f, c.text2) }
                    if (reading) {
                        val bookId = shown.bookId!!
                        val title = shown.title.orEmpty()
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            if (model.canAsk) WpButton(stringResource(Res.string.tv_remote_ask), { model.ask(bookId = bookId, title = title) }, kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles, compact = true)
                            WpButton(stringResource(Res.string.tv_remote_save_note), { writing = !writing }, kind = ButtonKind.SECONDARY, icon = WpIcons.notebookPen, compact = true,
                                enabled = shown.passage != null)
                        }
                        if (writing) NoteHere(model, shown) { done -> writing = false; message = done }
                        WpButton(stringResource(model.platform.readHere()), { model.open(Route.Reader(bookId, title)) }, icon = WpIcons.bookOpen)
                        WpText(stringResource(Res.string.tv_remote_picks_up), 13f, c.text3)
                    }
                }
            }
        }
    }
}

/** "Read on this phone", "tablet" or "device". */
private fun Platform.readHere() = when (device) {
    wordperch.ui.tokens.Device.PHONE -> Res.string.tv_remote_read_on_phone
    wordperch.ui.tokens.Device.TABLET -> Res.string.tv_remote_read_on_tablet
    else -> Res.string.tv_remote_read_on_device
}

@Composable
private fun Reading(model: AppModel, now: RemoteNow) {
    val c = wp.colors
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        WpCover(now.title.orEmpty(), dimensions = DpSize(56.dp, 84.dp), radius = 4.dp) { CoverArt(model, now.bookId!!) }
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(now.title.orEmpty(), 20f, c.text1, weight = FontWeight.Medium, book = true, maxLines = 2)
            now.chapter?.let { WpText(it, 14f, c.text2) }
        }
    }
    now.passage?.let { passage ->
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fill2).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpText(stringResource(Res.string.tv_remote_on_tv_now), 12f, c.text3, weight = FontWeight.SemiBold)
            WpText(passage, 18f, c.text1, book = true, lineHeight = 1.5f, maxLines = 8)
        }
    }
}

/** Page turns on the page; pause and play in Focus and Listen. */
@Composable
private fun Controls(now: RemoteNow, send: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(28.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically) {
        if (now.mode == "pages") {
            RoundControl(WpIcons.chevronLeft, stringResource(Res.string.tv_remote_previous_page), 64) { send("previous") }
            RoundControl(WpIcons.chevronRight, stringResource(Res.string.tv_remote_next_page), 64) { send("next") }
        } else {
            val playing = now.playing != false
            RoundControl(if (playing) WpIcons.pause else WpIcons.play, stringResource(if (playing) Res.string.tv_remote_pause else Res.string.tv_remote_play), 76, primary = true) {
                send(if (playing) "pause" else "play")
            }
        }
    }
}

@Composable
private fun RoundControl(icon: WpIcon, label: String, size: Int, primary: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).clip(CircleShape).semantics(mergeDescendants = true) { contentDescription = label; role = Role.Button }
        .wpTap(i, onClick).background(if (primary) c.primary else c.fill2), contentAlignment = Alignment.Center) {
        WpIconView(icon, size * 0.4f, if (primary) c.textOnPrimary else c.text1)
    }
}

/** A note on the passage the TV shows, written on the phone; kept on the phone and sent later when the server is away. */
@Composable
private fun NoteHere(model: AppModel, now: RemoteNow, done: (String) -> Unit) {
    val c = wp.colors
    val words = rememberTextFieldState()
    val scope = rememberCoroutineScope()
    val client = model.client ?: return
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpField(words, stringResource(Res.string.tv_remote_note_hint), Modifier.fillMaxWidth(), icon = null, lines = 4, autoFocus = true)
        WpButton(stringResource(Res.string.tv_remote_note_save), {
            val passage = now.passage ?: return@WpButton
            val localNotes = model.waitingNotes
            val reader = (model.session as? Session.Reader)?.profile?.id
            val quote = passage.take(4000).dropLastWhile { it.isHighSurrogate() }
            val note = ReaderNoteInput(now.href!!, now.passageStart!!, minOf(now.passageEnd!!, now.passageStart!! + quote.length), quote, words.text.toString().trim(),
                now.chapter?.filter { it.isDigit() }?.toIntOrNull(), operationUuid())
            scope.launch {
                runCatching { client.addNote(now.bookId!!, note, expectedReader = reader) }
                    .onSuccess { words.clearText(); done(tr(Res.string.tv_remote_note_saved)) }
                    .onFailure { e ->
                        if (!worthRetrying(e)) { done(tr(Res.string.tv_remote_note_failed, failure(e).message)); return@onFailure }
                        if (!localNotes.add(now.bookId!!, note, attempted = true)) {
                            model.notice = noteNotSaved
                            return@onFailure
                        }
                        words.clearText(); done(tr(Res.string.tv_remote_note_kept))
                    }
            }
        }, compact = true, enabled = words.text.isNotBlank())
        WpText(stringResource(Res.string.tv_remote_note_pinned), 13f, c.text3)
    }
}

/**
 * On Home, when one of the reader's TVs has a book open: which one, and a way to its remote. Asks
 * every 15 seconds while Home is open; shows nothing when no TV is reading.
 */
@Composable
internal fun TvReadingStrip(model: AppModel, modifier: Modifier = Modifier) {
    val c = wp.colors
    val client = model.client ?: return
    if (model.session !is Session.Reader) return
    var showing by remember { mutableStateOf<RemoteNow?>(null) }
    LaunchedEffect(client) {
        while (true) {
            showing = runCatching {
                client.devices().firstNotNullOfOrNull { d ->
                    runCatching { client.remoteNow(d.id) }.getOrNull()?.takeIf { it.live && it.bookId != null && it.mode != "home" }
                }
            }.getOrNull()
            delay(15_000)
        }
    }
    val now = showing ?: return
    val i = rememberInteraction()
    Row(modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill2)
        .semantics(mergeDescendants = true) { role = Role.Button }
        .wpTap(i, { model.open(Route.Remote(now.deviceId, now.device)) }).padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.tv, 22f, c.text1)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(stringResource(Res.string.tv_remote_reading_on, now.device), 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            WpText(listOfNotNull(now.title, now.chapter).joinToString(", "), 13f, c.text2, maxLines = 1)
        }
        WpText(stringResource(Res.string.tv_remote_remote), 15f, c.text1, weight = FontWeight.Medium)
        WpIconView(WpIcons.chevronRight, 16f, c.text3)
    }
}
