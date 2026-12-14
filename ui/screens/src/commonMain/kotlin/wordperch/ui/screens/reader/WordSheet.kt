package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import wordperch.reader.WordLocation
import wordperch.reader.WordRequest
import wordperch.client.WordLookup
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure

/** A long press selects the resource coordinates. The server resolves the sentence. */
internal class PickedWord(val word: String, val href: String, val start: Int, val end: Int)

/** The languages a word can be translated into, as the server lists them. */
private val languages = listOf(
    "es" to "Spanish", "fr" to "French", "de" to "German", "it" to "Italian", "pt" to "Portuguese", "nl" to "Dutch",
    "sv" to "Swedish", "pl" to "Polish", "ru" to "Russian", "ja" to "Japanese", "zh" to "Chinese", "ko" to "Korean",
    "ar" to "Arabic", "hi" to "Hindi", "en" to "English",
)
private const val LANGUAGE_KEY = "reader.translateTo"

/**
 * Define, Translate and In this book so far, for a word picked in the reader (F-10), with Highlight,
 * Save word and Ask. In this book so far reads only what the reader has read.
 */
@Composable
internal fun WordSheet(
    model: AppModel, client: WordPerchClient, bookId: String, edition: String, picked: PickedWord, highlightLabel: String,
    onHighlight: () -> Unit, onSave: (WordLookup?) -> Unit, onJump: (href: String, offset: Int) -> Unit,
) {
    val c = wp.colors
    val store = model.platform.store
    var tab by remember(picked) { mutableIntStateOf(0) }
    var found by remember(picked) { mutableStateOf<WordLookup?>(null) }
    var failed by remember(picked) { mutableStateOf<String?>(null) }
    var language by remember { mutableStateOf(store.get(LANGUAGE_KEY)?.takeIf { code -> languages.any { it.first == code } }) }
    val location = remember(picked, edition) { WordLocation(edition, picked.href, picked.start, picked.end) }
    var translated by remember(picked, language) { mutableStateOf<WordLookup?>(null) }
    var translateFailure by remember(picked, language) { mutableStateOf<String?>(null) }
    var retry by remember(picked, language) { mutableIntStateOf(0) }
    LaunchedEffect(location, client) {
        try {
            val result = client.lookUpWord(bookId, WordRequest(picked.word, location = location, operationId = operationUuid()))
            currentCoroutineContext().ensureActive()
            found = result
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) { failed = failure(e).message }
    }
    LaunchedEffect(location, client, language, tab, retry) {
        val to = language ?: return@LaunchedEffect
        if (tab != 1 || translated != null || translateFailure != null) return@LaunchedEffect
        try {
            val result = client.lookUpWord(bookId, WordRequest(picked.word, translateTo = to, define = false,
                location = location, operationId = operationUuid()))
            currentCoroutineContext().ensureActive()
            translated = result
        } catch (e: CancellationException) {
            translateFailure = "Translation stopped."
            throw e
        } catch (e: Exception) { translateFailure = failure(e).message }
    }
    val focus = LocalFocusManager.current
    val scroll = rememberScrollState()
    LaunchedEffect(tab, language, translated, translateFailure) { scroll.scrollTo(0) }
    WpSheet(picked.word, Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(440.dp)).heightIn(max = 600.dp)) {
        WpSegmented(listOf("Define", "Translate", "Mentions"), tab, { focus.clearFocus(); tab = it }, Modifier.fillMaxWidth())
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(min = 120.dp, max = 300.dp).verticalScroll(scroll),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val f = found
            when {
                failed != null && f == null && tab != 1 -> WpText("Couldn't look this up. $failed", 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                tab == 0 -> if (f == null) Skeletons(2, "Looking up ${picked.word}") else if (f.definition != null) {
                    f.partOfSpeech?.let { WpText(it, 14f, c.text3, italic = true, book = true) }
                    WpText(f.definition.orEmpty(), 18f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true, lineHeight = 1.45f)
                    WpText(if (f.definedBy == "dictionary") "Server dictionary" else "Defined by your server’s AI",
                        13f, c.text3, lineHeight = 1.4f)
                } else if (f.needsAccount) wordperch.ui.screens.settings.ConnectAccountNote(model, f.defineReason ?: "Defining words needs an AI account.")
                else WpText(f.defineReason ?: "No definition for this word.", 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                tab == 1 -> {
                    val search = rememberTextFieldState()
                    val term = search.text.toString().trim()
                    val options = languages.filter { it.second.contains(term, true) || it.first.equals(term, true) }
                    val result: @Composable () -> Unit = {
                        WpText(language?.let { code -> "Translate into " + languages.first { it.first == code }.second }
                            ?: "Choose a language", 15f, c.text2, weight = FontWeight.SemiBold)
                        val t = translated
                        when {
                            language == null -> WpText("Pick a language. This device remembers it.", 15f, c.text2)
                            translateFailure != null -> {
                                WpText(translateFailure.orEmpty(), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                                WpButton("Try again", { translateFailure = null; retry++ }, kind = ButtonKind.SECONDARY, compact = true)
                            }
                            t == null -> Skeletons(2, "Translating")
                            t.translation != null -> {
                                WpText(t.translation.orEmpty(), 22f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true, weight = FontWeight.Medium)
                                t.sentenceTranslation?.let { s ->
                                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                                        Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                                        WpText(s, 15f, c.text2, Modifier.padding(start = 10.dp), book = true, italic = true, lineHeight = 1.45f)
                                    }
                                }
                                WpText("Translated by your server’s AI", 13f, c.text3, lineHeight = 1.4f)
                            }
                            t.needsAccount -> wordperch.ui.screens.settings.ConnectAccountNote(model, t.translateReason ?: "Translating needs an AI account.")
                            else -> WpText(t.translateReason ?: "This word couldn't be translated.", 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                        }
                    }
                    val choose: @Composable () -> Unit = {
                        WpField(search, "Find a language", Modifier.fillMaxWidth())
                        if (options.isEmpty()) WpText("No matching language", 15f, c.text2)
                        androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            options.forEach { (code, name) ->
                                WpChip(name, language == code, {
                                    focus.clearFocus()
                                    search.setTextAndPlaceCursorAtEnd("")
                                    language = code
                                    store.put(LANGUAGE_KEY, code)
                                })
                            }
                        }
                    }
                    BoxWithConstraints(Modifier.fillMaxWidth()) {
                        if (maxWidth >= 560.dp) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) { result() }
                                Column(Modifier.weight(1.2f), verticalArrangement = Arrangement.spacedBy(8.dp)) { choose() }
                            }
                        } else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            result()
                            choose()
                        }
                    }
                }
                f == null -> Skeletons(2)
                f.upTo == null -> WpText("Start reading, and this shows where the word comes up in what you've read.", 15f, c.text2, lineHeight = 1.45f)
                f.count == 0 -> WpText("“${f.word}” doesn't come up in what you've read, up to Chapter ${f.upTo}.", 15f, c.text2, lineHeight = 1.45f)
                else -> {
                    val times = if (f.count == 1) "once" else if (f.count == 2) "twice" else "${f.count} times"
                    WpText("Comes up $times up to Chapter ${f.upTo}" + (f.firstChapter?.let { ", first in Chapter $it." } ?: "."), 15f, c.text2, lineHeight = 1.45f)
                    f.moments.forEach { m ->
                        val i = rememberInteraction()
                        Column(Modifier.fillMaxWidth().wpTap(i, { onJump(m.href, m.start) }).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText("Chapter ${m.chapter}", 13f, c.text3, weight = FontWeight.SemiBold)
                            WpText(m.quote, 15f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.45f)
                        }
                    }
                }
            }
        }
        val tight = wp.isPhone
        androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (model.canAsk) WpButton("Ask", { model.ask("What does “${picked.word}” mean here?", bookId) }, kind = ButtonKind.SECONDARY, icon = if (tight) null else WpIcons.sparkles, compact = true)
            WpButton("Save word", { onSave(found) }, kind = ButtonKind.SECONDARY, icon = if (tight) null else WpIcons.bookmark, compact = true)
            WpButton(highlightLabel, onHighlight, icon = if (tight) null else WpIcons.highlighter, compact = true)
        }
    }
}
