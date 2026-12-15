package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd

@Composable
internal fun MoreTools(c: Conversation, p: Place, art: Boolean) {
    val j = c.journey
    when(p) {
        GENRE -> Shell(c,"Library","Browse by subject","Choose a genre or a tag from your shelves.",WpIcons.library) {
            j.cycleRow("genre","Genre","Fiction","Nature","History")
            j.switch("Saved only")
            val ids = recentBooks.filter { id ->
                val genre = sampleBooks[id].genre
                val matches = when (j.pick("genre")) {
                    1 -> genre in listOf("Natural history", "Travel")
                    2 -> genre == "Historical fiction"
                    else -> genre !in listOf("Natural history", "Travel", "Memoir")
                }
                matches && (!j.enabled("Saved only") || j.enabled("savedBook$id"))
            }
            if (ids.isNotEmpty()) BookRow(c, ids, true) else Prose("No saved books in this genre.")
            c.to(FIND,icon=WpIcons.search)
            c.to(REQUEST,"Can’t find a title?",WpIcons.plus)
        }
        REQUEST -> Shell(c,"Library","Suggest a title","Your librarian would see the title and author. No purchase or download.",WpIcons.bookOpen) {
            Field(j.libraryQuery,"Book title",icon=WpIcons.search)
            if (j.libraryQuery.text.isNotBlank()) j.confirm("Send suggestion",j.libraryQuery.text.toString(),"Suggestion saved")
            Action(WpIcons.x,"Cancel") { c.back() }
        }
        BOOK_MENU -> Shell(c,"Library",j.title,icon=WpIcons.bookOpen) {
            val saved = "savedBook" + j.book
            Item("Saved", "Keep in your library", WpIcons.bookmark, true, j.enabled(saved)) { j.toggle(saved) }
            c.to(BOOKMARKS,icon=WpIcons.bookmark)
            c.to(COPIES, "Formats and reading position", WpIcons.bookOpen)
            c.to(LOAN, "Household", WpIcons.share)
            c.to(SEND, icon=WpIcons.smartphone)
            c.to(SEARCH_BOOK,icon=WpIcons.search)
            c.to(PAGES,icon=WpIcons.bookOpen)
            c.to(COMIC,icon=WpIcons.eye)
            c.to(OFFLINE,icon=WpIcons.download)
            c.to(SPOILERS,icon=WpIcons.shieldCheck)
            c.to(FINISHED,icon=WpIcons.check)
        }
        PAGES, COMIC -> IllustratedPages(c,p == COMIC,art)
        SEARCH_BOOK -> Shell(c,"Find in book",BOOK,"Only chapters you’ve read are searched.",WpIcons.search) {
            Field(j.searchBook,"Find a word or phrase")
            val hits = moments.withIndex().filter { it.value.passage.contains(j.searchBook.text,true) }
            if(hits.isEmpty()) Prose("No matching passage. Try “key” or “map”.")
            hits.forEach { (i,m) -> Quote("Chapter "+m.chapter,m.passage) { c.study.show(StudyPage.PASSAGE,i) } }
            c.to(MENTIONS,"Find related ideas",WpIcons.sparkles,true)
        }
        BOOKMARKS -> Shell(c,"In this book","Your places",icon=WpIcons.bookmark) {
            j.switch("Bookmark","Chapter 7 · The crossing",true)
            if(j.enabled("Bookmark")) Item("Return to Chapter 7") { j.chapter=7;c.visit(PAGE) }
            Quote("Chapter 6   ·   Highlight", moments[1].passage) { c.study.show(StudyPage.PASSAGE,1) }
            c.to(EDITOR,"A promise kept",WpIcons.penLine)
            c.to(HIGHLIGHTS,"All highlights",WpIcons.highlighter)
        }
        FINISHED -> Shell(c,"Reading history","The last page","7 chapters   ·   3 hours 12 minutes",lead={ Jacket(j.book,if(small) 114 else 154) }) {
            j.switch("Mark as finished",j.title,true)
            c.to(DEBRIEF,"Remember what mattered",WpIcons.notebookPen)
            c.to(SCOPE,"Look back at the story",WpIcons.history)
            c.to(YEAR,"My year in books",WpIcons.star)
            c.to(HOME,"Choose another book",WpIcons.library)
        }
        DEBRIEF -> Shell(c,"Reflection","What stayed with you?",BOOK,WpIcons.notebookPen) {
            Field(j.reflection,"A thought to keep",5,WpIcons.penLine)
            if(j.reflection.text.isNotBlank()) {
                Action(WpIcons.check,"Keep in Notebook",true) { j.toggleOnce("reflect");c.visit(BOOKS) }
            }
            Item("Discuss the ending",icon=WpIcons.messageCircle) { c.discuss(Topic.KEY) }
            c.to(HOME,label="Skip for now")
        }
        REVISIONS -> Shell(c,"Notebook","Earlier drafts",j.noteTitle.text.toString(),WpIcons.history) {
            Quote("Today",j.note.text.toString())
            val old = j.previousNote ?: "Jory waited, even after his watch ended."
            Quote("Yesterday",old)
            Action(WpIcons.rotateCcw,"Restore earlier draft",true) {
                j.previousNote=j.note.text.toString()
                j.note.setTextAndPlaceCursorAtEnd(old)
            }
            c.to(CONFLICT,"Compare changes",WpIcons.penLine)
            c.to(EDITOR,"Continue writing",WpIcons.notebookPen)
        }
        SUGGESTIONS -> Shell(c,"Notebook","Review suggestions","Only changes you accept enter your note.",WpIcons.sparkles) {
            if(j.enabled("dismissEdits")) Action(WpIcons.rotateCcw,"Undo dismissal",true) { j.toggle("dismissEdits") }
            else {
                Quote("Agent draft   ·   Chapter 6","Waited beyond the end of his watch. A reason to trust him?")
                c.to(PROPOSE,"See the change in context",WpIcons.penLine,true)
                Action(WpIcons.x,"Dismiss") { j.toggle("dismissEdits") }
            }
            c.to(REVISIONS,icon=WpIcons.history)
        }
        OUTBOX -> Shell(c,"Notebook","Sync status","Local drafts remain available if a connection drops.",WpIcons.cloudOff) {
            Item(j.noteTitle.text.toString(),if(j.enabled("sent")) "In sync" else "Waiting for a connection",WpIcons.penLine,true) { c.visit(EDITOR) }
            if (!j.enabled("sent")) Action(WpIcons.refreshCw,"Retry sync") { j.toggle("sent") }
            c.to(CONFLICT,"Two versions need review",WpIcons.history)
        }
        QUOTE_CARD -> Shell(c,"Highlights","Share a passage","Only this quote and its attribution are included.",WpIcons.share) {
            Column(Modifier.glass(shape).padding(gap)) {
                if(art && !j.enabled("Text only")) Art(4,Modifier.fillMaxWidth().height(if(small) 118.dp else 180.dp).clip(shape))
                Prose(moments[1].passage,true)
                WpText("Mae Linden   ·   The River Gate",meta,gold)
            }
            j.switch("Text only",first=true)
            j.confirm("Prepare to share","Review the attribution. No private notes are included.","Preview ready")
        }
        SAVED_VIEW -> Shell(c,"Notebook","Saved study","The River Gate   ·   Through Chapter 7",WpIcons.bookmark) {
            Item("The story so far","Three moments",WpIcons.history,true) { c.previewRecap(true) }
            Item("Mara and Jory","View the relationship",WpIcons.users) { c.study.show(StudyPage.BOND) }
            Item("Quiz","Check your recall",WpIcons.check) { c.open(Topic.QUIZ) }
            c.to(DUE,"Review a missed question",WpIcons.lightbulb)
        }
        LOADING, EMPTY -> {
            val loading=p==LOADING
            Shell(c,"Library",if(loading) "Preparing your shelves" else "Your first book",
                if(loading) "6 of 8 books ready" else "Connect a collection or explore the sample library.",WpIcons.library) {
                if(loading) Meter(.75f)
                c.to(if(loading) HOME else LINK_LIBRARY,icon=WpIcons.library,first=true,label=if(loading) "Show available books" else "Connect a library")
                c.to(if(loading) FIX else HOME,label=if(loading) "Connection interrupted" else "Explore sample books")
            }
        }
        else -> error("Unknown tool $p")
    }
}

private fun Journey.toggleOnce(key: String) { if (!enabled(key)) toggle(key) }

@Composable
private fun IllustratedPages(c: Conversation, comic: Boolean, art: Boolean) {
    val j = c.journey
    val i = j.pick("panel")
    val m = moments[i]
    val zoom = j.enabled("zoom")
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=gutter),horizontalAlignment=Alignment.CenterHorizontally) {
        Top(c, if(comic) "Panel " + (i+1) + " of 3" else "Page " + (i+1) + " of 3") {
            Button(if(zoom) WpIcons.minus else WpIcons.plus,"Zoom",size=if(wp.isTv) 68 else 44) { j.toggle("zoom") }
        }
        Column(Modifier.weight(1f).widthIn(max=if(wp.isTv) 1100.dp else 700.dp)
            .verticalScroll(rememberScrollState()).padding(vertical=gap),verticalArrangement=Arrangement.spacedBy(gap)) {
            if(art) Art(i+3,Modifier.fillMaxWidth().aspectRatio(if(zoom) .94f else 1.94f).clip(shape))
            WpText(m.title,titleSize,ink,book=true)
            WpText(if(comic) m.detail else m.passage,bodySize*if(zoom) 1.38f else 1f,ink,book=!comic,lineHeight=1.45f)
        }
        Row(Modifier.padding(vertical=10.dp),horizontalArrangement=Arrangement.spacedBy(gap)) {
            if (i>0) Action(WpIcons.chevronLeft,"Previous") { j.choose("panel",i-1) }
            Action(WpIcons.chevronRight,if(i==2) "Finish" else "Next",true) {
                if(i==2) c.visit(FINISHED) else j.choose("panel",i+1)
            }
        }
    }
}
