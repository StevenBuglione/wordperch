package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

@Composable
internal fun ReadingTools(c: Conversation, p: Place, illustrated: Boolean) {
    val j = c.journey
    val saved = j.enabled("Save word")
    val tv = wp.isTv
    when (p) {
        MARK -> Shell(c, "Chapter 7", "A passage", lead = { WpIconView(WpIcons.textQuote, titleSize, gold) }) {
            Quote("Selected · " + j.title, j.sampleText)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                hues.forEachIndexed { i, hue ->
                    Box(Modifier.size(if (wp.isTv) 70.dp else 46.dp).action(stylesForMark[i]) {
                        j.choose("highlight", i)
                        if (!j.enabled("Marked")) j.toggle("Marked")
                    }.padding(6.dp).background(hue, pill), Alignment.Center) {
                        if (j.pick("highlight") == i && j.enabled("Marked")) WpIconView(WpIcons.check, 22f, Color.Black)
                    }
                }
            }
            Item("Explain", icon = WpIcons.sparkles, first = true) {
                c.askFromPage(true)
            }
            Item("Add note", "Keep the quote with your thought", WpIcons.notebookPen) {
                j.selectedPassage = true
                c.visit(EDITOR)
            }
            c.to(WORD, "Tide", WpIcons.wholeWord)
            c.to(TRANSLATE, icon = WpIcons.type)
            c.to(XRAY, icon = WpIcons.users)
            c.to(FIGURE, "Explore the harbour map", WpIcons.eye)
        }
        WORD -> Shell(c, "Dictionary", "tide", "/taɪd/   ·   noun", WpIcons.wholeWord) {
            Section("From your dictionary")
            Prose("The regular rise and fall of the sea.", true)
            Quote("Chapter 7", PASSAGE) { c.study.show(StudyPage.PASSAGE,2) }
            Item(if (saved) "In vocabulary" else "Save word", icon = WpIcons.bookmark, first = true, checked = saved) { j.toggle("Save word") }
            c.to(WORDS, "Review saved words", WpIcons.bookOpen)
            c.to(MENTIONS, "Tide in this book", WpIcons.search)
        }
        TRANSLATE -> Shell(c, "Translate", "In context", "Only the selected sentence · Sample translation", WpIcons.type) {
            Quote("English · Chapter 7", PASSAGE)
            val es = j.pick("lang") == 0
            Item(if (es) "Spanish" else "French", "Change language", WpIcons.wholeWord, true) { j.cycle("lang",2) }
            Prose(if (es) "Mara siguió con el dedo las líneas de la marea en el mapa, contando las horas como le había enseñado su madre."
                else "Mara suivit du doigt les lignes de marée sur la carte, comptant les heures comme sa mère le lui avait appris.", true)
            c.to(WORD, "Original word · Tide", WpIcons.bookOpen)
            j.switch("Keep translation")
        }
        FIGURE -> Shell(c, "Figure 1 · Chapter 2", "The harbour map", lead = {
            if (illustrated) Art(3, Modifier.fillMaxWidth().aspectRatio(1.68f).clip(shape))
        }) {
            Section("Image description")
            Prose("A finger follows a series of fine curves across a map. A candle lights the channel near the river mouth.")
            Section("What the lines mean")
            Prose("The marks show when the tide reaches each part of the harbour. Mara counts them like hours on a clock.", true)
            Cite(c.study, 0, true)
            c.to(EVIDENCE, "Check the limits of this explanation", WpIcons.info)
        }
        XRAY -> Shell(c, "X-Ray", if (j.book == 0) chapters[j.chapter - 1] else j.title,
            if (j.book == 0) "Through Chapter " + j.chapter else "Sample passage", lead = {
                val words = j.readerText.split(' ')
                val at = j.beat.coerceIn(words.indices)
                val from = (at - 5).coerceAtLeast(0)
                val to = (at + 7).coerceAtMost(words.size)
                Quote("Your place", words.subList(from, to).joinToString(" ")) { c.back() }
            }) {
            if (j.book == 0 && j.chapter == 7) {
                Section("People")
                people.forEachIndexed { i, _ -> PersonLink(c.study, i, illustrated, first = i == 0) }
                Item("How they’re connected", icon = WpIcons.users) { c.study.show(StudyPage.BOND, 0) }
                Section("Places & objects")
                c.to(FIGURE, "A map that tells time", WpIcons.mapPin, label = "The harbour map")
                c.to(MENTIONS, "A promise kept", WpIcons.lock, label = "The gate key")
            } else {
                // Never present a later chapter's relationship or another book's characters.
                Section("In this passage")
                if (j.book == 0 && j.chapter >= 2) {
                    Quote("Mara", "She learned to read the lines on the harbour map from her mother.")
                    Quote("The harbour map", "The lines mark the passing hours.")
                } else Prose("No character entries in this sample yet.")
                Action(WpIcons.bookOpen, "Return to reading", true) { c.back() }
            }
        }
        MENTIONS -> Shell(c, "Search the book", "The gate key", "Related passages through your place", WpIcons.search) {
            Field(j.mentionQuery, "Find a phrase or an idea")
            val list = moments.indices.filter { (moments[it].passage + moments[it].detail + "river gate key").contains(j.mentionQuery.text, true) }
            if (list.isEmpty()) Prose("No related passages before your place.")
            list.forEachIndexed { n, i -> Item("Chapter " + moments[i].chapter, moments[i].detail, WpIcons.bookOpen, n == 0) {
                c.study.show(StudyPage.PASSAGE,i)
            } }
        }
        END -> Shell(c, "Chapter 7 complete", "The crossing", "Take a moment or keep reading.", lead = {
            if (illustrated) Art(4, Modifier.fillMaxWidth().aspectRatio(2.1f).clip(shape))
        }) {
            Item("Back to the book", "Your place is saved", WpIcons.bookOpen, true) { c.visit(PAGE) }
            Section("Before you go")
            Item("Catch me up", icon = WpIcons.history) { c.open(Topic.RECAP) }
            c.to(SCOPE, "Scope, depth and perspective", WpIcons.settings)
            Item("Who’s who", icon = WpIcons.users) { c.study.show(StudyPage.PEOPLE) }
            Item(c.study.quizLabel, icon = WpIcons.lightbulb) { c.open(Topic.QUIZ) }
            c.to(TRAIN, "More ways to practice", WpIcons.star)
            c.to(BOOKS, icon = WpIcons.notebookPen)
        }
        SCOPE -> Shell(c, "Catch me up", "Where should we start?", "Only confirmed reading through Chapter 7. Unread sections stay hidden.", WpIcons.history) {
            val scopes = listOf("Since last visit", "Through my place", "Chapter 7 only")
            val depths = listOf("Story", "Short", "In detail")
            val angles = listOf("Everyone","Mara","Jory")
            Item("Include", scopes[j.pick("scope")], WpIcons.book, true) { j.cycle("scope",3) }
            Item("Length", depths[j.pick("depth")], WpIcons.list) { j.cycle("depth",3) }
            Item("Perspective", angles[j.pick("angle")], WpIcons.users) { j.cycle("angle",3) }
            Item("Keep on Home", "Reopen this version", WpIcons.bookmark, checked = j.savedRecap) { j.savedRecap = !j.savedRecap; if (j.savedRecap) j.rememberRecap() }
            Action(WpIcons.history, "Preview recap") {
                if (j.savedRecap) j.rememberRecap()
                c.previewRecap()
            }
        }
        EVIDENCE -> Shell(c, "Sources", "What’s missing?", "The map doesn’t identify the ferryman. There’s no verified name before your place.", WpIcons.info) {
            Quote("What the book says", moments[2].passage)
            Cite(c.study, 2, true)
            c.to(MENTIONS, "Search only what you’ve read", WpIcons.search)
        }
        else -> error("Unknown reading tool")
    }
}

private val stylesForMark = listOf("Amber", "Sea glass", "Lilac", "Rose")
