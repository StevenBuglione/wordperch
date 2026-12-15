package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalResourceApi::class)
private val jackets by lazy {
    checkNotNull(Conversation::class.java.getResourceAsStream("/library-review.jpg")).use { it.readBytes() }.decodeToImageBitmap()
}

@Composable
internal fun Jacket(id: Int, w: Int, modifier: Modifier = Modifier) {
    if (id == 0) return Cover(w, modifier)
    val corners = RoundedCornerShape((w / 24f).dp)
    Canvas(modifier.width(w.dp).aspectRatio(.68f).shadow(8.dp, corners).clip(corners)) {
        val cw = jackets.width / 3
        val ch = jackets.height / 2
        drawImage(jackets, IntOffset((id - 1) % 3 * cw + 2, (id - 1) / 3 * ch + 2),
            IntSize(cw - 4, ch - 4), dstSize = IntSize(size.width.toInt(), size.height.toInt()),
            filterQuality = FilterQuality.Medium)
        drawRect(Brush.horizontalGradient(0f to Color.Black.copy(.42f), .03f to Color.White.copy(.15f),
            .06f to Color.Black.copy(.12f), .09f to Color.Transparent))
    }
}

@Composable
internal fun Dock(c: Conversation, p: Place) {
    val tabs = listOf(HOME to WpIcons.house, LIBRARY to WpIcons.library, CHATS to WpIcons.messageCircle, BOOKS to WpIcons.notebookPen)
    Row(Modifier.widthIn(max = if (wp.isTv) 980.dp else if (roomy) 590.dp else 420.dp).fillMaxWidth()
        .glass().padding(5.dp), verticalAlignment = Alignment.CenterVertically) {
        tabs.forEach { (to, icon) ->
            val label = if (to == CHATS) "Chats" else to.label
            val color = if (p == to) canvas else ink
            Row(Modifier.weight(if (to == p && small) 1.95f else 1f).height(if (wp.isTv) 68.dp else 46.dp)
                .action(label) { c.journey.tab(to) }.background(if (p == to) ink else Color.Transparent, pill),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
                WpIconView(icon, meta + 6, color)
                if (!small || p == to) WpText(label, if (small) 14f else meta, color, Modifier.padding(start = 7.dp), FontWeight.Medium)
            }
        }
    }
}

@Composable
internal fun BookRow(c: Conversation, ids: List<Int>, first: Boolean = false) {
    val width = when { wp.isTv -> 182; view.wide -> 158; view.split -> 136; view.short -> 96; else -> 108 }
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 12.dp, horizontal = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(gap * .8f)) {
        ids.forEachIndexed { i, id ->
            Jacket(id, width, Modifier.action(titles[id], RoundedCornerShape(8.dp), initial = first && i == 0) {
                c.journey.book = id
                c.visit(DETAIL)
            })
        }
    }
}

@Composable
internal fun LibraryPage(c: Conversation, p: Place, illustrated: Boolean) {
    val j = c.journey
    val home = p == HOME
    val detail = p == DETAIL
    val hero = p != LIBRARY
    val bg = canvas
    val size = if (wp.isTv) 62 else 44
    val art = illustrated && hero && (home || j.book == 0) && wp.mode == wordperch.ui.tokens.Mode.DARK
    Box(Modifier.fillMaxSize()) {
        if (art) Box(Modifier.fillMaxWidth().fillMaxHeight(if (detail) 1f else .73f)) {
            Image(panorama, null, Modifier.fillMaxSize(), alignment = Alignment.CenterEnd, contentScale = ContentScale.Crop)
            Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(0f to bg.copy(.76f), .68f to Color.Transparent)))
            Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to bg.copy(.60f), .25f to Color.Transparent,
                .58f to bg.copy(if (small) .63f else .32f), 1f to bg)))
        }
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Top(c, if (home) "WordPerch" else if (detail) "Book" else "Library", root = !detail) {
                if (detail) Button(if (j.enabled("Saved")) WpIcons.check else WpIcons.bookmark, "Save book", size = size) {
                    j.toggle("Saved")
                } else Button(WpIcons.search, "Search", size = size, glyph = size / 2) { c.visit(FIND) }
                Button(WpIcons.userRound, "Profile", size = size, glyph = size / 2) { c.visit(PROFILE) }
            }
            Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState()).padding(bottom = gap)) {
                if (hero) {
                    if (!art && small) Jacket(if (home) 0 else j.book, 96)
                    Spacer(Modifier.height(when { !art && small -> 44.dp; !art -> gap; view.short -> 6.dp; wp.isTv -> 82.dp; view.wide -> 120.dp; else -> 154.dp }))
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap * 1.6f)) {
                        Column(Modifier.weight(1f)) {
                            val id = if (home) 0 else j.book
                            WpText(if (home) "Continue reading" else authors[id], meta, gold, weight = FontWeight.Medium)
                            WpText(titles[id], titleSize * 1.12f, ink, Modifier.padding(vertical = gap * .35f), book = true, lineHeight = 1.08f)
                            WpText(if (id == 0) "Chapter " + j.chapter + "   ·   12 min left" else "In your library", meta, wp.colors.text2)
                            Spacer(Modifier.height(gap))
                            Row(horizontalArrangement = Arrangement.spacedBy(gap * .66f)) {
                                Action(WpIcons.bookOpen, if (id == 0) "Resume" else "Preview", true) { j.book = id; c.visit(PAGE) }
                                if (id == 0) Action(WpIcons.history, "Catch me up") { j.book = 0; c.open(Topic.RECAP) }
                                else Action(WpIcons.library, "Copies") { c.visit(COPIES) }
                                if (view.split && id == 0) Action(WpIcons.headphones, "Listen") { j.book = id; c.visit(PLAYER) }
                            }
                        }
                        if (!art && !small) Jacket(if (home) 0 else j.book, if (small) 78 else if (wp.isTv) 260 else 160)
                    }
                    Spacer(Modifier.height(gap * 1.35f))
                }
                if (detail) {
                    Column(Modifier.widthIn(max = if (wp.isTv) 925.dp else 660.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (j.book == 0) {
                            Prose("At the last crossing before high tide, a mapmaker’s daughter must choose who can be trusted with a key.")
                            c.to(END, "Recap, characters and practice", WpIcons.sparkles, label = "Study this book")
                        }
                        c.to(AUTHOR, "Author", WpIcons.userRound, label = authors[j.book])
                        if (j.book < 2) c.to(SERIES, "Two books", WpIcons.library, label = "The Harbour novels")
                        c.to(COPIES, "Compare formats and reading position", WpIcons.bookOpen)
                        c.to(LOAN, "Household", WpIcons.share)
                        c.to(SEND, icon = WpIcons.smartphone)
                    }
                } else {
                    if (!home) {
                        Section("Your shelves")
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                            Action(WpIcons.search, "Find a book", true) { c.visit(FIND) }
                            Action(WpIcons.scanText, "Scan") { c.visit(SCAN) }
                        }
                    }
                    WpText(if (home) "Winter reading" else "Recently added", bodySize + 4, ink,
                        Modifier.padding(top = gap), FontWeight.SemiBold)
                    BookRow(c, if (home) (1..6).toList() else titles.indices.toList())
                    if (home) {
                        if (wp.isTv) Spacer(Modifier.height(40.dp))
                        Section("Pick up where you left off")
                        if (j.savedRecap) Item("Saved recap", "Through Chapter 7", WpIcons.history) { c.previewRecap(saved = true) }
                        Item(c.study.quizLabel, BOOK, WpIcons.lightbulb) { c.open(Topic.QUIZ) }
                        c.to(DUE, "From your notebook", WpIcons.notebookPen)
                        Item(BOOK, "Editions, characters and more", WpIcons.book) { j.book = 0; c.visit(DETAIL) }
                        c.to(TRAIN, "Flashcards, matching and more", WpIcons.star)
                    } else {
                        Section("Collections")
                        c.to(SERIES, "2 books by Mae Linden", WpIcons.library, label = "The Harbour novels")
                        c.to(SOURCES, "Manage libraries", WpIcons.server)
                        c.to(INBOX, "Review an import", WpIcons.download)
                    }
                }
            }
            if (!detail && !view.short) Box(Modifier.padding(vertical = 9.dp)) { Dock(c, p) }
        }
    }
}

@Composable
internal fun LibraryTools(c: Conversation, p: Place) {
    val j = c.journey
    val id = j.book
    val title = j.title
    when (p) {
        FIND -> Shell(c, "Library", "Find a book", icon = WpIcons.search) {
            Field(j.libraryQuery, "Title, author or idea")
            val sort = listOf("Recent", "Title", "Author")[j.pick("sort")]
            Item("Sorted by " + sort, icon = WpIcons.list, first = true) { j.cycle("sort", 3) }
            val results = titles.indices.filter { (titles[it] + " " + authors[it]).contains(j.libraryQuery.text, true) }
                .sortedBy { when (sort) { "Title" -> titles[it]; "Author" -> authors[it]; else -> "" } }
            if (results.isEmpty()) Prose("No match in this library. Search a passage or scan a page.")
            if (results.isNotEmpty()) BookRow(c, results)
            j.switch("Table view")
            if (j.enabled("Table view")) results.forEach { i ->
                Item(titles[i], authors[i]) { j.book = i; c.visit(DETAIL) }
            }
            c.to(SCAN, "Find a book by its words", WpIcons.scanText)
            c.to(MENTIONS, "Search the chapters you’ve read", WpIcons.bookOpen, label = "Search by meaning")
        }
        SCAN -> Shell(c, "Find a book", "A line from the page", "Sample scan · Camera off",
            lead = { Art(3, Modifier.fillMaxWidth().height(if (small) 162.dp else 264.dp).clip(shape)) }) {
            Quote("Recognized text", "Mara traced the tide lines on the map…")
            Item(BOOK, "Chapter 7 · One close match", WpIcons.bookOpen, true) { j.book = 0; c.visit(MARK) }
        }
        SERIES, AUTHOR -> Shell(c, p.label, if (p == AUTHOR) authors[id] else "The Harbour novels",
            if (id < 2) "Two stories of life on the water." else "In your library",
            lead = { Jacket(id, if (small) 88 else 146) }) {
            (if (id < 2) listOf(0,1) else listOf(id)).forEachIndexed { i, b ->
                Item(titles[b], if (p == SERIES) "Book " + (i + 1) else "Novel", WpIcons.bookOpen, i == 0) { j.book = b; c.visit(DETAIL) }
            }
            c.to(CORRECT, "Check sources and suggested changes", WpIcons.info)
        }
        COPIES -> Shell(c, "Editions", title, "Choose which copy opens when you read.", lead = { Jacket(id, if (small) 92 else 176) }) {
            j.options("copy", listOf("Home library · EPUB", "Travel copy · PDF"))
            c.to(MOVE, "Check your place and notes", WpIcons.highlighter)
            c.to(MATCH, "Review a possible duplicate", WpIcons.library)
            c.to(SYNC, "Download or reconnect", WpIcons.download)
        }
        MATCH, MOVE -> Shell(c, title, if (p == MOVE) "Keep your place" else "The same book?",
            "Your original copy stays available until you decide.", WpIcons.libraryBig) {
            Quote("Home · Chapter 7", "Mara traced the tide lines on the map…")
            Quote("Travel copy · Page 84", "Mara traced the tide lines on the map…")
            j.switch(if (p == MOVE) "Carry over 3 notes" else "Group these copies", "One highlight needs review", true)
            c.to(ANCHOR, icon = WpIcons.mapPin)
            Action(WpIcons.check, "Done") { c.back() }
        }
        LOAN -> Shell(c, "Household", title, "Shared by Robin · Available for 14 days", lead = { Jacket(id, 124) }) {
            Prose("Your place and notes stay private. Return the book whenever you’re finished.")
            j.switch("Borrowed", if (j.enabled("Borrowed")) "Select to return early" else "Select to borrow", true)
        }
        YEAR -> Shell(c, "Year in books", "A year by the water", "12 books   ·   48 hours   ·   36 notes",
            lead = { BookRow(c, listOf(0,3,1)) }) {
            Section("Your reading rhythm")
            val goldColor = gold
            Canvas(Modifier.fillMaxWidth().height(108.dp)) {
                listOf(4,2,6,8,3,5,9,5,7,4,6,9).forEachIndexed { i, h ->
                    val w = size.width / 12
                    drawRoundRect(goldColor.copy(.42f + h * .06f), androidx.compose.ui.geometry.Offset(w*i, size.height*(1-h/10f)),
                        androidx.compose.ui.geometry.Size(w*.68f, size.height*h/10f), androidx.compose.ui.geometry.CornerRadius(7f))
                }
            }
            Quote("A favorite line", moments[1].passage)
            c.to(HIGHLIGHTS, icon = WpIcons.highlighter, first = true)
        }
        else -> error("Unknown library preview")
    }
}
