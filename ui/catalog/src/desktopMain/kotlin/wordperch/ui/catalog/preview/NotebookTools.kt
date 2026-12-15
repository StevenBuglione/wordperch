package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

@Composable
internal fun NotebookTool(c: Conversation, title: String, actions: @Composable RowScope.() -> Unit = {},
                         body: @Composable ColumnScope.() -> Unit) {
    val n = c.journey.journal
    Box(Modifier.fillMaxSize().background(canvas), Alignment.TopCenter) {
        Column(Modifier.widthIn(max = 1110.dp).fillMaxSize().then(view.safe).padding(horizontal = gutter)) {
            Row(Modifier.fillMaxWidth().height(if (view.short) 52.dp else 82.dp),
                verticalAlignment = Alignment.CenterVertically) {
                Button(WpIcons.chevronLeft, "Back", flat = true) { c.back() }
                WpText(title, if (small) 24f else 30f, ink, Modifier.weight(1f).padding(start = 6.dp), book = true)
                actions()
            }
            body()
        }
        n.panel?.let { JournalSheet(c, it) }
    }
}

internal fun JournalPage.proposal(conflict: Boolean = false): String {
    val original = text.text.toString()
    val range = text.selection
    if (conflict) return previous ?: if (original == NOTE)
        "Jory’s watch was over, yet he chose to wait for Mara." else original + " — revisit this passage."
    if (!range.collapsed) {
        val phrase = original.substring(range.min, range.max)
        return original.replaceRange(range.min, range.max, phrase.trim().replace(Regex("\\s+"), " ")
            .replaceFirstChar { it.uppercase() }.trimEnd('.') + ".")
    }
    return if (original == NOTE || original.isBlank() && book == 0) suggested
        else original.trim().replace(Regex("[ \\t]+"), " ").replaceFirstChar { it.uppercase() }
            .let { if (it.lastOrNull() in listOf('.', '!', '?')) it else "$it." }
}

@Composable
internal fun JournalReview(c: Conversation, conflict: Boolean) {
    val p = c.journey.journal.current
    val words = p.proposal(conflict)
    val side = view.split || view.short
    var rename by remember(p) { mutableStateOf(false) }
    NotebookTool(c, if (conflict) "Compare drafts" else "Review changes") {
        Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
            .padding(vertical = if (view.h > 700) 32.dp else 0.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            ThreadTitle(titles[p.book] + "   /   Chapter " + p.chapter, 16, color = gold)
            WpText(p.name, if (small || view.short) 31f else 46f, ink, book = true)
            @Composable fun comparison(next: Boolean, modifier: Modifier) {
                Column(modifier.background(if (next) gold.copy(.08f) else ink.copy(.05f), shape).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    ThreadTitle(when {
                        !next -> "Your words"
                        conflict -> "From another device"
                        p.text.selection.collapsed -> "Suggested wording"
                        else -> "Suggested edit to selection"
                    }, 16, FontWeight.Medium, color = if (next) gold else wp.colors.text2)
                    WpText(if (next) words else p.text.text.toString(), if (small) 20f else 25f, ink, book = true)
                }
            }
            if (side) Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                comparison(false, Modifier.weight(1f))
                comparison(true, Modifier.weight(1f))
            } else {
                comparison(false, Modifier.fillMaxWidth())
                comparison(true, Modifier.fillMaxWidth())
            }
            if (!conflict && p.book == 0 && p.text.selection.collapsed)
                Option("Also change the title", "When waiting means trust", selected = rename) { rename = !rename }
        }
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically) {
            Link(WpIcons.x, "Keep mine", false) { c.visit(EDITOR) }
            ChoicePill(if (conflict) "Use other draft" else "Apply wording", solid = true) {
                p.revise(words, if (rename) "When waiting means trust" else null)
                c.visit(EDITOR)
            }
        }
    }
}

@Composable
internal fun Clippings(c: Conversation, export: Boolean) {
    val n = c.journey.journal
    val clips = n.results(true)
    NotebookTool(c, if (export) "Export" else "Highlights", {
        Button(adjust, "Filter highlights", flat = !n.filtered) { n.panel = JournalPanel.FILTER }
        if (!export) Button(WpIcons.share, "Export", flat = true) { c.visit(EXPORT) }
    }) {
        if (!export) Field(n.query, "Search passages")
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (export) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (type in listOf("Markdown", "CSV", "JSON"))
                        ChoicePill(type, solid = n.format == type) { n.format = type }
                }
                Option("Include my notes", "Only visible passages are included", selected = n.exportNotes) {
                    n.exportNotes = !n.exportNotes
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                ThreadTitle((if (export) "Preview   ·   " else "") + clips.size + " passages", 17, modifier = Modifier.weight(1f), color = gold)
                if (n.filtered || n.query.text.isNotEmpty()) Link(WpIcons.rotateCcw, "Clear") { n.reset() }
            }
            for (row in clips.chunked(if (view.split || view.short) 2 else 1)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(22.dp)) {
                    for (p in row) {
                        Column(Modifier.weight(1f).action(p.name, shape) { c.openNote(p) }
                            .background(ink.copy(.05f), shape).padding(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                Jacket(p.book, 41)
                                Column(Modifier.weight(1f)) {
                                    ThreadTitle(titles[p.book], 17, FontWeight.Medium)
                                    ThreadTitle("Ch. " + p.chapter + "   ·   " + p.color + "   ·   " + p.device, 14, color = dim)
                                }
                            }
                            WpText(p.source, if (small) 20f else 23f, ink, book = true)
                            if (!export || n.exportNotes) Prose(p.text.text.toString())
                        }
                    }
                    if ((view.split || view.short) && row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        if (export && clips.isNotEmpty()) Row(Modifier.fillMaxWidth().padding(vertical = 10.dp),
            horizontalArrangement = Arrangement.Center) {
            ChoicePill("Preview " + n.format, solid = true) { n.panel = JournalPanel.OUTPUT }
        }
    }
}

@Composable
internal fun NotebookTV(c: Conversation) {
    val n = c.journey.journal
    val talk = n.tvMode == "editor"
    Column(Modifier.fillMaxSize().then(view.safe), horizontalAlignment = Alignment.CenterHorizontally) {
        AppHeader(c, BOOKS)
        Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(25.dp, Alignment.CenterVertically)) {
            Jacket(0, if (talk) 142 else 200)
            WpText(if (talk) "Think out loud" else "Notebook", 66f, ink, book = true)
            if (talk) {
                Ribbon(c, Modifier.width(600.dp).height(88.dp))
                WpText("Discuss the book here. Review edits privately on your phone.", 30f, wp.colors.text2)
            } else WpText(if (c.journey.enabled("Finished")) "All caught up" else "Two cards to review   ·   $BOOK",
                29f, wp.colors.text2)
            key(talk) {
                Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    if (talk) {
                        TvButton(WpIcons.smartphone, "Open voice editor", true) {
                            n.tvMode = ""
                            n.desk.show(Margin.VOICE)
                            c.visit(EDITOR)
                        }
                        TvButton(WpIcons.messageCircle, "Ask on TV") { n.tvMode = ""; c.phoneTab(CHATS) }
                        TvButton(WpIcons.x, "Cancel") { n.tvMode = "" }
                    } else {
                        TvButton(WpIcons.history, "Review cards", true) { n.desk.card = null; c.visit(DUE) }
                        TvButton(WpIcons.bookOpen, "Study a passage") {
                            n.desk.practise(n.first)
                            n.desk.card = publicPrompt()
                            n.desk.sharedSample = true
                            n.revealed = false
                            c.visit(DUE)
                        }
                        TvButton(WpIcons.audioLines, "Talk it through") { n.tvMode = "editor" }
                        TvButton(WpIcons.smartphone, "Open privately") { c.visit(EDITOR) }
                    }
                }
            }
        }
    }
}

@Composable
internal fun JournalReviewCard(c: Conversation) {
    val n = c.journey.journal
    val tv = wp.isTv
    val j = c.journey
    val done = j.enabled("Finished")
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().height(if (tv) 90.dp else 56.dp), verticalAlignment = Alignment.CenterVertically) {
            ThreadTitle("Notebook   /   Review", if (tv) 28 else 17, modifier = Modifier.weight(1f))
            if (!done) ThreadTitle((n.card + 1).toString() + " of 2", if (tv) 26 else 16, color = gold)
            Button(WpIcons.x, "Close review", flat = true) { c.back() }
        }
        Crossfade(n.card to done, Modifier.weight(1f).widthIn(max = 920.dp), animationSpec = tween(if (wp.reduceMotion) 0 else 220)) { (i, end) ->
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(if (tv) 32.dp else 20.dp, Alignment.CenterVertically),
                horizontalAlignment = Alignment.CenterHorizontally) {
                if (!view.short) Jacket(0, if (tv) 188 else if (view.h <= 650) 74 else 111)
                ThreadTitle(BOOK + "   ·   Chapter " + (6 + i), if (tv) 27 else 17, color = gold)
                WpText(if (end) "All caught up" else if (i == 0) "Why did Jory stay?" else "What sets the deadline?",
                    if (tv) 56f else if (small) 32f else 41f, ink, book = true)
                if (n.revealed && !end) WpText(if (i == 0) "He kept his promise to Mara." else "The rising tide will close the gate.",
                    if (tv) 35f else 22f, wp.colors.text2)
            }
        }
        key(n.revealed, done) {
            Row(Modifier.padding(vertical = 15.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (done) ChoicePill("Done", true, true) { c.back() }
                else if (!n.revealed) ChoicePill("Show answer", true, true) { n.revealed = true }
                else {
                    ChoicePill("Try again") { n.revealed = false }
                    ChoicePill(if (n.card == 0) "Next card" else "Finish", true, true) {
                        n.revealed = false
                        if (n.card == 0) n.card++ else j.toggle("Finished")
                    }
                }
            }
        }
    }
}

/** History, agent suggestions and pending changes use the same page identity as the editor. */
@Composable
internal fun JournalActivity(c: Conversation, place: Place) {
    val n = c.journey.journal
    val page = n.current
    val title = when (place) {
        REVISIONS -> "Earlier drafts"
        SUGGESTIONS -> "Suggestions"
        else -> "Sync status"
    }
    NotebookTool(c, title) {
        Column(Modifier.weight(1f).widthIn(max = 790.dp).align(Alignment.CenterHorizontally)
            .verticalScroll(rememberScrollState()).padding(vertical = if (view.short) 4.dp else 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Jacket(page.book, if (view.short) 40 else 70)
                Column(Modifier.weight(1f)) {
                    ThreadTitle(titles[page.book], 16, color = gold)
                    WpText(page.name, if (small) 27f else 38f, ink, book = true)
                }
            }
            when (place) {
                REVISIONS -> {
                    Quote("Current draft", page.text.text.toString())
                    val old = page.previous ?: if (page == n.first) "Jory waited, even after his watch ended." else null
                    if (old != null) {
                        Quote("Previous draft", old)
                        Link(WpIcons.rotateCcw, "Restore earlier draft") {
                            page.revise(old, page.previousTitle)
                            c.openNote(page)
                        }
                    } else Prose("This is the first draft.")
                    Link(WpIcons.history, "Compare changes", false) { c.visit(CONFLICT) }
                }
                SUGGESTIONS -> {
                    if (page.dismissed) Link(WpIcons.rotateCcw, "Undo dismissal") { page.dismissed = false }
                    else {
                        Quote("Suggested wording", page.proposal())
                        ChoicePill("Review changes", solid = true) { c.visit(PROPOSE) }
                        Link(WpIcons.x, "Dismiss", false) { page.dismissed = true }
                    }
                    Link(WpIcons.history, "Earlier drafts") { c.visit(REVISIONS) }
                }
                else -> {
                    Quote(if (page.synced) "In sync" else "Waiting for a connection", page.text.text.toString())
                    if (!page.synced) ChoicePill("Retry sync", solid = true) { page.synced = true }
                    Link(WpIcons.history, "Compare drafts") { c.visit(CONFLICT) }
                }
            }
            Link(WpIcons.penLine, "Continue writing", false) { c.openNote(page) }
        }
    }
}
