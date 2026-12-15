package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import wordperch.ui.catalog.preview.Place.*

/** Small, deterministic actions keep scrubbing and live playback equivalent. The paired screen
 * carries personal writing. Only the fictional study prompt is shared on the review stage. */
internal fun notebookTour(display: Viewport): List<TourStep> = buildList {
    var chapter = ""
    val tv = display == Viewport.TV
    fun begin(title: String, caption: String, page: Place = BOOKS, setup: Conversation.() -> Unit = {}) {
        chapter = title
        add(TourStep(title, display, caption, { sampleAt(page).apply(setup) }))
    }
    fun step(caption: String, personal: Boolean = true, run: Conversation.(Journal) -> Unit) {
        val phone = personal && tv
        add(TourStep(chapter, display, caption, null, phone, 3750) {
            if (phone) link = PhoneLink.CONNECTED
            run(journey.journal)
            journey.privateTask = if (phone) journey.current?.takeIf { it.privateOnTv() } else null
        })
    }

    begin("Read and write", "Read the crossing", PAGE)
    step("Select a passage", false) { journey.selecting = true }
    step("Carry the passage into your journal") { newNote(fromReader = true) }
    step("Write beside the excerpt") {
        it.current.heading.setTextAndPlaceCursorAtEnd("The map is a clock")
        it.current.text.setTextAndPlaceCursorAtEnd("Mara counts hours where I expected her to see distance. Elin gave her a way to read time.")
    }
    step("Check the passage and links") { it.sources = true }
    step("Add a question to revisit") {
        it.sources = false
        it.current.parts.add(NoteBlock("Checklist").apply { text.setTextAndPlaceCursorAtEnd("Compare the map with Jory’s watch.") })
    }
    step("Browse this book without losing your page") {
        it.book = 0
        if (display.split && !tv) it.desk.navigator = true else it.panel = JournalPanel.INDEX
    }
    step("Choose the book and collapse the list") { it.openBook(0); openNote(it.current) }

    begin("Work with a voice editor", if (tv) "Think out loud and edit privately" else "Return to A promise kept") {
        if (tv) journey.journal.tvMode = "editor"
    }
    step("Choose voice editing or dictation") { it.tvMode = ""; openNote(it.first); it.desk.show(Margin.VOICE) }
    step("Talk while the page stays open") { it.desk.start(it.first) }
    step("Review the proposed link and question") { it.first.edit.stage = VoiceStage.PROPOSED }
    step("Interrupt and keep your wording") { it.first.edit.interrupt() }
    step("Keep the link and decline the tag") { it.first.edit.revise(); it.first.edit.topic = false }
    step("Apply one change and keep writing") {
        it.first.edit.apply(it.first, it.editorLink())
        it.first.text.setTextAndPlaceCursorAtEnd(NOTE + " I want to remember that distinction.")
    }
    step("Undo the link and keep your words") { it.first.edit.undo(it.first) }

    begin("Build a personal knowledge library", "Start with your journals")
    step("Find a heading inside a page") {
        it.search = true
        it.query.setTextAndPlaceCursorAtEnd("hour after the bell")
    }
    step("Compare the thought with another book") { openNote(it.first); it.suggestLink(it.science) }
    step("Link the two pages") { it.first.links.add(it.science) }
    step("Collect both without making copies") { it.collect(it.science) }
    step("Follow the link to A World of Tides") { openNote(it.science, linked = true) }
    step("See which notes link here") { it.sources = true }
    step("Return to Time and trust") {
        it.openCollection()
        if (!display.split || tv) returnToJournal()
    }

    begin("Create an intelligent document", "Compare a story with science", CHATS) { advanceAsk(AskTurn.COMPARE) }
    step("Build a study guide", false) { advanceAsk(AskTurn.GUIDE) }
    step("Keep the complete interactive guide") { askSave() }
    step("Open the saved comparison") { keepAsk(); phoneTab(BOOKS); openNote(it.current) }
    step("Inspect both passages") { it.sources = true }
    step("Make the question your own") {
        it.sources = false
        checkNotNull(it.current.guide).section = 1
        it.current.prompt.question.setTextAndPlaceCursorAtEnd("How would Mara know when the last safe crossing begins?")
    }
    step("Reveal the answer in the offline copy") {
        it.desk.offline = true
        checkNotNull(it.current.guide).revealed = true
    }
    step("Reopen the original conversation", false) {
        it.desk.offline = false
        newAsk()
        openSession(it.current.thread)
    }

    begin("Study and remember", "Choose a thought to practise")
    step("Make a question from your note") { openNote(it.first); it.desk.show(Margin.PRACTISE) }
    step(if (tv) "Show the sample card on TV" else "Try to recall before revealing", false) {
        it.review(this)
        if (tv) {
            // Leave the private editor on the phone. The shared sample contains no reader text.
            link = PhoneLink.OFF
            it.desk.card = publicPrompt()
            it.desk.sharedSample = true
        }
    }
    step("Reveal the answer", false) { it.revealed = true }
    step("Inspect the supporting line", false) { it.desk.excerpt = true }
    step("Ask for a hint", false) { it.desk.excerpt = false; it.desk.explaining = true }
    step("Come back to the same card", false) { it.desk.explaining = false }
    step("Finish at the original note") {
        it.desk.finished = true
        it.revealed = false
        it.desk.card = null
        back()
    }
}
