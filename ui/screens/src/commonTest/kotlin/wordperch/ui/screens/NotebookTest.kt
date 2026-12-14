package wordperch.ui.screens

import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.BlockDescriptor
import wordperch.client.DisplayNote
import wordperch.client.MemoryStore
import wordperch.ui.screens.notebook.NoteIndex
import wordperch.ui.screens.notebook.NoteKind
import wordperch.ui.screens.notebook.NotePins
import wordperch.ui.screens.notebook.SavedStudy
import wordperch.ui.screens.notebook.category
import wordperch.ui.screens.notebook.location
import wordperch.ui.screens.notebook.recentStudy
import wordperch.ui.screens.notebook.paragraphAt
import wordperch.ui.screens.notebook.recallPrompt
import wordperch.ui.screens.reader.paragraphs
import wordperch.ui.screens.settings.Appearance
import wordperch.ui.screens.settings.NoteOrder
import wordperch.ui.screens.settings.Personalization
import wordperch.ui.screens.study.AnswerBlock
import wordperch.ui.screens.study.Sources
import wordperch.ui.screens.study.answerLayout
import kotlin.test.*

class NotebookTest {
    @Test
    fun draggingATabInsertsItWithoutMovingHiddenDestinations() {
        val style = Appearance()
        val moved = style.moveTab(true, 0, 3, chats = true)
        assertEquals(listOf("library", "chats", "series", "authors", "notebook", "home"), moved.order)
        assertEquals(style.destinations(true, true).map { it.id }, moved.moveTab(true, 3, -3, true).destinations(true, true).map { it.id })
        assertEquals(style, style.moveTab(false, 1, 0))
        assertEquals(style, style.moveTab(true, 0, 4, true))
    }

    private val a = DisplayNote("a", "Chapter 10", "The Keeper", "Chapter 10", "Where is Iris? #light", 20, "note", "The storm came.", "1")
    private val b = DisplayNote("b", "Chapter 2", "The Keeper", "Chapter 2", "A storm again #lightning", 22, "note", "Morning.", "1")
    private val c = a.copy(id = "c", bookId = "2", body = "Map #light", quote = null, createdAt = 23)
    private val d = b.copy(id = "d", bookId = "3", body = "", quote = "A storm again", kind = "highlight")
    private val index = NoteIndex(listOf(a, b, c, d))

    @Test fun homeOffersEachSavedStudyKindOnceAndChecksTheOriginalRevisionOnOpen() {
        val newest = a.copy(body = "A storm.\n\n#explanation", revision = 3, href = "a.xhtml#5")
        val older = newest.copy(id = "b")
        val recap = newest.copy(id = "c", body = "It rained.\n\n#recap")
        val notes = listOf(newest.copy(bookId = "2", id = "d"), newest, older, recap)
        val targets = recentStudy(notes, "1")
        assertEquals(listOf(SavedStudy.Explanation, SavedStudy.Recap), targets.map { it.study })
        val target = targets.first()
        assertEquals(newest, target.resolve(notes.reversed()))
        for (other in listOf(older, newest.copy(bookId = "2"), newest.copy(revision = 4), newest.copy(href = null),
            newest.copy(kind = "highlight"), newest.copy(quote = null), newest.copy(body = "A storm."))) {
            assertNull(target.resolve(listOf(other)))
        }
        assertTrue(recentStudy(listOf(newest.copy(revision = null), a, b, c, d), "1").isEmpty())
    }

    @Test fun savedCopiesUseExactPlacedPassagesInBothDirectionsAndNeverRepeatAsSuggestions() {
        val source = a.copy(href = "a.xhtml#0", revision = 1, kind = "highlight", body = "", quote = "Hi.")
        val first = source.copy(id = "one", kind = "note", body = "Hello.\n\n#explanation")
        val second = first.copy(id = "two", body = "Greeting.\n\n#explanation", createdAt = 30)
        val recap = first.copy(id = "recap", body = "They met.\n\n#recap", createdAt = 40)
        val others = listOf(first.copy(href = "a.xhtml#1"), first.copy(href = "b.xhtml#0"),
            first.copy(quote = "Hi!"), first.copy(bookId = "other"), first.copy(href = null),
            first.copy(revision = null), first.copy(kind = "study")).mapIndexed { i, n -> n.copy(id = "x$i") }
        val notes = NoteIndex(others + listOf(first, second, source, recap))
        assertEquals(listOf(recap, second, first), notes.onPassage(source))
        assertEquals(listOf(recap, second, source), notes.onPassage(first))
        assertTrue(notes.related(first).none { it.first in notes.onPassage(first) })
        for (bad in listOf("a.xhtml", "#0", "a.xhtml#-5", "a.xhtml#x")) {
            val badSource = source.copy(href = bad)
            assertTrue(NoteIndex(listOf(badSource, first.copy(href = bad))).onPassage(badSource).isEmpty())
        }
    }

    @Test fun reservedMarkersAreSearchableButAreNotTopics() {
        val saved = a.copy(quote = null, body = "Hello.\n\n#explanation")
        val unrelated = b.copy(quote = null, body = "Rain.\n\n#explanation")
        val notes = NoteIndex(listOf(saved, unrelated, unrelated.copy(id = "c", bookId = "2")))
        assertTrue(notes.related(saved).isEmpty())
        assertEquals(3, notes.filter("#explanation", null, "all", emptySet(), NoteOrder.RECENT).size)
    }

    @Test fun exactTagAndFullTextSearchStayInsideTheBook() {
        assertEquals(listOf(a), index.filter("keeper STORM #light", "1", "all", emptySet(), NoteOrder.RECENT))
        assertEquals(listOf(b, a), index.filter("", "1", "all", emptySet(), NoteOrder.CHAPTER))
        assertEquals(listOf(c), index.filter("", null, "pinned", setOf("c"), NoteOrder.RECENT))
        assertEquals(NoteKind.QUESTION, a.category)
        assertEquals(NoteKind.HIGHLIGHT, d.category)
        assertEquals(listOf(a), index.filter("", null, "QUESTION", emptySet(), NoteOrder.BOOK))
    }

    @Test fun crossBookConnectionsRequireAnExplicitSharedTag() {
        val matches = index.related(a)
        assertEquals(c to "#light", matches.first())
        assertTrue(matches.any { it.first == b && "storm" in it.second })
        assertFalse(matches.any { it.first == d })
    }

    @Test fun savedParagraphUsesAbsoluteOffsetsAndHandlesWhitespace() {
        val text = "First\n\nSecond line\n\nLast"
        val lines = paragraphs(BlockDescriptor("b", "c", 0, 60, 60 + text.length, ""), text)
        assertEquals("First", paragraphAt(lines, -1)?.text)
        assertEquals("Second line", paragraphAt(lines, 66)?.text)
        assertEquals(67, paragraphAt(lines, 70)?.start)
        assertEquals("Last", paragraphAt(lines, 999)?.text)
        assertNull(paragraphAt(emptyList(), 0))
    }

    @Test fun reviewRevealsOnlySavedContent() {
        assertEquals("Where is Iris?" to a.quote, recallPrompt(a))
        val (prompt, source) = recallPrompt(d)
        assertTrue("_____" in prompt)
        assertEquals(d.quote, source)
    }

    @Test fun pinsAreIsolatedAndDeviceSettingsRoundTrip() {
        val store = MemoryStore()
        NotePins(store, "one").toggle("a")
        assertTrue("a" in NotePins(store, "one").ids)
        assertTrue(NotePins(store, "two").ids.isEmpty())
        val style = Appearance(labels = false, order = listOf("search", "home", "notebook", "library"), compactPlayer = true,
            compactNotes = true, noteOrder = NoteOrder.CHAPTER, start = "notebook")
        Personalization(store).apply(style)
        assertEquals(style, Personalization(store).value)
        assertEquals(listOf("home", "notebook", "library"), style.destinations(true).map { it.id })
        // An order saved before Chats keeps Chats just before Notes.
        assertEquals(listOf("home", "chats", "notebook", "library"), style.destinations(true, chats = true).map { it.id })
        val reordered = style.moveTab(true, 0, 1)
        assertEquals(listOf("notebook", "home", "library"), reordered.destinations(true).map { it.id })
        assertEquals(5, reordered.destinations(false).distinctBy { it.id }.size)
        assertEquals(reordered, reordered.moveTab(true, 0, -1))
        store.put("appearance.v1", "{bad")
        assertEquals(Appearance(), Personalization(store).value)
    }

    @Test fun searchLivesInTheLibraryAndChatsJoinsTheBarWhereTheReaderCanAsk() {
        assertEquals(listOf("home", "library", "notebook"), Appearance().destinations(true).map { it.id })
        assertEquals(listOf("home", "library", "chats", "notebook"), Appearance().destinations(true, chats = true).map { it.id })
        assertEquals("library", navTab("search"))
        assertEquals("chats", navTab("chats"))
    }

    @Test fun onlyKnownOpenUiComponentsReceiveGroundedData() {
        val source = AskMoment(1, "Storm", "The storm came", "chapter", 0, 14)
        val answer = AskAnswer("Where?", title = "Iris", moments = listOf(source), written = true)
        fun layout(lang: String) = answerLayout(answer.copy(openUi = lang))
        assertEquals(AnswerBlock.Trail, layout("root = Stack([Trail(), Summary()])").first())
        assertEquals(AnswerBlock.Recall, layout("root = Stack([Recall(), Summary(), Sources()])").first())
        val fallback = listOf(AnswerBlock.Summary, AnswerBlock.Sources)
        assertEquals(fallback, layout("root = Stack([Unknown(), Trail()])"))
        assertEquals(fallback, answerLayout(answer.copy(openUi = "root = Stack([Trail(), Summary()])", moments = emptyList())))
    }

    @Test
    fun aNoteAnchoredToAnotherEditionSaysSoInsteadOfItsChapter() = kotlinx.coroutines.test.runTest {
        wordperch.ui.screens.i18n.Words.load(wordperch.ui.screens.i18n.UiLocale("en"))
        assertEquals("Chapter 10", a.location)
        assertEquals("Anchored to another edition", a.copy(placement = "review", href = null).location)
        assertEquals("Chapter 10", a.copy(placement = "left").location, "a note kept without a place shows where it was")
    }
}
