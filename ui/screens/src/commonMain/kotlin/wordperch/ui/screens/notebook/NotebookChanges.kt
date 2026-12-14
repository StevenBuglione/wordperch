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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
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
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.i18n.plural
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.notes_accept
import wordperch.ui.screens.resources.notes_added_tag
import wordperch.ui.screens.resources.notes_after
import wordperch.ui.screens.resources.notes_after_one
import wordperch.ui.screens.resources.notes_and
import wordperch.ui.screens.resources.notes_before
import wordperch.ui.screens.resources.notes_chapter
import wordperch.ui.screens.resources.notes_export_archive
import wordperch.ui.screens.resources.notes_export_archive_about
import wordperch.ui.screens.resources.notes_export_ask
import wordperch.ui.screens.resources.notes_export_ask_about
import wordperch.ui.screens.resources.notes_export_books
import wordperch.ui.screens.resources.notes_export_contents
import wordperch.ui.screens.resources.notes_export_download
import wordperch.ui.screens.resources.notes_export_every_about
import wordperch.ui.screens.resources.notes_export_every_book
import wordperch.ui.screens.resources.notes_export_failed
import wordperch.ui.screens.resources.notes_export_folder
import wordperch.ui.screens.resources.notes_export_folder_name
import wordperch.ui.screens.resources.notes_export_format
import wordperch.ui.screens.resources.notes_export_intro
import wordperch.ui.screens.resources.notes_export_markdown
import wordperch.ui.screens.resources.notes_export_markdown_about
import wordperch.ui.screens.resources.notes_export_notes
import wordperch.ui.screens.resources.notes_export_notes_about
import wordperch.ui.screens.resources.notes_export_only
import wordperch.ui.screens.resources.notes_export_only_about
import wordperch.ui.screens.resources.notes_export_only_this
import wordperch.ui.screens.resources.notes_export_reading
import wordperch.ui.screens.resources.notes_export_reading_about
import wordperch.ui.screens.resources.notes_export_started
import wordperch.ui.screens.resources.notes_export_summary
import wordperch.ui.screens.resources.notes_export_this_book
import wordperch.ui.screens.resources.notes_export_title
import wordperch.ui.screens.resources.notes_export_vault
import wordperch.ui.screens.resources.notes_export_zip
import wordperch.ui.screens.resources.notes_export_zip_about
import wordperch.ui.screens.resources.notes_history
import wordperch.ui.screens.resources.notes_history_changed
import wordperch.ui.screens.resources.notes_history_days
import wordperch.ui.screens.resources.notes_history_hours
import wordperch.ui.screens.resources.notes_history_just_now
import wordperch.ui.screens.resources.notes_history_line
import wordperch.ui.screens.resources.notes_history_minutes
import wordperch.ui.screens.resources.notes_history_now
import wordperch.ui.screens.resources.notes_history_restore
import wordperch.ui.screens.resources.notes_history_restore_failed
import wordperch.ui.screens.resources.notes_history_restored
import wordperch.ui.screens.resources.notes_history_took_in
import wordperch.ui.screens.resources.notes_history_version
import wordperch.ui.screens.resources.notes_history_yesterday
import wordperch.ui.screens.resources.notes_move_to_chapter
import wordperch.ui.screens.resources.notes_no_chapter
import wordperch.ui.screens.resources.notes_not_filed
import wordperch.ui.screens.resources.notes_reason_changed
import wordperch.ui.screens.resources.notes_reason_edited
import wordperch.ui.screens.resources.notes_reason_filed
import wordperch.ui.screens.resources.notes_reason_filed_in
import wordperch.ui.screens.resources.notes_reason_made
import wordperch.ui.screens.resources.notes_reason_merged
import wordperch.ui.screens.resources.notes_reason_moved
import wordperch.ui.screens.resources.notes_reason_restored
import wordperch.ui.screens.resources.notes_reason_tagged
import wordperch.ui.screens.resources.notes_skip
import wordperch.ui.screens.resources.notes_skip_failed
import wordperch.ui.screens.resources.notes_suggestion_file
import wordperch.ui.screens.resources.notes_suggestion_merge
import wordperch.ui.screens.resources.notes_suggestion_tag
import wordperch.ui.screens.resources.notes_suggestions_about
import wordperch.ui.screens.resources.notes_suggestions_accept_all
import wordperch.ui.screens.resources.notes_suggestions_changed
import wordperch.ui.screens.resources.notes_suggestions_count
import wordperch.ui.screens.resources.notes_suggestions_failed
import wordperch.ui.screens.resources.notes_suggestions_intro
import wordperch.ui.screens.resources.notes_suggestions_none
import wordperch.ui.screens.resources.notes_suggestions_stale
import wordperch.ui.screens.resources.notes_suggestions_title
import wordperch.ui.screens.reader.operationUuid

@OptIn(kotlin.time.ExperimentalTime::class)
private fun nowSeconds(): Long = kotlin.time.Clock.System.now().epochSeconds

/** How long ago [at] was, as it follows a revision's reason: "just now", "5 min ago", "3 h ago", "yesterday". */
@Composable
private fun ago(at: Long): String {
    val s = (nowSeconds() - at).coerceAtLeast(0)
    return when {
        s < 60 -> stringResource(Res.string.notes_history_just_now)
        s < 3600 -> (s / 60).toInt().let { pluralStringResource(Res.plurals.notes_history_minutes, it, it) }
        s < 86_400 -> (s / 3600).toInt().let { pluralStringResource(Res.plurals.notes_history_hours, it, it) }
        s < 2 * 86_400 -> stringResource(Res.string.notes_history_yesterday)
        else -> (s / 86_400).toInt().let { pluralStringResource(Res.plurals.notes_history_days, it, it) }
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
            WpText(pluralStringResource(Res.plurals.notes_suggestions_count, count, count), 16f, c.text1, weight = FontWeight.Medium)
            WpText(stringResource(Res.string.notes_suggestions_about), 13f, c.text3, maxLines = 2)
        }
        WpIconView(WpIcons.chevronRight, 18f, c.text3)
    }
}

private fun kindLabel(kind: String): StringResource = when (kind) {
    "merge" -> Res.string.notes_suggestion_merge
    "tag" -> Res.string.notes_suggestion_tag
    else -> Res.string.notes_suggestion_file
}

/** How a note reads in a comparison: the reader's words, or the passage for a highlight. */
@Composable
private fun NoteFace(label: String, note: ReaderNote, muted: Boolean, modifier: Modifier = Modifier) {
    val c = wp.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(label, 13f, c.text3, weight = FontWeight.Medium)
        WpText(note.quote, 16f, if (muted) c.text3 else c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
        if (note.body.isNotBlank()) WpText(note.body, 16f, if (muted) c.text3 else c.text1, maxLines = 6, lineHeight = 1.4f)
        WpText(note.chapter?.let { stringResource(Res.string.notes_chapter, it) } ?: stringResource(Res.string.notes_not_filed), 12f, c.text3)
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
                    val changed = plural(Res.plurals.notes_suggestions_changed, n, n)
                    model.notice = if (r.stale.isEmpty()) changed
                        else changed + " " + plural(Res.plurals.notes_suggestions_stale, r.stale.size, r.stale.size)
                    if (r.stale.isNotEmpty()) tries++
                }
                .onFailure { model.notice = tr(Res.string.notes_suggestions_failed, failure(it).message) }
            busy = false
        }
    }
    val surface = if (wp.reduceMotion) Modifier.presentOnChange(loaded, list.size, busy, failed) else Modifier
    Page(model, surface = surface) {
        WpText(stringResource(Res.string.notes_suggestions_title), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        WpText(stringResource(Res.string.notes_suggestions_intro),
            16f, c.text2, lineHeight = 1.45f)
        when {
            failed != null && !loaded -> Failed(model, failed!!, { tries++ })
            !loaded -> Skeletons(3)
            list.isEmpty() -> WpText(stringResource(Res.string.notes_suggestions_none), 17f, c.text2)
            else -> {
                if (list.size > 1) WpButton(stringResource(Res.string.notes_suggestions_accept_all, list.size), { accept(list.map { it.id }, operation) }, enabled = !busy)
                for (s in list.toList()) Column(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(c.fill1).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    WpText(stringResource(kindLabel(s.kind)), 15f, c.text1, weight = FontWeight.SemiBold)
                    WpText(s.reason, 15f, c.text2, lineHeight = 1.4f)
                    when (s.kind) {
                        "merge" -> {
                            val beforeLabel = stringResource(Res.string.notes_before)
                            val andLabel = stringResource(Res.string.notes_and)
                            if (phone) {
                                NoteFace(beforeLabel, s.note, true)
                                s.other?.let { NoteFace(andLabel, it, true) }
                            } else Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                                NoteFace(beforeLabel, s.note, true, Modifier.weight(1f))
                                s.other?.let { NoteFace(andLabel, it, true, Modifier.weight(1f)) }
                            }
                            NoteFace(stringResource(Res.string.notes_after_one), s.after, false)
                        }
                        "tag" -> {
                            NoteFace(stringResource(Res.string.notes_before), s.note, true)
                            NoteFace(stringResource(Res.string.notes_after), s.after, false)
                            WpText(stringResource(Res.string.notes_added_tag, s.value.toString()), 16f, c.text1, weight = FontWeight.SemiBold)
                        }
                        else -> {
                            WpText(s.note.quote, 16f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.4f)
                            val from = s.note.chapter?.let { stringResource(Res.string.notes_chapter, it) } ?: stringResource(Res.string.notes_no_chapter)
                            WpText(stringResource(Res.string.notes_move_to_chapter, from, s.value.toString()), 15f, c.text1, weight = FontWeight.Medium)
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpButton(stringResource(Res.string.notes_accept), { accept(listOf(s.id), operationUuid()) }, enabled = !busy, compact = true)
                        WpButton(stringResource(Res.string.notes_skip), {
                            scope.launch {
                                runCatching { client.skipSuggestion(s.id) }
                                    .onSuccess { list.removeAll { it.id == s.id } }
                                    .onFailure { model.notice = tr(Res.string.notes_skip_failed, failure(it).message) }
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
        "created" -> tr(Res.string.notes_reason_made)
        "edit" -> tr(Res.string.notes_reason_edited)
        "restore" -> tr(Res.string.notes_reason_restored)
        "merge" -> tr(Res.string.notes_reason_merged)
        "tag" -> tr(Res.string.notes_reason_tagged)
        "file" -> r.chapter?.let { c -> tr(Res.string.notes_reason_filed_in, c) } ?: tr(Res.string.notes_reason_filed)
        "place" -> tr(Res.string.notes_reason_moved)
        else -> tr(Res.string.notes_reason_changed)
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
        WpText(stringResource(Res.string.notes_history), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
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
                        WpText(if (r.current) stringResource(Res.string.notes_history_now) else stringResource(Res.string.notes_history_version, r.revision), 15f, c.text1, weight = FontWeight.SemiBold)
                        WpText(stringResource(Res.string.notes_history_line, reasonLabel(r), ago(r.createdAt)), 13f, c.text3, Modifier.weight(1f), maxLines = 2)
                    }
                    WpText(r.quote, 16f, c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
                    if (r.body.isNotBlank()) WpText(r.body, 16f, c.text1, lineHeight = 1.4f)
                    r.merged?.let { WpText(stringResource(Res.string.notes_history_took_in, it.take(160)), 13f, c.text3, maxLines = 3) }
                    if (!r.current) WpButton(stringResource(Res.string.notes_history_restore), {
                        busy = true
                        scope.launch {
                            runCatching { client.restoreNote(route.noteId, r.revision, current) }
                                .onSuccess { model.notice = tr(Res.string.notes_history_restored); tries++ }
                                .onFailure { e ->
                                    model.notice = if (e is ApiException && e.code == "note_changed") tr(Res.string.notes_history_changed)
                                        else tr(Res.string.notes_history_restore_failed, failure(e).message)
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
            val target = if (oneBook) route.bookTitle.ifBlank { stringResource(Res.string.notes_export_this_book) }
                else stringResource(Res.string.notes_export_every_book)
            WpText(stringResource(Res.string.notes_export_summary, format.uppercase(), target), 15f, c.text2, Modifier.weight(1f), maxLines = 2)
            WpButton(stringResource(Res.string.notes_export_download), {
                busy = true
                scope.launch {
                    val options = wordperch.client.ExportOptions(format, notes, reading, ask, folder.text.toString().trim().ifEmpty { "WordPerch" },
                        route.bookId?.takeIf { oneBook })
                    runCatching { model.platform.openUrl(client.exportLink(options)) }
                        .onSuccess { model.notice = tr(Res.string.notes_export_started) }
                        .onFailure { model.notice = tr(Res.string.notes_export_failed, failure(it).message) }
                    busy = false
                }
            }, icon = WpIcons.download, enabled = !busy && (format != "zip" || notes || reading || ask))
        }
    }) {
        WpText(stringResource(Res.string.notes_export_title), if (phone) 30f else 28f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Bold)
        WpText(stringResource(Res.string.notes_export_intro, model.serverName), 16f, c.text2, lineHeight = 1.45f)
        WpText(stringResource(Res.string.notes_export_format), 13f, c.text3, weight = FontWeight.Medium)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ChoiceRow(stringResource(Res.string.notes_export_zip), stringResource(Res.string.notes_export_zip_about), format == "zip", true) { format = "zip" }
            ChoiceRow(stringResource(Res.string.notes_export_markdown), stringResource(Res.string.notes_export_markdown_about), format == "markdown", true) { format = "markdown" }
            ChoiceRow(stringResource(Res.string.notes_export_archive), stringResource(Res.string.notes_export_archive_about), format == "json", true) { format = "json" }
        }
        if (format == "markdown") {
            WpText(stringResource(Res.string.notes_export_folder), 13f, c.text3, weight = FontWeight.Medium)
            wordperch.ui.kit.WpField(folder, stringResource(Res.string.notes_export_folder_name), Modifier.fillMaxWidth(), icon = null)
            WpText(stringResource(Res.string.notes_export_vault), 13f, c.text3)
        }
        if (format == "zip") {
            WpText(stringResource(Res.string.notes_export_contents), 13f, c.text3, weight = FontWeight.Medium)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ChoiceRow(stringResource(Res.string.notes_export_notes), stringResource(Res.string.notes_export_notes_about), notes, false) { notes = !notes }
                ChoiceRow(stringResource(Res.string.notes_export_reading), stringResource(Res.string.notes_export_reading_about), reading, false) { reading = !reading }
                ChoiceRow(stringResource(Res.string.notes_export_ask), stringResource(Res.string.notes_export_ask_about), ask, false) { ask = !ask }
            }
        }
        if (route.bookId != null) {
            WpText(stringResource(Res.string.notes_export_books), 13f, c.text3, weight = FontWeight.Medium)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val only = if (route.bookTitle.isBlank()) stringResource(Res.string.notes_export_only_this)
                    else stringResource(Res.string.notes_export_only, route.bookTitle)
                ChoiceRow(only, stringResource(Res.string.notes_export_only_about), oneBook, true) { oneBook = true }
                ChoiceRow(stringResource(Res.string.notes_export_every_book), stringResource(Res.string.notes_export_every_about), !oneBook, true) { oneBook = false }
            }
        }
    }
}
