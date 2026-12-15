package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.catalog.preview.JournalPanel.*

@Composable
internal fun JournalSheet(c: Conversation, panel: JournalPanel) {
    val n = c.journey.journal
    val p = n.current
    val modal = view.split || view.short
    val shape = if (modal) RoundedCornerShape(28.dp) else RoundedCornerShape(topStart = 30.dp, topEnd = 30.dp)
    val duration = if (wp.reduceMotion) 0 else 230
    val progress = remember { Animatable(if (duration == 0) 1f else 0f) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus(); progress.animateTo(1f, tween(duration)) }
    Box(Modifier.fillMaxSize(), if (modal) Alignment.Center else Alignment.BottomCenter) {
        Spacer(Modifier.matchParentSize().background(Color.Black.copy(.6f * progress.value))
            .clickable(interactionSource = null, indication = null) { n.panel = null })
        Column(Modifier.widthIn(max = if (modal) 520.dp else view.w.dp).fillMaxWidth()
            .heightIn(max = (view.h - view.top - 16).coerceAtMost(790).dp)
            .graphicsLayer { alpha = progress.value; translationY = (1 - progress.value) * 36.dp.toPx() }
            .focusRequester(focus).focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
            .pullToDismiss(if (!modal) ({ n.panel = null }) else null)
            .clip(shape).background(sheet).padding(horizontal = 20.dp)
            .padding(top = 8.dp, bottom = if (modal) 22.dp else (view.bottom + 12).dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            if (!modal) Handle()
            Row(Modifier.fillMaxWidth().height(56.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(panel.label, 24f, ink, Modifier.weight(1f), book = true)
                Button(WpIcons.x, "Close", flat = true) { n.panel = null }
            }
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(4.dp)) {
                fun go(page: Place) { n.panel = null; c.visit(page) }
                when (panel) {
                    TOOLS -> {
                        Group {
                            Option("Dictate", icon = WpIcons.mic) { c.openNote(p); n.desk.show(Margin.DICTATE) }
                            Option("Voice editor", icon = WpIcons.audioLines) { c.openNote(p); n.desk.show(Margin.VOICE) }
                            Option("Highlights", icon = WpIcons.highlighter) { go(HIGHLIGHTS) }
                            Option("Vocabulary", icon = WpIcons.wholeWord) { go(WORDS) }
                            Option("Review cards", icon = WpIcons.history) { n.desk.card = null; go(DUE) }
                            Option("Quiz me", icon = WpIcons.lightbulb) { n.panel = null; c.open(Topic.QUIZ) }
                        }
                        Group {
                            Option("Organize notes", icon = WpIcons.sparkles) { n.panel = ORGANIZE }
                            Option("Suggestions", icon = WpIcons.penLine) { go(SUGGESTIONS) }
                            Option("Saved answers", icon = WpIcons.bookmark) { go(SAVED_VIEW) }
                            Option("Discoveries", icon = WpIcons.bookOpen) { n.panel = null; c.brainstorm(DISCOVERIES) }
                            if (c.journey.enabled("reflect")) Option("Reading reflection") { go(DEBRIEF) }
                            c.saved.forEach { topic -> Option(topic.title) { n.panel = null; c.discuss(topic) } }
                        }
                        Group {
                            Option("Export highlights", icon = WpIcons.share) { go(EXPORT) }
                            Option("Sync status", icon = WpIcons.cloudOff) { go(OUTBOX) }
                        }
                    }
                    MORE -> {
                        Option("Ask about this note", icon = WpIcons.messageCircle) { n.panel = ASK }
                        Option("Link to note", icon = WpIcons.link) { n.panel = LINK }
                        Option("File note", icon = WpIcons.bookmark) { n.panel = FILE }
                        Option("Focus on note", icon = expand) { n.panel = null; n.focus = true }
                        if (p.parts.isNotEmpty()) Option("Arrange blocks", icon = WpIcons.gripVertical) {
                            n.panel = null; c.journey.organizing = true
                        }
                        Option("Suggest an edit", icon = WpIcons.sparkles) { go(PROPOSE) }
                        Option("Organize notes", icon = WpIcons.list) { n.panel = ORGANIZE }
                        Option("Revisions", icon = WpIcons.history) { go(REVISIONS) }
                        Option("Sync status", icon = WpIcons.cloudOff) { go(OUTBOX) }
                        Option("Export highlights", icon = WpIcons.share) { go(EXPORT) }
                    }
                    INDEX -> {
                        for (group in listOf("All notes", "Pinned", "Highlights", "From Ask")) {
                            Option(group, selected = n.group == group && !n.filtered) {
                                n.reset(); n.group = group; n.panel = null
                            }
                        }
                        if (n.desk.collection.isNotEmpty()) Link(WpIcons.library, n.desk.collectionName.text.toString()) { n.openCollection() }
                        Section("Books")
                        for (id in n.pages.map { it.book }.distinct()) {
                            Row(Modifier.fillMaxWidth().action(titles[id], shape) {
                                n.openBook(id); c.openNote(n.current)
                            }.padding(8.dp), verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(15.dp)) {
                                Jacket(id, 34)
                                ThreadTitle(titles[id], 17, modifier = Modifier.weight(1f))
                                ThreadTitle(n.pages.count { it.book == id }.toString(), 15, color = dim)
                            }
                        }
                        for (label in n.pages.mapNotNull { sampleBooks[it.book].series }.distinct())
                            Link(WpIcons.library, label, false) { n.reset(); n.series = label; n.panel = null }
                        if (n.pages.any { it.folder.isNotBlank() }) {
                            Section("Folders")
                            for (folder in n.pages.map { it.folder }.filter { it.isNotBlank() }.distinct())
                                Link(WpIcons.notebookPen, folder, false) { n.reset(); n.folder = folder; n.panel = null }
                        }
                        Section("Topics")
                        for (tag in n.pages.flatMap { it.topics }.filter { it.isNotBlank() }.distinct())
                            Link(WpIcons.bookmark, tag, false) { n.reset(); n.tag = tag; n.panel = null }
                    }
                    FILE -> {
                        val folder = androidx.compose.foundation.text.input.rememberTextFieldState(p.folder)
                        val topic = androidx.compose.foundation.text.input.rememberTextFieldState(p.tag)
                        Section("Folder")
                        Field(folder, "Folder name", icon = WpIcons.notebookPen)
                        Section("Topic")
                        Field(topic, "Tag", icon = WpIcons.bookmark)
                        Spacer(Modifier.height(12.dp))
                        ChoicePill("Done", solid = true) {
                            p.folder = folder.text.toString().trim()
                            p.tag = topic.text.toString().trim()
                            n.panel = null
                        }
                    }
                    FILTER -> JournalFilters(n)
                    JournalPanel.SOURCES -> JournalSources(c)
                    INSERT -> for (kind in tools) {
                        Option(kind, icon = when (kind) {
                            "Checklist" -> WpIcons.circleCheck
                            "Heading" -> WpIcons.type
                            "Link to note" -> WpIcons.link
                            "Link to character" -> WpIcons.users
                            "Table" -> WpIcons.layoutGrid
                            "Divider" -> WpIcons.minus
                            else -> WpIcons.textQuote
                        }) {
                            if (kind == "Link to note") n.panel = LINK
                            else {
                                if (kind == "Passage" && p.source.isEmpty()) p.source = sampleBooks[p.book].excerpt
                                p.parts.add(NoteBlock(kind))
                                n.panel = null
                            }
                        }
                    }
                    LINK -> {
                        for (other in n.pages.filter { it != p }) {
                            Option(other.name, titles[other.book], WpIcons.link, selected = other in p.links) {
                                if (other in p.links) {
                                    p.links.remove(other)
                                    p.parts.removeAll { it.linked == other }
                                } else {
                                    p.links.add(other)
                                    p.parts.add(NoteBlock("Link to note", other))
                                }
                                n.panel = null
                            }
                        }
                    }
                    JournalPanel.PASSAGE -> {
                        Jacket(p.book, 92)
                        Quote(titles[p.book] + " · Chapter " + p.chapter, p.source)
                        Link(WpIcons.messageCircle, "Ask about this note") { n.panel = ASK }
                    }
                    ASK -> {
                        Quote(p.name, p.text.text.toString().ifBlank { p.source })
                        WpText("Review the question in Ask before sending.", 16f, wp.colors.text2)
                        Spacer(Modifier.height(12.dp))
                        ChoicePill("Continue in Ask", solid = true, icon = WpIcons.messageCircle) { c.discussNote() }
                    }
                    ORGANIZE -> {
                        WpText("A common thread", 32f, ink, book = true)
                        Prose("The hour Jory stays at the gate and the pull of the Moon both give time a role in the story.")
                        Quote(n.first.name, n.first.text.text.toString())
                        Quote(n.science.name, n.science.source)
                        if (!n.organization) {
                            for (change in listOf("Link the two notes", "Add the tag")) {
                                Option(change, if (change == "Add the tag") "Keep existing tags and add Time" else "Create a backlink",
                                    selected = change in n.selectedChanges) {
                                    if (!n.selectedChanges.remove(change)) n.selectedChanges.add(change)
                                }
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        if (n.selectedChanges.isNotEmpty()) ChoicePill(if (n.organization) "Undo changes" else "Apply selected", solid = true) {
                            n.organize()
                        }
                    }
                    OUTPUT -> {
                        for (page in n.results(true)) {
                            val fields = listOf(titles[page.book], page.source) +
                                if (n.exportNotes) listOf(page.text.text.toString()) else emptyList()
                            val formatted = when (n.format) {
                                "CSV" -> fields.joinToString(",") { "\"" + it.replace("\"", "\"\"") + "\"" }
                                "JSON" -> fields.joinToString(", ", "[", "]") {
                                    "\"" + it.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n") + "\""
                                }
                                else -> "---\nchapter: " + page.chapter + "\n---\n# " + fields[0] + "\n> " +
                                    page.source + "\n" + fields.getOrNull(2).orEmpty()
                            }
                            Prose(formatted)
                        }
                    }

                }
            }
        }
    }
}

@Composable
internal fun JournalFilters(n: Journal) {
    @Composable fun pick(label: String, choices: List<String>, value: String, set: (String) -> Unit) {
        WpText(label, 15f, dim, Modifier.padding(top = 12.dp))
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for (choice in choices) {
                val active = choice == value
                Row(Modifier.height(46.dp).action(choice) { set(if (active) "" else choice) }
                    .padding(vertical = 4.dp).background(if (active) ink else ink.copy(.07f), pill)
                    .padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    ThreadTitle(choice, 15, color = if (active) canvas else ink)
                }
            }
        }
    }
    pick("Book", n.pages.map { titles[it.book] }.distinct(), n.book?.let { titles[it] }.orEmpty()) {
        n.book = titles.indexOf(it).takeIf { id -> id >= 0 }
    }
    pick("Kind", n.pages.map { it.kind }.distinct(), n.kind) { n.kind = it }
    pick("Color", listOf("Gold", "Blue", "Rose"), n.color) { n.color = it }
    pick("Device", listOf("Phone", "Tablet", "Web"), n.device) { n.device = it }
    Row(Modifier.fillMaxWidth().padding(top = 16.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        Link(WpIcons.rotateCcw, "Reset") { n.reset() }
        ChoicePill("Show results", solid = true) { n.panel = null }
    }
}
