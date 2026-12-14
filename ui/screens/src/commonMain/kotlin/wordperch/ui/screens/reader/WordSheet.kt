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
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.reader_word_ask
import wordperch.ui.screens.resources.reader_word_ask_meaning
import wordperch.ui.screens.resources.reader_word_chapter
import wordperch.ui.screens.resources.reader_word_choose_language
import wordperch.ui.screens.resources.reader_word_comes_up
import wordperch.ui.screens.resources.reader_word_comes_up_first
import wordperch.ui.screens.resources.reader_word_comes_up_twice
import wordperch.ui.screens.resources.reader_word_comes_up_twice_first
import wordperch.ui.screens.resources.reader_word_defined_by_ai
import wordperch.ui.screens.resources.reader_word_find_language
import wordperch.ui.screens.resources.reader_word_lang_ar
import wordperch.ui.screens.resources.reader_word_lang_de
import wordperch.ui.screens.resources.reader_word_lang_en
import wordperch.ui.screens.resources.reader_word_lang_es
import wordperch.ui.screens.resources.reader_word_lang_fr
import wordperch.ui.screens.resources.reader_word_lang_hi
import wordperch.ui.screens.resources.reader_word_lang_it
import wordperch.ui.screens.resources.reader_word_lang_ja
import wordperch.ui.screens.resources.reader_word_lang_ko
import wordperch.ui.screens.resources.reader_word_lang_nl
import wordperch.ui.screens.resources.reader_word_lang_pl
import wordperch.ui.screens.resources.reader_word_lang_pt
import wordperch.ui.screens.resources.reader_word_lang_ru
import wordperch.ui.screens.resources.reader_word_lang_sv
import wordperch.ui.screens.resources.reader_word_lang_zh
import wordperch.ui.screens.resources.reader_word_looking_up
import wordperch.ui.screens.resources.reader_word_lookup_failed
import wordperch.ui.screens.resources.reader_word_no_definition
import wordperch.ui.screens.resources.reader_word_no_language
import wordperch.ui.screens.resources.reader_word_no_mentions
import wordperch.ui.screens.resources.reader_word_not_translated
import wordperch.ui.screens.resources.reader_word_pick_language
import wordperch.ui.screens.resources.reader_word_save
import wordperch.ui.screens.resources.reader_word_server_dictionary
import wordperch.ui.screens.resources.reader_word_start_reading
import wordperch.ui.screens.resources.reader_word_tab_define
import wordperch.ui.screens.resources.reader_word_tab_mentions
import wordperch.ui.screens.resources.reader_word_tab_translate
import wordperch.ui.screens.resources.reader_word_translate_into
import wordperch.ui.screens.resources.reader_word_translated_by_ai
import wordperch.ui.screens.resources.reader_word_translating
import wordperch.ui.screens.resources.reader_word_translation_stopped
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.reader_word_define_needs_account
import wordperch.ui.screens.resources.reader_word_translate_needs_account

/** A long press selects the resource coordinates. The server resolves the sentence. */
internal class PickedWord(val word: String, val href: String, val start: Int, val end: Int)

/** The languages a word can be translated into, as the server lists them. */
private val languages = listOf(
    "es" to Res.string.reader_word_lang_es, "fr" to Res.string.reader_word_lang_fr, "de" to Res.string.reader_word_lang_de,
    "it" to Res.string.reader_word_lang_it, "pt" to Res.string.reader_word_lang_pt, "nl" to Res.string.reader_word_lang_nl,
    "sv" to Res.string.reader_word_lang_sv, "pl" to Res.string.reader_word_lang_pl, "ru" to Res.string.reader_word_lang_ru,
    "ja" to Res.string.reader_word_lang_ja, "zh" to Res.string.reader_word_lang_zh, "ko" to Res.string.reader_word_lang_ko,
    "ar" to Res.string.reader_word_lang_ar, "hi" to Res.string.reader_word_lang_hi, "en" to Res.string.reader_word_lang_en,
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
            translateFailure = tr(Res.string.reader_word_translation_stopped)
            throw e
        } catch (e: Exception) { translateFailure = failure(e).message }
    }
    val focus = LocalFocusManager.current
    val scroll = rememberScrollState()
    LaunchedEffect(tab, language, translated, translateFailure) { scroll.scrollTo(0) }
    WpSheet(picked.word, Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(440.dp)).heightIn(max = 600.dp)) {
        WpSegmented(listOf(stringResource(Res.string.reader_word_tab_define), stringResource(Res.string.reader_word_tab_translate),
            stringResource(Res.string.reader_word_tab_mentions)), tab, { focus.clearFocus(); tab = it }, Modifier.fillMaxWidth())
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).heightIn(min = 120.dp, max = 300.dp).verticalScroll(scroll),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val f = found
            when {
                failed != null && f == null && tab != 1 -> WpText(stringResource(Res.string.reader_word_lookup_failed, failed.orEmpty()), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                tab == 0 -> if (f == null) Skeletons(2, stringResource(Res.string.reader_word_looking_up, picked.word)) else if (f.definition != null) {
                    f.partOfSpeech?.let { WpText(it, 14f, c.text3, italic = true, book = true) }
                    WpText(f.definition.orEmpty(), 18f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true, lineHeight = 1.45f)
                    WpText(stringResource(if (f.definedBy == "dictionary") Res.string.reader_word_server_dictionary else Res.string.reader_word_defined_by_ai),
                        13f, c.text3, lineHeight = 1.4f)
                } else if (f.needsAccount) wordperch.ui.screens.settings.ConnectAccountNote(model, f.defineReason ?: stringResource(Res.string.reader_word_define_needs_account))
                else WpText(f.defineReason ?: stringResource(Res.string.reader_word_no_definition), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                tab == 1 -> {
                    val search = rememberTextFieldState()
                    val term = search.text.toString().trim()
                    val named = languages.map { it.first to stringResource(it.second) }
                    val options = named.filter { it.second.contains(term, true) || it.first.equals(term, true) }
                    val result: @Composable () -> Unit = {
                        WpText(language?.let { code -> stringResource(Res.string.reader_word_translate_into, named.first { it.first == code }.second) }
                            ?: stringResource(Res.string.reader_word_choose_language), 15f, c.text2, weight = FontWeight.SemiBold)
                        val t = translated
                        when {
                            language == null -> WpText(stringResource(Res.string.reader_word_pick_language), 15f, c.text2)
                            translateFailure != null -> {
                                WpText(translateFailure.orEmpty(), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                                WpButton(stringResource(Res.string.common_try_again), { translateFailure = null; retry++ }, kind = ButtonKind.SECONDARY, compact = true)
                            }
                            t == null -> Skeletons(2, stringResource(Res.string.reader_word_translating))
                            t.translation != null -> {
                                WpText(t.translation.orEmpty(), 22f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true, weight = FontWeight.Medium)
                                t.sentenceTranslation?.let { s ->
                                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                                        Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                                        WpText(s, 15f, c.text2, Modifier.padding(start = 10.dp), book = true, italic = true, lineHeight = 1.45f)
                                    }
                                }
                                WpText(stringResource(Res.string.reader_word_translated_by_ai), 13f, c.text3, lineHeight = 1.4f)
                            }
                            t.needsAccount -> wordperch.ui.screens.settings.ConnectAccountNote(model, t.translateReason ?: stringResource(Res.string.reader_word_translate_needs_account))
                            else -> WpText(t.translateReason ?: stringResource(Res.string.reader_word_not_translated), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.45f)
                        }
                    }
                    val choose: @Composable () -> Unit = {
                        WpField(search, stringResource(Res.string.reader_word_find_language), Modifier.fillMaxWidth())
                        if (options.isEmpty()) WpText(stringResource(Res.string.reader_word_no_language), 15f, c.text2)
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
                f.upTo == null -> WpText(stringResource(Res.string.reader_word_start_reading), 15f, c.text2, lineHeight = 1.45f)
                f.count == 0 -> WpText(stringResource(Res.string.reader_word_no_mentions, f.word, f.upTo ?: 0), 15f, c.text2, lineHeight = 1.45f)
                else -> {
                    val upTo = f.upTo ?: 0
                    val first = f.firstChapter
                    // English says "twice", which no plural form covers.
                    val line = when {
                        first == null -> if (f.count == 2) stringResource(Res.string.reader_word_comes_up_twice, upTo)
                            else pluralStringResource(Res.plurals.reader_word_comes_up, f.count, number(f.count), upTo)
                        f.count == 2 -> stringResource(Res.string.reader_word_comes_up_twice_first, upTo, first)
                        else -> pluralStringResource(Res.plurals.reader_word_comes_up_first, f.count, number(f.count), upTo, first)
                    }
                    WpText(line, 15f, c.text2, lineHeight = 1.45f)
                    f.moments.forEach { m ->
                        val i = rememberInteraction()
                        Column(Modifier.fillMaxWidth().wpTap(i, { onJump(m.href, m.start) }).padding(vertical = 4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(stringResource(Res.string.reader_word_chapter, m.chapter), 13f, c.text3, weight = FontWeight.SemiBold)
                            WpText(m.quote, 15f, c.text2, book = true, italic = true, maxLines = 3, lineHeight = 1.45f)
                        }
                    }
                }
            }
        }
        val tight = wp.isPhone
        androidx.compose.foundation.layout.FlowRow(Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (model.canAsk) WpButton(stringResource(Res.string.reader_word_ask), { model.ask(tr(Res.string.reader_word_ask_meaning, picked.word), bookId) }, kind = ButtonKind.SECONDARY, icon = if (tight) null else WpIcons.sparkles, compact = true)
            WpButton(stringResource(Res.string.reader_word_save), { onSave(found) }, kind = ButtonKind.SECONDARY, icon = if (tight) null else WpIcons.bookmark, compact = true)
            WpButton(highlightLabel, onHighlight, icon = if (tight) null else WpIcons.highlighter, compact = true)
        }
    }
}
