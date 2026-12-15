package wordperch.ui.catalog.preview

import wordperch.ui.catalog.preview.AskTurn.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd

/** The fixed display is the reader's destination. The fourth chapter follows one shared thread. */
internal fun askTour(display: Viewport): List<TourStep> = buildList {
    var chapter = ""
    fun begin(title: String, caption: String, books: AskBooks = AskBooks.current) {
        chapter = title
        add(TourStep(title, display, caption, { sampleAt(Place.CHATS).apply { chooseBooks(books) } }))
    }
    fun step(label: String, frame: Viewport = display, private: Boolean = false, ms: Int = 3200,
             run: Conversation.() -> Unit) {
        val phone = private && frame == Viewport.TV
        add(TourStep(chapter, frame, label, null, phone, ms) {
            if (phone) link = PhoneLink.CONNECTED
            run()
        })
    }
    begin("Returning reader", "Ask after three weeks away")
    step("Catch up through your place") { advanceAsk(RETURN) }
    step("Follow the next story beat") { advanceAsk(WATCH) }
    step("See where you left off") { advanceAsk(HAND) }
    step("Resume at the crossing") { resumeFromAsk() }

    begin("Curious reader", "Start with the current book")
    step("Ask about Jory") { advanceAsk(WHY) }
    step("Check the passage") { panel = Panel.SOURCE }
    step("Return to the same answer", ms=1800) { back() }
    step("Explore the relationship") { advanceAsk(BOND) }
    step("Select Elin") { askThread.event=0 }
    step("Trace the story") { advanceAsk(TIME) }
    step("Focus on the promise") { askThread.event=1 }
    step("Explore a hypothetical branch") { advanceAsk(WHAT_IF); askThread.event=2 }
    step("Back to the story") { back() }
    step("Return to the book") { resumeFromAsk() }

    begin("Study session", "Start an empty chat", AskBooks())
    step("Choose books") { pickBooks() }
    step("Ask across your library") { chooseBooks(AskBooks.all) }
    step("Find a shared theme") { advanceAsk(DISCOVER) }
    step("Inspect a second source") { askThread.event = 1 }
    step("Compare the two passages") { advanceAsk(COMPARE); askThread.event=0 }
    step("Read the second source") { askThread.event=1 }
    step("Try a question") { advanceAsk(QUIZ) }
    step("Get a hint") { askThread.choice=0 }
    step("Try again") { askThread.choice=1 }
    step("Turn the answer into a guide") { advanceAsk(GUIDE) }
    step("Review before saving", private=true) { askSave() }
    step("Save the guide") { keepAsk() }
    step("Find it in Notebook", private=true) { phoneTab(Place.BOOKS) }
    step("Reopen the linked conversation") { newAsk(); openSession(ask.notes.last().thread) }

    begin("Living room", "Take a question to the TV")
    step("Choose Use phone", Viewport.TV) { link=PhoneLink.INVITED }
    step("Review what gets shared", Viewport.TV, private=true) { link=PhoneLink.INVITED }
    step("Preview the question privately", Viewport.TV, private=true) {
        phoneDraft.setTextAndPlaceCursorAtEnd(WHY.prompt)
        previewTvQuestion()
    }
    step("Start voice explicitly", Viewport.TV) { askVoice() }
    step("Hear an answer", Viewport.TV) { speaking=true }
    step("Check the passage privately", Viewport.TV, private=true) { ask.pairedSource=true }
    step("Choose whether to save", Viewport.TV) { ask.pairedSource=false; ask.showVoiceEnd=true }
    step("Keep the conversation", Viewport.TV) { finishAskVoice(true) }
    step("Continue on iPad", Viewport.TABLET) { link=PhoneLink.OFF; advanceAsk(BOND) }
    step("Follow the same timeline") { advanceAsk(TIME) }

    begin("Everyday questions", "Start without a book", AskBooks())
    step("Choose the reading context", private=true) { pickBooks() }
    step("Ask a general question", private=true) { chooseBooks(AskBooks()); draft=FREE.prompt }
    step("Get a simple answer") { send() }
    step("Pick a model",private=true) { panel=Panel.MODEL }
    step("Attach a passage",private=true) { model=1; panel=Panel.ADD }
    step("Choose a passage",private=true) { pickBooks(BookPicker.PASSAGES) }
    step("Draft a follow-up",private=true) { attachClip("$BOOK · Ch. 7"); draft=WAIT.prompt }
    step("Check progress or stop") { ask.retrySample=true; send() }
    step("Keep the question after a failure") { advanceAsk(OFFLINE) }
    step("Retry in place") { retryAsk() }
    step("Review recent chats",private=true) { panel=Panel.HISTORY }
    step("Return to the answer") { panel=null; openSession(journey.recentThread) }
}
