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
internal val jackets by lazy {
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
    if (topTabs) return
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
            c.to(GENRE,icon=WpIcons.library)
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
            if(p == AUTHOR) c.to(ENRICH,icon=WpIcons.userRound)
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
            if(j.enabled("Group these copies")) c.to(UNLINK,icon=WpIcons.link)
            c.to(ANCHOR, icon = WpIcons.mapPin)
            Action(WpIcons.check, "Done") { c.back() }
        }
        LOAN -> Shell(c, "Household", title, "Shared by Robin · Available for 14 days", lead = { Jacket(id, 124) }) {
            Prose("Your place and notes stay private. Return the book whenever you’re finished.")
            c.to(HIDDEN,icon=WpIcons.lock)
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
