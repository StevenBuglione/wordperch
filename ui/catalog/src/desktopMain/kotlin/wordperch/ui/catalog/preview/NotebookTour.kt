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

    begin("Write a complete document", "Start a page in Notebook")
    step("Start with a blank page") { newNote(loose = true) }
    step("Write your opening and add a book passage") {
        val p=it.current
        p.heading.setTextAndPlaceCursorAtEnd("The map is a clock")
        p.text.setTextAndPlaceCursorAtEnd("I expected a route. Elin gave Mara a way to read time.")
        p.styleText("Italic")
        p.insert(NoteBlock("Passage").apply { citation=it.second })
    }
    step("Organize the thought into sections") {
        val p=it.current
        p.insert(blockOf("Heading","A different measure"))
        p.insert(blockOf("Paragraph","The marks on the map count the hours left before the crossing."))
        p.insert(NoteBlock("Link to note",it.first))
        p.links.add(it.first)
    }
    step("Check the passage and links") { it.desk.passage=it.second;it.sources=true }
    step("Add a question to revisit") {
        it.sources=false
        it.current.insert(blockOf("Checklist","Compare the map with Jory’s watch."))
    }
    step("Build an evidence table") {
        val p=it.current
        p.insert(blockOf("Heading","What gives time its value?"))
        p.insert(blockOf("Table","Observation").apply {
            val grid = checkNotNull(table)
            val cells = grid.cells
            if (display.split && !tv) {
                grid.selected = cells[0][1]
                grid.addColumn()
                grid.target = null
                cells[0][2].setTextAndPlaceCursorAtEnd("Source")
                cells[1][2].setTextAndPlaceCursorAtEnd("Chapter six")
            }
            cells[0][1].setTextAndPlaceCursorAtEnd("Evidence")
            cells[1][0].setTextAndPlaceCursorAtEnd("A deadline")
            cells[1][1].setTextAndPlaceCursorAtEnd("The gate closes at high tide.")
        })
    }
    step("Move through the outline") { it.desk.navigator=false;it.desk.show(Margin.OUTLINE) }

    begin("Work with a voice editor", if (tv) "Think out loud and edit privately" else "Return to A promise kept") {
        if (tv) journey.journal.tvMode = "editor"
    }
    step("Choose voice editing or dictation") { it.tvMode = ""; openNote(it.first); it.desk.show(Margin.VOICE) }
    step("Talk while the page stays open") { it.desk.start(it.first) }
    step("Restructure a paragraph while writing") {
        it.first.edit.session.propose(it,"Make a section and add a question: The price of waiting")
        it.first.text.setTextAndPlaceCursorAtEnd(NOTE+" I want to remember that distinction.")
    }
    step("Interrupt and keep your wording") { it.first.edit.interrupt() }
    step("Change the instruction and review the link") {
        it.first.edit.session.propose(it,"Just link A map that tells time")
        it.first.edit.session.check=tv || !display.split || display.portraitTablet || display.h<700
    }
    step("Apply one change and keep writing") {
        it.first.edit.apply(it.first, it.editorLink())
        it.first.text.setTextAndPlaceCursorAtEnd(NOTE + " I want to remember that distinction.")
    }
    step("Undo just the link and keep your words") { it.first.edit.undo(it.first);it.first.edit.session.expanded=true }

    begin("Organize a research library", "Browse 246 notes across books")
    step("Find a heading inside a page") {
        it.search = true
        it.query.setTextAndPlaceCursorAtEnd("hour after the bell")
    }
    step("Save this search and compare two books") {
        it.shelves.saved["An hour after the bell"]=JournalView(it)
        openNote(it.first); it.suggestLink(it.science)
    }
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
    step("Add your own writing beside the guide") {
        keepAsk(); phoneTab(BOOKS); openNote(it.current)
        it.current.insert(blockOf("Paragraph","I want to compare a physical limit with a choice someone makes."))
    }
    step("Inspect both passages") { it.sources = true }
    step("Add a second interactive view to this page") {
        it.sources = false
        it.current.embed(listOf(it.first,it.second,it.science),"Timeline")
        checkNotNull(it.current.guide).section = 1
        it.current.prompt.question.setTextAndPlaceCursorAtEnd("How would Mara know when the last safe crossing begins?")
    }
    step("Explore the connections in the offline copy") {
        it.current.draft.jump(it.current.parts.last())
        it.current.parts.last().research?.apply {
            mode="Idea map"
            caption.setTextAndPlaceCursorAtEnd("Time as a promise")
            relations[1].setTextAndPlaceCursorAtEnd("Measured in hours")
            relations[2].setTextAndPlaceCursorAtEnd("Limited by the tide")
            connect(sources[1],sources[2],"Predicts the crossing")
        }
        it.desk.offline = true
        checkNotNull(it.current.guide).revealed = true
    }
    step("Reopen the original conversation", false) {
        it.desk.offline = false
        newAsk()
        openSession(it.current.thread)
    }

    begin("Study and remember", "Choose a thought to practise")
    step("Make a question from your note") {
        openNote(it.first)
        it.prepareCard("What did Jory choose to do?\nHe stayed past his watch without being asked.")
    }
    step(if (tv) "Show the sample card on TV" else "Try to recall before revealing", false) {
        it.startPractice(this,listOf(it.practice.keep(checkNotNull(it.practice.draft))))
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
    step(if (tv) "Return to the card" else "Check your review history", false) {
        it.desk.explaining = false
        if (!tv) { it.ratePractice(false); it.practice.historyOpen=true }
    }
    step("Finish at the original note") {
        it.desk.finished = true
        it.revealed = false
        it.desk.card = null
        back()
    }
}
