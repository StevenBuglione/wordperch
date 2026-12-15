package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import wordperch.ui.catalog.preview.Place.*

/** On a shared screen the editor, drafts and clippings travel to the companion. */
internal fun notebookTour(display: Viewport): List<TourStep> = buildList {
    var chapter = ""
    val tv = display == Viewport.TV
    fun begin(title: String, caption: String, page: Place = BOOKS) {
        chapter = title
        add(TourStep(title, display, caption, { sampleAt(page) }))
    }
    fun step(caption: String, personal: Boolean = true, run: Conversation.(Journal) -> Unit) {
        val phone = personal && tv
        add(TourStep(chapter, display, caption, null, phone, 3450) {
            if (phone) link = PhoneLink.CONNECTED
            run(journey.journal)
            journey.privateTask = if (phone) journey.current?.takeIf { it.privateOnTv() } else null
        })
    }
    fun Conversation.sources(n: Journal) {
        if (display.split && !tv) n.sources = true else n.panel = JournalPanel.SOURCES
    }

    begin("Write beside the book", "Open Notebook")
    step("Open the pinned note") {
        if (display.split && !tv) it.group = "Pinned"
        openNote(it.first)
    }
    step("Check the passage and links") { sources(it) }
    step("Follow a link to the map") { it.group = "All notes"; openNote(it.second, linked = true) }
    step("Insert a block") { it.panel = JournalPanel.INSERT }
    step("Add a checklist") { it.panel = null; it.current.parts.add(NoteBlock("Checklist")) }
    step("Focus on writing") { it.focus = true }

    begin("Review an edit", "Keep the original within reach")
    step("Compare wording") { openNote(it.first); visit(PROPOSE) }
    step("Apply wording only") { it.current.revise(it.current.proposal()); visit(EDITOR) }
    step("Undo the suggestion") { it.current.undo() }
    step("Find a connection across books") { it.panel = JournalPanel.ORGANIZE }
    step("Just link the notes") { it.selectedChanges.remove("Add the tag"); it.organize() }
    step("See the linked passage") { it.panel = null; sources(it) }

    begin("Find a passage", "Start with your collection")
    step("Search across books") { it.search = true; it.query.setTextAndPlaceCursorAtEnd("time") }
    step("Filter highlights") { it.reset(); visit(HIGHLIGHTS); it.color = "Blue"; it.panel = JournalPanel.FILTER }
    step("See matching passages") { it.panel = null }
    step("Choose a portable format") { visit(EXPORT) }
    step("Preview with your notes") { it.exportNotes = true; it.panel = JournalPanel.OUTPUT }

    begin("A guide from Ask", "Start in Ask", CHATS)
    step("Compare the two passages", false) { advanceAsk(AskTurn.COMPARE) }
    step("Build a study guide", false) { advanceAsk(AskTurn.GUIDE) }
    step("Check the draft before saving") { askSave() }
    step("File it in Notebook") { keepAsk(); phoneTab(BOOKS); it.group = "From Ask" }
    step("Add your own question") {
        openNote(it.current)
        it.current.parts.add(NoteBlock("Paragraph").apply {
            text.setTextAndPlaceCursorAtEnd("Could Mara predict the next crossing just by watching the Moon?")
        })
    }
    step("Check both sources") { sources(it) }
    step("Reopen the original conversation", false) { it.panel = null; newAsk(); openSession(it.current.thread) }

    begin("A quick review", "Review without sharing private notes")
    step("Preview a voice note", false) { if (tv) it.tvMode = "draft" else it.panel = JournalPanel.VOICE }
    step("Save the draft", false) { it.saveVoice() }
    step("Undo and review a card", false) { it.undoVoice(); visit(DUE) }
    step("Reveal the answer", false) { it.revealed = true }
    step("Try the second card", false) { it.revealed = false; it.card = 1 }
    step("Check your answer", false) { it.revealed = true }
    step("Finish the review", false) { it.revealed = false; journey.toggle("Finished") }
}
