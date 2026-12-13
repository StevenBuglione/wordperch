package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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

/** A word a long press picked: the word, the sentence it sits in, and where it is in the book. */
internal class PickedWord(val word: String, val sentence: String, val href: String, val start: Int, val end: Int)

/** The word under [at] in [text], with the sentence around it; null when [at] isn't on a word. */
internal fun wordAt(text: String, at: Int): Pair<IntRange, IntRange>? {
    if (text.isEmpty()) return null
    val i = at.coerceIn(0, text.length - 1)
    fun inWord(ch: Char) = ch.isLetterOrDigit() || ch == '\'' || ch == '’' || ch == '-'
    if (!text[i].isLetter()) return null
    var a = i; var b = i
    while (a > 0 && inWord(text[a - 1])) a--
    while (b < text.length - 1 && inWord(text[b + 1])) b++
    // Quotes and dashes around a word aren't part of it.
    while (a < b && !text[a].isLetter()) a++
    while (b > a && !text[b].isLetter()) b--
    val s = text.lastIndexOfAny(charArrayOf('.', '!', '?', '\n'), (a - 1).coerceAtLeast(0)).let { if (it < 0 || it >= a) 0 else it + 1 }
    val e = text.indexOfAny(charArrayOf('.', '!', '?', '\n'), b).let { if (it < 0) text.length - 1 else it }
    return (a..b) to (s..e)
}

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
    model: AppModel, client: WordPerchClient, bookId: String, title: String, picked: PickedWord, highlightLabel: String,
    onHighlight: () -> Unit, onSave: (WordLookup?) -> Unit, onJump: (href: String, offset: Int) -> Unit,
) {
    val c = wp.colors
    val store = model.platform.store
    var tab by remember(picked) { mutableIntStateOf(0) }
    var found by remember(picked) { mutableStateOf<WordLookup?>(null) }
    var failed by remember(picked) { mutableStateOf<String?>(null) }
    var language by remember { mutableStateOf(store.get(LANGUAGE_KEY)?.takeIf { code -> languages.any { it.first == code } }) }
    var translated by remember(picked) { mutableStateOf<WordLookup?>(null) }
    var translating by remember(picked) { mutableStateOf(false) }
    LaunchedEffect(picked) {
        runCatching { client.lookUpWord(bookId, picked.word, picked.sentence) }
            .onSuccess { found = it }.onFailure { failed = failure(it).message }
    }
    LaunchedEffect(picked, language, tab) {
        val to = language ?: return@LaunchedEffect
        if (tab != 1 || translated?.translateTo == to) return@LaunchedEffect
        translating = true
        runCatching { client.lookUpWord(bookId, picked.word, picked.sentence, translateTo = to, define = false) }
            .onSuccess { translated = it }.onFailure { failed = failure(it).message }
        translating = false
    }
    WpSheet(picked.word, Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(440.dp)).heightIn(max = 600.dp)) {
        WpSegmented(listOf("Define", "Translate", "In this book"), tab, { tab = it }, Modifier.fillMaxWidth())
        Column(Modifier.fillMaxWidth().heightIn(min = 120.dp, max = 300.dp).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val f = found
            when {
                failed != null && f == null -> WpText("Couldn't look this up. $failed", 15f, c.text2, lineHeight = 1.45f)
                tab == 0 -> if (f == null) Skeletons(2) else if (f.definition != null) {
                    f.partOfSpeech?.let { WpText(it, 14f, c.text3, italic = true, book = true) }
                    WpText(f.definition.orEmpty(), 18f, c.text1, book = true, lineHeight = 1.45f)
                    WpText(if (f.definedBy == "dictionary") "From your server's dictionary." else "Written by your server's AI, from this word and its sentence only.",
                        13f, c.text3, lineHeight = 1.4f)
                } else WpText(f.defineReason ?: "No definition for this word.", 15f, c.text2, lineHeight = 1.45f)
                tab == 1 -> {
                    val search = rememberTextFieldState()
                    val term = search.text.toString().trim()
                    val options = languages.filter { it.second.contains(term, true) || it.first.equals(term, true) }
                    WpText(language?.let { code -> "Translate into " + languages.first { it.first == code }.second }
                        ?: "Choose a language", 15f, c.text2, weight = FontWeight.SemiBold)
                    val t = translated
                    when {
                        language == null -> WpText("Pick a language. This device remembers it.", 15f, c.text2)
                        translating || t == null -> Skeletons(2)
                        t.translation != null -> {
                            WpText(t.translation.orEmpty(), 22f, c.text1, book = true, weight = FontWeight.Medium)
                            t.sentenceTranslation?.let { s ->
                                Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                                    Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                                    WpText(s, 15f, c.text2, Modifier.padding(start = 10.dp), book = true, italic = true, lineHeight = 1.45f)
                                }
                            }
                            WpText("Translated by your server's AI, from this word and its sentence only.", 13f, c.text3, lineHeight = 1.4f)
                        }
                        else -> WpText(t.translateReason ?: "This word couldn't be translated.", 15f, c.text2, lineHeight = 1.45f)
                    }
                    WpField(search, "Find a language", Modifier.fillMaxWidth())
                    if (options.isEmpty()) WpText("No matching language", 15f, c.text2)
                    androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        options.forEach { (code, name) ->
                            WpChip(name, language == code, { language = code; store.put(LANGUAGE_KEY, code) })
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
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
            WpButton("Ask", { model.ask("What does “${picked.word}” mean here?", bookId) }, kind = ButtonKind.DIMMED, icon = WpIcons.sparkles, compact = true)
            WpButton("Save word", { onSave(found) }, kind = ButtonKind.SECONDARY, icon = WpIcons.bookmark, compact = true)
            WpButton(highlightLabel, onHighlight, icon = WpIcons.highlighter, compact = true)
        }
    }
}
