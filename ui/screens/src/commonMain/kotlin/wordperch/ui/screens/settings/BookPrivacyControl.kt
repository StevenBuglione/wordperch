package wordperch.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.client.WordPerchClient
import wordperch.study.BookPrivacy
import wordperch.ui.kit.*
import wordperch.ui.screens.presentOnChange

/** A confirmed book policy is independent of the reader's general model preferences. */
@Composable
internal fun BookPrivacyControl(
    client: WordPerchClient, reader: String, book: String, initial: BookPrivacy,
    title: String? = null, onRead: (BookPrivacy) -> Unit = {},
) = key(client, reader, book) {
    val scope = rememberCoroutineScope()
    var policy by remember { mutableStateOf<BookPrivacy?>(initial) }
    var confirming by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }
    fun accept(value: BookPrivacy) {
        policy = value
        onRead(value)
    }
    fun checkReader(e: Throwable): Boolean {
        if (e !is ApiException || e.code != "checkpoint_reader_changed") return false
        policy = null
        message = "Your profile changed. Reopen WordPerch before editing privacy."
        return true
    }
    // Never retry a PUT automatically, even when the original receipt is lost.
    suspend fun refresh(conflict: Boolean) {
        try {
            val latest = client.intelligence(book = book, expectedReader = reader)
            accept(BookPrivacy(latest.bookRevision, latest.bookPrivate))
            message = if (conflict) "Privacy changed on another device. Showing the latest setting."
                else "Checked the current setting on your server."
        } catch (e: CancellationException) { throw e }
        catch (e: Throwable) {
            policy = null
            if (!checkReader(e)) message = "Couldn’t verify privacy. Check your connection."
        }
    }
    fun submit(previous: BookPrivacy?) {
        if (busy || previous != policy) return
        confirming = false
        busy = true
        message = null
        scope.launch {
            try {
                if (previous == null) refresh(false) else {
                    val request = previous.copy(private = !previous.private)
                    val reply = client.bookPrivacy(book, request, reader)
                    if (reply == request.copy(revision = previous.revision + 1)) accept(reply)
                    else refresh(false)
                }
            } catch (e: CancellationException) { throw e }
            catch (e: Throwable) {
                // Kotlin/Wasm surfaces a failed fetch as a JavaScript Throwable.
                if (!checkReader(e)) refresh(e is ApiException && e.status == 409)
            } finally { busy = false }
        }
    }
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val current = policy
    val size = if (tv) 22f else 14f
    val frame = if (wp.reduceMotion) Modifier.presentOnChange(current, busy, confirming, message) else Modifier
    Column(frame.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill2).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (!title.isNullOrBlank()) Row(verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            WpIconView(WpIcons.shieldCheck, 16f, c.text2)
            WpText(title, size, c.text2, Modifier.weight(1f), maxLines = 2)
        }
        if (current != null) {
            Row(Modifier.fillMaxWidth().heightIn(min = if (tv) 64.dp else 44.dp)
                .wpTap(i, {
                    if (current.private) confirming = true else submit(current)
                }, role = Role.Switch, enabled = !busy && !confirming)
                .semantics(mergeDescendants = true) { toggleableState = ToggleableState(current.private) }
                .clip(RoundedCornerShape(10.dp)).then(if (i.focused || i.hovered) Modifier.background(c.control) else Modifier),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WpText("Keep this book private", if (tv) 26f else 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
                if (tv) WpText(if (current.private) "On" else "Off", 24f, c.text2) else WpSwitch(current.private)
            }
            WpText(when {
                confirming -> "Allow personal AI for this book again? Nothing is sent by changing this setting."
                current.private -> "Only sources and models on this server are available for this book on your profile."
                else -> "Turn on to block personal AI for this book across your devices."
            }, size, c.text2, lineHeight = 1.35f)
            if (confirming) {
                val cancel = remember { FocusRequester() }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpButton("Cancel", { confirming = false }, Modifier.focusRequester(cancel), kind = ButtonKind.SECONDARY)
                    WpButton("Use usual settings", { submit(current) }, kind = ButtonKind.SECONDARY)
                }
                LaunchedEffect(Unit) { cancel.requestFocus() }
            }
        } else WpButton("Check privacy", { submit(null) }, kind = ButtonKind.SECONDARY, enabled = !busy)
        (if (busy) "Checking privacy…" else message)?.let {
            WpText(it, size, if (current == null) c.error else c.text2,
                Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}
