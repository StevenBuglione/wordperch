package wordperch.ui.screens.library

import androidx.compose.foundation.focusable
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.foundation.border
import androidx.compose.ui.draw.shadow
import wordperch.ui.screens.reader.minutesLeftAt
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.foundation.ScrollState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import wordperch.client.DisplayBook
import wordperch.client.DisplayHome
import wordperch.client.HomeShelf
import wordperch.study.StudyRecord
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpListRow
import wordperch.ui.kit.WpProgressLine
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AccountButton
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.HomeRow
import wordperch.ui.screens.HomeSkeleton
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.notebook.NotebookShortcut
import wordperch.ui.screens.notebook.SavedStudy
import wordperch.ui.screens.notebook.recentStudy
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.PluginSlot
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.sizeLabel
import wordperch.ui.screens.tv.TvReadingStrip
import wordperch.ui.tokens.Device
import wordperch.ui.screens.rememberTabList
import wordperch.ui.screens.rememberTabScroll
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.library_ask
import wordperch.ui.screens.resources.library_chapter
import wordperch.ui.screens.resources.library_chapter_and_time
import wordperch.ui.screens.resources.library_continue_listening
import wordperch.ui.screens.resources.library_continue_reading
import wordperch.ui.screens.resources.library_details
import wordperch.ui.screens.resources.library_home_about_book
import wordperch.ui.screens.resources.library_home_also_reading
import wordperch.ui.screens.resources.library_home_cant_reach
import wordperch.ui.screens.resources.library_home_cast
import wordperch.ui.screens.resources.library_home_check_connection
import wordperch.ui.screens.resources.library_home_edit
import wordperch.ui.screens.resources.library_home_library_offline
import wordperch.ui.screens.resources.library_home_offline_note
import wordperch.ui.screens.resources.library_home_offline_note_waiting
import wordperch.ui.screens.resources.library_home_open_library
import wordperch.ui.screens.resources.library_home_practice_again
import wordperch.ui.screens.resources.library_home_quick_quiz
import wordperch.ui.screens.resources.library_home_reader_books
import wordperch.ui.screens.resources.library_home_recap
import wordperch.ui.screens.resources.library_home_results
import wordperch.ui.screens.resources.library_home_resume_quiz
import wordperch.ui.screens.resources.library_home_resume_quiz_tv
import wordperch.ui.screens.resources.library_home_saved_here
import wordperch.ui.screens.resources.library_home_see_all
import wordperch.ui.screens.resources.library_home_since_last_read
import wordperch.ui.screens.resources.library_home_try_another
import wordperch.ui.screens.resources.library_home_welcome
import wordperch.ui.screens.resources.library_home_where_left_off
import wordperch.ui.screens.resources.library_home_where_left_off_chapter
import wordperch.ui.screens.resources.library_left_hours
import wordperch.ui.screens.resources.library_left_hours_minutes
import wordperch.ui.screens.resources.library_left_minutes
import wordperch.ui.screens.resources.library_no_books
import wordperch.ui.screens.resources.library_no_books_note
import wordperch.ui.screens.resources.library_no_matches
import wordperch.ui.screens.resources.library_percent_read
import wordperch.ui.screens.resources.library_recently_added
import wordperch.ui.screens.resources.library_resume_focus
import wordperch.ui.screens.resources.library_search_your_library
import wordperch.ui.screens.resources.library_start_focus
import wordperch.ui.screens.resources.library_start_listening
import wordperch.ui.screens.resources.library_start_reading
import wordperch.ui.screens.resources.library_up_next
import wordperch.ui.screens.resources.library_check_again
import wordperch.ui.screens.resources.library_home_no_library
import wordperch.ui.screens.resources.library_home_no_library_title
import wordperch.ui.screens.resources.library_home_no_library_title_tv
import wordperch.ui.screens.resources.library_home_no_library_tv
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/** "Chapter 7, about 8 h 40 m left", or the share read when chapters are unknown. */
internal fun positionCaption(book: DisplayBook): String? {
    val time = timeLeft(book)
    val chapter = book.chapter
    return when {
        chapter != null && time != null -> tr(Res.string.library_chapter_and_time, chapter, time)
        chapter != null -> tr(Res.string.library_chapter, chapter)
        book.progressPercent > 0 -> tr(Res.string.library_percent_read, book.progressPercent)
        else -> null
    }
}

/** "about 8 h 40 m left" at the reader's speed, or null when the book's length isn't known. */
internal fun timeLeft(book: DisplayBook): String? = book.minutesLeftAt()?.let { left ->
    when {
        left < 60 -> tr(Res.string.library_left_minutes, left)
        left % 60 == 0 -> tr(Res.string.library_left_hours, left / 60)
        else -> tr(Res.string.library_left_hours_minutes, left / 60, left % 60)
    }
}

/** The other books to show beside the featured one: those in progress first, then the rest. */
private fun alsoReading(home: DisplayHome): List<DisplayBook> = home.reading.filter { it.id != home.featured?.id }

/** Library books not already on Home, newest first, as the server sends them. */
private fun fromLibrary(home: DisplayHome): List<DisplayBook> =
    home.books.filter { b -> b.id != home.featured?.id && home.reading.none { it.id == b.id } && home.upNext.none { it.id == b.id } }

/** What Ask is asked when a catch-up card is chosen; Ask answers only from what the reader has read. */
internal object CatchUpAsk {
    const val RECAP = "Give me a two-minute recap of what I've read so far." // i18n-ignore: Ask's study intent matches this question
    const val CAST = "Who's who so far? Just the people I've met." // i18n-ignore: Ask's study intent matches this question
    const val RESUME = "Resume my quiz." // i18n-ignore: Ask's study intent matches this question
    const val QUIZ = "Quiz me: five quick questions on what I've read so far." // i18n-ignore: Ask's study intent matches this question
}

/** Identifies the original shortcut even if another device changed the row's order. */
internal data class TvStudyOrigin(val book: String, val kind: String, val saved: NotebookShortcut.Saved?)

/** Compact shortcuts for the book in progress. The cover and Details always lead to the book. */
private class CatchUpCard(val kind: String, val title: String, val open: () -> Unit, val saved: NotebookShortcut.Saved? = null) {
    fun origin(book: String) = TvStudyOrigin(book, kind, saved)
    val existing get() = saved != null || kind == "resume" || kind == "cards"
    val icon get() = when (kind) {
        "cast" -> WpIcons.users
        "quiz", "resume" -> WpIcons.sparkles
        "notes" -> WpIcons.notebookPen
        SavedStudy.Explanation.name -> WpIcons.textQuote
        SavedStudy.Recap.name -> WpIcons.bookmark
        "cards" -> WpIcons.circleCheck
        else -> WpIcons.history
    }
}

private fun catchUpCards(model: AppModel, home: DisplayHome, book: DisplayBook, history: StudyRecord?): List<CatchUpCard> {
    val built = home.catchUp.associateBy { it.kind }
    val started = book.progressPercent > 0
    fun ask(q: String) = { model.ask(q, book.id, book.title) }
    val active = history?.takeIf { it.total > it.pending }
    // Quizzes, recaps and Who's who are Intelligence; saved notes and due cards are the reader's own.
    val asks = model.canAsk
    return buildList {
        if (asks && active != null) {
            val count = "${active.pending + 1}/${active.total}"
            add(CatchUpCard("resume", tr(if (model.isTv) Res.string.library_home_resume_quiz_tv else Res.string.library_home_resume_quiz, count), ask(CatchUpAsk.RESUME)))
        }
        built["cards"]?.let { add(CatchUpCard("cards", it.title, { model.openNotebook(NotebookShortcut.Due) })) }
        for (saved in recentStudy(home.notes, book.id)) {
            add(CatchUpCard(saved.study.name, saved.study.shortcut, { model.openNotebook(saved) }, saved))
        }
        if (asks && (started || "recap" in built)) add(CatchUpCard("recap", tr(Res.string.library_home_recap), ask(CatchUpAsk.RECAP)))
        if (asks && (started || "cast" in built)) add(CatchUpCard("cast", tr(Res.string.library_home_cast), ask(CatchUpAsk.CAST)))
        if (asks && active == null && (started || "quiz" in built)) {
            val label = if (history?.weak.isNullOrEmpty()) tr(Res.string.library_home_quick_quiz) else tr(Res.string.library_home_practice_again)
            add(CatchUpCard("quiz", label, ask(CatchUpAsk.QUIZ)))
        }
        built["notes"]?.let { add(CatchUpCard("notes", it.title, { model.tab("notebook") })) }
    }
}

@Composable
private fun SecondButton(model: AppModel, book: DisplayBook, compact: Boolean) {
    WpButton(if (wp.isPhone) stringResource(Res.string.library_details) else stringResource(Res.string.library_home_about_book), { model.open(Route.Book(book.id, book.title)) },
        kind = ButtonKind.SECONDARY, icon = WpIcons.info, compact = compact)
}

@Composable
private fun RowLabel(text: String, modifier: Modifier = Modifier) {
    WpText(text, if (wp.isTv) 30f else 18f, wp.colors.text1, modifier.semantics { heading() }, weight = FontWeight.SemiBold)
}

/** Home on a phone or tablet: the book being read over its own artwork, then ways back into it. */
@Composable
fun ReaderHomeScreen(model: AppModel) {
    val client = model.client ?: return
    // Loaded again when the server comes back, so Home doesn't keep what failed while it was away.
    val home = rememberLoad(client, model.offline) { client.home(wpm = model.readingSpeed, utcOffset = model.platform.utcOffsetMinutes()).also { model.readerName = it.readerName } }
    val name = (model.session as? Session.Reader)?.profile?.name.orEmpty()
    when (val st = home.state) {
        Load.Loading -> HomeSkeleton()
        is Load.Failed -> if (model.offline) Box(Modifier.fillMaxSize()) {
            OfflineHome(model)
            // A phone's Settings sits on Home's artwork, which isn't there offline; Settings still opens from here.
            if (wp.isPhone) AccountButton(name, { model.tab("settings") }, Modifier.align(Alignment.TopEnd).padding(top = pageTop() + 8.dp, end = 20.dp))
        } else Failed(model, st, home.retry, Modifier.fillMaxSize())
        is Load.Ready -> {
            val featured = st.value.featured
            LaunchedEffect(featured) {
                model.nowReading = featured?.takeIf { it.progressPercent in 1..99 } ?: st.value.reading.firstOrNull()
                model.nowReading?.let { model.lastBook = it.id to it.title }
            }
            Backdrop(model, featured?.id)
            Box(Modifier.fillMaxSize()) {
                if (featured == null) EmptyHome(model, name, st.value, home.retry)
                else if (wp.isPhone) PhoneHome(model, st.value, featured, name) else TabletHome(model, st.value, featured)
                // Just above a phone's tab bar, which Home's space already ends at.
                if (st.value.libraryOffline) LibraryOffline(Modifier.align(Alignment.BottomCenter)
                    .padding(bottom = if (wp.isPhone) 12.dp else 28.dp, start = 20.dp, end = 20.dp))
            }
        }
    }
}

/** Your server is up but can't reach your library (#93): Home lists what still reads, and says so quietly. */
@Composable
private fun LibraryOffline(modifier: Modifier = Modifier) {
    val shape = androidx.compose.foundation.shape.RoundedCornerShape(50)
    Row(modifier.shadow(12.dp, shape, ambientColor = wp.colors.shadow, spotColor = wp.colors.shadow).clip(shape)
        .background(wp.colors.popover.compositeOver(wp.colors.raised)).border(1.dp, wp.colors.popoverEdge, shape)
        .semantics(mergeDescendants = true) {}.padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        wordperch.ui.kit.WpIconView(WpIcons.cloudOff, 16f, wp.colors.text2)
        WpText(stringResource(Res.string.library_home_library_offline), 14f, wp.colors.text1, maxLines = 2)
    }
}

/** The TV's [LibraryOffline]: focusable so the remote can reach and read it, lit while focused, with nothing to press. */
@Composable
private fun TvLibraryOffline(modifier: Modifier = Modifier) {
    val i = wordperch.ui.kit.rememberInteraction()
    val c = wp.colors
    val lit = i.focused
    val shape = androidx.compose.foundation.shape.RoundedCornerShape(50)
    Row(modifier.wpTap(i, null).focusable(interactionSource = i.source).clip(shape)
        .background(if (lit) c.primary else c.popover.compositeOver(c.raised)).border(2.dp, if (lit) c.primary else c.popoverEdge, shape)
        .semantics(mergeDescendants = true) {}.padding(horizontal = 28.dp, vertical = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
        val ink = if (lit) c.textOnPrimary else c.text1
        wordperch.ui.kit.WpIconView(WpIcons.cloudOff, 26f, if (lit) c.textOnPrimary else c.text2)
        WpText(stringResource(Res.string.library_home_library_offline), 24f, ink, maxLines = 1)
    }
}

@Composable
private fun OfflineHome(model: AppModel) {
    val saved = model.saved.entries
    if (saved.isEmpty() || wp.isTv) return Box(Modifier.fillMaxSize()) {
        Failed(model, Load.Failed(stringResource(Res.string.library_home_check_connection), unreachable = true), { model.retry() })
    }
    // Books saved on this device still open without the server.
    val margin = wp.sizes.spaceMarginX.dp
    Column(Modifier.fillMaxSize().verticalScroll(rememberTabScroll(model)).padding(top = pageTop() + 8.dp, bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val waiting = model.waitingNotes.waiting.size
        WpStateBlock(WpIcons.cloudOff, stringResource(Res.string.library_home_cant_reach),
            if (waiting > 0) pluralStringResource(Res.plurals.library_home_offline_note_waiting, waiting, number(waiting))
            else stringResource(Res.string.library_home_offline_note), Modifier.fillMaxWidth(),
            primary = StateAction(stringResource(Res.string.common_try_again), { model.retry() }, WpIcons.rotateCcw))
        SectionLabel(stringResource(Res.string.library_home_saved_here), margin)
        for (e in saved.sortedByDescending { it.savedAt }) WpListRow(e.title, listOfNotNull(e.author, sizeLabel(e.bytes)).joinToString(", "),
            { model.open(Route.Reader(e.bookId, e.title)) }, Modifier.padding(horizontal = margin))
    }
}

@Composable
private fun EmptyHome(model: AppModel, name: String, home: DisplayHome, again: () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        // Signed in, but the reader's Kavita account sees no library: only the owner can change that, in Kavita (#196).
        if (home.noLibrary) WpStateBlock(WpIcons.library, stringResource(Res.string.library_home_no_library_title),
            stringResource(Res.string.library_home_no_library, home.readerName),
            primary = StateAction(stringResource(Res.string.library_check_again), again, WpIcons.rotateCcw))
        else WpStateBlock(WpIcons.library, if (name.isNotBlank()) stringResource(Res.string.library_home_welcome, name.substringBefore(' ')) else stringResource(Res.string.library_no_books),
            stringResource(Res.string.library_no_books_note),
            primary = StateAction(stringResource(Res.string.library_home_open_library), { model.tab("library") }, WpIcons.library))
    }
}

@Composable
private fun PhoneHome(model: AppModel, home: DisplayHome, book: DisplayBook, name: String) {
    val c = wp.colors
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        val compact = maxHeight < 510.dp && maxWidth > maxHeight
        val scroll = rememberTabScroll(model)
        val density = LocalDensity.current
        val narrowActions = maxWidth < (370 * density.fontScale).dp
        val still = wp.reduceMotion
        LaunchedEffect(scroll, density, compact) {
            val boundary = with(density) { (if (compact) 210.dp else 438.dp).toPx() }
            snapshotFlow { scroll.value > boundary }.collect { model.homeScrolled = it }
        }
        DisposableEffect(Unit) { onDispose { model.homeScrolled = false } }
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(bottom = 32.dp)) {
            if (compact) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                    WpCover(book.title, Modifier.bookMotion(model, book.id), dimensions = DpSize(116.dp, 166.dp), radius = 9.dp, lifted = true,
                        onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpText(book.title, 32f, c.text1, Modifier.semantics { heading() }, book = true,
                            weight = FontWeight.Medium, maxLines = 2, lineHeight = 1f)
                        book.author?.let { WpText(it, 16f, c.textOnArt, maxLines = 1) }
                        positionCaption(book)?.let { WpProgressLine(book.progressPercent / 100f, it) }
                        Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            WpButton(readLabel(model, book), { openYourWay(model, book) }, icon = wayIcon(model, book), lifted = true, compact = true)
                            SecondButton(model, book, compact = true)
                        }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                        AccountButton(name, { model.tab("settings") })
                        InboxButton(model)
                        wordperch.ui.screens.ai.AiIndicator(model)
                        if (model.canAsk) wordperch.ui.kit.WpIconButton(WpIcons.mic, stringResource(Res.string.library_ask), model::voice)
                    }
                }
            } else {
                Box(Modifier.fillMaxWidth().height(286.dp)) {
                    Row(Modifier.align(Alignment.TopEnd).padding(top = 8.dp, end = 20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        wordperch.ui.screens.ai.AiIndicator(model)
                        InboxButton(model)
                        AccountButton(name, { model.tab("settings") })
                    }
                    if (model.canAsk) wordperch.ui.kit.WpIconButton(WpIcons.mic, stringResource(Res.string.library_ask), model::voice, Modifier.align(Alignment.TopStart).padding(top = 8.dp, start = 20.dp))
                    WpCover(book.title, Modifier.align(Alignment.TopCenter).padding(top = 40.dp).bookMotion(model, book.id).graphicsLayer {
                        if (!still) {
                            val distance = (scroll.value / size.height.coerceAtLeast(1f)).coerceIn(0f, 1f)
                            scaleX = 1f - distance * 0.12f
                            scaleY = scaleX
                            translationY = scroll.value * 0.16f
                            alpha = 1f - distance
                        }
                    }, dimensions = DpSize(173.dp, 246.dp), radius = 8.dp,
                        lifted = true, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                }
                Column(
                    Modifier.fillMaxWidth().padding(top = 15.dp, start = 20.dp, end = 20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    WpText(book.title, 44f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Medium, book = true, maxLines = 2,
                        lineHeight = 1f, letterSpacing = -1f, align = androidx.compose.ui.text.style.TextAlign.Center)
                    book.author?.let { WpText(it, 16f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
                    positionCaption(book)?.let {
                        WpProgressLine(book.progressPercent / 100f, it, track = if (narrowActions) 48f else null, maxLines = 2)
                    }
                }
                Row(Modifier.fillMaxWidth().padding(top = 23.dp, start = 20.dp, end = 20.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpButton(readLabel(model, book), { openYourWay(model, book) }, Modifier.weight(1f),
                        icon = wayIcon(model, book), lifted = true, compact = narrowActions)
                    if (narrowActions) {
                        wordperch.ui.kit.WpIconButton(WpIcons.info, stringResource(Res.string.library_details), { model.open(Route.Book(book.id, book.title)) })
                    } else SecondButton(model, book, compact = true)
                }
            }
            TvReadingStrip(model, Modifier.padding(top = 20.dp, start = 20.dp, end = 20.dp))
            HomeRows(model, home, book, first = if (compact) 10.dp else 26.dp, gap = 24.dp)
        }
    }
}

@Composable
private fun TabletHome(model: AppModel, home: DisplayHome, book: DisplayBook) {
    val c = wp.colors
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()) {
        val narrow = maxWidth < 880.dp
        // A browser window (WEB) follows the prototype's 1440-wide web board: wider margins, a larger cover.
        val web = wp.device == Device.WEB
        val margin = if (web) wp.sizes.spaceMarginX.dp else 40.dp
        Column(Modifier.fillMaxSize().verticalScroll(rememberTabScroll(model)).padding(bottom = 48.dp)) {
            Box(Modifier.fillMaxWidth().heightIn(min = if (web) 560.dp else 463.dp)) {
                val cover = if (web) DpSize(309.dp, 439.dp) else if (narrow) DpSize(184.dp, 262.dp) else DpSize(264.dp, 375.dp)
                WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = if (web) 121.dp else 88.dp, end = margin).bookMotion(model, book.id),
                    dimensions = cover,
                    radius = 11.dp, lifted = true, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                // The words keep clear of the cover, so a narrow tablet (an iPad upright) wraps the title instead of running under it.
                Column(Modifier.padding(start = margin, end = margin + cover.width + 32.dp, top = if (home.passage == null) { if (web) 200.dp else 148.dp } else if (web) 136.dp else 108.dp).widthIn(max = 800.dp)) {
                    WpText(book.title, if (narrow) 46f else if (web) wp.sizes.typeBookTitleSize else 68f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Medium, book = true, maxLines = 2,
                        lineHeight = 1f, letterSpacing = -2f)
                    book.author?.let { WpText(it, 18f, c.text1, Modifier.padding(top = 14.dp), weight = FontWeight.Medium, maxLines = 1) }
                    positionCaption(book)?.let { WpProgressLine(book.progressPercent / 100f, it, Modifier.padding(top = 15.dp)) }
                    home.passage?.let { PassageQuote(it.text, passageSource(it.chapter), Modifier.padding(top = 18.dp).width(459.dp)) }
                    androidx.compose.foundation.layout.FlowRow(Modifier.padding(top = if (home.passage != null) 30.dp else 24.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpButton(readLabel(model, book), { openYourWay(model, book) }, icon = wayIcon(model, book), lifted = true)
                        SecondButton(model, book, compact = false)
                    }
                }
            }
            TvReadingStrip(model, Modifier.padding(start = margin, end = margin).widthIn(max = 640.dp))
            HomeRows(model, home, book, first = 38.dp, gap = 29.dp)
        }
    }
}

/**
 * Home's rows in the order this device keeps, hidden rows left out, as keys for [homeRow]. A themed row that leads
 * today (#99) comes right after Continue reading (Catch up and Also reading), unless Seasonal and themed rows are off.
 */
internal fun homeRowOrder(rows: List<HomeRow>, shelves: List<HomeShelf>, mine: List<String> = emptyList()): List<String> = buildList {
    val shown = rows.filter { it.shown }
    // The reader's own shelves (#135) come after Up next, or before Recently added when Up next is hidden, else last.
    val after = shown.indexOfFirst { it.id == "upnext" }.takeIf { it >= 0 }
    val before = shown.indexOfFirst { it.id == "recent" }.takeIf { it >= 0 }
    var minePlaced = mine.isEmpty()
    fun mine() { if (!minePlaced) { minePlaced = true; mine.forEach { add("mine:$it") } } }
    val leads = if (shown.any { it.id == "season" }) shelves.filter { it.lead } else emptyList()
    var placed = false
    fun lead() { if (!placed) { placed = true; leads.forEach { add("shelf:" + (it.theme ?: it.title)) } } }
    shown.forEachIndexed { i, row ->
        if (row.id !in setOf("catchup", "also")) lead()
        if (after == null && i == before) mine()
        if (row.id in setOf("catchup", "also", "upnext", "recent")) add(row.id)
        else shelves.filter { it.id == row.id && !it.lead }.forEach { add("shelf:" + (it.theme ?: it.id)) }
        if (i == after) mine()
    }
    lead()
    mine()
}

private fun shelfFor(home: DisplayHome, key: String): HomeShelf? =
    home.shelves.firstOrNull { "shelf:" + (it.theme ?: if (it.lead) it.title else it.id) == key }

/** Home's rows on a phone, tablet or browser, in the order this device keeps; hidden rows are left out. */
@Composable
private fun HomeRows(model: AppModel, home: DisplayHome, book: DisplayBook, first: androidx.compose.ui.unit.Dp, gap: androidx.compose.ui.unit.Dp) {
    val mine = rememberHomeShelves(model)
    homeRowOrder(model.homeRows, home.shelves, mine.map { it.id }).forEachIndexed { i, row ->
        val m = Modifier.padding(top = if (i == 0) first else gap)
        androidx.compose.runtime.key(row) {
            when (row) {
                "catchup" -> CatchUpRow(model, home, book, m)
                "also" -> AlsoReadingRow(model, home, m)
                "upnext" -> {
                    val upNext = stringResource(Res.string.library_up_next)
                    BookRail(model, upNext, home.upNext, m, action = stringResource(Res.string.library_home_edit) to { model.open(Route.Shelf("upnext", "", upNext)) })
                }
                "recent" -> LibraryRow(model, home, m)
                // One of the reader's collections or smart shelves (#135); its name opens the whole shelf.
                in mine.map { "mine:" + it.id } -> mine.first { "mine:" + it.id == row }.let { s ->
                    BookRail(model, s.name, s.books, m, action = stringResource(Res.string.library_home_see_all) to { model.open(Route.Shelf("shelf", s.id, s.name)) }, always = true)
                }
                // A curated row the server sent today (#99), under its own title and why it's there.
                else -> shelfFor(home, row)?.let { BookRail(model, it.title, it.books, m, why = it.why, accent = it.accent) }
            }
        }
    }
}

/** A curated row's "Why this row" line, after a dot in its theme's accent when it has one. */
@Composable
private fun RowNote(why: String, accent: String?, modifier: Modifier = Modifier) {
    val c = wp.colors
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (wp.isTv) 12.dp else 8.dp)) {
        c.accent(accent)?.let { tone -> Box(Modifier.size(if (wp.isTv) 10.dp else 7.dp).clip(CircleShape).background(tone)) }
        WpText(why, if (wp.isTv) 21f else 14f, c.text3, maxLines = 1)
    }
}

internal fun passageSource(chapter: Int?) =
    if (chapter != null) tr(Res.string.library_home_where_left_off_chapter, chapter) else tr(Res.string.library_home_where_left_off)

/** A passage set off by a rule, with where it comes from. */
@Composable
internal fun PassageQuote(text: String, source: String, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    Row(modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 16.dp)) {
        Box(Modifier.width(if (tv) 3.dp else 2.dp).fillMaxHeight().clip(RoundedCornerShape(2.dp)).background(c.text1.copy(alpha = if (tv) 0.25f else 0.35f)))
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            WpText(text, if (tv) 34f else 22f, if (tv) c.textOnArt else c.text1, Modifier.then(if (tv) Modifier.width(700.dp) else Modifier),
                book = true, maxLines = 3, lineHeight = if (tv) 44f / 34f else 1.35f, italic = true)
            WpText(source, if (tv) 24f else 13f, if (tv) c.text3 else c.text3Soft, maxLines = 1)
        }
    }
}

/** "Start reading" until the reader has a place in the book. */
private fun readLabel(book: DisplayBook) = if (book.progressPercent > 0) tr(Res.string.library_continue_reading) else tr(Res.string.library_start_reading)

/** The Home button in the way chosen at Welcome: read, listen, or a few words at a time. */
internal fun readLabel(model: AppModel, book: DisplayBook) = when (ReadingWay.forBook(model, book.id)) {
    "listen" -> if (book.progressPercent > 0) tr(Res.string.library_continue_listening) else tr(Res.string.library_start_listening)
    "focus" -> if (book.progressPercent > 0) tr(Res.string.library_resume_focus) else tr(Res.string.library_start_focus)
    else -> readLabel(book)
}
internal fun wayIcon(model: AppModel, book: DisplayBook) = when (ReadingWay.forBook(model, book.id)) { "listen" -> WpIcons.headphones; "focus" -> WpIcons.scanText; else -> WpIcons.play }
private fun openYourWay(model: AppModel, book: DisplayBook) {
    model.open(Route.Reader(book.id, book.title))
}

@Composable
private fun CatchUpRow(model: AppModel, home: DisplayHome, book: DisplayBook, modifier: Modifier = Modifier,
                       origin: TvStudyOrigin? = null, fallback: FocusRequester? = null) {
    val asks = model.canAsk
    val progress = rememberLoad(model.client, book.id, asks) {
        if (asks) checkNotNull(model.client).study(book.id, wordperch.study.StudyRequest("progress"), model.isTv).record else null
    }
    val history = (progress.state as? Load.Ready)?.value
    val shortcuts = catchUpCards(model, home, book, history)
    if (shortcuts.isEmpty()) return
    // Keep a single focus path on TV. On touch screens an off-screen shortcut
    // can make a saved answer look missing and lead to a second request.
    val existing = if (wp.isTv) emptyList() else shortcuts.filter { it.existing }
    val cards = if (existing.isEmpty()) shortcuts else shortcuts.filterNot { it.existing }
    val target = if (origin == null) null else cards.singleOrNull { it.origin(book.id) == origin }
    val previous = remember { FocusRequester() }
    if (origin != null && fallback != null) {
        // An unfinished round arrives separately. Never focus a replacement "Quick quiz"
        // or a changed note, and never steal focus when a slow response finally comes back.
        val waiting = origin.kind == "resume" && progress.state is Load.Loading
        var handled by remember(origin) { mutableStateOf(false) }
        LaunchedEffect(waiting) {
            if (handled) return@LaunchedEffect
            if (waiting) kotlinx.coroutines.delay(500)
            handled = true
            if (target == null || !runCatching { previous.requestFocus() }.getOrDefault(false))
                runCatching { fallback.requestFocus() }
        }
    }
    val margin = wp.sizes.spaceMarginX.dp
    val tv = wp.isTv
    val c = wp.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        RowLabel(stringResource(Res.string.library_home_since_last_read), Modifier.padding(horizontal = margin))
        if (existing.isNotEmpty()) StudyShortcuts(existing, Modifier.fillMaxWidth().padding(horizontal = margin))
        if (cards.isEmpty()) return@Column
        // A late quiz status may insert the first shortcut. Anchor this small row by scroll
        // offset so the old first item's lazy-list key cannot hide Resume to the left.
        Row(Modifier.horizontalScroll(rememberTabScroll(model))
            .padding(horizontal = margin, vertical = if (tv) 7.dp else 2.dp),
            horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 10.dp)) {
            for (card in cards) key(card.kind) {
                val focus = rememberInteraction()
                val ink = if (focus.focused) c.textOnPrimary else c.text1
                val destination = if (card === target) Modifier.focusRequester(previous) else Modifier
                Row(destination.wpTap(focus, {
                    card.open()
                    if (tv) model.tvStudyOrigin = card.origin(book.id)
                }).clip(RoundedCornerShape(50))
                    .background(if (focus.focused) c.primary else c.fill1)
                    .height(if (tv) 82.dp else 48.dp).padding(horizontal = if (tv) 30.dp else 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 9.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    WpIconView(card.icon, if (tv) 30f else 18f, ink)
                    WpText(card.title, if (tv) 27f else 14f, ink, weight = FontWeight.Medium, maxLines = 1)
                }
            }
        }
    }
}

/** At most four entries. Let labels grow while keeping every destination in the vertical reading order. */
@Composable
private fun StudyShortcuts(cards: List<CatchUpCard>, modifier: Modifier) {
    val c = wp.colors
    androidx.compose.foundation.layout.BoxWithConstraints(modifier) {
        val scale = LocalDensity.current.fontScale.coerceAtLeast(1f)
        val columns = when {
            maxWidth >= (cards.size * 192 * scale).dp -> cards.size
            maxWidth >= (336 * scale).dp -> 2
            else -> 1
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (line in cards.chunked(columns)) {
                Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (card in line) key(card.kind) {
                        val focus = rememberInteraction()
                        val ink = if (focus.focused) c.textOnPrimary else c.text1
                        Row(Modifier.weight(1f).fillMaxHeight().heightIn(min = 52.dp)
                            .wpTap(focus, card.open).clip(RoundedCornerShape(16.dp))
                            .background(when {
                                focus.focused -> c.primary
                                focus.hovered -> c.control
                                else -> c.fill2
                            }).padding(horizontal = 12.dp, vertical = 11.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            WpIconView(card.icon, 18f, if (focus.focused) ink else if (card.saved == null) c.position else c.text2)
                            WpText(card.title, 14f, ink, Modifier.weight(1f), weight = FontWeight.SemiBold, lineHeight = 1.28f)
                            if (line.size == 1 || this@BoxWithConstraints.maxWidth > (columns * 216 * scale).dp) {
                                WpIconView(WpIcons.chevronRight, 14f, if (focus.focused) ink else c.text3)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AlsoReadingRow(model: AppModel, home: DisplayHome, modifier: Modifier = Modifier) =
    BookRail(model, stringResource(Res.string.library_home_also_reading), alsoReading(home), modifier, progress = true)

/** A titled row of covers; with [progress], each shows where the reader is in it. */
@Composable
private fun BookRail(model: AppModel, label: String, others: List<DisplayBook>, modifier: Modifier = Modifier, progress: Boolean = false,
                     action: Pair<String, () -> Unit>? = null, why: String? = null, accent: String? = null, always: Boolean = false) {
    if (others.isEmpty()) return
    val margin = wp.sizes.spaceMarginX.dp
    val size = if (wp.isPhone) DpSize(100.dp, 150.dp) else DpSize(116.dp, 174.dp)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(11.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = margin), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                RowLabel(label)
                why?.let { RowNote(it, accent) }
            }
            // Up next can be put in order once it holds more than one book.
            action?.takeIf { always || others.size > 1 }?.let { (text, go) -> WpButton(text, go, kind = ButtonKind.DIMMED, compact = true) }
        }
        LazyRow(state = rememberTabList(model), contentPadding = PaddingValues(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            items(others.take(20), key = { it.id }) { b ->
                Column(Modifier.width(size.width), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpCover(b.title, Modifier.bookMotion(model, b.id), dimensions = size, radius = 6.dp, lifted = true, onClick = { model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
                    // Where the reader is in it: the one gold mark.
                    if (progress) WpProgressLine(b.progressPercent / 100f, "${b.progressPercent}%", track = size.width.value - 44f, gap = 8f, size = 12f, color = wp.colors.text3)
                    else WpText(b.author ?: b.title, 13f, wp.colors.text3, maxLines = 1)
                    // What reading on to it skips: "Book 4 isn't in your library" (#136).
                    b.note?.let { WpText(it, 12f, wp.colors.text3, maxLines = 3, lineHeight = 1.3f) }
                }
            }
        }
    }
}

@Composable
private fun LibraryRow(model: AppModel, home: DisplayHome, modifier: Modifier = Modifier) {
    val books = fromLibrary(home)
    if (books.isEmpty()) return
    val margin = wp.sizes.spaceMarginX.dp
    val size = if (wp.isPhone) DpSize(100.dp, 150.dp) else DpSize(116.dp, 174.dp)
    Column(modifier, verticalArrangement = Arrangement.spacedBy(11.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = margin), verticalAlignment = Alignment.CenterVertically) {
            RowLabel(stringResource(Res.string.library_recently_added), Modifier.weight(1f))
            WpButton(stringResource(Res.string.library_home_see_all), { model.tab("library") }, kind = ButtonKind.DIMMED, compact = true)
        }
        LazyRow(state = rememberTabList(model), contentPadding = PaddingValues(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            items(books.take(20), key = { it.id }) { b ->
                WpCover(b.title, Modifier.bookMotion(model, b.id), dimensions = size, radius = 6.dp, lifted = true, onClick = { model.open(Route.Book(b.id, b.title)) }) { CoverArt(model, b.id) }
            }
        }
    }
}

// TV ---------------------------------------------------------------------------------------------

/**
 * Scrolls a focused control into view only as far as needed, keeping it clear of the floating
 * navigation: the hero stays put while focus moves within it.
 */
@OptIn(ExperimentalFoundationApi::class)
internal class TvScrollSpec(private val top: Float, private val bottom: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = when {
        offset < top -> offset - top
        offset + size > containerSize - bottom -> offset + size - (containerSize - bottom)
        else -> 0f
    }
}

/** Home on TV: the book being read over its artwork, then ways back into it, then the library. */
@OptIn(FlowPreview::class, ExperimentalFoundationApi::class)
@Composable
fun TvHomeScreen(model: AppModel, search: Boolean = false) {
    val client = model.client ?: return
    val query = rememberTextFieldState()
    var filter by remember { mutableStateOf("") }
    if (search) LaunchedEffect(query) { snapshotFlow { query.text.toString() }.debounce(400).collect { filter = it.trim() } }
    val home = rememberLoad(client, filter) { client.displayHome(filter, model.readingSpeed, model.platform.utcOffsetMinutes()).also { model.readerName = it.readerName } }
    val s = wp.sizes
    val density = LocalDensity.current
    val spec = remember(density) { with(density) { TvScrollSpec(170.dp.toPx(), 60.dp.toPx()) } }
    val ready = (home.state as? Load.Ready)?.value
    // Selecting Home again on the tab bar brings the featured book back into view, as Up to it does.
    val scroll = rememberTabScroll(model)
    if (!search) Backdrop(model, ready?.featured?.id)
    CompositionLocalProvider(LocalBringIntoViewSpec provides spec) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(bottom = s.spaceMarginY.dp)) {
            if (search) WpField(query, stringResource(Res.string.library_search_your_library), Modifier.padding(start = s.spaceMarginX.dp, top = 170.dp, bottom = 40.dp).width(880.dp))
            when (val st = home.state) {
                Load.Loading -> if (search) Box(Modifier.padding(horizontal = s.spaceMarginX.dp, vertical = 170.dp)) { Skeletons(4) } else HomeSkeleton()
                is Load.Failed -> Failed(model, st, home.retry, Modifier.fillMaxWidth())
                is Load.Ready -> TvHomeContent(model, st.value, search, scroll, home.retry)
            }
        }
    }
}

@Composable
private fun TvHomeContent(model: AppModel, home: DisplayHome, search: Boolean, scroll: ScrollState, again: () -> Unit) {
    val featured = home.featured
    val first = remember { FocusRequester() }
    val hero = !search && featured != null
    val origin = remember {
        model.tvStudyOrigin?.takeIf { hero && it.book == featured.id && home.books.isNotEmpty() &&
            model.homeRows.any { row -> row.id == "catchup" && row.shown } }
    }
    LaunchedEffect(Unit) {
        model.tvStudyOrigin = null
        if (origin == null) runCatching { first.requestFocus() }
    }
    // Focus coming back to the featured book from the rows brings the whole of it back, title and cover included.
    // Scrolling only as far as the focused button would leave the top of the book under the tab bar.
    val scope = rememberCoroutineScope()
    if (hero) Box(Modifier.onFocusChanged { if (it.hasFocus && scroll.value > 0) scope.launch { scroll.animateScrollTo(0) } }) {
        TvHero(model, home, featured, first)
    }
    // The library is down (#93): said quietly under the book, reachable with the remote but never focused first.
    if (home.libraryOffline && !search) TvLibraryOffline(Modifier.padding(start = wp.sizes.spaceMarginX.dp, top = if (hero) 36.dp else 0.dp))
    if (home.books.isEmpty() && home.noLibrary && !search) {
        WpStateBlock(WpIcons.library, stringResource(Res.string.library_home_no_library_title_tv, home.readerName),
            stringResource(Res.string.library_home_no_library_tv),
            // Clear of the tab bar, in the middle of the screen where Home's book would be.
            Modifier.fillMaxWidth().padding(top = 300.dp), primary = StateAction(stringResource(Res.string.library_check_again), again, WpIcons.rotateCcw))
        return
    }
    if (home.books.isEmpty()) {
        WpStateBlock(WpIcons.library, if (search) stringResource(Res.string.library_no_matches) else stringResource(Res.string.library_no_books),
            if (search) stringResource(Res.string.library_home_try_another) else stringResource(Res.string.library_home_reader_books, home.readerName), Modifier.fillMaxWidth())
        return
    }
    // Up from the first row returns to the featured book's main button, wherever along the row focus is.
    // The remote's own search would take the button or tab bar in line with the card instead.
    val redirecting = remember { BooleanArray(1) }
    val rows = if (!hero) Modifier else Modifier.focusProperties {
        onExit = {
            // Moving focus to the button leaves the rows too; that move goes ahead as asked.
            if (requestedFocusDirection == FocusDirection.Up && !redirecting[0]) {
                redirecting[0] = true
                try { first.requestFocus() } finally { redirecting[0] = false }
            }
        }
    }.focusGroup()
    Column(rows) { TvRows(model, home, featured, search, hero, origin, first) }
}

@Composable
private fun TvRows(model: AppModel, home: DisplayHome, featured: DisplayBook?, search: Boolean, hero: Boolean, origin: TvStudyOrigin?, first: FocusRequester) {
    val s = wp.sizes
    // Search shows only its results; Home shows this TV's rows, in the order chosen in Settings.
    val mine = rememberHomeShelves(model)
    val rows = if (search) listOf("recent") else homeRowOrder(model.homeRows, home.shelves, mine.map { it.id })
    var above = hero
    for (row in rows) when (row) {
        "catchup" -> if (featured != null && !search) {
            CatchUpRow(model, home, featured, Modifier.padding(top = 46.dp), origin, first)
            above = true
        }
        "also" -> {
            val reading = alsoReading(home)
            if (reading.isNotEmpty()) TvRail(if (above) 60.dp else 0.dp, stringResource(Res.string.library_home_also_reading)) {
                items(reading, key = { it.id }) { book ->
                    Column(Modifier.width(220.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        WpCover(book.title, dimensions = DpSize(220.dp, 330.dp), radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                        WpProgressLine(book.progressPercent / 100f, "${book.progressPercent}%", track = 150f, gap = 14f, size = 20f, color = wp.colors.text3)
                    }
                }
            }
            if (reading.isNotEmpty()) above = true
        }
        "upnext" -> {
            if (home.upNext.isNotEmpty()) TvRail(if (above) 50.dp else 0.dp, stringResource(Res.string.library_up_next)) {
                items(home.upNext, key = { it.id }) { book ->
                    WpCover(book.title, dimensions = DpSize(220.dp, 330.dp), radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                }
            }
            if (home.upNext.isNotEmpty()) above = true
        }
        "recent" -> {
            val rest = if (search) home.books else fromLibrary(home)
            if (rest.isNotEmpty()) TvRail(if (above) 50.dp else 0.dp, if (search) stringResource(Res.string.library_home_results) else stringResource(Res.string.library_recently_added)) {
                itemsIndexed(rest, key = { _, it -> it.id }) { index, book ->
                    WpCover(book.title, if (index == 0 && !hero) Modifier.focusRequester(first) else Modifier, dimensions = DpSize(220.dp, 330.dp),
                        radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                }
            }
            if (rest.isNotEmpty()) above = true
        }
        // One of the reader's shelves (#135), to browse; it's changed on the reader's own devices.
        in mine.map { "mine:" + it.id } -> mine.first { "mine:" + it.id == row }.takeIf { it.books.isNotEmpty() }?.let { s ->
            TvRail(if (above) 50.dp else 0.dp, s.name) {
                items(s.books, key = { it.id }) { book ->
                    WpCover(book.title, dimensions = DpSize(220.dp, 330.dp), radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                }
            }
            above = true
        }
        // A curated row the server sent today (#99): a rail of covers, like Up next, with why it's there.
        else -> shelfFor(home, row)?.takeIf { !search }?.let { shelf ->
            TvRail(if (above) 50.dp else 0.dp, shelf.title, shelf.why, shelf.accent) {
                items(shelf.books, key = { it.id }) { book ->
                    Column(Modifier.width(220.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpCover(book.title, dimensions = DpSize(220.dp, 330.dp), radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
                        // What reading on to it skips (#136).
                        book.note?.let { WpText(it, 20f, wp.colors.text3, maxLines = 3, lineHeight = 1.3f) }
                    }
                }
            }
            above = true
        }
    }
    if (!search) PluginSlot(model, "home", modifier = Modifier.padding(horizontal = s.spaceMarginX.dp, vertical = 40.dp).width(880.dp))
}

/** A labelled row of covers on TV. */
@Composable
private fun TvRail(top: androidx.compose.ui.unit.Dp, label: String, why: String? = null, accent: String? = null,
                   content: androidx.compose.foundation.lazy.LazyListScope.() -> Unit) {
    val s = wp.sizes
    Column(Modifier.padding(top = top), verticalArrangement = Arrangement.spacedBy(22.dp)) {
        Column(Modifier.padding(horizontal = s.spaceMarginX.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            RowLabel(label)
            why?.let { RowNote(it, accent) }
        }
        LazyRow(contentPadding = PaddingValues(horizontal = s.spaceMarginX.dp, vertical = 16.dp), horizontalArrangement = Arrangement.spacedBy(30.dp), content = content)
    }
}

@Composable
private fun TvHero(model: AppModel, home: DisplayHome, book: DisplayBook, focus: FocusRequester) {
    val c = wp.colors
    Box(Modifier.fillMaxWidth().heightIn(min = 706.dp)) {
        WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = 170.dp, end = 210.dp).bookMotion(model, book.id), dimensions = DpSize(380.dp, 540.dp),
            radius = 10.dp, lifted = true)
        { CoverArt(model, book.id) }
        // A long title steps down and wraps to two lines rather than losing its end; the block rises to keep the buttons in view.
        val long = book.title.length > 16
        val titleSize = when { !long -> 132f; book.title.length <= 28 -> 100f; else -> 84f }
        Column(Modifier.padding(start = 90.dp, top = if (long) 150.dp else if (home.passage == null) 246.dp else 190.dp).width(1100.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpText(book.title, titleSize, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, book = true, maxLines = 2,
                    lineHeight = 1.02f, letterSpacing = if (long) -1.5f else -2f)
                book.author?.let { WpText(it, 34f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
            }
            positionCaption(book)?.let { WpProgressLine(book.progressPercent / 100f, it) }
            home.passage?.let { PassageQuote(it.text, passageSource(it.chapter)) }
            Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                WpButton(readLabel(model, book), { model.open(Route.Reader(book.id, book.title)) }, Modifier.focusRequester(focus), icon = wayIcon(model, book), lifted = true)
                SecondButton(model, book, compact = false)
            }
        }
    }
}
