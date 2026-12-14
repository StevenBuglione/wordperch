package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.takeWhile
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.client.BlockDescriptor
import wordperch.client.Checkpoint
import wordperch.client.DisplayBookDetail
import wordperch.client.KeyValueStore
import wordperch.client.ReaderBookmark
import wordperch.client.ReaderBookmarkInput
import wordperch.client.ReaderNote
import wordperch.client.ReaderNoteInput
import wordperch.client.ReadingManifest
import wordperch.client.SaveResult
import wordperch.client.SectionInfo
import wordperch.client.WordPerchClient
import wordperch.ui.kit.BackLayer
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpBanner
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpPage
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlassSource
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.KeepAwake
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Platform
import wordperch.ui.screens.Route
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_place_other_edition
import wordperch.ui.screens.resources.reader_selection_word
import wordperch.ui.screens.resources.reader_original_highlighted
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.common_discard
import wordperch.ui.screens.resources.common_discard_changes
import wordperch.ui.screens.resources.common_keep_editing
import wordperch.ui.screens.resources.common_off
import wordperch.ui.screens.resources.common_on
import wordperch.ui.screens.resources.common_remove
import wordperch.ui.screens.resources.reader_about_book
import wordperch.ui.screens.resources.reader_about_title
import wordperch.ui.screens.resources.reader_align_left
import wordperch.ui.screens.resources.reader_alignment
import wordperch.ui.screens.resources.reader_applies_this_book
import wordperch.ui.screens.resources.reader_ask
import wordperch.ui.screens.resources.reader_auto_rotate
import wordperch.ui.screens.resources.reader_back_to_chapter
import wordperch.ui.screens.resources.reader_back_to_place
import wordperch.ui.screens.resources.reader_bookmark
import wordperch.ui.screens.resources.reader_bookmark_add_failed
import wordperch.ui.screens.resources.reader_bookmark_added
import wordperch.ui.screens.resources.reader_bookmark_page
import wordperch.ui.screens.resources.reader_bookmark_remove_failed
import wordperch.ui.screens.resources.reader_bookmark_remove_failed_reason
import wordperch.ui.screens.resources.reader_bookmark_removed
import wordperch.ui.screens.resources.reader_bookmark_removed_notice
import wordperch.ui.screens.resources.reader_bookmark_restore_failed
import wordperch.ui.screens.resources.reader_bookmarks
import wordperch.ui.screens.resources.reader_bookmarks_count
import wordperch.ui.screens.resources.reader_brighter
import wordperch.ui.screens.resources.reader_brightness
import wordperch.ui.screens.resources.reader_brightness_device
import wordperch.ui.screens.resources.reader_chapters
import wordperch.ui.screens.resources.reader_chosen
import wordperch.ui.screens.resources.reader_compare_note_edits
import wordperch.ui.screens.resources.reader_complete_failed
import wordperch.ui.screens.resources.reader_complete_not_read
import wordperch.ui.screens.resources.reader_completed
import wordperch.ui.screens.resources.reader_contents
import wordperch.ui.screens.resources.reader_custom
import wordperch.ui.screens.resources.reader_custom_control
import wordperch.ui.screens.resources.reader_device_settings_device
import wordperch.ui.screens.resources.reader_device_settings_phone
import wordperch.ui.screens.resources.reader_dimmer
import wordperch.ui.screens.resources.reader_display
import wordperch.ui.screens.resources.reader_find_in_book
import wordperch.ui.screens.resources.reader_first_letter
import wordperch.ui.screens.resources.reader_first_letter_large
import wordperch.ui.screens.resources.reader_first_letter_plain
import wordperch.ui.screens.resources.reader_focus
import wordperch.ui.screens.resources.reader_highlight
import wordperch.ui.screens.resources.reader_highlighted
import wordperch.ui.screens.resources.reader_highlighted_words
import wordperch.ui.screens.resources.reader_hold_to_place
import wordperch.ui.screens.resources.reader_hyphenation
import wordperch.ui.screens.resources.reader_jump_not_read
import wordperch.ui.screens.resources.reader_justified
import wordperch.ui.screens.resources.reader_larger
import wordperch.ui.screens.resources.reader_less
import wordperch.ui.screens.resources.reader_load_chapter_failed
import wordperch.ui.screens.resources.reader_load_passage_failed
import wordperch.ui.screens.resources.reader_match_device
import wordperch.ui.screens.resources.reader_minutes
import wordperch.ui.screens.resources.reader_more
import wordperch.ui.screens.resources.reader_more_display
import wordperch.ui.screens.resources.reader_no_bookmarks
import wordperch.ui.screens.resources.reader_no_bookmarks_hint
import wordperch.ui.screens.resources.reader_no_chapter_list
import wordperch.ui.screens.resources.reader_note
import wordperch.ui.screens.resources.reader_note_move_failed
import wordperch.ui.screens.resources.reader_note_not_saved_reason
import wordperch.ui.screens.resources.reader_note_placed
import wordperch.ui.screens.resources.reader_note_remove_failed
import wordperch.ui.screens.resources.reader_note_removed_on_device
import wordperch.ui.screens.resources.reader_note_saved_on_device
import wordperch.ui.screens.resources.reader_notebook
import wordperch.ui.screens.resources.reader_numbered_chapter
import wordperch.ui.screens.resources.reader_one
import wordperch.ui.screens.resources.reader_open_note
import wordperch.ui.screens.resources.reader_orientation
import wordperch.ui.screens.resources.reader_page_layout
import wordperch.ui.screens.resources.reader_pages
import wordperch.ui.screens.resources.reader_pages_or_scroll
import wordperch.ui.screens.resources.reader_pause_punctuation
import wordperch.ui.screens.resources.reader_pdf_pages_note
import wordperch.ui.screens.resources.reader_pdf_scanned_note
import wordperch.ui.screens.resources.reader_percent
import wordperch.ui.screens.resources.reader_portrait
import wordperch.ui.screens.resources.reader_read_aloud
import wordperch.ui.screens.resources.reader_reattach_notes
import wordperch.ui.screens.resources.reader_remove_bookmark
import wordperch.ui.screens.resources.reader_remove_failed_reason
import wordperch.ui.screens.resources.reader_resolve_failed
import wordperch.ui.screens.resources.reader_save_flashcard
import wordperch.ui.screens.resources.reader_save_note
import wordperch.ui.screens.resources.reader_save_reflection
import wordperch.ui.screens.resources.reader_saved_person
import wordperch.ui.screens.resources.reader_saved_word
import wordperch.ui.screens.resources.reader_scroll
import wordperch.ui.screens.resources.reader_share
import wordperch.ui.screens.resources.reader_share_after_reading
import wordperch.ui.screens.resources.reader_share_of_place
import wordperch.ui.screens.resources.reader_show
import wordperch.ui.screens.resources.reader_show_original
import wordperch.ui.screens.resources.reader_show_text
import wordperch.ui.screens.resources.reader_smaller
import wordperch.ui.screens.resources.reader_speed
import wordperch.ui.screens.resources.reader_talk
import wordperch.ui.screens.resources.reader_talk_passage
import wordperch.ui.screens.resources.reader_text_size
import wordperch.ui.screens.resources.reader_theme
import wordperch.ui.screens.resources.reader_theme_graphite
import wordperch.ui.screens.resources.reader_theme_named
import wordperch.ui.screens.resources.reader_theme_night
import wordperch.ui.screens.resources.reader_theme_paper
import wordperch.ui.screens.resources.reader_theme_sepia
import wordperch.ui.screens.resources.reader_this_passage
import wordperch.ui.screens.resources.reader_this_section
import wordperch.ui.screens.resources.reader_three
import wordperch.ui.screens.resources.reader_two
import wordperch.ui.screens.resources.reader_two_side_by_side
import wordperch.ui.screens.resources.reader_typeface
import wordperch.ui.screens.resources.reader_typeface_named
import wordperch.ui.screens.resources.reader_undo
import wordperch.ui.screens.resources.reader_use_default
import wordperch.ui.screens.resources.reader_use_for_every_book
import wordperch.ui.screens.resources.reader_words_a_minute
import wordperch.ui.screens.resources.reader_words_at_once
import wordperch.ui.screens.resources.reader_wpm
import wordperch.ui.screens.resources.reader_you_are_here
import wordperch.ui.screens.resources.reader_your_highlight
import wordperch.ui.screens.resources.reader_your_note
import wordperch.ui.screens.resources.reader_explain
import wordperch.ui.screens.Session
import wordperch.ui.screens.voice.VoicePanel
import wordperch.ui.screens.voice.VoicePassage
import wordperch.ui.screens.voice.rememberVoiceConversation
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.library.pageTop
import wordperch.ui.screens.notebook.NoteComparison
import wordperch.ui.screens.notebook.ShareQuoteSheet
import wordperch.ui.screens.notebook.SharedQuote
import wordperch.ui.screens.notebook.noteNotSaved
import wordperch.ui.screens.notebook.paragraphAt
import wordperch.ui.screens.notebook.worthRetrying
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.shortTyping
import wordperch.ui.screens.study.StudyField
import wordperch.ui.screens.study.StudyFields
import wordperch.ui.screens.study.StudyForm
import wordperch.ui.screens.study.defaultForms
import wordperch.ui.screens.study.rememberStudyEditor
import wordperch.ui.screens.study.studyForms
import kotlin.math.roundToInt

private class TouchBook(
    val edition: String,
    val manifest: ReadingManifest,
    val checkpoint: Checkpoint?,
    /** Chapter numbers and reading times; the reader still works without them. */
    val detail: DisplayBookDetail?,
    /** Read from this device's saved copy, without the server. */
    val offline: Boolean = false,
    /** "pdf" or "pdf-scan" for a PDF with pages to show in their original layout (#124); "comic" for a comic (#125). */
    val layout: String? = null,
)

/** Where a block sits in the book: its chapter, the share read, and time left in the chapter and in the book. */
private class Place(val section: SectionInfo?, val fraction: Float, val minutesLeft: Int?, val bookMinutesLeft: Int? = null)

/** Book geometry from the section list: each section's start in the whole text. */
private class BookMap(detail: DisplayBookDetail?) {
    val sections = detail?.sections.orEmpty().sortedBy { it.index }
    private val starts = HashMap<String, Long>()
    val total: Long
    init {
        var at = 0L
        for (s in sections) { starts[s.href] = at; at += s.length }
        total = at
    }
    val chapters = sections.filter { it.chapter != null }
    fun section(href: String) = sections.firstOrNull { it.href == href }
    fun place(block: BlockDescriptor?, index: Int, count: Int): Place {
        if (block == null) return Place(null, 0f, null)
        val section = section(block.href)
        val start = starts[block.href]
        if (section == null || start == null || total <= 0) return Place(section, index.toFloat() / count.coerceAtLeast(1), null)
        val inSection = (block.start.toFloat() / section.length.coerceAtLeast(1)).coerceIn(0f, 1f)
        // At the reader's Reading speed (#181).
        val here = readingTime(section.words, section.minutes, ReadingSpeed.wpm)
        val left = here?.let { kotlin.math.ceil(it * (1 - inSection)).toInt().coerceAtLeast(1) }
        val after = sections.filter { it.index > section.index }.sumOf { it.minutesAt() }
        val bookLeft = if (left != null || after > 0) (left ?: 0) + after else null
        return Place(section, ((start + block.start).toFloat() / total).coerceIn(0f, 1f), left, bookLeft)
    }
}

/** Where a phone held upright pins Focus's word (#181), and the smallest share of its size a single word may shrink to. */
internal const val FOCUS_PHONE_PIVOT = 0.38f
internal const val FOCUS_FLOOR = 0.7f

/** The reader's text size, kept on this device. */
private const val SCALE_KEY = "reader.textScale"
private val scales = listOf(0.85f, 0.92f, 1f, 1.1f, 1.2f, 1.35f, 1.5f)

/** A page colour the reader can choose: the page, its ink, and whether controls over it are dark. */
internal val focusSpeeds = listOf(250, 300, 350, 400, 500, 600)

internal class PageTheme(val id: String, private val name: StringResource, val page: Color?, val ink: Color?, val dark: Boolean) {
    /** The theme's name in the interface's language. */
    val label: String get() = tr(name)
}

internal val pageThemes = listOf(
    PageTheme("night", Res.string.reader_theme_night, null, null, true),
    PageTheme("graphite", Res.string.reader_theme_graphite, Color(0xFF1F1F21), Color(0xFFD9D6D0), true),
    PageTheme("sepia", Res.string.reader_theme_sepia, Color(0xFFF2E8D5), Color(0xFF4B3A2A), false),
    PageTheme("paper", Res.string.reader_theme_paper, Color(0xFFFAF8F4), Color(0xFF1E1D1B), false),
)

/** The page's display settings, which a book can keep its own of. Focus pace and words stay one per device. */
private val bookLookKeys = listOf("reader.theme", "reader.font", SCALE_KEY, "reader.spacing", "reader.margins", "reader.justify",
    "reader.dropCaps", "reader.layout", "reader.columns", "reader.paragraphs", "reader.indent", "reader.letters", "reader.words", "reader.hyphens")

/**
 * Display settings for one book on this device, falling back to the device's own, which Settings sets.
 * Changes made in a book are that book's; Settings and Welcome (no book) change the device default.
 */
private class BookStore(private val store: KeyValueStore, private val book: String?) : KeyValueStore {
    private fun own(key: String) = if (book != null && key in bookLookKeys) "$key@$book" else null
    override fun get(key: String) = own(key)?.let(store::get) ?: store.get(key)
    override fun put(key: String, value: String) = store.put(own(key) ?: key, value)
    override fun remove(key: String) = store.remove(own(key) ?: key)
    fun hasOwn() = book != null && bookLookKeys.any { store.get("$it@$book") != null }
    /** Makes this book's look every book's: it becomes the default, and the book no longer keeps a copy. */
    fun makeDefault() { if (book != null) for (k in bookLookKeys) store.get("$k@$book")?.let { store.put(k, it); store.remove("$k@$book") } }
    fun forget() { if (book != null) for (k in bookLookKeys) store.remove("$k@$book") }
}

/** How the page is set, kept on this device per book: theme, typeface, size, line spacing, margins and justification. */
internal class ReaderLook(private val device: KeyValueStore, book: String? = null) {
    private val keep = BookStore(device, book)
    /** This device's own settings, for what a book keeps elsewhere, such as a comic series' reading direction (#125). */
    internal val deviceStore: KeyValueStore get() = device
    private val store: KeyValueStore = keep
    /** Whether this book has a look of its own, apart from the device's default. */
    var ownLook by mutableStateOf(keep.hasOwn()); private set
    var theme by mutableStateOf(pageThemes.firstOrNull { it.id == store.get("reader.theme") } ?: pageThemes[0]); private set
    /** "newsreader", "inter", or "font:" and the name of one of the reader's own typefaces (#144). */
    private var chosenFont by mutableStateOf(store.get("reader.font") ?: "newsreader")
    /** The typeface as it's called now, following the reader's renames (#144). */
    val font: String get() = ReaderTypefaces.current(chosenFont)
    /** Serif unless Inter: the reader's own typefaces fall back to Newsreader until they load. */
    val serif: Boolean get() = font != "inter"
    /** The reader's own typeface this page is set in, if it is. */
    val ownFont: String? get() = font.takeIf { it.startsWith("font:") }?.removePrefix("font:")
    var scale by mutableFloatStateOf(store.get(SCALE_KEY)?.toFloatOrNull()?.takeIf { it in 0.5f..2f } ?: 1f); private set
    var spacing by mutableStateOf(store.get("reader.spacing") ?: "normal"); private set
    var margins by mutableStateOf(store.get("reader.margins") ?: "normal"); private set
    var justify by mutableStateOf(store.get("reader.justify") == "on"); private set
    // Fine layout (#144): each is a preset's id or a custom number, and unset keeps the book as it's set.
    var paragraphs by mutableStateOf(store.get("reader.paragraphs")); private set
    var indent by mutableStateOf(store.get("reader.indent")); private set
    var letters by mutableStateOf(store.get("reader.letters")); private set
    var words by mutableStateOf(store.get("reader.words")); private set
    /** Words broken at line ends, where the platform can. */
    var hyphens by mutableStateOf(store.get("reader.hyphens") == "on"); private set
    /** Focus reading's pace, in words a minute. */
    var pace by mutableIntStateOf(store.get("reader.focusWpm")?.toIntOrNull()?.takeIf { it in 150..900 } ?: 350); private set

    fun theme(t: PageTheme) { theme = t; keep.put("reader.theme", t.id) ; ownLook = keep.hasOwn() }
    fun serif(on: Boolean) = typeface(if (on) "newsreader" else "inter")
    fun typeface(id: String) { val kept = ReaderTypefaces.stamp(id); chosenFont = kept; keep.put("reader.font", kept); ownLook = keep.hasOwn() }
    fun hyphens(on: Boolean) { hyphens = on; keep.put("reader.hyphens", if (on) "on" else "off") ; ownLook = keep.hasOwn() }
    /** What [control] is set to: a preset's id, a custom number, or null for its default. */
    fun stored(control: LayoutControl): String? = when (control.key) {
        "reader.spacing" -> spacing; "reader.margins" -> margins; "reader.paragraphs" -> paragraphs
        "reader.indent" -> indent; "reader.letters" -> letters; "reader.words" -> words; else -> null
    }
    fun set(control: LayoutControl, value: String) {
        when (control.key) {
            "reader.spacing" -> spacing = value; "reader.margins" -> margins = value; "reader.paragraphs" -> paragraphs = value
            "reader.indent" -> indent = value; "reader.letters" -> letters = value; "reader.words" -> words = value
            else -> return
        }
        keep.put(control.key, value); ownLook = keep.hasOwn()
    }
    /** The page's fine layout, as numbers the views draw with. [hyphenation] says whether this platform can break words. */
    fun setting(hyphenation: Boolean = false) = PageSetting(
        lineFactor = PageLayout.lineSpacing.value(spacing),
        paragraphEm = PageLayout.paragraphs.value(paragraphs).takeIf { it >= 0f },
        indentEm = PageLayout.indent.value(indent),
        letterEm = PageLayout.letters.value(letters),
        wordEm = PageLayout.words.value(words),
        hyphens = hyphenation && hyphens,
        customMargin = PageLayout.margins.value(margins).takeIf { it >= 0f },
    )
    fun scale(v: Float) { scale = v; keep.put(SCALE_KEY, v.toString()) ; ownLook = keep.hasOwn() }
    fun spacing(v: String) { spacing = v; keep.put("reader.spacing", v) ; ownLook = keep.hasOwn() }
    fun margins(v: String) { margins = v; keep.put("reader.margins", v) ; ownLook = keep.hasOwn() }
    fun justify(on: Boolean) { justify = on; keep.put("reader.justify", if (on) "on" else "off") ; ownLook = keep.hasOwn() }
    /** A large first letter at each chapter's opening. */
    var dropCaps by mutableStateOf(store.get("reader.dropCaps") != "off"); private set
    fun dropCaps(on: Boolean) { dropCaps = on; keep.put("reader.dropCaps", if (on) "on" else "off") ; ownLook = keep.hasOwn() }
    /** "scroll", or "pages": turned a page (or two side by side) at a time. */
    var layout by mutableStateOf(store.get("reader.layout") ?: "scroll"); private set
    fun layout(v: String) { layout = v; keep.put("reader.layout", v) ; ownLook = keep.hasOwn() }
    /** In pages, one page at a time or two side by side on a wide screen. */
    var columns by mutableIntStateOf(store.get("reader.columns")?.toIntOrNull()?.takeIf { it in 1..2 } ?: 2); private set
    // Brightness and holding the screen upright belong to the device and the room, not the book: one per device.
    /** The screen's brightness while reading, or null to match the device. */
    var brightness by mutableStateOf(device.get("reader.brightness")?.toFloatOrNull()?.takeIf { it in 0.05f..1f }); private set
    fun brightness(v: Float?) { brightness = v; if (v == null) device.remove("reader.brightness") else device.put("reader.brightness", v.toString()) }
    var portrait by mutableStateOf(device.get("reader.portrait") == "on"); private set
    fun portrait(on: Boolean) { portrait = on; device.put("reader.portrait", if (on) "on" else "off") }
    fun columns(v: Int) { columns = v; keep.put("reader.columns", v.toString()) ; ownLook = keep.hasOwn() }
    fun pace(v: Int) { pace = v.coerceAtMost(top); keep.put("reader.focusWpm", pace.toString()) }
    /** Accessibility: the fastest Focus may go, so a pace control never runs past it. */
    var top by mutableIntStateOf(store.get("reader.focusTop")?.toIntOrNull()?.takeIf { it in focusSpeeds } ?: focusSpeeds.last()); private set
    fun top(v: Int) { top = v; keep.put("reader.focusTop", v.toString()); if (pace > v) pace(v) }
    /** The Focus paces up to the top speed. */
    val speeds: List<Int> get() = focusSpeeds.filter { it <= top }
    /** How many words Focus shows at once, and whether it lingers at commas and full stops. */
    var focusWords by mutableIntStateOf(store.get("reader.focusWords")?.toIntOrNull()?.takeIf { it in 1..3 } ?: 1); private set
    var focusPause by mutableStateOf(store.get("reader.focusPause") != "off"); private set
    fun focusWords(v: Int) { focusWords = v; keep.put("reader.focusWords", v.toString()) }
    var focusSerif by mutableStateOf(store.get("reader.focusFont") == "serif"); private set
    fun focusSerif(on: Boolean) { focusSerif = on; keep.put("reader.focusFont", if (on) "serif" else "inter") }
    var focusVoice by mutableStateOf(store.get("reader.focusVoice") == "on"); private set
    fun focusVoice(on: Boolean) { focusVoice = on; keep.put("reader.focusVoice", if (on) "on" else "off") }
    fun focusPause(on: Boolean) { focusPause = on; keep.put("reader.focusPause", if (on) "on" else "off") }

    /** Every book on this device now looks like this one. */
    fun useForEveryBook() { keep.makeDefault(); ownLook = false }
    /** This book goes back to the device's default look. */
    fun useDefault() { keep.forget(); ownLook = false; reload() }
    private fun reload() {
        theme = pageThemes.firstOrNull { it.id == store.get("reader.theme") } ?: pageThemes[0]
        chosenFont = store.get("reader.font") ?: "newsreader"
        scale = store.get(SCALE_KEY)?.toFloatOrNull()?.takeIf { it in 0.5f..2f } ?: 1f
        spacing = store.get("reader.spacing") ?: "normal"
        margins = store.get("reader.margins") ?: "normal"
        justify = store.get("reader.justify") == "on"
        paragraphs = store.get("reader.paragraphs")
        indent = store.get("reader.indent")
        letters = store.get("reader.letters")
        words = store.get("reader.words")
        hyphens = store.get("reader.hyphens") == "on"
        dropCaps = store.get("reader.dropCaps") != "off"
        layout = store.get("reader.layout") ?: "scroll"
        columns = store.get("reader.columns")?.toIntOrNull()?.takeIf { it in 1..2 } ?: 2
    }

    fun lineHeight(base: Float) = base * PageLayout.lineSpacing.value(spacing)

    // Text or Original belongs to this one book on this device, apart from its look (#124).
    private val pdfKey = book?.let { "reader.pdfView.$it" }
    /** A text PDF shown as its pages in their original layout rather than as text. */
    var original by mutableStateOf(pdfKey?.let { device.get(it) } == "original"); private set
    fun original(on: Boolean) { original = on; pdfKey?.let { device.put(it, if (on) "original" else "text") } }
}

/** Reads the server's verified text blocks and keeps the position in step with other devices. */
@Composable
internal fun TouchReader(model: AppModel, route: Route.Reader) {
    val client = model.client ?: return
    val opened = rememberLoad(route.id, client) {
        try {
            val copy = client.prepare(route.id)
            // Their place was in another edition of the book, and its words aren't in this one (#188).
            if (copy.placeNotice == "another_edition") model.notice = tr(Res.string.reader_place_other_edition)
            val detail = runCatching { client.bookDetail(route.id) }.getOrNull()
            TouchBook(copy.editionId, client.manifest(copy.editionId), client.progress(copy.editionId), detail, layout = copy.layout)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Throwable) {
            // Without the server, a book saved on this device opens from its own copy, at the place last read here.
            val saved = model.saved.open(route.id) ?: throw e
            TouchBook(saved.editionId, saved.manifest, saved.place, saved.detail, offline = true, layout = saved.layout)
        }
    }
    val look = remember(route.id) { ReaderLook(model.platform.store, route.id) }
    // While the book is open the screen takes the reader's brightness and, on a phone, stays upright if asked.
    DisposableEffect(look.brightness) {
        if (model.platform.canSetBrightness) model.platform.screenBrightness(look.brightness)
        onDispose { if (model.platform.canSetBrightness) model.platform.screenBrightness(null) }
    }
    DisposableEffect(look.portrait) {
        if (model.platform.canLockPortrait) model.platform.lockPortrait(look.portrait)
        onDispose { if (model.platform.canLockPortrait) model.platform.lockPortrait(false) }
    }
    val theme = look.theme
    LaunchedEffect(theme.dark) { model.platform.systemBarContrast(!theme.dark) }
    WpPage(if (theme.dark) wordperch.ui.tokens.Mode.DARK else wordperch.ui.tokens.Mode.PAPER, theme.page, theme.ink) {
    // Night keeps the book's artwork faintly behind the page; the other themes are a plain sheet.
    if (theme.page == null) Backdrop(model, route.id, quiet = true) else Box(Modifier.fillMaxSize().background(theme.page))
    val safe = LocalSafeInsets.current ?: androidx.compose.foundation.layout.WindowInsets.safeDrawing
    Box(Modifier.fillMaxSize().background(look.theme.page ?: wp.colors.canvas)
        .then(if (opened.state is Load.Ready) Modifier else Modifier.windowInsetsPadding(safe))) {
    when (val st = opened.state) {
        Load.Loading -> Column(Modifier.fillMaxSize()) {
            ReaderTopBar(model, route.title, null, panel = false, onType = null)
            Box(Modifier.padding(horizontal = wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
        }
        is Load.Failed -> Column(Modifier.fillMaxSize()) {
            ReaderTopBar(model, route.title, null, panel = false, onType = null)
            Failed(model, st, opened.retry, Modifier.fillMaxWidth())
        }
        // A comic is read page by page (#125). A scanned PDF is read only as its pages; a text PDF as its pages
        // when the reader chose Original (#124).
        is Load.Ready -> if (st.value.layout == "comic")
            ComicReader(model, client, route.id, st.value.edition, route.title.ifBlank { st.value.detail?.book?.title.orEmpty() }, st.value.checkpoint, look)
        else if (st.value.layout == "pdf-scan" || (st.value.layout == "pdf" && look.original))
            OriginalPages(model, client, route.id, st.value.edition, route.title.ifBlank { st.value.detail?.book?.title.orEmpty() },
                st.value.checkpoint, look, canShowText = st.value.layout == "pdf")
        else TouchPages(model, client, route.id, route.title.ifBlank { st.value.detail?.book?.title.orEmpty() }, st.value, look,
            route.href.takeIf { route !in model.jumpsDone }, route.placing, onReadOn = { model.jumpsDone += route })
    }
    }
    }
}

@Composable
internal fun Tool(icon: WpIcon, label: String, onClick: () -> Unit, on: Boolean = false) {
    val i = rememberInteraction()
    val size = if (wp.isPhone) 36.dp else 44.dp
    Box(
        Modifier.semantics { contentDescription = label }.wpTap(i, onClick).size(size).clip(CircleShape)
            .background(if (on) wp.colors.control else Color.Transparent),
        contentAlignment = Alignment.Center,
    ) { WpIconView(icon, 20f, wp.colors.text1) }
}

/** Back, the book and chapter, and the reading tools; a solid panel while the controls are up. */
@Composable
internal fun ReaderTopBar(model: AppModel, title: String, chapter: String?, panel: Boolean, onType: (() -> Unit)?, onTitle: (() -> Unit)? = null, extra: @Composable () -> Unit = {}) {
    val c = wp.colors
    val tablet = !wp.isPhone
    Row(
        // While reading, the page fades out under the bar so scrolled text never runs into the back button.
        Modifier.fillMaxWidth()
            .background(if (panel) SolidColor(c.canvas.copy(alpha = 0.95f)) else Brush.verticalGradient(0.7f to c.canvas, 1f to c.canvas.copy(alpha = 0f)))
            .padding(start = if (tablet) 32.dp else 14.dp, end = if (tablet) 32.dp else 14.dp, top = 4.dp, bottom = 14.dp).height(52.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tablet) 14.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Tool(WpIcons.chevronLeft, stringResource(Res.string.common_back), { model.back() })
        // The title opens the book's page.
        val about = rememberInteraction()
        Column(Modifier.weight(1f).then(if (onTitle != null) run { val described = stringResource(Res.string.reader_about_title, title); Modifier.semantics { contentDescription = described } }.wpTap(about, onTitle) else Modifier)) {
            WpText(title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            chapter?.let { WpText(it, if (tablet) 13f else 12f, c.text3, maxLines = 1) }
        }
        extra()
        onType?.let { Tool(WpIcons.type, stringResource(Res.string.reader_display), it) }
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TouchPages(model: AppModel, client: WordPerchClient, bookId: String, title: String, book: TouchBook, look: ReaderLook, jump: String? = null,
    placingNote: String? = null, onReadOn: () -> Unit = {}) {
    val c = wp.colors
    // A book's note, opened from its number in the text.
    var footnote by remember { mutableStateOf<OpenNote?>(null) }
    // Closing a note gives focus back to the paragraph that holds its number.
    fun closeNote() { val back = footnote?.back; footnote = null; back?.let { r -> runCatching { r.requestFocus() } } }
    val blocks = book.manifest.blocks
    val map = remember(book) { BookMap(book.detail) }
    val start = remember(book) {
        // A jump is a section, or "section#offset" for a passage such as a note's.
        jump?.let { j ->
            val h = j.substringBefore('#'); val at = j.substringAfter('#', "").toIntOrNull()
            blocks.indexOfFirst { it.href == h && (at == null || (at >= it.start && at < it.end)) }.takeIf { it >= 0 }
        }
            ?: book.checkpoint?.let { cp ->
                // A place saved by another device can fall between two blocks here; it opens at the block before it.
                val here = blocks.indices.filter { blocks[it].href == cp.href }
                here.firstOrNull { cp.offset >= blocks[it].start && cp.offset < blocks[it].end }
                    ?: here.lastOrNull { blocks[it].start <= cp.offset } ?: here.firstOrNull()
            }
            ?: 0
    }
    // The character it opens at, inside that block: a note's passage or the saved place.
    val startOffset = remember(book) {
        val b = blocks.getOrNull(start)
        val wanted = jump?.substringAfter('#', "")?.toIntOrNull() ?: book.checkpoint?.takeIf { jump == null && it.href == b?.href }?.offset
        if (b == null || wanted == null) -1 else wanted.coerceIn(b.start, maxOf(b.start, b.end - 1))
    }
    // Page shows one chapter at a time (#181): the list holds the chapter's blocks, from [chapterFirst], then its end-of-chapter step.
    var chapterFirst by remember(book) { mutableIntStateOf(chapterRange(blocks, start).let { if (it.isEmpty()) 0 else it.first }) }
    val chapterBlocks = remember(book, chapterFirst) { chapterRange(blocks, chapterFirst) }
    val list = rememberLazyListState((start - chapterFirst).coerceAtLeast(0))
    /** Shows the chapter holding block [index], so the list can scroll to it. */
    fun showChapter(index: Int) {
        val range = chapterRange(blocks, index)
        if (!range.isEmpty() && range.first != chapterFirst) chapterFirst = range.first
    }
    /** The block a list item stands for; the end-of-chapter step stands for the chapter's last block. */
    fun blockAt(item: Int) = (chapterFirst + item).coerceAtMost(chapterBlocks.last.coerceAtLeast(chapterFirst))
    val texts = remember(book) { mutableStateMapOf<String, String>() }
    // Where each paragraph of a laid-out block sits: its first character and its top, in pixels down the block.
    val tops = remember(book) { mutableStateMapOf<String, List<Pair<Int, Int>>>() }
    // Where each laid-out block's last paragraph ends, past the block when that paragraph runs on into the next.
    val reach = remember(book) { mutableStateMapOf<String, Int>() }
    // The first character on the page in Pages, as the page reports it.
    var pageTop by remember(book) { mutableIntStateOf(startOffset) }
    var pageEnd by remember(book) { mutableIntStateOf(-1) }
    // A place to bring onto the screen once its block is laid out: a block and a character in it.
    var aim by remember(book) { mutableStateOf<Pair<Int, Int>?>(if (startOffset >= 0) start to startOffset else null) }
    var revision by remember(book) { mutableIntStateOf(book.checkpoint?.revision ?: 0) }
    var moved by remember(book) { mutableStateOf<Checkpoint?>(null) }
    val scope = rememberCoroutineScope()
    val reader = (model.session as? Session.Reader)?.profile?.id
    // The place (block and paragraph) this device last saved or jumped to; only the reader's own reading saves anew.
    var settled by remember(book) { mutableStateOf(start to startOffset) }
    val tourPanel = remember { model.initialPanel(bookId, jump != null || placingNote != null) }
    // A person picked in Search opens in X-Ray, counted up to the reader's place as always.
    // X-Ray's people and places come from Intelligence; with it off, a link to X-Ray just opens the book.
    val xrayStart = remember { model.openXrayOn.also { model.openXrayOn = null }?.takeIf { model.canAsk } }
    // Listen and Focus open on their own; other panels open over the controls.
    var controls by remember { mutableStateOf(xrayStart != null || tourPanel != null && tourPanel !in setOf("listen", "focus", "note", "word", "select", "end")) }
    /** How much of the screen's foot the player's bar covers, in pixels, while it shows (#73). */
    var covered by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    var sheet by remember { mutableStateOf(tourPanel?.takeIf { it != "controls" && it != "end" } ?: xrayStart?.let { "xray" }) }
    var pluginView by remember { mutableStateOf<wordperch.client.PluginViewOut?>(null) }
    val playback = sheet == "listen" || sheet == "focus"
    // A conversation is scoped to this reader and book; leaving either ends it and forgets it.
    val talk = rememberVoiceConversation(model, reader, bookId)
    val talkFocus = remember { FocusRequester() }
    var returnFocus by remember { mutableIntStateOf(0) }
    // Closing the conversation by any route ends it, and focus returns to Talk on the controls.
    LaunchedEffect(sheet) {
        if (sheet != "talk" && talk?.active == true) { talk.end(); controls = true; returnFocus++ }
    }
    LaunchedEffect(returnFocus) { if (returnFocus > 0) runCatching { delay(80); talkFocus.requestFocus() } }
    var paused by remember(sheet) { mutableStateOf(false) }
    // The current source character is independent of the hidden page's scroll position.
    val cursor = remember(book) { mutableStateOf(settled) }
    // The quote being shared, once the reader has been found to have read up to it.
    var sharing by remember { mutableStateOf<SharedQuote?>(null) }
    // Where the reader was before jumping with the contents or the scrubber, to go back to.
    var returnTo by remember(book) { mutableStateOf<Pair<Int, Int>?>(null) }

    // The reader's highlights and notes in this book, and the paragraph a long press picked.
    val localNotes = model.waitingNotes
    val notes = remember(book, localNotes) { androidx.compose.runtime.mutableStateListOf<ReaderNote>() }
    var noteForms by remember(book) { mutableStateOf(defaultForms) }
    LaunchedEffect(book, localNotes) {
        val library = runCatching { client.notes(bookId) }.getOrNull()
        noteForms = studyForms(library?.forms.orEmpty())
        val mine = library?.notes
        notes.clear(); notes.addAll(localNotes.over(bookId, mine.orEmpty()))
        // Notes kept on this device go to the server while the book is open, once it answers.
        while (true) { delay(30_000); model.sendWaitingNotes() }
    }
    /** Shows [note] in place of any earlier copy of it. */
    fun put(note: ReaderNote) { notes.removeAll { it.id == note.id }; notes.add(note) }
    // A note to put on the passage the reader long-presses next, and how many notes a new file of the book lost the passage of.
    // A note another device changed while this one edited it: theirs, and the words this device kept.
    var clash by remember(book, localNotes) { mutableStateOf<ReaderNote?>(null) }
    var deferred by remember(book, localNotes) { mutableStateOf<wordperch.client.WaitingNote?>(null) }
    var resolving by remember(book, localNotes) { mutableStateOf(false) }
    val pendingClash = localNotes.waiting.firstOrNull { it.bookId == bookId && it.conflict }
    val currentPending by androidx.compose.runtime.rememberUpdatedState(pendingClash)
    val comparison = pendingClash?.takeIf { it != deferred && sheet in listOf(null, "page", "controls") && !model.offline }
    LaunchedEffect(comparison) {
        clash = null
        val conflict = comparison ?: return@LaunchedEffect
        val latest = runCatching { client.notes(bookId).notes.firstOrNull { it.id == conflict.id } }.getOrNull()
        if (latest != null) clash = latest
        else deferred = conflict
    }
    fun decideLater() {
        if (!resolving) {
            deferred = currentPending
            clash = null
        }
    }
    var placing by remember(book) { mutableStateOf(placingNote) }
    // The chapters this reader completed (#181), marked in Contents; a completion here adds to them.
    var completed by remember(book) { mutableStateOf(book.detail?.sections.orEmpty().filter { it.completed }.map { it.href }.toSet()) }
    LaunchedEffect(book) {
        if (!book.offline) runCatching { client.completedChapters(book.edition) }.onSuccess { r -> completed = r.chapters.map { it.href }.toSet() }
    }
    // A chapter whose end-of-chapter step is sending what was read, then completing it.
    var completing by remember(book) { mutableStateOf<String?>(null) }
    var toPlace by remember(book) { mutableIntStateOf(0) }
    LaunchedEffect(book) { if (placing == null) toPlace = runCatching { client.noteReviews(bookId).size }.getOrDefault(0) }
    /**
     * Saves a new note. When the server can't be reached it's kept on this device and sent later;
     * when the server turns it down, the reader is told and nothing closes.
     */
    fun addNote(input: ReaderNoteInput, saved: String?, done: () -> Unit) {
        val note = input.copy(id = input.id ?: operationUuid())
        scope.launch {
            runCatching { client.addNote(bookId, note, expectedReader = reader) }
                .onSuccess { put(it); done(); saved?.let { m -> model.notice = m } }
                .onFailure { e ->
                    if (!worthRetrying(e)) { model.notice = tr(Res.string.reader_note_not_saved_reason, failure(e).message.orEmpty()); return@onFailure }
                    if (!localNotes.add(bookId, note, attempted = true)) {
                        model.notice = noteNotSaved
                        return@onFailure
                    }
                    localNotes.over(bookId, emptyList()).firstOrNull { it.id == note.id }?.let(::put)
                    done()
                    model.notice = tr(Res.string.reader_note_saved_on_device)
                }
        }
    }
    fun changeNote(old: ReaderNote, body: String, done: () -> Unit) {
        scope.launch {
            val waiting = localNotes.waiting.any { it.id == old.id }
            val result = if (waiting) null else runCatching { client.changeNote(old.id, body, old.revision, reader) }
            val e = result?.exceptionOrNull()
            when {
                result?.isSuccess == true -> { put(result.getOrThrow()); done() }
                // Another device changed it since: show theirs beside these words, and keep these until the reader chooses.
                e is wordperch.client.ApiException && e.code == "note_changed" -> {
                    if (localNotes.keepConflict(bookId, old.id, body, old.revision)) {
                        deferred = null
                        put(old.copy(body = body))
                        done()
                    } else model.notice = noteNotSaved
                }
                result == null || worthRetrying(result.exceptionOrNull()!!) -> {
                    if (!localNotes.change(bookId, old.id, body, old.revision, old.body)) {
                        model.notice = noteNotSaved
                        return@launch
                    }
                    put(old.copy(body = body))
                    done()
                    if (result != null) model.notice = tr(Res.string.reader_note_saved_on_device)
                }
                else -> model.notice = tr(Res.string.reader_note_not_saved_reason, failure(result.exceptionOrNull()!!).message.orEmpty())
            }
        }
    }
    fun removeNote(old: ReaderNote, done: () -> Unit) {
        scope.launch {
            val waiting = localNotes.waiting.any { it.id == old.id }
            val result = if (waiting) null else runCatching { client.deleteNote(old.id, reader) }
            when {
                result?.isSuccess == true -> { notes.removeAll { it.id == old.id }; done() }
                result == null || worthRetrying(result.exceptionOrNull()!!) -> {
                    if (!localNotes.delete(bookId, old.id, old.body)) {
                        model.notice = tr(Res.string.reader_note_remove_failed)
                        return@launch
                    }
                    notes.removeAll { it.id == old.id }
                    done()
                    if (result != null) model.notice = tr(Res.string.reader_note_removed_on_device)
                }
                else -> model.notice = tr(Res.string.reader_remove_failed_reason, failure(result.exceptionOrNull()!!).message.orEmpty())
            }
        }
    }
    var picked by remember { mutableStateOf<Passage?>(null) }
    // Where the reader last pressed, in the window's root, so the selection menu opens beside their finger (#211).
    var pressAt by remember { mutableStateOf(androidx.compose.ui.geometry.Offset.Unspecified) }
    var pageOrigin by remember { mutableStateOf(androidx.compose.ui.geometry.Offset.Zero) }
    // Where the selected paragraph is drawn, in the root: the menu sits just above or below it, as the design has it.
    var selectedAt by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    // The word a long press landed on, for Define, Translate and In this book so far.
    var word by remember { mutableStateOf<PickedWord?>(null) }
    // Words for Search in book to start with, as X-Ray's All mentions gives it.
    var findWords by remember { mutableStateOf("") }
    // The reader's bookmarks in this book, kept on their server.
    val marks = remember(book) { androidx.compose.runtime.mutableStateListOf<ReaderBookmark>() }
    LaunchedEffect(book) { runCatching { client.bookmarks(bookId) }.onSuccess { marks.clear(); marks.addAll(it) } }
    // A tour that asks for the note sheet opens it on the second paragraph where the reader is.
    if (tourPanel == "note") LaunchedEffect(texts[blocks.getOrNull(start)?.id]) {
        val block = blocks.getOrNull(start) ?: return@LaunchedEffect
        val text = texts[block.id] ?: return@LaunchedEffect
        if (picked == null) picked = paragraphAt(blockParagraphs(blocks, start, texts) ?: paragraphs(block, text), startOffset)
    }
    // A tour that asks for the word sheet picks the first long word of that paragraph.
    if (tourPanel == "word" || tourPanel == "select") LaunchedEffect(texts[blocks.getOrNull(start)?.id]) {
        val block = blocks.getOrNull(start) ?: return@LaunchedEffect
        val text = texts[block.id] ?: return@LaunchedEffect
        val p = (blockParagraphs(blocks, start, texts) ?: paragraphs(block, text)).let { it.getOrNull(1) ?: it.firstOrNull() } ?: return@LaunchedEffect
        val at = Regex("\\p{L}{7,}").find(p.text)?.range?.first ?: return@LaunchedEffect
        if (word == null) { picked = p; word = pickWord(p, at) }
    }

    // Reading modes share one route. Only a transient sheet should consume Back.
    // The playback disposal effect saves its cursor without ever mounting Page on the way out.
    DisposableEffect(book) {
        model.backStep = {
            when {
                clash != null -> { decideLater(); true }
                footnote != null -> { closeNote(); true }
                word != null && sheet == "word" -> { word = null; picked = null; sheet = null; true }
                picked != null -> { picked = null; word = null; sheet = null; true }
                sheet == "focus" || sheet == "listen" || sheet == null -> false
                else -> { sheet = null; true }
            }
        }
        onDispose { model.backStep = null }
    }

    // Each chapter's headings, notes and pictures, fetched as the chapter comes into view.
    val markup = remember(book) { mutableStateMapOf<String, List<wordperch.client.ReadingMark>>() }
    val asked = remember(book) { HashSet<String>() }
    suspend fun loadMarkup(href: String) {
        if (!asked.add(href)) return
        runCatching { client.markup(book.edition, href).marks }.onSuccess { markup[href] = it }.onFailure { asked.remove(href) }
    }

    // Pages mode keeps its own place; scrolling keeps it in the list.
    val paged = look.layout == "pages" && !wp.isTv
    var pageAt by remember(book) { mutableIntStateOf(start) }
    fun at() = if (paged) pageAt else blockAt(list.firstVisibleItemIndex)
    /** The first character of the paragraph at the top of the screen (Pages: the page's first line). */
    fun offsetAt(): Int {
        val b = blocks.getOrNull(at()) ?: return 0
        if (paged) return pageTop.takeIf { it in b.start until b.end } ?: b.start
        val down = list.firstVisibleItemScrollOffset
        return tops[b.id]?.lastOrNull { it.second <= down + 8 }?.first ?: b.start
    }
    fun pagePosition(): Pair<Int, Int> {
        val index = at()
        val b = blocks.getOrNull(index) ?: return index to 0
        val top = offsetAt()
        val end = if (paged) pageEnd.takeIf { it > top } ?: b.end
            else tops[b.id]?.firstOrNull { it.first > top }?.first ?: reach[b.id] ?: b.end
        // A jump close to the end can be clamped by the viewport. The paragraph
        // above the citation is extra context, not a new reading position.
        val last = if (!paged && !list.canScrollForward) list.layoutInfo.visibleItemsInfo.lastOrNull()?.index?.let(::blockAt) else null
        return pageAnchor(index, top, end, settled, last)
    }
    val current by remember(book, paged) { derivedStateOf { at() } }
    // Plugin views for the reader's More menu (#107), asked for with the chapter open, once the controls are shown.
    val readerBook = model.currentBookId(blocks)
    val readerHref = blocks.getOrNull(current)?.href
    val readerViews by produceState(emptyList<wordperch.client.PluginViewOut>(), readerBook, readerHref, controls) {
        if (controls && readerBook != null && !model.offline) value = runCatching { client.pluginViews("reader", readerBook, readerHref) }.getOrDefault(value)
    }
    val place = map.place(blocks.getOrNull(current), current, blocks.size)
    val chapterLabel = place.section?.chapter?.let { stringResource(Res.string.reader_numbered_chapter, it) }
    // How far into the chapter on screen the top of the page is: the bars and the progress line cover only the chapter.
    val chapterShare by remember(book, paged) { derivedStateOf { chapterFraction(blocks, chapterRange(blocks, at()), offsetAt()) } }

    fun go(index: Int, remember: Boolean, offset: Int = -1) {
        if (index !in blocks.indices) return
        if (remember) returnTo = pagePosition()
        settled = index to (if (offset >= 0) offset else blocks[index].start)
        if (offset >= 0) aim = index to offset
        if (paged) pageAt = index else {
            showChapter(index)
            if (offset < 0) list.requestScrollToItem(index - chapterFirst)
        }
    }

    // Unloaded blocks are shorter than their text, so the list may settle above the saved block.
    // Once that block's text is in, go to it.
    LaunchedEffect(book) {
        if (startOffset >= 0) return@LaunchedEffect // The aim below brings the exact paragraph in.
        val id = blocks.getOrNull(start)?.id ?: return@LaunchedEffect
        snapshotFlow { texts.containsKey(id) }.first { it }
        // Cached text can arrive while the parent is measuring. Request the next
        // layout instead of forcing a second measure inside the first one.
        list.requestScrollToItem(start - chapterFirst)
    }
    // A place inside a block: once the block's paragraphs are laid out, scroll down to the one holding it.
    LaunchedEffect(aim, paged) {
        val (index, offset) = aim ?: return@LaunchedEffect
        if (paged) return@LaunchedEffect
        val id = blocks.getOrNull(index)?.id ?: return@LaunchedEffect
        showChapter(index)
        val item = index - chapterFirst
        // Bring the block in first, so its paragraphs are laid out where they are now.
        if (list.firstVisibleItemIndex != item) list.requestScrollToItem(item)
        val laid = withTimeoutOrNull(8_000) { snapshotFlow { tops[id] }.first { it != null } }
        // Paragraph coordinates may be published by layout itself.
        withFrameNanos { }
        // A place in the text a block opens with, before its first paragraph, belongs to the paragraph the block before began.
        val b = blocks[index]
        val first = laid?.firstOrNull()?.first ?: b.end
        val opening = if (first <= offset) null else texts[id]?.let { t ->
            t.substring((offset - b.start).coerceIn(0, t.length), (first - b.start).coerceIn(0, t.length).coerceAtLeast((offset - b.start).coerceIn(0, t.length)))
        }
        if (!opening.isNullOrBlank() && blocks.getOrNull(index - 1)?.href == b.href) {
            aim = index - 1 to offset
            return@LaunchedEffect
        }
        var y = laid?.lastOrNull { it.first <= offset }?.second ?: 0
        list.scrollToItem(item, y)
        // Paragraphs settle as fonts, notes and figures arrive; follow them for a moment unless the reader scrolls.
        withTimeoutOrNull(1_500) {
            snapshotFlow { tops[id] }
                .takeWhile { list.firstVisibleItemIndex == item && list.firstVisibleItemScrollOffset == y }
                .collect { now ->
                    val again = now?.lastOrNull { it.first <= offset }?.second ?: return@collect
                    if (again != y) { y = again; list.scrollToItem(item, y) }
                }
        }
        aim = null
    }
    // A tour that asks for the chapter's end opens on its end-of-chapter step.
    if (tourPanel == "end") LaunchedEffect(book, paged) {
        if (paged) aim = chapterBlocks.last to Int.MAX_VALUE
        else {
            val id = blocks.getOrNull(chapterBlocks.last)?.id ?: return@LaunchedEffect
            snapshotFlow { texts.containsKey(id) }.first { it }
            delay(300)
            list.scrollToItem(chapterBlocks.count())
        }
    }

    /** The block a saved place falls in, or -1. */
    fun blockOf(href: String, offset: Int) = blocks.indexOfFirst { it.href == href && offset >= it.start && offset < it.end }
    /**
     * The block a place saved elsewhere falls in. Another device counts places its own way (the TV by
     * paragraph), so one between two blocks here belongs to the block before it.
     */
    fun nearestBlock(href: String, offset: Int): Int {
        blockOf(href, offset).takeIf { it >= 0 }?.let { return it }
        val here = blocks.indices.filter { blocks[it].href == href }
        return here.lastOrNull { blocks[it].start <= offset } ?: here.firstOrNull() ?: -1
    }
    /** Where what this screen shows ends: the page's last line in Pages, the last paragraph mostly in view when scrolling. */
    fun endAt(): Int {
        val b = blocks.getOrNull(at()) ?: return 0
        if (paged) return pageEnd.takeIf { it > pageTop } ?: b.end
        val info = list.layoutInfo
        val bottom = list.firstVisibleItemScrollOffset + (info.viewportEndOffset - info.viewportStartOffset) * 4 / 5
        return tops[b.id]?.firstOrNull { it.second >= bottom }?.first ?: reach[b.id] ?: b.end
    }
    /** Whether a place saved elsewhere is past what this screen shows, so going there would move the reader on. */
    fun isAhead(cp: Checkpoint): Boolean {
        if (sheet == "focus" || sheet == "listen") {
            val (index, offset) = cursor.value
            return if (blocks.getOrNull(index)?.href == cp.href) cp.offset > offset + 1 else nearestBlock(cp.href, cp.offset) > index
        }
        val here = blocks.getOrNull(at()) ?: return false
        if (cp.href == here.href) return cp.offset >= endAt()
        return nearestBlock(cp.href, cp.offset) > at()
    }

    // What the reader reads, as it is read, so answers and search reach only as far as that.
    val tracker = remember(book, reader) {
        if (reader == null) null else ReadingTracker(readingReports(client, book.edition, display = false) { revision })
    }
    LaunchedEffect(tracker) {
        val t = tracker ?: return@LaunchedEffect
        while (true) { delay(2_500); t.step() }
    }
    DisposableEffect(tracker) { onDispose { tracker?.let { t -> model.later { t.close() } } } }

    val keeping = rememberCoroutineScope()
    /**
     * Saves the place at block [index]. When another device saved first, the reader is asked only if that
     * device is further on; if it is behind, this place wins and is saved over it.
     */
    suspend fun save(index: Int, again: Boolean = true, offset: Int = blocks.getOrNull(index)?.start ?: 0) {
        val block = blocks.getOrNull(index) ?: return
        val at = offset.coerceIn(block.start, maxOf(block.start, block.end - 1))
        // A saved copy keeps the place too, marked unsent until the server takes it, so a place read without the
        // server is sent once it's back (AppModel.sendWaitingNotes). So does the copy kept automatically.
        val keep = model.saved.holds(bookId)
        val here = Checkpoint(block.href, at, revision)
        // Reading from the server, this chapter and the next are kept here automatically, in case the connection drops (#93).
        // Not when the owner turned downloads off for this reader; a TV reads with TvReader and keeps nothing.
        if (!book.offline && model.permissions.download) keeping.launch {
            model.saved.keepCurrent(client, bookId, title, book.detail?.book?.author, book.edition, book.manifest, here, book.detail,
                block.href, kotlin.time.Clock.System.now().epochSeconds)
        }
        if (reader == null) { if (keep) model.saved.place(bookId, here, unsent = true); return }
        tracker?.beforeSave()
        val result = runCatching { client.saveProgress(book.edition, reader, block.href, at, revision, model.platform.deviceName) }.getOrNull()
        if (keep) model.saved.place(bookId, (result as? SaveResult.Saved)?.checkpoint ?: here, unsent = result == null)
        when (result) {
            is SaveResult.Saved -> { revision = result.checkpoint.revision; tracker?.afterSave() }
            is SaveResult.Moved -> {
                revision = result.current?.revision ?: revision
                val other = result.current
                if (other != null && isAhead(other)) moved = other
                else if (again) save(index, again = false, offset = at)
            }
            null -> Unit
        }
    }
    val saving = rememberCoroutineScope()
    val saveLock = remember(book) { kotlinx.coroutines.sync.Mutex() }
    fun report(index: Int, offset: Int, end: Int) {
        val b = blocks.getOrNull(index) ?: return
        cursor.value = index to offset
        // A reader can catch up before the next pause. A stale prompt must not block checkpoints.
        moved?.let { cp ->
            if (!isAhead(cp)) { revision = maxOf(revision, cp.revision); moved = null }
        }
        if (end > offset) tracker?.seen(b.href, offset, end.coerceAtMost(b.end))
    }
    suspend fun checkpoint() {
        saveLock.withLock {
            val (index, offset) = cursor.value
            if (moved == null && cursor.value != settled) {
                save(index, offset = offset)
                settled = index to offset
            }
        }
    }
    fun playbackChanged(playing: Boolean) {
        paused = !playing
        if (!playing) saving.launch { checkpoint() }
    }
    if (playback) {
        LaunchedEffect(book) { while (true) { delay(10_000); checkpoint() } }
        DisposableEffect(book) { onDispose { model.later { checkpoint() } } }
    }
    fun selectMode(mode: ReadMode) {
        ReadingWay.choose(model, bookId, mode)
        if (mode == ReadMode.PAGE) {
            val (index, offset) = cursor.value
            sheet = null
            controls = false
            if (moved == null && cursor.value != settled) {
                model.later { saveLock.withLock { save(index, offset = offset) } }
            }
            go(index, remember = false, offset = offset)
        } else sheet = if (mode == ReadMode.FOCUS) "focus" else "listen"
    }

    /**
     * Complete chapter, at the end of a chapter in Page (#181): what was read there goes in first, then the server
     * records the chapter as completed, which it does only for a chapter read through, and the next one opens at its
     * start. After the book's last chapter, the reader is asked whether they finished the book.
     */
    fun finishChapter(range: IntRange) {
        val href = blocks.getOrNull(range.first)?.href ?: return
        if (completing != null) return
        completing = href
        scope.launch {
            try {
                if (map.section(href)?.chapter != null && href !in completed && reader != null && !book.offline) {
                    tracker?.let { t -> for (i in 0 until 10) { if (t.flush(href)) break; delay(1_500) } }
                    runCatching { client.completeChapter(book.edition, href, "page") }
                        .onSuccess { r -> completed = r.chapters.map { it.href }.toSet() }
                        .onFailure { e ->
                            model.notice = if ((e as? wordperch.client.ApiException)?.code == "chapter_not_read")
                                tr(Res.string.reader_complete_not_read) else tr(Res.string.reader_complete_failed, failure(e).message.orEmpty())
                        }
                }
                val next = range.last + 1
                if (next > blocks.lastIndex) { model.open(Route.Finished(bookId, title)); return@launch }
                returnTo = null
                go(next, remember = false)
                saving.launch { saveLock.withLock { save(next); settled = next to blocks[next].start } }
            } finally {
                completing = null
            }
        }
    }
    /** Focus or Listen reached the end of [href]: it's recorded as completed if it was read through (#181). */
    fun completeInPlayback(href: String, mode: String) {
        if (href in completed || reader == null || book.offline || map.section(href)?.chapter == null) return
        scope.launch {
            tracker?.let { t -> for (i in 0 until 10) { if (t.flush(href)) break; delay(1_500) } }
            // A chapter skimmed with the scrubber isn't read through, and isn't marked; nothing more is said.
            runCatching { client.completeChapter(book.edition, href, mode) }.onSuccess { r -> completed = r.chapters.map { it.href }.toSet() }
        }
    }
    /** The book's share and time left, for the right of a player's progress line. */
    fun bookAt(index: Int, @Suppress("UNUSED_PARAMETER") offset: Int): String = // i18n-ignore: annotation
        map.place(blocks.getOrNull(index), index, blocks.size).let { bookLine(it.fraction, it.bookMinutesLeft) }
    /** The end-of-chapter step for the chapter of [range]: in the list after its last block, or on its last page. */
    val chapterEnd: @Composable (IntRange) -> Unit = { range ->
        val href = blocks.getOrNull(range.first)?.href
        val number = href?.let { map.section(it)?.chapter }
        LaunchedEffect(href) { href?.let { loadMarkup(it) } }
        ChapterEndStep(number, chapterTitle(blocks, range, href?.let { markup[it] }, texts), last = range.last == blocks.lastIndex,
            done = href in completed, busy = completing != null, onComplete = { finishChapter(range) },
            onLookBack = if (number != null && model.canAsk) { { model.open(Route.Debrief(bookId, title, number)) } } else null,
            modifier = Modifier.underBar(if (controls) covered else 0f))
    }

    // Another device reading on (the TV, a tablet) is noticed while this one sits open, not only when it saves.
    LaunchedEffect(book, reader) {
        if (reader == null) return@LaunchedEffect
        while (true) {
            delay(20_000)
            if (moved != null) continue
            val there = runCatching { client.progress(book.edition) }.getOrNull() ?: continue
            if (there.revision > revision && aim == null && isAhead(there)) moved = there
        }
    }

    LaunchedEffect(tracker, paged, playback) {
        val t = tracker ?: return@LaunchedEffect
        if (paged || playback) return@LaunchedEffect
        snapshotFlow {
            list.layoutInfo.let { info ->
                // The chapter's blocks on screen, as indices in the book; the end-of-chapter step is no text.
                info.visibleItemsInfo.filter { chapterFirst + it.index <= chapterBlocks.last }
                    .map { Triple(chapterFirst + it.index, it.offset, it.size) } to info.viewportEndOffset
            }
        }
            .collect { (items, viewEnd) -> seenInList(blocks, items, viewEnd)?.let { (h, a, b) -> t.seen(h, a, b) } }
    }

    LaunchedEffect(book, paged) {
        snapshotFlow { pagePosition() }.distinctUntilChanged().debounce(1200).collect { here ->
            if (here == settled || aim != null || sheet == "listen" || sheet == "focus") return@collect
            // Reading on from where it opened: from now on this reader is at the saved place.
            if (jump != null) onReadOn()
            saveLock.withLock {
                if (moved == null && aim == null && sheet != "listen" && sheet != "focus") {
                    settled = here
                    save(here.first, offset = here.second)
                }
            }
        }
    }

    val phone = wp.isPhone
    val drawer = phone && (sheet == "type" || sheet == "contents")
    val phoneSheet = phone && sheet != null && !playback && !drawer
    val size = wp.sizes.typeReadingSize * look.scale
    val setting = look.setting(model.platform.hyphenation)
    // A custom margin sets the side margin, and the line narrows as it grows (#144).
    val custom = setting.customMargin
    val side = if (custom != null) custom.dp else when (look.margins) { "narrow" -> if (phone) 16.dp else 24.dp; "wide" -> if (phone) 40.dp else 72.dp; else -> if (phone) 26.dp else 40.dp }
    val measure = if (custom != null) (800f - 4f * custom).coerceIn(480f, 760f).dp else when (look.margins) { "narrow" -> 760.dp; "wide" -> 520.dp; else -> if (phone) 680.dp else 600.dp }
    // Ctrl+F (Cmd+F) searches the book, since a browser's own find can't see text drawn on a canvas.
    DisposableEffect(book) {
        model.onFind = { if (sheet == null) { sheet = "find"; controls = false } }
        onDispose { model.onFind = null }
    }
    /** A long press: puts a note that lost its place here, or opens the word or note sheet. */
    fun hold(passage: Passage, at: Int?) {
        val id = placing
        if (id != null) {
            saving.launch {
                runCatching { client.placeNote(id, wordperch.client.NotePlace(passage.href, passage.start, passage.end)) }
                    .onSuccess { put(it); placing = null; model.notice = tr(Res.string.reader_note_placed); model.back() }
                    .onFailure { model.notice = tr(Res.string.reader_note_move_failed, failure(it).message.orEmpty()) }
            }
            return
        }
        picked = passage; controls = false; selectedAt = null
        word = at?.let { pickWord(passage, it) }
        // The selection menu offers Highlight, Note, Ask, Explain and Word (#211).
        sheet = "select"
    }
    // A scrub may settle beyond the other device's checkpoint. Wait for that update first.
    val canOffer = if (playback) paused else sheet == null && !controls
    val clear = canOffer && model.closeOverlay == null && clash == null && placing == null
    var offer by remember(moved, clear) { mutableStateOf(false) }
    LaunchedEffect(moved, clear) {
        if (clear && moved != null) { delay(460); offer = true }
    }
    val proposal = if (!offer || !clear) null else moved?.let { cp ->
        PlaceOffer(cp.savedBy, map.section(cp.href)?.chapter, goThere = {
            val target = nearestBlock(cp.href, cp.offset)
            if (target >= 0) {
                revision = maxOf(revision, cp.revision)
                moved = null
                cursor.value = target to cp.offset
                sheet = null
                controls = false
                go(target, remember = false, offset = cp.offset)
            }
        }, stay = {
            val (index, offset) = if (playback) cursor.value else pagePosition()
            revision = maxOf(revision, cp.revision)
            moved = null
            model.later { saveLock.withLock {
                save(index, again = false, offset = offset)
                settled = index to offset
            } }
        })
    }
    var removed by remember(book) { mutableStateOf<ReaderBookmark?>(null) }
    var removing by remember(book) { mutableStateOf(false) }
    val contents: @Composable ColumnScope.() -> Unit = {
        // The player bar is the line alone; the chapter's and the book's numbers live here (#73).
        ProgressSummary(chapterLine(chapterShare, place.minutesLeft), bookLine(place.fraction, place.bookMinutesLeft))
        removed?.let { b ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText(stringResource(Res.string.reader_bookmark_removed), 15f, wp.colors.text2, Modifier.weight(1f))
                WpButton(stringResource(Res.string.reader_undo), {
                    removing = true
                    scope.launch {
                        try {
                            val saved = client.addBookmark(bookId, ReaderBookmarkInput(b.href, b.offset, b.excerpt))
                            marks.removeAll { it.id == saved.id }
                            marks.add(saved)
                            removed = null
                        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                        catch (e: Throwable) { model.notice = tr(Res.string.reader_bookmark_restore_failed) }
                        finally { removing = false }
                    }
                }, enabled = !removing, compact = true)
            }
        }

        ContentsList(map, place.section, completed, marks.sortedWith(compareBy({ map.section(it.href)?.index ?: 0 }, { it.offset })),
            onBookmark = { b ->
                sheet = null; controls = false
                blockOf(b.href, b.offset).takeIf { it >= 0 }?.let { go(it, remember = true, offset = b.offset) }
            },
            onRemove = { b ->
                if (!removing) {
                    removing = true
                    scope.launch {
                        try {
                            client.deleteBookmark(b.id)
                            marks.removeAll { it.id == b.id }
                            removed = b
                        } catch (e: kotlinx.coroutines.CancellationException) { throw e }
                        catch (e: Throwable) { model.notice = tr(Res.string.reader_bookmark_remove_failed) }
                        finally { removing = false }
                    }
                }
            },
        ) { s ->
            sheet = null; controls = false
            blocks.indexOfFirst { it.href == s.href }.takeIf { it >= 0 }?.let { go(it, remember = true) }
        }
    }
    val safe = LocalSafeInsets.current ?: androidx.compose.foundation.layout.WindowInsets.safeDrawing
    val glass = wordperch.ui.kit.rememberWpGlass()
    LaunchedEffect(Unit) { ReaderTypefaces.refresh(model, display = false) }
    androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass, LocalPlaceOffer provides proposal,
        LocalPageSetting provides setting, LocalReaderFamily provides rememberReaderFamily(model, look, display = false)) {
    // A short chapter may have nothing to scroll. When reduced motion is on,
    // present the loaded text even if the initial jump never moves the list.
    val pageSurface = if (wp.reduceMotion) Modifier.presentOnChange(book.edition, texts.size, aim, notes.size) else Modifier
    // Focus and Listen cover the page: a screen reader reads only the player, not the controls hidden under it.
    Box(pageSurface.fillMaxSize().windowInsetsPadding(safe)
        .then(if (drawer || phoneSheet || playback || clash != null) Modifier.clearAndSetSemantics { } else Modifier)
        .onGloballyPositioned { pageOrigin = it.positionInRoot() }
        .pointerInput(Unit) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial)
                    event.changes.firstOrNull { it.pressed && !it.previousPressed }?.let { pressAt = pageOrigin + it.position }
                }
            }
        }) {
        // The page is recorded, with its own background and Night's faint artwork, for the glass controls over it.
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(look.theme.page ?: c.canvas)) {
            if (look.theme.page == null) Backdrop(model, bookId, quiet = true)
        if (paged) PagedView(client, book.edition, blocks, texts, markup, ::loadMarkup, look, size, side, measure, pageAt, { pageAt = it },
            marked = { h, a, b -> notes.filter { it.placement == null && it.href == h && it.start < b && it.end > a }.map { maxOf(it.start, a) until minOf(it.end, b) } },
            onTap = { controls = !controls; sheet = null },
            onHold = { passage, at -> hold(passage, at) },
            onNote = { footnote = it; controls = false }, onSeen = { h, a, b -> pageTop = a; pageEnd = b; if (!playback) tracker?.seen(h, a, b) },
            aim = aim?.takeIf { paged }, onAimed = { aim = null }) {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { chapterEnd(chapterRange(blocks, pageAt)) }
        } else LazyColumn(
            state = list,
            modifier = Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { controls = !controls; sheet = null } },
            contentPadding = PaddingValues(start = side, end = side, top = 58.dp, bottom = 96.dp),
            verticalArrangement = Arrangement.spacedBy(setting.gap(size, (size * if (phone) 0.9f else 0.82f).dp)),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            itemsIndexed(if (chapterBlocks.isEmpty()) emptyList() else blocks.subList(chapterBlocks.first, chapterBlocks.last + 1), key = { _, b -> b.id }) { item, block ->
                val index = chapterFirst + item
                Box(Modifier.widthIn(max = measure)) {
                    val text = @Composable {
                        LaunchedEffect(block.href) { loadMarkup(block.href) }
                        BlockText(client, book.edition, blocks, index, texts, size, look, setting.gap(size, (size * if (phone) 0.9f else 0.82f).dp),
                            onTops = { tops[block.id] = it }, onReach = { reach[block.id] = it }, marks = markup[block.href], onNote = { footnote = it; controls = false },
                            marked = { a, b -> notes.filter { it.placement == null && it.href == block.href && it.start < b && it.end > a }.map { maxOf(it.start, a) until minOf(it.end, b) } },
                            onTap = { controls = !controls; sheet = null },
                            onHold = { passage, at -> hold(passage, at) },
                            selected = picked?.takeIf { it.href == block.href && (sheet == "select" || sheet == "note" || sheet == "word") }?.start,
                            onSelectedAt = { selectedAt = it })
                    }
                    // In a browser, words can be selected with the mouse and copied, as on any web page.
                    if (wp.device == wordperch.ui.tokens.Device.WEB) androidx.compose.foundation.text.selection.SelectionContainer { text() } else text()
                }
            }
            // The chapter ends here: the next one opens from its end-of-chapter step, never by scrolling on.
            if (!chapterBlocks.isEmpty()) item(key = "end-${blocks[chapterBlocks.first].href}") {
                Box(Modifier.widthIn(max = measure).fillMaxWidth(), contentAlignment = Alignment.Center) { chapterEnd(chapterBlocks) }
            }
        }
        }

        // A bookmark marks the paragraph at the top of the screen (Pages: the page's first line), not the start of
        // its reading block, which can be several pages back. A page showing a bookmark takes the mark away.
        val top = blocks.getOrNull(current)
        val shown by remember(book, paged) { derivedStateOf { offsetAt() to endAt() } }
        val here = top?.let { b ->
            marks.firstOrNull { it.href == b.href && it.offset >= shown.first && it.offset < maxOf(shown.second, shown.first + 1) }
        }
        fun toggleMark() {
            if (top == null) return
            scope.launch {
                if (here != null) runCatching { client.deleteBookmark(here.id) }
                    .onSuccess { marks.removeAll { it.id == here.id }; model.notice = tr(Res.string.reader_bookmark_removed_notice) }
                    .onFailure { model.notice = tr(Res.string.reader_bookmark_remove_failed_reason, failure(it).message.orEmpty()) }
                else {
                    val offset = shown.first.coerceIn(top.start, maxOf(top.start, top.end - 1))
                    val words = texts[top.id]?.let { it.substring((offset - top.start).coerceIn(0, it.length)) }
                        ?.replace(Regex("\\s+"), " ")?.trim()?.take(140)?.ifBlank { null } ?: chapterLabel ?: title
                    runCatching { client.addBookmark(bookId, ReaderBookmarkInput(top.href, offset, words)) }
                        .onSuccess { saved -> marks.removeAll { it.id == saved.id }; marks.add(saved); model.notice = tr(Res.string.reader_bookmark_added) }
                        .onFailure { model.notice = tr(Res.string.reader_bookmark_add_failed, failure(it).message.orEmpty()) }
                }
            }
        }
        // Talk opens one conversation about the passage at the top of the screen. It never moves the page.
        fun talkHere() {
            val voice = talk ?: return
            val block = top ?: return
            val offset = shown.first.coerceIn(block.start, maxOf(block.start, block.end - 1))
            val words = texts[block.id]?.let { it.substring((offset - block.start).coerceIn(0, it.length)) }
                ?.replace(Regex("\\s+"), " ")?.trim()?.take(280)?.ifBlank { null } ?: return
            voice.start(VoicePassage(reader ?: return, bookId, title, chapterLabel, block.href, offset, words))
            controls = false
            sheet = "talk"
        }
        // The top bar while reading; with the controls up, the control layer has its own.
        if (!controls && !drawer) Box(Modifier.align(Alignment.TopCenter)) {
            ReaderTopBar(model, title, chapterLabel, panel = controls, onType = { sheet = if (sheet == "type") null else "type" },
                onTitle = { model.open(Route.Book(bookId, title)) }) {
                if (!phone || controls) Tool(WpIcons.search, stringResource(Res.string.reader_find_in_book), { findWords = ""; sheet = if (sheet == "find") null else "find" }, on = sheet == "find")
                if (!phone || controls) Tool(WpIcons.list, stringResource(Res.string.reader_contents), { sheet = if (sheet == "contents") null else "contents" }, on = sheet == "contents")
                if (top != null && (!phone || controls)) Tool(WpIcons.bookmark, if (here != null) stringResource(Res.string.reader_remove_bookmark) else stringResource(Res.string.reader_bookmark_page), ::toggleMark, on = here != null)
            }
        }

        if (controls && !drawer) {
            ReaderControlLayer(model, ReadMode.PAGE, title, chapterLabel, onBack = { model.back() }, onHide = { controls = false },
                onCover = { covered = it },
                onMode = { mode ->
                    cursor.value = aim ?: pagePosition()
                    controls = false
                    if (mode != ReadMode.PAGE) selectMode(mode)
                },
                fraction = chapterShare, ticks = emptyList(),
                leftLabel = chapterLine(chapterShare, place.minutesLeft), rightLabel = bookLine(place.fraction, place.bookMinutesLeft),
                brief = chapterBrief(chapterShare, place.minutesLeft),
                // The scrubber covers this chapter only; another chapter opens from Contents or the end-of-chapter step.
                target = SeekTarget(
                    label = { f -> tr(Res.string.reader_share_of_place, percent(f), chapterLabel ?: tr(Res.string.reader_this_section)) },
                    move = { f -> seekInChapter(blocks, chapterRange(blocks, current), f)?.let { (i, o) -> go(i, remember = true, offset = o) } },
                ),
                display = emptyList(), onDisplay = { sheet = "type" },
                pendingAction = if (deferred != null && pendingClash == deferred && !model.offline)
                    PageAction(WpIcons.notebookPen, stringResource(Res.string.reader_compare_note_edits)) { deferred = null } else null,
                actions = listOfNotNull(
                    PageAction(WpIcons.list, stringResource(Res.string.reader_contents)) { sheet = "contents" },
                    if (model.canAsk) PageAction(WpIcons.mic, stringResource(Res.string.reader_ask)) { model.ask(bookId = model.currentBookId(blocks), title = title) } else null,
                ) + listOfNotNull(talk?.takeIf { model.canAsk }?.let { PageAction(WpIcons.audioLines, stringResource(Res.string.reader_talk), talkFocus, ::talkHere) }),
                more = listOfNotNull(
                    if (toPlace > 0) MenuRow(pluralStringResource(Res.plurals.reader_reattach_notes, toPlace, number(toPlace)),
                        icon = WpIcons.notebookPen) { model.open(Route.PlaceNotes(bookId, title)) } else null,
                    MenuRow(stringResource(Res.string.reader_find_in_book), icon = WpIcons.search) { findWords = ""; sheet = "find"; controls = false },
                    top?.let { MenuRow(if (here != null) stringResource(Res.string.reader_remove_bookmark) else stringResource(Res.string.reader_bookmark_page), icon = WpIcons.bookmark, onClick = ::toggleMark) },
                    if (model.canAsk) MenuRow("X-Ray", icon = WpIcons.sparkles) { sheet = "xray" } else null, // i18n-ignore: product name
                    MenuRow(stringResource(Res.string.reader_notebook), icon = WpIcons.notebookPen) { model.tab("notebook") },
                    model.currentBookId(blocks)?.let { id -> MenuRow(stringResource(Res.string.reader_about_book), icon = WpIcons.book) { model.open(Route.Book(id, title)) } },
                ) + readerViews.map { view ->
                    // What a plugin adds to the reader (#107) opens in a sheet, drawn from its data with the kit.
                    MenuRow((view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName, icon = WpIcons.puzzle) {
                        pluginView = view; sheet = "plugin"; controls = false
                    }
                })
        } else {
            QuietFooter(chapterShare, if (model.style.value.playerProgress) chapterBrief(chapterShare, place.minutesLeft) else null,
                Modifier.align(Alignment.BottomCenter))
        }

        if (!controls && sheet == null) returnTo?.let { (back, offset) ->
            val where = map.place(blocks.getOrNull(back), back, blocks.size).section?.chapter?.let { stringResource(Res.string.reader_back_to_chapter, it) } ?: stringResource(Res.string.reader_back_to_place)
            // A jump to another chapter (Contents, search, a bookmark) says it isn't reading, and offers the way back.
            val elsewhere = blocks.getOrNull(back)?.href != blocks.getOrNull(current)?.href
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 76.dp).pullToDismiss { returnTo = null }
                .clip(RoundedCornerShape(24.dp)).background(c.raised).padding(top = if (elsewhere) 10.dp else 0.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                if (elsewhere) WpText(stringResource(Res.string.reader_jump_not_read), 13f, c.text3, Modifier.padding(horizontal = 16.dp), maxLines = 1)
                WpButton(where, { returnTo = null; go(back, remember = false, offset = offset) }, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, compact = true)
            }
        }

        footnote?.let { note -> NotePopover(note, ::closeNote) }
    }

    // The page keeps its reading margins. Every sheet over it opens in the kit's modal: on each touch screen
    // its scrim keeps taps off the book and closes one layer, a phone sheet owns the whole bottom edge
    // (including in landscape), and elsewhere the sheet stays inside the safe area. Focus and Listen
    // cover the page and keep their own controls in the safe area, so their sheets can reach the edges too.
    val sheets: @Composable BoxScope.() -> Unit = {
        // The open sheet is one Back layer, so it closes before anything opened under it (a minimised Ask).
        // A clash or footnote drawn over it goes first.
        BackLayer(active = sheet != null && !playback && !drawer && clash == null && footnote == null) { word = null; picked = null; sheet = null }
        when (sheet) {
            "select" -> picked?.let { passage ->
                val existing = notes.firstOrNull { it.href == passage.href && it.start < passage.end && it.end > passage.start }
                val chapter = map.section(passage.href)?.chapter
                val close = { sheet = null; picked = null; word = null }
                val markLabel = stringResource(if (existing == null) Res.string.reader_highlight
                    else if (existing.body.isBlank()) Res.string.reader_highlighted else Res.string.reader_your_note)
                val noteLabel = stringResource(Res.string.reader_note)
                val askLabel = stringResource(Res.string.reader_ask)
                val explainLabel = stringResource(Res.string.reader_explain)
                val wordLabel = stringResource(Res.string.reader_selection_word)
                val actions = buildList {
                    add(SelectionAction(markLabel, WpIcons.highlighter) {
                        if (existing != null) sheet = "note"
                        else {
                            val quote = passage.text.take(4000).dropLastWhile { it.isHighSurrogate() }
                            addNote(ReaderNoteInput(passage.href, passage.start, minOf(passage.end, passage.start + quote.length), quote, "", chapter),
                                tr(Res.string.reader_original_highlighted), close)
                        }
                    })
                    add(SelectionAction(noteLabel, WpIcons.notebookPen) { sheet = "note" })
                    if (model.canAsk && model.aiChats != null) for ((mode, label, icon) in listOf(
                        Triple("ask", askLabel, WpIcons.messageCircle), Triple("explain", explainLabel, WpIcons.lightbulb))) {
                        add(SelectionAction(label, icon) {
                            val quote = (existing?.quote ?: passage.text).trim()
                            close()
                            model.askAboutPassage(quote, bookId, title, chapter, mode)
                        })
                    }
                    if (word != null) add(SelectionAction(wordLabel, WpIcons.wholeWord) { sheet = "word" })
                }
                SelectionMenu(actions, selectedAt, pressAt, close)
            }
            "plugin" -> pluginView?.let { view ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                    val heading = (view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName
                    WpSheet(heading, (if (phone) Modifier.fillMaxWidth() else Modifier.width(400.dp)).heightIn(max = 680.dp),
                        onDismiss = { sheet = null; pluginView = null }) {
                        wordperch.ui.screens.settings.PluginView(model, view, "reader", Modifier.fillMaxWidth(), readerBook, readerHref, card = false)
                    }
                }
            }
            "share" -> sharing?.let { q ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    ShareQuoteSheet(model, bookId, q) { sheet = null; sharing = null; picked = null }
                }
            }
            "type" -> if (!phone) Box(Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp)) {
                WpSheet(stringResource(Res.string.reader_display), Modifier.width(400.dp).heightIn(max = 680.dp)) { DisplayOptions(look, model.platform, pdf = book.layout == "pdf") }
            }
            "note" -> picked?.let { passage ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    val existing = notes.firstOrNull { it.href == passage.href && it.start < passage.end && it.end > passage.start }
                    val people by produceState(emptyList<String>(), bookId) {
                        value = runCatching { client.xray(bookId, "book", null, null, null).entries.filter { it.kind == "person" }.map { it.name } }.getOrDefault(emptyList())
                    }
                    NoteSheet(model, noteForms, existing?.quote ?: passage.text, existing, map.section(passage.href)?.chapter, people = people,
                        tags = notes.flatMap { wordperch.client.noteTags(it.body) }.distinct(),
                        onSave = { body ->
                            val close = { sheet = null; picked = null }
                            if (existing != null) changeNote(existing, body, close)
                            else {
                                // A note keeps at most 4,000 characters; its end moves with the quote so the link stays exact.
                                val quote = passage.text.take(4000).dropLastWhile { it.isHighSurrogate() }
                                addNote(ReaderNoteInput(passage.href, passage.start, minOf(passage.end, passage.start + quote.length), quote, body,
                                    map.section(passage.href)?.chapter), null, close)
                            }
                        },
                        onDelete = existing?.let { n -> { removeNote(n) { sheet = null; picked = null } } },
                        onClose = { sheet = null; picked = null; word = null },
                        onShare = {
                            val words = (existing?.quote ?: passage.text).trim()
                            // Only a passage the reader has read can be shared (F-18), so a quote never spoils it for anyone.
                            scope.launch {
                                val read = runCatching { client.reach(book.edition) }.getOrNull()
                                if (!reachedTo(blocks, read, current, passage.href, passage.end)) {
                                    model.notice = tr(Res.string.reader_share_after_reading)
                                    return@launch
                                }
                                sharing = SharedQuote(words, title, book.detail?.book?.author, map.section(passage.href)?.chapter)
                                sheet = "share"
                            }
                        })
                }
            }
            "word" -> word?.let { w ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    val existing = picked?.let { p -> notes.firstOrNull { it.href == p.href && it.start < p.end && it.end > p.start } }
                    WordSheet(model, client, bookId, book.edition, w,
                        highlightLabel = when { existing == null -> stringResource(Res.string.reader_highlight); existing.body.isBlank() -> stringResource(Res.string.reader_your_highlight); else -> stringResource(Res.string.reader_your_note) },
                        onHighlight = { sheet = "note" },
                        onSave = { found ->
                            val chapter = map.section(w.href)?.chapter
                            val body = listOfNotNull(found?.definition?.let { d -> found.partOfSpeech?.let { "($it) $d" } ?: d }, "#word").joinToString(" ")
                            addNote(ReaderNoteInput(w.href, w.start, w.end, w.word, body, chapter), tr(Res.string.reader_saved_word, w.word)) {
                                word = null; picked = null; sheet = null
                            }
                        },
                        onJump = { href, offset ->
                            word = null; picked = null; sheet = null
                            blockOf(href, offset).takeIf { it >= 0 }?.let { go(it, remember = true) }
                        })
                }
            }
            "xray" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                // This page is the blocks on screen now.
                val shown = if (paged) listOfNotNull(blocks.getOrNull(current)) else list.layoutInfo.visibleItemsInfo.mapNotNull { blocks.getOrNull(chapterFirst + it.index)?.takeIf { _ -> chapterFirst + it.index <= chapterBlocks.last } }
                val top = blocks.getOrNull(current)
                val page = XrayPlace(top?.href, shown.filter { it.href == top?.href }.minOfOrNull { it.start }, shown.filter { it.href == top?.href }.maxOfOrNull { it.end })
                XraySheet(model, client, bookId, title, page, book.detail?.enrichments.orEmpty(), start = xrayStart,
                    onJump = { href, offset ->
                        sheet = null; controls = false
                        (blockOf(href, offset).takeIf { it >= 0 } ?: blocks.indexOfFirst { it.href == href }.takeIf { it >= 0 })?.let { go(it, remember = true) }
                    },
                    onMentions = { name -> findWords = name; sheet = "find" },
                    onSave = { person ->
                        val m = person.moments.firstOrNull() ?: return@XraySheet
                        val about = person.about?.because ?: person.about?.subtitle
                        val body = listOfNotNull(person.name + (about?.let { ": $it" } ?: ""), "#xray").joinToString(" ")
                        addNote(ReaderNoteInput(m.href, m.start, m.end, m.quote.removeSuffix("\u2026"), body, m.chapter), tr(Res.string.reader_saved_person, person.name)) {}
                    })
            }
            "talk" -> talk?.let { voice ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                    WpSheet(stringResource(Res.string.reader_talk_passage), if (phone) Modifier.fillMaxWidth() else Modifier.width(440.dp).heightIn(max = 720.dp)) {
                        VoicePanel(voice, Modifier.fillMaxWidth()) { sheet = null; controls = true; returnFocus++ }
                    }
                }
            }
            "listen" -> ReaderListen(model, client, book.edition, bookId, title, blocks, remember { cursor.value }, texts,
                chapterOf = { map.section(it)?.chapter }, onPosition = ::report, onPlaying = ::playbackChanged,
                onFocus = { selectMode(ReadMode.FOCUS) }, onClose = { selectMode(ReadMode.PAGE) },
                onChapterEnd = { completeInPlayback(it, "listen") }, bookAt = ::bookAt, display = listOf(themeRow(look)))
            "focus" -> Box(Modifier.fillMaxSize().windowInsetsPadding(safe)) {
                FocusReader(model, client, book.edition, bookId, blocks, remember { cursor.value }, texts,
                    look, model.platform.screenReaderOn, title.ifBlank { stringResource(Res.string.reader_focus) }, { map.section(it)?.chapter },
                    ::report, ::playbackChanged, ::selectMode, ::bookAt, { completeInPlayback(it, "focus") })
            }
            "find" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                ReaderSearchSheet(client, book.edition, blocks, texts, { href -> map.section(href)?.chapter?.let { tr(Res.string.reader_numbered_chapter, it) } }, initial = findWords, place = current) { at ->
                    sheet = null; controls = false
                    go(at, remember = true)
                }
            }
            "contents" -> if (!phone) Box(Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp)) {
                WpSheet(stringResource(Res.string.reader_contents), Modifier.width(380.dp).heightIn(max = 560.dp), content = contents)
            }
        }
    }
    val hidden = if (clash != null) Modifier.clearAndSetSemantics { } else Modifier
    // The selection menu floats over the page, which stays in view, rather than under a sheet's scrim.
    if (sheet != null && sheet != "select" && !playback && !drawer) WpModal(null, hidden, dim = 0.32f, content = sheets)
    else Box(Modifier.fillMaxSize().then(if (playback) Modifier else Modifier.windowInsetsPadding(safe)).then(hidden), content = sheets)
    Box(Modifier.fillMaxSize().windowInsetsPadding(safe)
        .then(if (drawer || phoneSheet || clash != null) Modifier.clearAndSetSemantics { } else Modifier)) {
        placing?.let { id ->
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp).pullToDismiss { placing = null; model.back() }, horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpBanner(stringResource(Res.string.reader_hold_to_place), icon = WpIcons.notebookPen)
                WpButton(stringResource(Res.string.common_cancel), { placing = null; model.back() }, kind = ButtonKind.SECONDARY)
            }
        }
        if (proposal != null && !playback) {
            PlaceOfferBar(proposal, Modifier.align(Alignment.BottomCenter).padding(16.dp))
        }
    }
    val serverNote = clash
    if (serverNote != null && comparison != null && comparison.id == serverNote.id) {
        val mine = comparison.body.orEmpty()
        NoteComparison(model, serverNote, mine, resolving, ::decideLater) { mineWins ->
            if (!resolving) {
                resolving = true
                scope.launch {
                    try {
                        if (localNotes.resolve(serverNote.id, serverNote.revision.takeIf { mineWins }, comparison)) {
                            put(if (mineWins) serverNote.copy(body = mine) else serverNote)
                            clash = null
                            model.sendWaitingNotes()
                        } else model.notice = tr(Res.string.reader_resolve_failed)
                    } finally { resolving = false }
                }
            }
        }
    }
    if (phone) {
        PageDrawer(stringResource(Res.string.reader_display), sheet == "type", { if (sheet == "type") sheet = null }) {
            DisplayOptions(look, model.platform, pdf = book.layout == "pdf")
        }
        PageDrawer(stringResource(Res.string.reader_contents), sheet == "contents", { if (sheet == "contents") sheet = null }, contents)
    }
    }
}

/** The book this reader shows, for the controls' link back to its page. */
private fun AppModel.currentBookId(@Suppress("UNUSED_PARAMETER") blocks: List<BlockDescriptor>): String? = // i18n-ignore: annotation
    (stack.lastOrNull() as? Route.Reader)?.id


@Composable
private fun Track(fraction: Float, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(3.dp).clip(RoundedCornerShape(2.dp)).background(wp.colors.trackOnArt)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).height(3.dp).clip(RoundedCornerShape(2.dp)).background(wp.colors.position))
    }
}

/**
 * While reading: one thin line for the place in the chapter. Its numbers are in Contents and a tap on the
 * player's line away; "Show progress in the player" adds the chapter's beside it (#73).
 */
@Composable
private fun QuietFooter(chapterShare: Float, label: String?, modifier: Modifier) {
    val c = wp.colors
    val phone = wp.isPhone
    Column(
        modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Brush.verticalGradient(0f to c.canvas.copy(alpha = 0f), 0.5f to c.canvas))
            .padding(start = if (phone) 26.dp else 32.dp, end = if (phone) 26.dp else 32.dp, top = 24.dp, bottom = if (phone) 20.dp else 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Track(chapterShare)
        if (label != null) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            WpText(label, 13f, c.text4, maxLines = 1)
        }
    }
}

/** Focus's Display: how the word looks (#73). */
@Composable
internal fun focusDisplay(look: ReaderLook): List<MenuRow> = listOf(
    MenuRow(stringResource(Res.string.reader_typeface), if (look.focusSerif) "Newsreader" else "Inter", choices = { // i18n-ignore: typeface names
        listOf(MenuChoice("Inter", !look.focusSerif) { look.focusSerif(false) }, MenuChoice("Newsreader", look.focusSerif) { look.focusSerif(true) }) // i18n-ignore: typeface names
    }),
    MenuRow(stringResource(Res.string.reader_words_at_once), number(look.focusWords), choices = { (1..3).map { v -> MenuChoice(if (v == 1) stringResource(Res.string.reader_one) else if (v == 2) stringResource(Res.string.reader_two) else stringResource(Res.string.reader_three), v == look.focusWords) { look.focusWords(v) } } }),
    themeRow(look),
)

/** Focus's More: how it reads (#73). */
@Composable
internal fun focusOptions(look: ReaderLook, canSpeak: Boolean): List<MenuRow> = listOfNotNull(
    MenuRow(stringResource(Res.string.reader_speed), stringResource(Res.string.reader_wpm, number(look.pace)), choices = { look.speeds.map { v -> MenuChoice(pluralStringResource(Res.plurals.reader_words_a_minute, v, number(v)), v == look.pace) { look.pace(v) } } }),
    if (canSpeak) MenuRow(stringResource(Res.string.reader_read_aloud), if (look.focusVoice) stringResource(Res.string.common_on) else stringResource(Res.string.common_off), choices = {
        listOf(MenuChoice(stringResource(Res.string.common_on), look.focusVoice) { look.focusVoice(true) }, MenuChoice(stringResource(Res.string.common_off), !look.focusVoice) { look.focusVoice(false) })
    }) else null,
    MenuRow(stringResource(Res.string.reader_pause_punctuation), if (look.focusPause) stringResource(Res.string.common_on) else stringResource(Res.string.common_off), choices = {
        listOf(MenuChoice(stringResource(Res.string.common_on), look.focusPause) { look.focusPause(true) }, MenuChoice(stringResource(Res.string.common_off), !look.focusPause) { look.focusPause(false) })
    }),
)

/** The page's colours, the one Display choice every mode shares. */
@Composable
internal fun themeRow(look: ReaderLook) =
    MenuRow(stringResource(Res.string.reader_theme), look.theme.label, choices = { pageThemes.map { t -> MenuChoice(t.label, t.id == look.theme.id) { look.theme(t) } } })

/** Page mode's compact settings: the look of the page, each row showing its value; rarer ones are in the full Display sheet. */
@Composable
internal fun pageMenu(look: ReaderLook, onMore: () -> Unit): List<MenuRow> {
    val locale = LocalUiLocale.current
    fun pct(v: Float) = tr(Res.string.reader_percent, locale.number(kotlin.math.round(v * 100).toInt()))
    return listOfNotNull(
        MenuRow(stringResource(Res.string.reader_theme), look.theme.label, choices = { pageThemes.map { t -> MenuChoice(t.label, t.id == look.theme.id) { look.theme(t) } } }),
        MenuRow(stringResource(Res.string.reader_text_size), pct(look.scale), choices = { scales.map { v -> MenuChoice(pct(v), kotlin.math.abs(v - look.scale) < 0.001f) { look.scale(v) } } }),
        MenuRow(stringResource(Res.string.reader_typeface), look.ownFont ?: if (look.serif) "Newsreader" else "Inter", choices = { // i18n-ignore: typeface names
            (listOf("newsreader" to "Newsreader", "inter" to "Inter") + ReaderTypefaces.fonts?.families?.keys.orEmpty().map { "font:$it" to it }) // i18n-ignore: typeface names
                .map { (id, name) -> MenuChoice(name, look.font == id) { look.typeface(id) } }
        }),
        MenuRow(stringResource(Res.string.reader_page_layout), PageLayout.lineSpacing.label(look.spacing), choices = {
            // Presets here; More display settings has a custom value for each.
            PageLayout.all.flatMap { control ->
                listOf(MenuChoice(control.title, header = true)) + control.presets.map { (id, label) ->
                    MenuChoice(label, control.choice(look.stored(control)) == id) { look.set(control, id) }
                }
            } +
                MenuChoice(stringResource(Res.string.reader_alignment), header = true) +
                listOf(MenuChoice(stringResource(Res.string.reader_align_left), !look.justify) { look.justify(false) }, MenuChoice(stringResource(Res.string.reader_justified), look.justify) { look.justify(true) }) +
                MenuChoice(stringResource(Res.string.reader_first_letter), header = true) +
                listOf(MenuChoice(stringResource(Res.string.reader_first_letter_large), look.dropCaps) { look.dropCaps(true) }, MenuChoice(stringResource(Res.string.reader_first_letter_plain), !look.dropCaps) { look.dropCaps(false) })
        }),
        if (!wp.isTv) MenuRow(stringResource(Res.string.reader_pages_or_scroll), if (look.layout == "pages") stringResource(Res.string.reader_pages) else stringResource(Res.string.reader_scroll), choices = {
            listOf(MenuChoice(stringResource(Res.string.reader_scroll), look.layout == "scroll") { look.layout("scroll") }, MenuChoice(stringResource(Res.string.reader_pages), look.layout == "pages") { look.layout("pages") })
        }) else null,
        MenuRow(stringResource(Res.string.reader_more_display), onClick = onMore),
    )
}

/** Display: the page's theme, typeface, size, spacing, margins and justification, as the prototype's sheet. */
@Composable
internal fun ColumnScope.DisplayOptions(look: ReaderLook, platform: Platform, pdf: Boolean = false, pages: Boolean = false) {
    val own = ReaderTypefaces.fonts?.families?.keys?.toList().orEmpty()
    val c = wp.colors
    // A text PDF reads as text, or as its pages in their original layout (#124).
    if (pdf) {
        Choice(stringResource(Res.string.reader_show), listOf("text" to stringResource(Res.string.reader_show_text), "original" to stringResource(Res.string.reader_show_original)), if (pages) "original" else "text") { look.original(it == "original") }
        if (!pages) androidx.compose.foundation.layout.Spacer(Modifier.height(16.dp))
    }
    // The pages are pictures as printed: the text's look doesn't apply to them.
    if (pages) {
        WpText(if (pdf) stringResource(Res.string.reader_pdf_pages_note)
            else stringResource(Res.string.reader_pdf_scanned_note),
            13f, c.text3, Modifier.fillMaxWidth().padding(bottom = 8.dp), lineHeight = 1.4f)
        DeviceOptions(look, platform)
        return
    }
    val at = scales.indexOfFirst { it >= look.scale - 0.001f }.takeIf { it >= 0 } ?: scales.lastIndex
    var section by androidx.compose.runtime.saveable.rememberSaveable { mutableIntStateOf(0) }
    val textScroll = rememberScrollState()
    val layoutScroll = rememberScrollState()
    WpText(stringResource(Res.string.reader_applies_this_book), 13f, c.text2, Modifier.fillMaxWidth().padding(bottom = 8.dp))
    WpSegmented(listOf(stringResource(Res.string.reader_show_text), stringResource(Res.string.reader_page_layout)), section, { section = it }, Modifier.fillMaxWidth())
    val scroll = if (section == 0) textScroll else layoutScroll
    Column(Modifier.weight(1f, fill = false).pageScrollEdges(scroll).verticalScroll(scroll),
        verticalArrangement = Arrangement.spacedBy(if (LocalShortPhone.current) 10.dp else 16.dp)) {
        if (section == 0) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                for (t in pageThemes) ThemeSwatch(t, t.id == look.theme.id, Modifier.weight(1f)) { look.theme(t) }
            }
            ReadingStep(stringResource(Res.string.reader_text_size), stringResource(Res.string.reader_percent, number((scales[at] * 100).roundToInt())),
                stringResource(Res.string.reader_smaller), stringResource(Res.string.reader_larger), at > 0, at < scales.lastIndex,
                { scales.getOrNull(at - 1)?.let(look::scale) }, { scales.getOrNull(at + 1)?.let(look::scale) })
            TypefaceChoice(look, own)
            LayoutChoice(look, PageLayout.letters)
            LayoutChoice(look, PageLayout.words)
        } else {
            // Book keeps the spacing and indents the book is set with; each control overrides only itself (#144).
            LayoutChoice(look, PageLayout.lineSpacing)
            LayoutChoice(look, PageLayout.paragraphs)
            LayoutChoice(look, PageLayout.indent)
            LayoutChoice(look, PageLayout.margins)
            Choice(stringResource(Res.string.reader_alignment), listOf("left" to stringResource(Res.string.reader_align_left), "justify" to stringResource(Res.string.reader_justified)), if (look.justify) "justify" else "left") { look.justify(it == "justify") }
            if (platform.hyphenation) Choice(stringResource(Res.string.reader_hyphenation), listOf("off" to stringResource(Res.string.common_off), "on" to stringResource(Res.string.common_on)), if (look.hyphens) "on" else "off") { look.hyphens(it == "on") }
            Choice(stringResource(Res.string.reader_first_letter), listOf("large" to stringResource(Res.string.reader_first_letter_large), "plain" to stringResource(Res.string.reader_first_letter_plain)), if (look.dropCaps) "large" else "plain") { look.dropCaps(it == "large") }
            Choice(stringResource(Res.string.reader_page_layout), listOf("scroll" to stringResource(Res.string.reader_scroll), "pages" to stringResource(Res.string.reader_pages)), look.layout, look::layout)
            if (look.layout == "pages" && !wp.isPhone) Choice(stringResource(Res.string.reader_pages), listOf("1" to stringResource(Res.string.reader_one), "2" to stringResource(Res.string.reader_two_side_by_side)), look.columns.toString()) { look.columns(it.toInt()) }
        }
        if (look.ownLook) BookLookNote(look)
        DeviceOptions(look, platform)
    }
}

/** Brightness and turning belong to the device and the room, so they apply in every book. */
@Composable
internal fun DeviceOptions(look: ReaderLook, platform: Platform) {
    if (!platform.canSetBrightness && !platform.canLockPortrait) return
    Column(verticalArrangement = Arrangement.spacedBy(if (LocalShortPhone.current) 10.dp else 16.dp)) {
        androidx.compose.foundation.layout.Spacer(Modifier.fillMaxWidth().height(1.dp).background(wp.colors.hairline))
        if (platform.canSetBrightness) Brightness(look)
        if (platform.canLockPortrait) Choice(stringResource(Res.string.reader_orientation), listOf("turn" to stringResource(Res.string.reader_auto_rotate), "upright" to stringResource(Res.string.reader_portrait)),
            if (look.portrait) "upright" else "turn") { look.portrait(it == "upright") }
        WpText(if (platform.canLockPortrait) stringResource(Res.string.reader_device_settings_phone) else stringResource(Res.string.reader_device_settings_device), 13f, wp.colors.text3, lineHeight = 1.4f)
    }
}

private val brightnessSteps = listOf(0.05f, 0.1f, 0.2f, 0.3f, 0.4f, 0.5f, 0.6f, 0.7f, 0.8f, 0.9f, 1f)

/** The screen's brightness while reading, in steps, or the device's own. */
@Composable
private fun Brightness(look: ReaderLook) {
    val level = look.brightness
    val at = level?.let { l -> brightnessSteps.indexOfFirst { it >= l - 0.001f }.takeIf { it >= 0 } ?: brightnessSteps.lastIndex }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ReadingStep(stringResource(Res.string.reader_brightness), if (at == null) stringResource(Res.string.reader_brightness_device) else stringResource(Res.string.reader_percent, number((brightnessSteps[at] * 100).roundToInt())),
            stringResource(Res.string.reader_dimmer), stringResource(Res.string.reader_brighter), at != 0, at != brightnessSteps.lastIndex,
            { look.brightness(brightnessSteps[((at ?: 6) - 1).coerceAtLeast(0)]) },
            { look.brightness(brightnessSteps[((at ?: 4) + 1).coerceAtMost(brightnessSteps.lastIndex)]) })
        if (level != null) WpButton(stringResource(Res.string.reader_match_device), { look.brightness(null) }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED, compact = true)
    }
}

@Composable
internal fun ReadingStep(
    title: String, value: String, less: String, more: String, canDecrease: Boolean, canIncrease: Boolean,
    decrease: () -> Unit, increase: () -> Unit,
) {
    val c = wp.colors
    @Composable fun Step(icon: WpIcon, label: String, enabled: Boolean, action: () -> Unit) {
        Box(Modifier.size(48.dp).semantics { contentDescription = label }
            .wpTap(rememberInteraction(), action, enabled = enabled), contentAlignment = Alignment.Center) {
            WpIconView(icon, 19f, c.text1)
        }
    }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        WpText(title, 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
        Row(Modifier.clip(CircleShape).background(c.fill2), verticalAlignment = Alignment.CenterVertically) {
            Step(WpIcons.minus, less, canDecrease, decrease)
            WpText(value, 15f, c.text1, Modifier.widthIn(min = 62.dp), weight = FontWeight.SemiBold, align = TextAlign.Center)
            Step(WpIcons.plus, more, canIncrease, increase)
        }
    }
}

@Composable
internal fun Choice(label: String, options: List<Pair<String, String>>, value: String, onPick: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 13f, wp.colors.text3, weight = FontWeight.SemiBold, maxLines = 1)
        WpSegmented(options.map { it.second }, options.indexOfFirst { it.first == value },
            { onPick(options[it].first) }, Modifier.fillMaxWidth())
    }
}

/**
 * One layout control (#144): its presets, and Custom, which shows a stepper for the exact value. Picking Custom
 * starts from the value the preset had, so the page doesn't jump.
 */
@Composable
internal fun LayoutChoice(look: ReaderLook, control: LayoutControl) {
    val stored = look.stored(control)
    val choice = control.choice(stored)
    val options = control.presets.map { it.first to it.second } + (LayoutControl.CUSTOM to stringResource(Res.string.reader_custom))
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Choice(control.title, options, choice) { id ->
            if (id == LayoutControl.CUSTOM) { if (choice != LayoutControl.CUSTOM) look.set(control, PageLayout.customStart(control, stored).toString()) }
            else look.set(control, id)
        }
        if (choice == LayoutControl.CUSTOM) {
            val v = control.value(stored)
            ReadingStep(stringResource(Res.string.reader_custom_control, control.title.lowercase()), control.text(v), stringResource(Res.string.reader_less), stringResource(Res.string.reader_more),
                v > control.range.start + 0.0001f, v < control.range.endInclusive - 0.0001f,
                { look.set(control, control.nudge(v, -1).toString()) }, { look.set(control, control.nudge(v, 1).toString()) })
        }
    }
}

/** WordPerch's two typefaces and the reader's own, each shown in itself once it has loaded. */
@Composable
internal fun TypefaceChoice(look: ReaderLook, own: List<String>) {
    val c = wp.colors
    if (own.isEmpty()) {
        Choice(stringResource(Res.string.reader_typeface), listOf("newsreader" to "Newsreader", "inter" to "Inter"), if (look.serif) "newsreader" else "inter") { look.typeface(it) } // i18n-ignore: typeface names
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(stringResource(Res.string.reader_typeface), 13f, c.text3, weight = FontWeight.SemiBold, maxLines = 1)
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            val faces = listOf(Triple("newsreader", "Newsreader", wp.book), Triple("inter", "Inter", wp.ui)) + // i18n-ignore: typeface names
                own.map { Triple("font:$it", it, ReaderTypefaces.family(it)) }
            for ((id, name, family) in faces) {
                val on = look.font == id
                val described = stringResource(Res.string.reader_typeface_named, name)
                val chosen = stringResource(Res.string.reader_chosen)
                Column(Modifier.width(92.dp).semantics { contentDescription = described; if (on) stateDescription = chosen }
                    .wpTap(rememberInteraction(), { look.typeface(id) }, role = Role.Button),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Box(Modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(12.dp)).background(if (on) c.text1 else c.hairline).padding(if (on) 2.dp else 1.dp)
                        .clip(RoundedCornerShape(11.dp)).background(c.canvas), contentAlignment = Alignment.Center) {
                        WpText("Aa", 20f, c.text1, maxLines = 1, family = family ?: wp.book) // i18n-ignore: type sample
                    }
                    WpText(name, 12f, if (on) c.text1 else c.text3, weight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
                }
            }
        }
    }
}

/** A page colour as a small page with "Aa" on it, outlined when chosen. */
@Composable
private fun ThemeSwatch(t: PageTheme, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val page = t.page ?: Color(0xFF0B0B0C)
    val ink = t.ink ?: Color(0xFFE8E6E3)
    val described = stringResource(Res.string.reader_theme_named, t.label)
    val chosen = stringResource(Res.string.reader_chosen)
    Column(modifier.semantics { contentDescription = described; if (on) stateDescription = chosen }.wpTap(i, onClick, role = Role.Button),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(12.dp)).background(if (on) c.text1 else c.hairline).padding(if (on) 2.dp else 1.dp)
            .clip(RoundedCornerShape(11.dp)).background(page), contentAlignment = Alignment.Center) {
            WpText("Aa", 20f, ink, book = true, maxLines = 1) // i18n-ignore: type sample
        }
        WpText(t.label, 12f, if (on) c.text1 else c.text3, weight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
    }
}

/** Highlight a paragraph, or write about it; an existing note can be changed or removed. */
@Composable
private fun NoteSheet(
    model: AppModel, forms: Map<StudyForm, List<StudyField>>, quote: String, existing: ReaderNote?, chapter: Int?, onSave: (String) -> Unit, onDelete: (() -> Unit)?, onClose: () -> Unit,
    onShare: (() -> Unit)? = null, people: List<String> = emptyList(), tags: List<String> = emptyList(),
    /** Ask about or explain the passage in a chat over the page (#211): "ask" or "explain". */
    onAi: ((String) -> Unit)? = null,
) {
    val c = wp.colors
    val editor = rememberStudyEditor(existing?.body.orEmpty())
    val draft = editor.draft
    var confirmClose by remember { mutableStateOf(false) }
    val dismiss = { if (editor.dirty) confirmClose = true else onClose() }
    // Inside the sheet's own layer: with changes, Back asks first and a second Back keeps editing.
    BackLayer(active = editor.dirty) { confirmClose = !confirmClose }
    val typing = shortTyping()
    WpSheet(if (existing == null) stringResource(Res.string.reader_highlight) else if (existing.body.isBlank()) stringResource(Res.string.reader_your_highlight) else stringResource(Res.string.reader_your_note),
        Modifier.imePadding().then(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(520.dp)), onDismiss = dismiss, editing = typing) {
        if (confirmClose) {
            WpText(stringResource(Res.string.common_discard_changes), 17f, c.text1, weight = FontWeight.SemiBold)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton(stringResource(Res.string.common_keep_editing), { confirmClose = false }, compact = true)
                WpButton(stringResource(Res.string.common_discard), onClose, kind = ButtonKind.SECONDARY, compact = true)
            }
        }
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (!typing) Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                WpText(quote.ifEmpty { stringResource(Res.string.reader_this_passage) }, 16f, c.text2, Modifier.padding(start = 12.dp), book = true, italic = true, maxLines = 5, lineHeight = 24f / 16f)
            }
            if (!typing) chapter?.let { WpText(stringResource(Res.string.reader_numbered_chapter, it), 13f, c.text3, maxLines = 1) }
            StudyFields(editor, forms, people, tags, autoFocus = wp.device == wordperch.ui.tokens.Device.WEB)
            // Remove and Share sit on their own row, so Cancel and Save always have room, even on a phone.
            if (onDelete != null || onShare != null || onAi != null) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                onAi?.let { ai ->
                    WpButton(stringResource(Res.string.reader_ask), { ai("ask") }, kind = ButtonKind.DIMMED, icon = WpIcons.sparkles, compact = true)
                    WpButton(stringResource(Res.string.reader_explain), { ai("explain") }, kind = ButtonKind.DIMMED, icon = WpIcons.textQuote, compact = true)
                }
                onDelete?.let { WpButton(stringResource(Res.string.common_remove), it, kind = ButtonKind.DIMMED, icon = WpIcons.trash2, compact = true) }
                onShare?.let { WpButton(stringResource(Res.string.reader_share), it, kind = ButtonKind.DIMMED, icon = WpIcons.share, compact = true) }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
            WpButton(stringResource(Res.string.common_cancel), dismiss, kind = ButtonKind.SECONDARY, compact = true)
            val body = draft.body.trim()
            val save = when (draft.mode) {
                StudyForm.Card -> stringResource(Res.string.reader_save_flashcard)
                StudyForm.Reflection -> stringResource(Res.string.reader_save_reflection)
                StudyForm.Note -> if (existing == null && body.isEmpty()) stringResource(Res.string.reader_highlight) else stringResource(Res.string.reader_save_note)
            }
            WpButton(save, { onSave(body) }, enabled = draft.complete && body.length <= 8000, compact = true)
        }
    }
}

/** Focus: one word at a time at the reader's pace, from where they are; closing returns to where it stopped. */
@Composable
private fun FocusReader(
    model: AppModel, client: WordPerchClient, edition: String, bookId: String, blocks: List<BlockDescriptor>, from: Pair<Int, Int>,
    texts: MutableMap<String, String>, look: ReaderLook, sentences: Boolean, book: String, chapterOf: (String) -> Int?,
    report: (Int, Int, Int) -> Unit, onPlaying: (Boolean) -> Unit, onMode: (ReadMode) -> Unit,
    /** The book's share and time left at a block and a character in it, for the right of the progress line. */
    bookAt: (Int, Int) -> String = { _, _ -> "" },
    /** The chapter of [String] (its href) is complete: Up next went on, or the book ended. Recorded if it was read through. */
    onChapterEnd: (String) -> Unit = {},
) {
    val c = wp.colors
    var at by remember { mutableIntStateOf(from.first) }
    var initial by remember { mutableIntStateOf(from.second) }
    var playing by remember(bookId) { mutableStateOf(false) }
    KeepAwake(model, playing)
    var hideControls by remember { mutableStateOf(false) }
    LaunchedEffect(playing) { hideControls = false }
    var countdown by remember { mutableStateOf(model.tourNext) }
    var seek by remember { mutableIntStateOf(0) }
    val block = blocks.getOrNull(at) ?: return
    val chapter = chapterOf(block.href)
    val speeds = look.speeds
    val wpm = look.pace
    var failed by remember(at) { mutableStateOf(false) }
    val text = texts[block.id]
    LaunchedEffect(at, failed) {
        if (text == null && !failed) runCatching { client.block(edition, block.id).text }
            .onSuccess { texts[block.id] = it }.onFailure { failed = true; playing = false }
    }
    // On a phone held upright, a word too long to fit even at 70% of the base size goes in two steps (#181).
    var fits by remember { mutableStateOf<((String) -> Boolean)?>(null) }
    val line = remember(at, text, fits) { text?.let { FocusLine(it, fits) } }
    // Where in the block Focus is, so a line split anew (the phone turned) keeps the word on screen.
    val spot = remember { intArrayOf(initial - block.start) }
    var word by remember(line) { mutableIntStateOf(line?.wordAt(spot[0]) ?: 0) }
    fun jump(target: Int, offset: Int = 0) {
        initial = offset
        spot[0] = offset - (blocks.getOrNull(target)?.start ?: 0)
        if (at == target) word = line?.wordAt(initial - block.start) ?: 0
        at = target
        seek++
    }
    val list = line?.words.orEmpty()
    val n = word.coerceIn(0, list.lastIndex.coerceAtLeast(0))
    androidx.compose.runtime.SideEffect { if (line != null && list.isNotEmpty()) spot[0] = line.start(n) }
    val shownWords = if (sentences) sentenceSpan(list, n) else if (look.focusVoice) 1 else look.focusWords
    val current = list.subList(n, (n + shownWords).coerceAtMost(list.size)).joinToString(" ")
    val sentence = if (playing) "" else line?.context(n).orEmpty()
    // Focus keeps to one chapter (#181): back and ahead, the bar and the scrubber stay inside it.
    val range = remember(block.href, blocks) { chapterRange(blocks, at) }
    fun back() {
        if (line == null) return
        if (n < 3 && line.sentenceStart(n) == 0 && at > range.first) {
            val prev = blocks[at - 1]
            val previous = texts[prev.id]?.let(::FocusLine)
            jump(at - 1, prev.start + (previous?.start(previous.sentenceStart(previous.words.lastIndex)) ?: 0))
        } else { word = line.previous(n); seek++ }
    }
    fun ahead() {
        if (line == null) return
        val next = line.next(n)
        if (next < list.size) { word = next; seek++ } else if (at < range.last) jump(at + 1)
    }
    var started by remember(bookId) { mutableStateOf(false) }
    LaunchedEffect(at, line, n, playing, seek) {
        if (line != null && list.isNotEmpty()) {
            val start = block.start + line.start(n)
            // Resolving the first visible word can skip whitespace. A preview must not save that change.
            if (playing || seek != 0) started = true
            if (started) report(at, start, if (playing) block.start + line.end((n + shownWords - 1).coerceAtMost(list.lastIndex)) else start)
            onPlaying(playing)
        }
    }
    FocusClock(line, playing, look, sentences, model.platform.speaker, seek, { word }, { word = it }) {
        val next = blocks.getOrNull(at + 1)
        when {
            next == null -> { playing = false; word = 0.coerceAtLeast(list.lastIndex); onChapterEnd(block.href) }
            // The chapter's end: Up next counts down; Continue, or the countdown running out, completes it.
            next.href != block.href && chapter != null -> { playing = false; countdown = true }
            else -> jump(at + 1)
        }
    }
    var paceHint by remember { mutableStateOf(false) }
    LaunchedEffect(paceHint, wpm) { if (paceHint) { delay(1200); paceHint = false } }
    // A callable reference can compare equal to the one captured before the block loaded.
    // Keys, swipes and visible buttons must all operate on the same current source position.
    val transport = remember(line, at, n, playing) {
        Transport(playing, { failed = false; playing = !playing }, { back() }, { ahead() })
    }
    val currentTransport by androidx.compose.runtime.rememberUpdatedState(transport)
    PlaybackKeys(model, transport.onPlay, transport.onBack, transport.onAhead)
    val axis = remember(range) { ReadingAxis(range.map { blocks[it].end - blocks[it].start }) }
    val shown = axis.fraction(at - range.first, line?.start(n) ?: (initial - block.start))
    // Look ahead without moving the real cursor, starting the clock or recording a read range.
    var preview by remember { mutableStateOf<Pair<Int, Int>?>(null) }
    val pending = preview?.let { blocks.getOrNull(it.first) }
    LaunchedEffect(pending) {
        if (pending == null || pending.id in texts) return@LaunchedEffect
        delay(180) // Don't fetch every block passed during a fast swipe.
        runCatching { client.block(edition, pending.id).text }.onSuccess { texts[pending.id] = it }
    }
    val sample = pending?.let { texts[it.id] }
    val excerpt = remember(sample) { sample?.let(::FocusLine) }
    val peek = preview?.let { (_, offset) ->
        excerpt?.let { it.sample(it.wordAt(offset), shownWords) } ?: "…"
    } ?: if (line == null) "…" else current
    val remaining = remember(block.href, blocks) { blocks.lastOrNull { it.href == block.href }?.end ?: block.end }
    val minutes = kotlin.math.ceil((remaining - block.start - (line?.start(n) ?: 0)).coerceAtLeast(0) / (wpm * 6f)).toInt().coerceAtLeast(1)
    val glass = wordperch.ui.kit.rememberWpGlass()
    BoxWithConstraints(Modifier.fillMaxSize().readerKeyboard().background(c.canvas)
        .pointerInput(speeds) {
            var dx = 0f
            var dy = 0f
            var edge = false
            var speedIndex = 0
            run {
                detectDragGestures(onDragStart = {
                    dx = 0f; dy = 0f
                    edge = it.x >= size.width - 60.dp.toPx()
                    speedIndex = speeds.indexOf(look.pace)
                }, onDragEnd = {
                    if (kotlin.math.abs(dx) > kotlin.math.abs(dy)) {
                        if (dx < -48.dp.toPx()) currentTransport.onAhead() else if (dx > 48.dp.toPx()) currentTransport.onBack()
                    }
                }) { change, d ->
                    change.consume()
                    dx += d.x; dy += d.y
                    if (edge && kotlin.math.abs(dy) > maxOf(20.dp.toPx(), kotlin.math.abs(dx))) {
                        val i = (speedIndex - (dy / 42.dp.toPx()).roundToInt()).coerceIn(speeds.indices)
                        look.pace(speeds[i]); paceHint = true
                    }
                }
            }
        }
        .pointerInput(failed) { detectTapGestures {
            if (hideControls) hideControls = false
            else { failed = false; playing = !playing }
        } }) {
        // A short screen: a phone on its side, where the paused sentence would crowd the word.
        val landscape = maxWidth > maxHeight && maxHeight < 560.dp
        // The anchor: one fixed point the word's focus letter always sits on, a little above the middle in portrait.
        val anchor = androidx.compose.ui.BiasAlignment(0f, if (landscape) -0.18f else if (maxHeight < 720.dp) -0.23f else -0.14f)
        val base = when { wp.isPhone && !landscape -> 48f; wp.isPhone -> 52f; else -> 64f }
        // On a phone held upright the focus letter sits about 38% from the left, so a long word has room to its right.
        val upright = wp.isPhone && !landscape
        val pivotAt = if (upright) FOCUS_PHONE_PIVOT else 0.5f
        val measurer = androidx.compose.ui.text.rememberTextMeasurer()
        val family = if (look.focusSerif) wp.book else wp.ui
        val density = androidx.compose.ui.platform.LocalDensity.current
        val room = with(density) { (maxWidth - 48.dp).toPx() } - 4
        // Whether a word fits either side of the focus letter at the smallest size; one that doesn't is split.
        val fitting = remember(upright, room, family, base, sentences, shownWords) {
            if (!upright || sentences || shownWords > 1) null else { w: String ->
                val r = measurer.measure(w, androidx.compose.ui.text.TextStyle(fontFamily = family, fontWeight = FontWeight.Medium,
                    fontSize = (base * FOCUS_FLOOR).sp), softWrap = false)
                val center = r.getBoundingBox(focusPivot(w).first).center.x
                center <= room * pivotAt && r.size.width - center <= room * (1 - pivotAt)
            }
        }
        androidx.compose.runtime.SideEffect { if (fits !== fitting) fits = fitting }
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas)) {
            if (sentences) {
                Column(Modifier.align(Alignment.Center).fillMaxWidth().padding(horizontal = 24.dp)) {
                    WpText(peek, 26f, c.text1, Modifier.fillMaxWidth().semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite },
                        book = true, align = androidx.compose.ui.text.style.TextAlign.Center, lineHeight = 1.45f)
                }
            } else {
                // Ticks, word slot and ticks are all fixed heights, so nothing that changes can move the word.
                Column(Modifier.align(anchor).fillMaxWidth().padding(horizontal = 24.dp),
                    horizontalAlignment = androidx.compose.ui.BiasAlignment.Horizontal(pivotAt * 2 - 1)) {
                    Box(Modifier.width(2.dp).height(18.dp).background(c.text4))
                    Box(Modifier.fillMaxWidth().height((base * 1.5f).dp), contentAlignment = Alignment.Center) {
                        PinnedWord(peek, if (shownWords > 1) base * 0.75f else base, look.focusSerif, phrase = shownWords > 1,
                            at = pivotAt, floor = if (upright) FOCUS_FLOOR else 0f)
                    }
                    Box(Modifier.width(2.dp).height(18.dp).background(c.text4))
                }
            }
        }
        // Paused: the shared control layer fades in around the word, which stays put, with the sentence for context.
        if (paceHint && playing) WpText(stringResource(Res.string.reader_wpm, number(wpm)), 17f, c.text2, Modifier.align(Alignment.TopCenter).padding(top = 22.dp))
        androidx.compose.animation.AnimatedVisibility(!playing && !countdown && !hideControls, Modifier.fillMaxSize(),
            enter = androidx.compose.animation.EnterTransition.None,
            exit = if (wp.reduceMotion) androidx.compose.animation.ExitTransition.None else
                androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(wordperch.ui.tokens.Motion.EXIT))) {
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
                ReaderControlLayer(model, ReadMode.FOCUS, book, chapter?.let { stringResource(Res.string.reader_numbered_chapter, it) }, onBack = { model.back() },
                    onMode = { m -> if (m != ReadMode.FOCUS) onMode(m) },
                    fraction = shown, ticks = emptyList(), leftLabel = chapterLine(shown, minutes),
                    rightLabel = bookAt(at, block.start + (line?.start(n) ?: 0)), brief = chapterBrief(shown, minutes),
                    target = SeekTarget(
                        label = { f -> tr(Res.string.reader_share_of_place, percent(f), chapter?.let { tr(Res.string.reader_numbered_chapter, it) } ?: tr(Res.string.reader_this_section)) },
                        move = { f -> axis.locate(f)?.let { (i, delta) -> jump(range.first + i, blocks[range.first + i].start + delta) } },
                        preview = { preview = it?.let(axis::locate)?.let { (i, delta) -> range.first + i to delta } },
                    ),
                    display = focusDisplay(look), more = focusOptions(look, model.platform.speaker != null && !sentences),
                    note = if (failed) stringResource(Res.string.reader_load_passage_failed) else null,
                    transport = transport,
                    pace = PaceSteps(speeds.map { stringResource(Res.string.reader_wpm, number(it)) }, speeds.indexOf(wpm).coerceAtLeast(0)) { look.pace(speeds[it]) },
                    context = sentence.takeIf { !sentences }, onHide = { hideControls = true }, dim = false)
            }
        }
        if (countdown) NextChapter(model, bookId, book, chapter,
            onNext = {
                countdown = false
                val target = (at + 1..blocks.lastIndex).firstOrNull { blocks[it].href != block.href }
                if (target != null) { jump(target); playing = true }
            }, onStay = { countdown = false; word = n }, onComplete = { onChapterEnd(block.href) })
        // How far through: one gold hairline at the bottom edge, the only thing besides the word while it plays.
        if (playing) Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(2.dp).background(c.fill2)) {
            Box(Modifier.fillMaxWidth(shown).height(2.dp).background(c.position))
        }
    }
}

@Composable
private fun ColumnScope.ContentsList(
    map: BookMap, current: SectionInfo?, completed: Set<String>, bookmarks: List<ReaderBookmark>, onBookmark: (ReaderBookmark) -> Unit, onRemove: (ReaderBookmark) -> Unit,
    onPick: (SectionInfo) -> Unit,
) {
    val c = wp.colors
    var tab by androidx.compose.runtime.saveable.rememberSaveable { mutableStateOf("contents") }
    // Reserve the same viewport for both tabs. Keep each list at its own scroll position.
    val chapter = map.chapters.indexOfFirst { it.href == current?.href }.coerceAtLeast(0)
    val chapters = rememberLazyListState(initialFirstVisibleItemIndex = (chapter - 1).coerceAtLeast(0))
    val marks = rememberLazyListState()
    val viewport = Modifier.fillMaxWidth().weight(1f, fill = false)
        .height((map.chapters.size.coerceIn(4, 14) * 52).dp)
    val saved = if (bookmarks.isEmpty()) stringResource(Res.string.reader_bookmarks) else stringResource(Res.string.reader_bookmarks_count, number(bookmarks.size))
    WpSegmented(listOf(stringResource(Res.string.reader_chapters), saved), if (tab == "contents") 0 else 1,
        { tab = if (it == 0) "contents" else "bookmarks" }, Modifier.fillMaxWidth())
    if (wp.isPhone) Spacer(Modifier.height(12.dp))
    if (tab == "bookmarks") {
        if (bookmarks.isEmpty()) {
            Column(viewport.verticalScroll(rememberScrollState()).padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterVertically)) {
                WpIconView(WpIcons.bookmark, 26f, c.text2)
                WpText(stringResource(Res.string.reader_no_bookmarks), 18f, c.text1, weight = FontWeight.SemiBold)
                WpText(stringResource(Res.string.reader_no_bookmarks_hint), 15f, c.text2,
                    lineHeight = 1.4f, align = TextAlign.Center)
            }
            return
        }
        LazyColumn(viewport.pageScrollEdges(marks), state = marks) {
            items(bookmarks, key = { it.id }) { b ->
                val i = rememberInteraction()
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Column(Modifier.weight(1f).wpTap(i, { onBookmark(b) }, role = Role.Button), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        WpText(b.chapter?.let { stringResource(Res.string.reader_numbered_chapter, it) } ?: stringResource(Res.string.reader_bookmark), 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                        WpText(b.excerpt, 14f, c.text3, book = true, maxLines = 2)
                    }
                    WpIconButton(WpIcons.x, stringResource(Res.string.reader_remove_bookmark), { onRemove(b) })
                }
            }
        }
        return
    }
    if (map.chapters.isEmpty()) {
        WpText(stringResource(Res.string.reader_no_chapter_list), 15f, c.text3)
        return
    }
    LazyColumn(viewport.pageScrollEdges(chapters), state = chapters) {
        items(map.chapters, key = { it.href }) { s ->
            val i = rememberInteraction()
            val on = s.href == current?.href
            Row(
                Modifier.fillMaxWidth().height(52.dp).wpTap(i, { onPick(s) }, role = Role.Button).clip(RoundedCornerShape(12.dp))
                    .background(if (on) c.glassControl else Color.Transparent).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WpText(stringResource(Res.string.reader_numbered_chapter, s.chapter ?: 0), 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                // A completed chapter has a check (#181).
                if (s.href in completed) WpIconView(WpIcons.check, 16f, c.text3, Modifier.padding(start = 8.dp).semantics { contentDescription = tr(Res.string.reader_completed) })
                Spacer(Modifier.weight(1f))
                // Gold marks the reader's place, here as everywhere.
                if (on) {
                    Box(Modifier.padding(end = 8.dp).width(14.dp).height(2.dp).clip(RoundedCornerShape(1.dp)).background(c.position))
                    WpText(stringResource(Res.string.reader_you_are_here), 13f, c.text2, Modifier.padding(end = 10.dp), maxLines = 1)
                }
                s.minutesAt().takeIf { it > 0 }?.let { WpText(pluralStringResource(Res.plurals.reader_minutes, it, number(it)), 13f, c.text4, maxLines = 1) }
            }
        }
    }
}

/** A paragraph of the book: where it sits in its section and its text. */
internal class Passage(val href: String, val start: Int, val end: Int, val text: String)

/**
 * The text a scrolled list has on screen, for [ReadingTracker]: from the top block's start to the end
 * of the last block whose end is in view in the same section, or of the block just scrolled past.
 * [items] are each visible item's index, offset and size.
 */
internal fun seenInList(blocks: List<BlockDescriptor>, items: List<Triple<Int, Int, Int>>, viewEnd: Int): Triple<String, Int, Int>? {
    val first = items.firstOrNull { it.first in blocks.indices } ?: return null
    val top = blocks[first.first]
    var end = items.filter { (i, offset, size) -> i in blocks.indices && blocks[i].href == top.href && offset + size <= viewEnd }
        .maxOfOrNull { blocks[it.first].end } ?: top.start
    blocks.getOrNull(first.first - 1)?.takeIf { it.href == top.href }?.let { end = maxOf(end, it.end) }
    return if (end > top.start) Triple(top.href, top.start, end) else null
}

/** The word at [at] in a paragraph, as a long press picks it. */
private fun pickWord(p: Passage, at: Int): PickedWord? = wordperch.reader.wordAt(p.text, at)?.let { (w, _) ->
    PickedWord(p.text.substring(w.first, w.last + 1), p.href, p.start + w.first, p.start + w.last + 1)
}

private val paragraphBreak = Regex("\\n\\s*\\n")

/**
 * The paragraphs that begin in a block, each placed exactly in its section, since a block is the section's own characters.
 * The server cuts sections into blocks by length, so a paragraph can run across a block's edge. Given the text of the
 * block before, [before], the block leaves the paragraph it opens partway through to that block. Given the texts of the
 * blocks after, [after], its last paragraph runs on into them until it ends.
 */
internal fun paragraphs(block: BlockDescriptor, text: String, before: String? = null, after: Sequence<String> = emptySequence()): List<Passage> {
    val head = before.orEmpty()
    val window = StringBuilder(head).append(text)
    val base = block.start - head.length
    // A last paragraph that begins in this block and is still open at its end takes in the blocks after it until it ends.
    val lastBreak = paragraphBreak.findAll(window).lastOrNull()?.range?.last?.plus(1) ?: 0
    val open = window.substring(lastBreak)
    if (open.isNotBlank() && base + lastBreak + (open.length - open.trimStart().length) >= block.start) {
        val more = after.iterator()
        while (more.hasNext() && paragraphBreak.find(window, lastBreak) == null) window.append(more.next())
    }
    val out = ArrayList<Passage>()
    var at = 0
    for (m in paragraphBreak.findAll(window) + sequenceOf(null)) {
        val stop = m?.range?.first ?: window.length
        val raw = window.substring(at, stop)
        val lead = raw.length - raw.trimStart().length
        val body = raw.trim()
        val start = base + at + lead
        if (body.isNotEmpty() && start >= block.start && start < block.end) out.add(Passage(block.href, start, start + body.length, body))
        at = m?.range?.last?.plus(1) ?: window.length
        if (base + at >= block.end) break
    }
    return out
}

/**
 * The paragraphs that begin in `blocks[index]`, read across the blocks beside it in its section as far as their
 * texts are loaded, or null until its own text is.
 */
internal fun blockParagraphs(blocks: List<BlockDescriptor>, index: Int, texts: Map<String, String>): List<Passage>? {
    val block = blocks.getOrNull(index) ?: return null
    val text = texts[block.id] ?: return null
    // Enough of the blocks before to reach a character that isn't a space, which says whether a paragraph is open.
    val before = buildString {
        var start = block.start
        for (i in index - 1 downTo 0) {
            val prior = blocks[i]
            if (prior.href != block.href || prior.end != start) break
            val t = texts[prior.id] ?: break
            insert(0, t)
            start = prior.start
            if (t.isNotBlank()) break
        }
    }.ifEmpty { null }
    val after = sequence {
        var end = block.end
        for (i in index + 1..blocks.lastIndex) {
            val next = blocks[i]
            if (next.href != block.href || next.start != end) break
            yield(texts[next.id] ?: break)
            end = next.end
        }
    }
    return paragraphs(block, text, before, after)
}

@Composable
private fun BlockText(
    client: WordPerchClient, edition: String, blocks: List<BlockDescriptor>, index: Int, cache: MutableMap<String, String>, size: Float, look: ReaderLook,
    gap: androidx.compose.ui.unit.Dp, marked: (Int, Int) -> List<IntRange>, onTap: () -> Unit, onHold: (Passage, Int?) -> Unit,
    marks: List<wordperch.client.ReadingMark>? = null, onNote: (OpenNote) -> Unit = {},
    /** Each paragraph's first character and its top in pixels down the block, once laid out. */
    onTops: (List<Pair<Int, Int>>) -> Unit = {},
    /** Where the block's last paragraph ends, which can be past the block's own end. */
    onReach: (Int) -> Unit = {},
    /** The first character of the paragraph a long press selected, shaded while its menu or sheet is open (#211). */
    selected: Int? = null,
    /** Where that paragraph is drawn, in the root, for the selection menu beside it. */
    onSelectedAt: (androidx.compose.ui.geometry.Rect) -> Unit = {},
) {
    val block = blocks[index]
    val detail = wp.a11y.fullDetail
    val text by produceState(cache[block.id], block.id) {
        if (value == null) value = runCatching { client.block(edition, block.id).text }.getOrNull()?.also { cache[block.id] = it }
    }
    // The blocks beside this one in its section, so a paragraph that runs across their edge reads as one.
    val before = blocks.getOrNull(index - 1)?.takeIf { it.href == block.href }
    val after = blocks.getOrNull(index + 1)?.takeIf { it.href == block.href }
    var asked by remember(block.id) { mutableStateOf(before == null || cache[before.id] != null) }
    LaunchedEffect(block.id) {
        for (b in listOfNotNull(before, after)) {
            if (cache[b.id] == null) runCatching { client.block(edition, b.id).text }.getOrNull()?.let { cache[b.id] = it }
            asked = true
        }
    }
    // Wait for the block before, so the end of its last paragraph doesn't show here first and then move.
    val shown = text?.takeIf { asked }
    val lineHeight = look.lineHeight(if (wp.isPhone) 31f / 19f else wp.sizes.typeReadingLineHeight)
    // Until the text arrives, hold roughly the space it will take, so positions below stay put.
    val lines = ((block.end - block.start) / 45).coerceIn(1, 400)
    if (shown == null) {
        Box(Modifier.fillMaxWidth().height((lines * size * lineHeight).dp)) { Skeletons(1) }
        return
    }
    val parts by remember(blocks, index) { derivedStateOf { blockParagraphs(blocks, index, cache).orEmpty() } }
    LaunchedEffect(parts) {
        parts.lastOrNull()?.let { onReach(it.end) }
        // A block that only carries on a paragraph from the one before has none of its own to place.
        if (parts.isEmpty()) onTops(emptyList())
    }
    val closing = marks?.filter { it.kind == "figure" && it.start == block.end && parts.lastOrNull()?.let { p -> p.end <= block.end } == true }.orEmpty()
    val c = wp.colors
    val layout = LocalPageSetting.current
    val family = LocalReaderFamily.current
    val opening = remember(marks) { firstBody(marks.orEmpty()) }
    val placed = remember(block.id, shown) { HashMap<Int, Int>() }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap)) {
        for (p in parts) {
            // The highlighted words, as ranges of this paragraph's text.
            val ranges = marked(p.start, p.end).map { (it.first - p.start)..(it.last - p.start) }
            // Where the words landed, so a long press knows which word it is on.
            val laid = remember(p.start) { arrayOfNulls<androidx.compose.ui.text.TextLayoutResult>(1) }
            val set = remember(p.start, shown, marks, size, look.dropCaps) { setting(p.start, p.end, p.text, marks, size, c.reading.copy(alpha = 0.72f), look.dropCaps) }
            // A paragraph with note numbers takes focus back when its note closes, and offers each note to a screen reader.
            val placedAt = remember(p.start) { arrayOfNulls<androidx.compose.ui.layout.LayoutCoordinates>(1) }
            val back = remember(p.start) { androidx.compose.ui.focus.FocusRequester() }
            for (figure in set.figures) BookPicture(client, edition, figure)
            Box(Modifier.fillMaxWidth()
                // The selected paragraph sits on a quiet wash that reaches a little past its words.
                .then(if (selected == p.start) Modifier.drawBehind {
                    val pad = 8.dp.toPx()
                    drawRoundRect(c.selected, androidx.compose.ui.geometry.Offset(-pad, -pad / 2),
                        androidx.compose.ui.geometry.Size(this.size.width + pad * 2, this.size.height + pad),
                        androidx.compose.ui.geometry.CornerRadius(pad, pad))
                } else Modifier)
                .onPlaced { at ->
                    val y = at.positionInParent().y.toInt()
                    if (placed[p.start] != y) {
                        placed[p.start] = y
                        if (parts.all { it.start in placed }) onTops(parts.map { it.start to placed.getValue(it.start) })
                    }
                }
                .onGloballyPositioned { placedAt[0] = it; if (selected == p.start) onSelectedAt(it.boundsInRoot()) }
                .then(if (set.notes.isEmpty()) Modifier else Modifier.focusRequester(back).focusable())
                .semantics {
                    if (set.notes.isNotEmpty()) customActions = set.notes.map { (r, n) ->
                        androidx.compose.ui.semantics.CustomAccessibilityAction(tr(Res.string.reader_open_note, p.text.substring(r.first.coerceIn(0, p.text.length), (r.last + 1).coerceIn(0, p.text.length)))) {
                            onNote(OpenNote(n, placedAt[0]?.localToRoot(androidx.compose.ui.geometry.Offset.Zero)?.y ?: 0f, back)); true
                        }
                    }
                    if (ranges.isNotEmpty()) stateDescription = if (!detail) tr(Res.string.reader_highlighted) else
                        tr(Res.string.reader_highlighted_words, ranges.joinToString(" … ") { r -> p.text.substring(r.first.coerceIn(0, p.text.length), (r.last + 1).coerceIn(0, p.text.length)) })
                }
                .then(if (set.heading != null) Modifier.padding(top = (size * 0.8f).dp) else Modifier)
                .pointerInput(p.start, set) {
                    detectTapGestures(onTap = { at ->
                        // A note number opens its note; anywhere else shows or hides the controls.
                        val i = laid[0]?.getOffsetForPosition(at)
                        set.notes.firstOrNull { i != null && i in (it.first.first - 1)..(it.first.last + 1) }
                            ?.let { onNote(OpenNote(it.second, placedAt[0]?.localToRoot(at)?.y ?: at.y, back)) } ?: onTap()
                    }, onLongPress = { at -> onHold(p, laid[0]?.getOffsetForPosition(at)) })
                }) {
                // A highlight is a quiet wash behind its words: gold stays the reading position's alone.
                WpText(p.text, set.heading?.let { headingSize(it, size) } ?: if (set.epigraph) epigraphSize(size) else size,
                    if (set.epigraph) c.reading.copy(alpha = 0.82f) else c.reading, Modifier.fillMaxWidth().then(if (set.heading != null) Modifier.semantics { heading() } else Modifier),
                    book = look.serif, lineHeight = if (set.heading != null) 1.25f else lineHeight,
                    weight = if (set.heading != null) FontWeight.SemiBold else FontWeight.Normal,
                    align = when {
                        set.epigraph -> androidx.compose.ui.text.style.TextAlign.Center
                        look.justify && set.heading == null -> androidx.compose.ui.text.style.TextAlign.Justify
                        else -> androidx.compose.ui.text.style.TextAlign.Start
                    },
                    marks = ranges, mark = c.reading.copy(alpha = 0.16f), onLayout = { laid[0] = it }, spans = set.spans,
                    family = family,
                    letterSpacing = if (set.heading == null) layout.letterEm * size else 0f,
                    wordSpacing = if (set.heading == null) layout.wordEm * size else 0f,
                    indent = if (layout.indents(p.start, opening, set.heading != null, set.epigraph)) layout.indentEm else 0f,
                    hyphens = layout.hyphens && set.heading == null)
            }
        }
        for (figure in closing) BookPicture(client, edition, figure)
    }
}

/** Listen inside the reader: the chapter the reader is in, from their paragraph; closing returns to where it stopped. */
@Composable
private fun ReaderListen(
    model: AppModel, client: WordPerchClient, edition: String, bookId: String, title: String, blocks: List<BlockDescriptor>,
    from: Pair<Int, Int>, texts: MutableMap<String, String>, chapterOf: (String) -> Int?,
    onPosition: (Int, Int, Int) -> Unit, onPlaying: (Boolean) -> Unit, onFocus: () -> Unit, onClose: () -> Unit,
    onChapterEnd: (String) -> Unit = {}, bookAt: (Int, Int) -> String = { _, _ -> "" },
    display: List<MenuRow> = emptyList(),
) {
    var start by remember { mutableStateOf(from) }
    // Where the voice is, for the book's share on the progress line.
    var here by remember { mutableStateOf(from) }
    val href = blocks.getOrNull(start.first)?.href ?: return
    val next = remember(href) { (start.first + 1..blocks.lastIndex).firstOrNull { blocks[it].href != href } }
    val loaded by produceState<Pair<ListenChapter, List<Pair<Int, Int>>>?>(null, href) {
        value = null
        val paras = ArrayList<String>()
        val owners = ArrayList<Pair<Int, Int>>()
        val chapter = blocks.indices.filter { blocks[it].href == href }
        for (i in chapter) {
            val b = blocks[i]
            if (texts[b.id] == null) runCatching { client.block(edition, b.id).text }.getOrNull()?.let { texts[b.id] = it }
            if (texts[b.id] == null) {
                model.notice = tr(Res.string.reader_load_chapter_failed)
                onClose()
                return@produceState
            }
        }
        for (i in chapter) for (p in blockParagraphs(blocks, i, texts).orEmpty()) { paras.add(p.text); owners.add(i to p.start) }
        val p = owners.indexOfLast { it.second <= start.second }.coerceAtLeast(0)
        val offset = (start.second - (owners.getOrNull(p)?.second ?: 0)).coerceAtLeast(0)
        value = ListenChapter(href, chapterOf(href)?.let { tr(Res.string.reader_numbered_chapter, it) }, paras, p, offset) to owners
    }
    ListenPlayer(model, bookId, title, loaded?.first,
        onAt = { p, a, b -> loaded?.second?.getOrNull(p)?.let { (i, base) -> here = i to base + a; onPosition(i, base + a, base + b) } },
        hasNext = next != null, onPlaying = onPlaying,
        onNext = { if (next == null) false else { start = next to blocks[next].start; true } },
        onFocus = onFocus, onClose = onClose, onChapterEnd = { onChapterEnd(href) }, bookLabel = bookAt(here.first, here.second), display = display)
}

internal fun endsSentence(w: String): Boolean = w.trimEnd('\'', '"', '’', '”', ')').let { it.endsWith('.') || it.endsWith('?') || it.endsWith('!') }

/** How many words from [from] to the end of its sentence, at most 60: Focus's step when a screen reader reads it. */
internal fun sentenceSpan(list: List<String>, from: Int): Int {
    if (from >= list.size) return 1
    var b = from
    while (b < list.size - 1 && b - from < 59 && !endsSentence(list[b])) b++
    return b - from + 1
}

/** Under Display: whose look this is, with a way to share it with every book or go back to the default. */
@Composable
private fun BookLookNote(look: ReaderLook) {
    val c = wp.colors
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton(stringResource(Res.string.reader_use_for_every_book), look::useForEveryBook, kind = ButtonKind.SECONDARY, compact = true)
        WpButton(stringResource(Res.string.reader_use_default), look::useDefault, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/**
 * A book's note, open in place beside its number (F-11): the page stays in view, a tap anywhere else or Back
 * closes it, and focus goes back to the paragraph that holds the number.
 */
@Composable
private fun NotePopover(note: OpenNote, close: () -> Unit) {
    val c = wp.colors
    val density = androidx.compose.ui.platform.LocalDensity.current
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    val noteTitle = stringResource(Res.string.reader_note)
    LaunchedEffect(note) { runCatching { focus.requestFocus() } }
    // The number's place is measured from the window's top; this layer may start lower, under the status bar.
    var top by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()
        .onGloballyPositioned { top = it.positionInRoot().y }
        .pointerInput(note) { detectTapGestures { close() } }) {
        val height = with(density) { maxHeight.toPx() }
        val y = note.y - top
        val gap = with(density) { 28.dp.toPx() }
        // Below the number when there's room, otherwise above it.
        val below = y < height * 0.6f
        val card = Modifier.padding(horizontal = 20.dp).widthIn(max = 460.dp).fillMaxWidth().pullToDismiss(close)
            .clip(RoundedCornerShape(18.dp)).background(c.raised).border(1.dp, c.hairline, RoundedCornerShape(18.dp))
            .pointerInput(Unit) { detectTapGestures { } }
            .focusRequester(focus).focusable()
            .semantics { paneTitle = noteTitle }
            .padding(horizontal = 18.dp, vertical = 14.dp)
        val place = if (below) Modifier.align(Alignment.TopCenter).offset { androidx.compose.ui.unit.IntOffset(0, (y + gap).toInt()) }
            else Modifier.align(Alignment.BottomCenter).offset { androidx.compose.ui.unit.IntOffset(0, -(height - y + gap).toInt()) }
        Column(place.then(card), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText(note.words, 16f, c.text1, book = true, lineHeight = 1.5f)
            WpButton(stringResource(Res.string.common_close), close, kind = ButtonKind.DIMMED, compact = true)
        }
    }
}
