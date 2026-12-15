package wordperch.ui.catalog.preview

import androidx.compose.runtime.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.*
import kotlinx.coroutines.delay
import wordperch.ui.catalog.preview.Place.*

internal enum class TourMode { SHOWCASE, SINGLE, SEARCH, ASK, NOTEBOOK, CATALOG }

/** Each chapter starts with a reproducible sample. Within a chapter we use the same state
 * changes as a reader. Seeking replays only that chapter and never needs a live account. */
internal class TourStep(
    val chapter: String, val frame: Viewport, val caption: String,
    val start: (() -> Conversation)?, val phone: Boolean = false,
    val duration: Int = 3400, val carry: Boolean = false, val action: Conversation.() -> Unit = {}
)

private class Script(val fixed: Viewport?) {
    val steps = mutableListOf<TourStep>()
    private lateinit var chapter: String
    private lateinit var frame: Viewport

    fun begin(name: String, device: Viewport, caption: String, carry: Boolean = false, start: () -> Conversation) {
        chapter = name
        frame = fixed ?: device
        steps += TourStep(chapter, frame, caption, start, carry = carry)
    }

    fun step(caption: String, phone: Boolean = false, duration: Int = 3400, action: Conversation.() -> Unit) {
        steps += TourStep(chapter, frame, caption, null, phone, duration, action = action)
    }

    fun searchStory() {
        begin("Find a book from memory", Viewport.PHONE, "Start on Home") { sampleAt(HOME) }
        val quick = frame.web
        step("Open Search") { journey.search(quick = quick) }
        step("Describe it by voice") { journey.catalogSearch.voice = true }
        step("See why The Last Light matches") {
            journey.catalogSearch.apply { voice = false; type(voiceSample); submit() }
        }
        step("Open The Last Light") { journey.catalogSearch.open(this, lookup(journey, voiceSample).first()) }
        step("Return to the same match") { back() }
        if (frame != Viewport.TV) {
            step("Repeat or remove a recent search") { journey.catalogSearch.type("") }
        }
        step("Try a misspelling") { journey.catalogSearch.type("nroth line") }
        step("Accept the correction") { journey.catalogSearch.type("north line") }
        step("Narrow to books") { journey.catalogSearch.scope = ResultKind.BOOK }
        step("Inspect Signal Fire") {
            journey.catalogSearch.open(this, lookup(journey, "north line").first { it.name == "Signal Fire" })
        }
        step("Keep the filter and your place") { back() }
        step("Return to Home") { back() }

        begin("Quick lookup", Viewport.WEB, "Find something from Library") { sampleAt(LIBRARY) }
        val desktop = frame.web
        step("See matches as you type") {
            journey.search(quick = desktop)
            journey.catalogSearch.apply { editing = true; type("nor") }
        }
        step("Browse every match") { journey.catalogSearch.apply { type("north"); submit() } }
        step("Choose the audiobook") {
            journey.catalogSearch.open(this, lookup(journey, "north").first { it.kind == ResultKind.AUDIOBOOK })
        }
        step("Return to all formats") { back() }
        step("Find a character you have met") { journey.catalogSearch.type("Jory") }
        step("Meet Jory") {
            journey.catalogSearch.open(this, lookup(journey, "Jory").first { it.kind == ResultKind.PERSON })
        }
        step("Back to the character and passage") { back() }
        step("Look up the passage") {
            journey.catalogSearch.open(this, lookup(journey, "Jory").first { it.kind == ResultKind.PASSAGE })
        }
        step("Return without losing your spot") { back() }
        if (frame != Viewport.TV) {
            step("Include notes on this device") { journey.catalogSearch.options = true }
            step("Find your note about trust") {
                journey.catalogSearch.apply { options = false; includeNotes = true; type("trust") }
            }
            step("Open the original note") {
                journey.catalogSearch.open(this, lookup(journey, "trust", notes = true).first { it.kind == ResultKind.NOTE })
            }
            step("Back to search") { back() }
        }
        step("Return to Library") { back() }
        if (fixed == null || fixed == Viewport.TV) {
            begin("Search from the couch", Viewport.TV, "Start with the remote") { sampleAt(FIND) }
            step("One letter is enough") { journey.catalogSearch.type("n") }
            step("Type from a phone") { journey.catalogSearch.type(""); phoneSearch() }
            step("Review before sharing", phone = true) {
                journey.catalogSearch.phoneInput.setTextAndPlaceCursorAtEnd("What comes after Signal Fire?")
            }
            step("See the next book on TV") { sendPhoneSearch() }
        }
    }

    fun story() {
        begin("Start a book", Viewport.PHONE, "Choose The River Gate") { sampleAt(HOME) }
        step("Look inside the book") { visit(DETAIL) }
        step("Meet the author") { visit(AUTHOR) }
        step("Return to The River Gate") { back() }
        step("Meet Mara") { study.show(StudyPage.BIO, 0) }
        step("Back to the book details") { back() }
        step("Discover the story so far") { journey.detailSection = 2 }
        step("Check the source") { study.show(StudyPage.PASSAGE, 0) }
        step("Find The crossing") { study.close(); journey.detailSection = 1 }
        step("Open chapter seven") { visit(PAGE) }
        step("Open the mode menu") { journey.choosingMode = true }
        step("Switch to Focus") { visit(FOCUS) }
        step("Adjust the pace") { journey.adjustingSpeed = true }
        step("Read at 400 WPM", duration = 3100) {
            journey.adjustingSpeed = false
            journey.wordsPerMinute = 400
            journey.playing = true
        }
        step("Pause on the current word") { journey.playing = false }

        begin("Listen along", Viewport.LANDSCAPE, "Resume at the same line", carry = true) {
            sampleAt(FOCUS).apply { journey.beat = 18; journey.wordsPerMinute = 400 }
        }
        step("Change reading mode") { journey.choosingMode = true }
        step("Choose Listen") { visit(LISTEN) }
        step("Follow the narration") { visit(ALONG); journey.playing = true }
        step("Pause and adjust the text") { visit(DISPLAY) }
        step("Increase the type size") { journey.choose("font", 1); back() }

        begin("Meet the cast", Viewport.TABLET, "Before reading · the author") {
            sampleAt(DETAIL).apply { journey.startFresh() }
        }
        step("After chapter 2 · Mara and Elin") {
            journey.show(PAGE)
            journey.chapter = 3
            journey.show(DETAIL)
            journey.revealCast = true
        }
        step("What we know about Mara") { study.show(StudyPage.BIO, 0) }
        step("After chapter 6 · Jory joins the cast") {
            back()
            journey.chapter = 7
            journey.revealCast = true
        }
        step("Revisit Mara’s story") { study.show(StudyPage.BIO, 0) }

        begin("Browse an author", Viewport.TV, "Mae Linden · 58 books") { sampleAt(AUTHOR) }
        step("Browse all 58 books") { journey.authorVisit?.open("Books") }
        step("Find a series") { journey.authorVisit?.query?.setTextAndPlaceCursorAtEnd("North Line") }
        step("Follow the reading order") { openSeries("The North Line") }
        step("Look inside Northbound") {
            inspectVolume(northLine.first())
        }
        step("Back to the same series") { back() }

        begin("Find your next book", Viewport.TV, "Browse the library") { sampleAt(FIND) }
        step("Search for North") { journey.catalogSearch.type("north") }
        step("Choose The North Line") {
            val results = searchCatalog("north")
            journey.catalogSearch.open(this, results.first { it.kind == ResultKind.SERIES })
        }
        step("See what follows Signal Fire") { inspectVolume(northLine[3]) }
        step("Return to book three") { back() }
        step("Finish Signal Fire") { journey.seriesVisit!!.complete(journey, northLine[2]) }
        step("Start Cold Iron") { journey.book = northLine[3]; visit(PAGE) }

        searchStory()

        begin("Explore the story", Viewport.SMALL, "Return to the page") { sampleAt(PAGE).apply { journey.beat = 24 } }
        step("Open X-Ray") { visit(XRAY) }
        step("Meet Mara") { study.show(StudyPage.BIO) }
        step("Follow the family link") { study.chooseBond(true) }
        step("See the evidence") { study.laterEvidence = true }
        step("Trace Mara’s timeline") { study.show(StudyPage.LIFE) }
        step("Read the cited passage") { study.show(StudyPage.PASSAGE, 2) }

        begin("Ask from a passage", Viewport.PAD, "Read the passage") {
            sampleAt(PAGE).apply { walk.next(this) }
        }
        for (label in ReadingWalk().labels.drop(1)) step(label) { walk.next(this) }

        begin("Chat and voice", Viewport.ANDROID, "Reopen the conversation") { Conversation(Scene.CHAT) }
        if (frame != Viewport.TV) {
            step("Open the model pill") { panel = Panel.MODEL }
            step("Choose Opus") { model = 1; panel = null }
            step("Check the source") { panel = Panel.SOURCE }
            step("Return to the answer") { panel = null }
        }
        val tv = frame == Viewport.TV
        step("Start a voice session") { talk(); if (tv) forDisplay() }
        step("Hear the answer") { speaking = true }
        step("Continue in text") { back() }

        begin("Catch me up", Viewport.TV, "Start the story recap") { Conversation(Scene.RECAP) }
        step("A promise kept") { study.show(StudyPage.MOMENTS, 1) }
        if (frame == Viewport.TV) {
            step("Pair a phone") { link = PhoneLink.CONNECTED }
            step("Use the phone remote", phone = true) { }
            step("Read privately on the phone", phone = true) { study.privatePassage = 1 }
            step("Return to the TV") { study.privatePassage = null }
        } else {
            step("Check the cited line") { study.show(StudyPage.PASSAGE, 1) }
            step("Back to the recap") { study.back() }
        }
        step("The handoff") { study.show(StudyPage.MOMENTS, 2) }
        step("Review the short recap") { study.show(StudyPage.RECAP) }

        begin("Practice", Viewport.TABLET, "Try a quick quiz") { Conversation(Scene.QUIZ) }
        step("Try the ferry bell") { study.answer(0) }
        step("Ask for a hint") { study.show(StudyPage.HELP) }
        step("Switch to the voice coach") { study.voice = true }
        step("Try the tide lines") { study.voice = false; study.back(); study.answer(1) }
        step("Identify the speaker") { study.next() }
        step("Choose Elin") { study.answer(2) }
        step("Find the clue") { study.next() }
        step("Check the detail") { study.answer(0) }
        step("Review your results") { study.next() }
        step("Revisit the missed question") { study.show(StudyPage.REVIEW) }

        begin("Brainstorm", Viewport.SLATE, "Ask who Mara trusts") { sampleAt(IDEAS) }
        step("Focus on Elin") { lab.go(KINSHIP, "Who was her mother?") }
        step("Build a timeline") { lab.go(THREADLINE, "Show me how this unfolded.") }
        step("Explore an alternate ending") { lab.go(FORK, "What if Jory had left?") }
        step("Compare two books") { lab.go(CONTRAST, "Where else have I read about tides?") }
        step("Save the discovery", phone = frame == Viewport.TV) { lab.proposeSave(); lab.paired = true }
        step("Return to the comparison") { lab.save() }

        begin("Write a note", Viewport.MINI, "Open the notebook") { sampleAt(BOOKS) }
        val companion = frame == Viewport.TV
        step("Edit a reading note", phone = companion) {
            visit(EDITOR)
            if (companion) link = PhoneLink.CONNECTED
        }
        step("Compare suggested wording", phone = companion) { visit(PROPOSE) }
        step("Keep the original", phone = companion) { visit(EDITOR) }
        step("Insert a block", phone = companion) { visit(BLOCK) }
        step("Add a checklist", phone = companion) { journey.blocks.add(NoteBlock("Checklist")); visit(EDITOR) }

        begin("First read", Viewport.WEB, "Start with covers alone") { sampleAt(FRESH) }
        step("Look inside The Last Light") { journey.book = 1; visit(DETAIL) }
        step("Read the opening passage") { visit(PAGE) }
        step("Return to the last book you read") { back() }

        begin("Library and audio", Viewport.WEB, "Browse the library") { sampleAt(LIBRARY) }
        step("Open Library options") { journey.libraryTools = true }
        step("Choose audiobooks") { journey.choose("library", 1); journey.libraryTools = false }
        step("Open the audiobook") { visit(AUDIO) }
        step("Browse the chapters") { journey.detailSection = 1 }
        step("Preview playback") { journey.listening = true }
        step("Check narration settings") { visit(SOUND) }
        step("Set a sleep timer") { visit(TIMER) }

        begin("Personal settings", Viewport.COMPACT, "Open the profile menu") { sampleAt(PROFILE) }
        step("Go to Settings") { visit(SETTINGS) }
        step("Choose reading preferences") { visit(READING_PREFS) }
        step("Review spoiler limits") { visit(SPOILERS) }
        step("Manage AI accounts") { visit(ACCOUNTS) }
        step("Preview sign-in", phone = companion) { visit(CONNECT); if (companion) link = PhoneLink.CONNECTED }

        begin("Administration", Viewport.LARGE, "Start in Settings") { sampleAt(SETTINGS) }
        step("Open Administration", phone = companion) { visit(ADMIN); if (companion) link = PhoneLink.CONNECTED }
        step("Check reader access", phone = companion) { visit(READERS) }
        step("Review Intelligence policy", phone = companion) { visit(AI_POLICY) }
        step("Return home") { link = PhoneLink.OFF; journey.privateTask = null; visit(HOME) }
    }
}


internal fun tourSteps(mode: TourMode, display: Viewport): List<TourStep> {
    if (mode == TourMode.NOTEBOOK) return notebookTour(display)
    if (mode == TourMode.ASK) return askTour(display)
    if (mode == TourMode.SEARCH) return Script(display).apply { searchStory() }.steps
    if (mode != TourMode.CATALOG) return Script(display.takeIf { mode == TourMode.SINGLE }).apply { story() }.steps
    return buildList {
        Place.entries.forEach { place ->
            add(TourStep(place.shelf.label, display, place.label, { sampleAt(place) }))
        }
        Scene.entries.forEach { scene ->
            val compatible = when {
                scene.supports(display) -> display
                scene.supports(Viewport.PHONE) -> Viewport.PHONE
                else -> Viewport.TV
            }
            val section = if (scene.ordinal < Scene.ASK.ordinal) "Story & characters" else "Chat & voice"
            add(TourStep(section, compatible, scene.title, { Conversation(scene).startScene(compatible, scene) }))
        }
    }
}

/** Shared player for the Wasm and desktop hosts. A manual example is independent of playback. */
internal class ReviewTour {
    var mode by mutableStateOf(TourMode.SHOWCASE)
        private set
    var base by mutableStateOf(Viewport.PHONE)
        private set
    var steps by mutableStateOf<List<TourStep>>(emptyList())
        private set
    var index by mutableIntStateOf(-1)
        private set
    var playing by mutableStateOf(false)
        private set
    var speed by mutableFloatStateOf(1f)
    var finished by mutableStateOf(false)
        private set
    var current by mutableStateOf<Conversation?>(null)
        private set
    val step get() = steps.getOrNull(index)
    val active get() = current != null
    private var interrupted = false
    private var resumeReading = false

    fun start(mode: TourMode, frame: Viewport, at: Int = 0, play: Boolean = true) {
        this.mode = mode
        base = frame
        steps = tourSteps(mode, frame)
        seek(at, play)
    }

    fun stop() {
        pause()
        index = -1
        current = null
        finished = false
    }

    fun pause(interacting: Boolean = false) {
        val c = current ?: return
        if (playing) {
            resumeReading = c.journey.playing
            if (!interacting) c.journey.playing = false
        }
        if (interacting) interrupted = true
        playing = false
    }

    fun toggle(frame: Viewport) {
        when {
            !active -> start(mode, frame)
            finished -> seek(0, true)
            playing -> pause()
            else -> {
                if (interrupted) seek(index, true)
                else {
                    if (resumeReading) current?.journey?.playing = true
                    playing = true
                }
            }
        }
    }

    fun seek(target: Int, play: Boolean = false) {
        if (steps.isEmpty()) return
        val next = target.coerceIn(steps.indices)
        val to = steps[next]
        val advancing = !interrupted && current != null && next == index + 1 && play && playing
        val c = if (advancing && (to.start == null || to.carry)) {
            checkNotNull(current).apply(to.action)
        } else {
            val first = (next downTo 0).first { steps[it].start != null }
            checkNotNull(steps[first].start).invoke().apply {
                for (i in first..next) steps[i].action(this)
            }
        }
        current = c
        index = next
        interrupted = false
        finished = false
        resumeReading = false
        playing = true
        if (!play) pause()
    }

    fun advance() {
        if (!playing) return
        if (index < steps.lastIndex) seek(index + 1, true)
        else { pause(); finished = true }
    }

    fun chapterStart(direction: Int): Int {
        val chapters = steps.indices.filter { it == 0 || steps[it].chapter != steps[it - 1].chapter }
        return if (direction < 0) chapters.lastOrNull { it < index } ?: 0
            else chapters.firstOrNull { it > index } ?: steps.lastIndex
    }
}

@Composable
internal fun TourClock(tour: ReviewTour) {
    LaunchedEffect(tour.current, tour.index, tour.playing, tour.speed) {
        if (!tour.playing) return@LaunchedEffect
        val step = tour.step ?: return@LaunchedEffect
        withFrameNanos { }
        delay((step.duration / tour.speed).toLong())
        tour.advance()
    }
}

internal fun Modifier.pauseTour(tour: ReviewTour) = onPreviewKeyEvent {
    tour.pause(interacting = true)
    false
}.pointerInput(tour) {
    awaitPointerEventScope {
        while (true) {
            val type = awaitPointerEvent(PointerEventPass.Initial).type
            if (type == PointerEventType.Press || type == PointerEventType.Scroll) tour.pause(interacting = true)
        }
    }
}
