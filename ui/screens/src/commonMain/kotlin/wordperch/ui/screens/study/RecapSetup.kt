package wordperch.ui.screens.study

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import wordperch.study.RecapScopes
import wordperch.study.StudyRequest
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt

/*
 * The personal recap's setup (#61): how much to cover, how long, and whose side, chosen before anything is sent.
 * The choices come from the reader's own history; this screen asks no model. On TV the remote meets them in order:
 * scope, Brief or Detailed, perspective, then Recap.
 */

internal enum class RecapScope(val label: String) { Chapter("This chapter"), Since("Since you last read"), All("Everything so far") }

/** A recap that came with no scope of its own starts here; one already scoped, resumed or compared does not. */
internal fun StudyRequest.needsRecapSetup() = mode == "recap" && !resumeOnly && noteId == null && from == null &&
    person == null && compareTo == null && operationId == null

/** "Chapters 3–5 · Up to Chapter 5, ‘The Crossing’": what a scope covers, ending at the reader's place. */
internal fun recapBoundary(scope: RecapScope, scopes: RecapScopes, chapter: Int?): String {
    val upTo = scopes.upTo ?: return ""
    val title = scopes.current?.title
    val end = "Up to Chapter $upTo" + (title?.let { ", ‘$it’" } ?: "")
    return when (scope) {
        RecapScope.Chapter -> chapter?.takeIf { it != upTo }?.let { "Chapter $it" } ?: "Chapter $upTo" + (title?.let { ", ‘$it’" } ?: "")
        RecapScope.Since -> scopes.since?.let { if (it.from == upTo) end else "Chapters ${it.from}–$upTo · $end" } ?: end
        RecapScope.All -> if (upTo == 1) end else "Chapters 1–$upTo · $end"
    }
}

/** The request a set of choices makes. Never past the reader's place: the server holds that line too. */
internal fun recapRequest(initial: StudyRequest, scope: RecapScope, scopes: RecapScopes, deep: Boolean, person: String?) = StudyRequest(
    "recap",
    chapter = if (scope == RecapScope.Chapter) initial.chapter ?: scopes.current?.from else null,
    depth = if (deep) "deep" else "quick",
    from = if (scope == RecapScope.Since) scopes.since?.from else null,
    person = person,
    choice = initial.choice,
)

@Composable
internal fun RecapSetup(model: AppModel, book: AskBook, initial: StudyRequest, start: (StudyRequest) -> Unit) {
    val api = model.client ?: return
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    var scopes by remember(api, book.id) { mutableStateOf<RecapScopes?>(null) }
    LaunchedEffect(api, book.id) {
        val read = try { api.recapScopes(book.id, model.isTv) }
            catch (e: CancellationException) { throw e }
            catch (_: Exception) { null }
        // An older server, or nothing read yet: the recap as before, which says what to read first.
        if (read?.upTo == null) start(initial) else scopes = read
    }
    val known = scopes ?: return StudyBand(model, book, Modifier.widthIn(max = if (tv) 1120.dp else 680.dp)) {
        WpText("Looking at what you’ve read…", 17f * k, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
    var scope by remember(known) {
        mutableStateOf(when {
            initial.chapter != null -> RecapScope.Chapter
            known.since != null -> RecapScope.Since
            else -> RecapScope.All
        })
    }
    var deep by remember(known) { mutableStateOf(initial.depth == "deep") }
    var person by remember(known) { mutableStateOf<String?>(null) }
    val first = remember { FocusRequester() }
    LaunchedEffect(known) { if (tv) first.requestFocus() }
    StudyBand(model, book, Modifier.widthIn(max = if (tv) 1120.dp else 680.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            val width = if (tv) 82.dp else 48.dp
            WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 6.dp) { CoverArt(model, book.id) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(book.title.ifBlank { "Your reading" }, 15f * k, c.text2, weight = FontWeight.Medium, maxLines = 2)
                WpText("Recap", 30f * k, c.text1, Modifier.semantics { heading() }, book = true)
            }
        }
        Section("What to cover") {
            RecapScope.entries.filter { it != RecapScope.Since || known.since != null }.forEach { option ->
                val label = if (option == RecapScope.Chapter && initial.chapter != null && initial.chapter != known.upTo)
                    "Chapter ${initial.chapter}" else option.label
                WpChip(label, scope == option, { scope = option },
                    if (scope == option) Modifier.focusRequester(first) else Modifier, fullTouch = true)
            }
        }
        WpText(recapBoundary(scope, known, initial.chapter), 16f * k, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        Section("Length") {
            WpChip("Brief", !deep, { deep = false }, fullTouch = true)
            WpChip("Detailed", deep, { deep = true }, fullTouch = true)
        }
        Section("Perspective") {
            WpChip("The book’s order", person == null, { person = null }, fullTouch = true)
            known.people.forEach { name -> WpChip(name, person == name, { person = name }, fullTouch = true) }
        }
        WpButton("Recap", { start(recapRequest(initial, scope, known, deep, person)) }, icon = WpIcons.sparkles)
        WpText("Recaps use only what you’ve read. Nothing is sent until you choose Recap.", 14f * k, c.text3)
    }
}

@Composable
private fun Section(title: String, chips: @Composable FlowRowScope.() -> Unit) {
    val k = if (wp.isTv) 1.55f else 1f
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(title, 14f * k, wp.colors.text2, weight = FontWeight.SemiBold)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), content = chips)
    }
}
