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
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.client.NoteRevision
import wordperch.client.NotebookSuggestion
import wordperch.client.ReaderNote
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
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.operationUuid

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

private fun ago(at: Long): String {
    val s = (nowSeconds() - at).coerceAtLeast(0)
    return when {
        s < 60 -> "just now"
        s < 3600 -> "${s / 60} min ago"
        s < 86_400 -> "${s / 3600} h ago"
        s < 2 * 86_400 -> "yesterday"
        else -> "${s / 86_400} days ago"
    }
}

/** The back row every full screen starts with. */
@Composable
private fun BackRow(model: AppModel) {
    val c = wp.colors
    val back = rememberInteraction()
    Row(Modifier.height(44.dp).wpTap(back, { model.back() }), horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.chevronLeft, 20f, c.text1)
        WpText(model.backLabel, 17f, c.text1)
    }
}

@Composable
internal fun Page(model: AppModel, surface: Modifier = Modifier, footer: (@Composable () -> Unit)? = null, content: @Composable () -> Unit) {
    val phone = wp.isPhone
    val edge = if (phone) 20.dp else 40.dp
    Column(surface.fillMaxSize().imePadding().padding(horizontal = edge)
        .padding(top = if (phone) 2.dp else 32.dp, bottom = if (phone) 12.dp else 28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.widthIn(max = 900.dp).fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(18.dp)) {
            BackRow(model)
            content()
        }
        if (footer != null) Column(Modifier.widthIn(max = 900.dp).fillMaxWidth()) { footer() }
    }
}

/** On the Notebook: how many changes WordPerch suggests, opening the list. Shows nothing when there are none. */
@Composable
internal fun SuggestionsRow(model: AppModel, modifier: Modifier = Modifier) {
    val c = wp.colors
    val client = model.client ?: return
    var count by remember { mutableIntStateOf(0) }
    LaunchedEffect(client, model.route) { count = runCatching { client.notebookSuggestions().size }.getOrDefault(count) }
    if (count == 0) return
    val i = rememberInteraction()
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.fill1).wpTap(i, { model.open(Route.NoteSuggestions) })
            .padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(WpIcons.notebookPen, 18f, c.text2)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(if (count == 1) "1 suggested change" else "$count suggested changes", 16f, c.text1, weight = FontWeight.Medium)
            WpText("Merges, tags and filing WordPerch noticed in your notes.", 13f, c.text3, maxLines = 2)
        }
        WpIconView(WpIcons.chevronRight, 18f, c.text3)
    }
}

private fun kindLabel(kind: String) = when (kind) { "merge" -> "Merge two notes"; "tag" -> "Add a tag"; else -> "File under a chapter" }

/** How a note reads in a comparison: the reader's words, or the passage for a highlight. */
@Composable
private fun NoteFace(label: String, note: ReaderNote, muted: Boolean, modifier: Modifier = Modifier) {
    val c = wp.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, 13f, c.text3, weight = FontWeight.Medium)
        WpText(note.quote, 16f, if (muted) c.text3 else c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
        if (note.body.isNotBlank()) WpText(note.body, 16f, if (muted) c.text3 else c.text1, maxLines = 6, lineHeight = 1.4f)
        WpText(note.chapter?.let { "Chapter $it" } ?: "Not filed under a chapter", 12f, c.text3)
    }
}

/**
 * Suggested changes (F-14): merge, tag and file, each with Accept or Skip, and Accept all. They are WordPerch's
 * until accepted; a merge shows the notes before and the one note after. Accept all makes one revision per note,
 * and sending it again after a lost reply changes nothing more.
 */
@Composable
fun NoteSuggestionsScreen(model: AppModel) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val list = remember { mutableStateListOf<NotebookSuggestion>() }
    var loaded by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var tries by remember { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    // One id per Accept all, kept for retries of the same press.
    var operation by remember { mutableStateOf(operationUuid()) }
    LaunchedEffect(client, tries) {
        runCatching { client.notebookSuggestions() }
            .onSuccess { list.clear(); list.addAll(it); loaded = true; failed = null }
            .onFailure { failed = failure(it) }
    }
    fun accept(ids: List<String>, op: String) {
        busy = true
        scope.launch {
            runCatching { client.acceptSuggestions(op, ids) }
                .onSuccess { r ->
                    list.removeAll { it.id in r.accepted || it.id in r.stale }
                    operation = operationUuid()
                    val n = r.changed.size
                    model.notice = buildString {
                        append(if (n == 1) "1 note changed." else "$n notes changed.")
                        if (r.stale.isNotEmpty()) append(" ${r.stale.size} no longer applied, because the note changed.")
                    }
                    if (r.stale.isNotEmpty()) tries++
                }
                .onFailure { model.notice = "Couldn't change your notes. ${failure(it).message}" }
            busy = false
        }
    }
    val surface = if (wp.reduceMotion) {
        // With no transition, WebKit can present the previous frame even after semantics
        // update. Invalidate drawing once on the following frame, without motion or a timer.
        val paint = remember { mutableIntStateOf(0) }
        LaunchedEffect(loaded, list.size, busy, failed) {
            withFrameNanos { }
            paint.intValue++
        }
        Modifier.drawWithContent {
            paint.intValue // Subscribe only the draw phase.
            drawContent()
        }
    } else Modifier
    Page(model, surface = surface) {
        WpText("Suggested changes", if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        WpText("Suggested by WordPerch from your notes. Nothing changes until you accept, and every change can be undone from a note's history.",
            16f, c.text2, lineHeight = 1.45f)
        when {
            failed != null && !loaded -> Failed(model, failed!!, { tries++ })
            !loaded -> Skeletons(3)
            list.isEmpty() -> WpText("Nothing to suggest right now.", 17f, c.text2)
            else -> {
                if (list.size > 1) WpButton("Accept all ${list.size}", { accept(list.map { it.id }, operation) }, enabled = !busy)
                for (s in list.toList()) Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    WpText(kindLabel(s.kind), 15f, c.text1, weight = FontWeight.SemiBold)
                    WpText(s.reason, 15f, c.text2, lineHeight = 1.4f)
                    when (s.kind) {
                        "merge" -> {
                            if (phone) {
                                NoteFace("Before", s.note, true)
                                s.other?.let { NoteFace("And", it, true) }
                            } else Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                                NoteFace("Before", s.note, true, Modifier.weight(1f))
                                s.other?.let { NoteFace("And", it, true, Modifier.weight(1f)) }
                            }
                            NoteFace("After, one note", s.after, false)
                        }
                        "tag" -> {
                            NoteFace("Before", s.note, true)
                            NoteFace("After", s.after, false)
                            WpText("Added  #${s.value}", 16f, c.text1, weight = FontWeight.SemiBold)
                        }
                        else -> {
                            WpText(s.note.quote, 16f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.4f)
                            WpText("${s.note.chapter?.let { "Chapter $it" } ?: "No chapter"}  →  Chapter ${s.value}", 15f, c.text1, weight = FontWeight.Medium)
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpButton("Accept", { accept(listOf(s.id), operationUuid()) }, enabled = !busy, compact = true)
                        WpButton("Skip", {
                            scope.launch {
                                runCatching { client.skipSuggestion(s.id) }
                                    .onSuccess { list.removeAll { it.id == s.id } }
                                    .onFailure { model.notice = "Couldn't skip it. ${failure(it).message}" }
                            }
                        }, kind = ButtonKind.SECONDARY, enabled = !busy, compact = true)
                    }
                }
            }
        }
    }
}

private fun reasonLabel(r: NoteRevision): String = r.reason.split('+').joinToString(", ") {
    when (it) {
        "created" -> "Made"; "edit" -> "Edited"; "restore" -> "Restored an earlier version"; "merge" -> "Merged with another note"
        "tag" -> "Tag added"; "file" -> "Filed under ${r.chapter?.let { c -> "Chapter $c" } ?: "a chapter"}"; "place" -> "Moved to the new file"
        else -> "Changed"
    }
}.replaceFirstChar { it.uppercase() }

/** A note's revisions, newest first; an earlier one can be restored, which makes it the newest. */
@Composable
fun NoteHistoryScreen(model: AppModel, route: Route.NoteHistory) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    val list = remember { mutableStateListOf<NoteRevision>() }
    var loaded by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf<Load.Failed?>(null) }
    var tries by remember { mutableIntStateOf(0) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(client, tries) {
        runCatching { client.noteRevisions(route.noteId) }
            .onSuccess { list.clear(); list.addAll(it); loaded = true; failed = null }
            .onFailure { failed = failure(it) }
    }
    Page(model) {
        WpText("Note history", if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        if (route.bookTitle.isNotBlank()) WpText(route.bookTitle, 16f, c.text2)
        when {
            failed != null && !loaded -> Failed(model, failed!!, { tries++ })
            !loaded -> Skeletons(3)
            else -> {
                val current = list.firstOrNull { it.current }?.revision ?: list.maxOfOrNull { it.revision } ?: 1
                for (r in list.toList()) Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(if (r.current) c.fill2 else c.fill1).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        WpText(if (r.current) "Now" else "Version ${r.revision}", 15f, c.text1, weight = FontWeight.SemiBold)
                        WpText("${reasonLabel(r)}, ${ago(r.createdAt)}", 13f, c.text3, Modifier.weight(1f), maxLines = 2)
                    }
                    WpText(r.quote, 16f, c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
                    if (r.body.isNotBlank()) WpText(r.body, 16f, c.text1, lineHeight = 1.4f)
                    r.merged?.let { WpText("Took in: “${it.take(160)}”", 13f, c.text3, maxLines = 3) }
                    if (!r.current) WpButton("Restore this version", {
                        busy = true
                        scope.launch {
                            runCatching { client.restoreNote(route.noteId, r.revision, current) }
                                .onSuccess { model.notice = "Restored. The note's history keeps every version."; tries++ }
                                .onFailure { e ->
                                    model.notice = if (e is ApiException && e.code == "note_changed") "This note changed on another device. Here is its history now."
                                        else "Couldn't restore it. ${failure(e).message}"
                                    tries++
                                }
                            busy = false
                        }
                    }, kind = ButtonKind.SECONDARY, enabled = !busy, compact = true)
                }
            }
        }
    }
}

/** A choice in the export screen: a title, what it means, and a switch or a mark that it's picked. */
@Composable
private fun ChoiceRow(title: String, about: String, on: Boolean, radio: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(if (radio && on) c.fill2 else c.fill1)
            .then(if (enabled) Modifier.wpTap(i, onClick) else Modifier).padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(title, 16f, if (enabled) c.text1 else c.text3, weight = FontWeight.Medium)
            WpText(about, 13f, c.text3, maxLines = 3)
        }
        if (radio) { if (on) WpIconView(WpIcons.check, 20f, c.text1) } else wordperch.ui.kit.WpSwitch(on)
    }
}

/**
 * Export (F-14): the format (everything in a ZIP, Markdown files for an editor such as Obsidian, or the
 * WordPerch archive alone), the folder Markdown files go in, what an everything export holds, and one book or all.
 */
@Composable
fun ExportScreen(model: AppModel, route: Route.Export) {
    val c = wp.colors
    val phone = wp.isPhone
    val client = model.client ?: return
    val scope = rememberCoroutineScope()
    var format by remember { mutableStateOf("zip") }
    var notes by remember { mutableStateOf(true) }
    var reading by remember { mutableStateOf(true) }
    var ask by remember { mutableStateOf(true) }
    var oneBook by remember { mutableStateOf(route.bookId != null) }
    val folder = androidx.compose.foundation.text.input.rememberTextFieldState("WordPerch")
    var busy by remember { mutableStateOf(false) }
    Page(model, footer = {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            val target = if (oneBook) route.bookTitle.ifBlank { "This book" } else "Every book"
            WpText("${format.uppercase()}  ·  $target", 15f, c.text2, Modifier.weight(1f), maxLines = 2)
            WpButton("Download", {
                busy = true
                scope.launch {
                    val options = wordperch.client.ExportOptions(format, notes, reading, ask, folder.text.toString().trim().ifEmpty { "WordPerch" },
                        route.bookId?.takeIf { oneBook })
                    runCatching { model.platform.openUrl(client.exportLink(options)) }
                        .onSuccess { model.notice = "Your export is downloading." }
                        .onFailure { model.notice = "Couldn't export. ${failure(it).message}" }
                    busy = false
                }
            }, icon = WpIcons.download, enabled = !busy && (format != "zip" || notes || reading || ask))
        }
    }) {
        WpText("Export", if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        WpText("Everything comes from ${model.serverName}. WordPerch keeps no copy anywhere else.", 16f, c.text2, lineHeight = 1.45f)
        WpText("Format", 13f, c.text3, weight = FontWeight.Medium)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ChoiceRow("Everything, in one ZIP", "Notes as Markdown, reading as CSV, Ask as JSON, and wordperch.json to put it back.", format == "zip", true) { format = "zip" }
            ChoiceRow("Markdown files", "A file per note, with its WordPerch id and version, for Obsidian or any editor.", format == "markdown", true) { format = "markdown" }
            ChoiceRow("WordPerch archive", "wordperch.json alone, to import on another WordPerch server.", format == "json", true) { format = "json" }
        }
        if (format == "markdown") {
            WpText("Folder", 13f, c.text3, weight = FontWeight.Medium)
            wordperch.ui.kit.WpField(folder, "Folder name", Modifier.fillMaxWidth(), icon = null)
            WpText("Unzip it into your vault: each book gets a folder of notes and a page listing them.", 13f, c.text3)
        }
        if (format == "zip") {
            WpText("What goes in", 13f, c.text3, weight = FontWeight.Medium)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceRow("Notes and highlights", "notes.md, by book, with each passage.", notes, false) { notes = !notes }
                ChoiceRow("Reading", "Where you are in each book, and a Goodreads file.", reading, false) { reading = !reading }
                ChoiceRow("Ask history", "Your questions and how far each answer could read.", ask, false) { ask = !ask }
            }
        }
        if (route.bookId != null) {
            WpText("Books", 13f, c.text3, weight = FontWeight.Medium)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceRow("Only ${route.bookTitle.ifBlank { "this book" }}", "Just this book's notes and reading.", oneBook, true) { oneBook = true }
                ChoiceRow("Every book", "Everything you've read and kept.", !oneBook, true) { oneBook = false }
            }
        }
    }
}
