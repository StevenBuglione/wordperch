package wordperch.ui.screens.notebook

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.NoteDraft
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.shortTyping

/**
 * Finishing a note started on the TV (F-13): the passage it is pinned to, the words the TV heard, ready to
 * change, then Save note. It is saved with the draft's own id, so it becomes that one note whichever device
 * sends it, however often, and the draft leaves the Inbox.
 */
@Composable
fun FinishNoteScreen(model: AppModel, draftId: String) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var draft by remember { mutableStateOf<NoteDraft?>(null) }
    var gone by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var title by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val words = rememberTextFieldState()
    var tries by remember { mutableStateOf(0) }
    LaunchedEffect(client, draftId, tries) {
        failed = null
        runCatching { client.noteDrafts().firstOrNull { it.id == draftId } }
            .onSuccess { d ->
                draft = d; gone = d == null
                if (d != null) {
                    words.setTextAndPlaceCursorAtEnd(d.body)
                    title = runCatching { client.book(d.bookId).title }.getOrNull()
                }
            }
            .onFailure { failed = failure(it) }
    }

    Column(
        Modifier.widthIn(max = 680.dp).fillMaxSize().imePadding()
            .padding(start = if (phone) 20.dp else 40.dp, end = if (phone) 20.dp else 40.dp, top = if (phone) 2.dp else 40.dp, bottom = 14.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        val typing = shortTyping()
        val back = rememberInteraction()
        if (!typing) Row(Modifier.height(44.dp).wpTap(back, { model.back() }), horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.chevronLeft, 20f, c.text1)
            WpText(model.backLabel, 17f, c.text1)
        }
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            if (!typing) WpText("Finish your note", if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
            val d = draft
            when {
                failed != null -> Failed(model, failed!!, { tries++ })
                gone -> WpText("This note was finished or let go already. Notes you save are in your notebook.", 17f, c.text2)
                d == null -> Skeletons(3)
                else -> {
                    if (!typing) WpText(listOfNotNull("Started on ${d.fromDevice ?: "another device"}", title, d.chapter?.let { "Chapter $it" }).joinToString(", "),
                        15f, c.text3)
                    // The passage, in the book's own type.
                    if (!typing) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        WpText("The passage", 13f, c.text3, weight = FontWeight.Medium)
                        WpText(d.quote, 18f, c.text1, book = true, maxLines = 8, lineHeight = 1.5f)
                    }
                    WpField(words, if (d.body.isBlank()) "Write your note" else "Your note", Modifier.fillMaxWidth(), icon = null, lines = 5, autoFocus = d.body.isBlank())
                    problem?.let { WpText(it, 15f, c.text2) }
                    WpButton("Let it go", {
                        saving = true
                        scope.launch {
                            runCatching { client.discardNoteDraft(d.id) }
                                .onSuccess { model.notice = "Let go. Nothing was saved."; model.back() }
                                .onFailure { saving = false; problem = "Couldn't let it go. ${failure(it).message}" }
                        }
                    }, kind = ButtonKind.DIMMED, enabled = !saving, compact = true)
                }
            }
        }
        val d = draft
        if (d != null && !gone && failed == null) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpButton("Save note", {
                    saving = true; problem = null
                    val localNotes = model.waitingNotes
                    val reader = (model.session as? Session.Reader)?.profile?.id
                    val note = ReaderNoteInput(d.href, d.start, d.end, d.quote, words.text.toString().trim(), d.chapter, d.id)
                    scope.launch {
                        runCatching { client.addNote(d.bookId, note, expectedReader = reader) }
                            .onSuccess { model.notice = "Saved to your notebook."; model.back() }
                            .onFailure { e ->
                                if (worthRetrying(e)) {
                                    // Kept on this device and sent once the server is back; still the same one note.
                                    if (!localNotes.add(d.bookId, note, attempted = true)) {
                                        saving = false
                                        problem = noteNotSaved
                                        return@onFailure
                                    }
                                    model.notice = "Saved on this device. It goes to your server once it's back."; model.back()
                                } else { saving = false; problem = "Couldn't save your note. ${failure(e).message}" }
                            }
                    }
                }, Modifier.weight(1f), enabled = !saving, icon = WpIcons.check)
                WpButton("Read there", { model.open(Route.Reader(d.bookId, title ?: "", "${d.href}#${d.start}")) },
                    modifier = Modifier.weight(1f), kind = ButtonKind.SECONDARY, enabled = !saving)
            }
        }
    }
}
