package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Margin.*

@Composable
internal fun DeskPanel(c: Conversation, margin: Margin, modifier: Modifier, compact: Boolean = false) {
    val n = c.journey.journal
    val desk = n.desk
    val p = n.current
    val splitView=view.split
    val close = { desk.show(null) }
    Column(modifier.padding(horizontal = 19.dp).padding(top = 9.dp, bottom = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        if (compact && !view.short) Handle()
        Row(Modifier.fillMaxWidth().height(52.dp), verticalAlignment = Alignment.CenterVertically) {
            val confirm = margin==VOICE && p.edit.pending && p.edit.session.check
            ThreadTitle(if(confirm) "Review changes" else margin.title, 19, FontWeight.Medium, Modifier.weight(1f))
            if (confirm && desk.live === p) VoiceStrip(c)
            Button(WpIcons.x, if (margin == SOURCE) "Close sources" else "Close margin", flat = true, click = close)
        }
        Crossfade(margin, animationSpec = tween(if (wp.reduceMotion) 0 else 175),
            modifier = Modifier.weight(1f, fill = !compact && !p.edit.session.check).fillMaxWidth()) { mode ->
            val scroll = rememberScrollState()
            LaunchedEffect(p,p.edit.stage,p.edit.session.task) { scroll.scrollTo(0) }
            Column(Modifier.fillMaxWidth().verticalScroll(scroll).padding(vertical = 6.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                when (mode) {
                    SOURCE -> JournalSources(c)
                    VOICE -> VoiceEditor(c)
                    CONNECT -> Connections(c)
                    OUTLINE -> {
                        WpText(p.name, 24f, ink, book = true)
                        p.order.forEachIndexed { i,block ->
                            Row(Modifier.fillMaxWidth().heightIn(min=44.dp).action("Go to block "+(i+1),shape) {
                                p.reveal(block)
                                p.draft.jump(block,true)
                                if (!splitView) close()
                            },verticalAlignment=Alignment.CenterVertically) {
                                ThreadTitle((i+1).toString(),14,modifier=Modifier.width(28.dp),color=dim)
                                ThreadTitle(block.label,16,if (block.kind=="Heading") FontWeight.Bold else FontWeight.Normal,
                                    Modifier.weight(1f), if (block==p.draft.active) gold else ink)
                            }
                        }
                        Link(WpIcons.plus,"Insert block") { close(); n.panel=JournalPanel.INSERT }
                        Link(WpIcons.gripVertical,"Arrange blocks") { c.journey.organizing=true;close() }
                    }
                    PRACTISE -> PracticeEditor(c)
                    DICTATE -> {
                        ThreadTitle(p.name, 17, FontWeight.Medium)
                        WpText("Sample transcript", 15f, gold)
                        Field(desk.dictation, "Transcript", 5, WpIcons.mic)
                        if (desk.dictation.text.isNotBlank()) ChoicePill("Insert at cursor", solid = true) {
                            val words = desk.dictation.text.toString()
                            if (p.draft.active.writable) p.draft.active.text.edit { replace(selection.min, selection.max, words) }
                            else p.insert(blockOf("Paragraph",words))
                            close()
                        }
                        Link(WpIcons.audioLines, "Talk to Ask", false) { desk.show(VOICE) }
                    }
                }
            }
        }
        if (margin == VOICE && p.edit.pending) {
            VoiceDecisions(n)
        }
    }
}

@Composable
private fun Connections(c: Conversation) {
    val n = c.journey.journal
    val desk = n.desk
    val page = n.current
    val target = desk.preview ?: n.related()
    val saved = page in desk.collection && target in desk.collection
    ThreadTitle("Across books", 15, color = gold)
    Column {
        for (entry in listOf(page, target)) {
            if (entry == target) {
                Row(Modifier.padding(start = 20.dp).height(37.dp), verticalAlignment = Alignment.CenterVertically) {
                    Spacer(Modifier.width(1.dp).fillMaxHeight().background(gold.copy(.65f)))
                    ThreadTitle(if (entry in page.links) "Linked" else "Possible connection", 14,
                        modifier = Modifier.padding(start = 20.dp), color = gold)
                }
            }
            Row(Modifier.fillMaxWidth().action("View " + entry.name, shape) {
                if (entry != page) c.openNote(entry, linked = true) else n.sources = true
            }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(13.dp)) {
                Jacket(entry.book, 43)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    ThreadTitle(entry.name, 17, FontWeight.Medium)
                    ThreadTitle(entry.location, 14, color = wp.colors.text2)
                }
                WpIconView(WpIcons.chevronRight, 15f, dim)
            }
        }
    }
    if (target.text.text.isNotBlank()) Quote("Personal note",target.text.text.toString())
    if (target.source.isNotBlank()) Quote(target.sourceLocation, target.source) { c.openNote(target, linked = true) }
    if (target !in page.links) Link(WpIcons.link, "Link these notes") { page.links.add(target) }
    else Link(WpIcons.check, "Follow link") { c.openNote(target, linked = true) }
    val split = view.split
    if (saved) Link(WpIcons.library, "Open collection") {
        n.openCollection()
        if (!split) c.returnToJournal()
    } else {
        Field(desk.collectionName, "Collection name", 1, WpIcons.library)
        if (desk.collectionName.text.isNotBlank()) ChoicePill("Collect both", solid = true) { n.collect(target) }
    }
    Section("Compare with")
    val needle = rememberTextFieldState()
    Field(needle,"Find another page")
    for (other in n.library.filter { it != page && it != target && it.name.contains(needle.text,true) }.take(10)) {
        Link(WpIcons.bookOpen, other.name, false) { desk.preview = other }
    }
}

@Composable
internal fun GuideBlock(c: Conversation, p: JournalPage, guide: TideGuide) {
    val n = c.journey.journal
    val d = n.desk
    val question = p.prompt
    Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        ThreadTitle("Study guide", 17, FontWeight.Medium, Modifier.weight(1f), gold)
        Link(if (d.offline) WpIcons.wifiOff else WpIcons.download, if (d.offline) "Offline copy" else "Keep offline", false) {
            d.offline = !d.offline
            if (d.offline) d.stop()
        }
    }
    if (d.textOnly) {
        WpText("In the novel", 16f, gold)
        Prose(guide.story.text.toString())
        WpText("In nature", 16f, gold)
        Prose(guide.science.text.toString())
        WpText("Test yourself", 16f, gold)
        Prose(question.question.text.toString())
        Link(WpIcons.layoutGrid, "Interactive view") { d.textOnly = false }
        return
    }
    Row(Modifier.padding(vertical = 10.dp).frost().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
        listOf("Compare", "Practise").forEachIndexed { i, name ->
            val selected = guide.section == i
            Box(Modifier.height(44.dp).action(name) { guide.section = i }
                .background(if (selected) ink.copy(.14f) else androidx.compose.ui.graphics.Color.Transparent, pill)
                .padding(horizontal = 18.dp), contentAlignment = Alignment.Center) {
                ThreadTitle(name, 15, FontWeight.Medium, color = if (selected) ink else wp.colors.text2)
            }
        }
    }
    if (guide.section == 0) {
        @Composable fun entry(index: Int, modifier: Modifier) {
            val novel = index == 0
            Column(modifier) {
                Row(Modifier.fillMaxWidth().action(if (novel) "Inspect the novel" else "Inspect the science", shape) {
                    n.desk.passage = if (novel) p else n.science
                    n.sources = true
                }.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Jacket(if (novel) 0 else 3, 38)
                    Column(Modifier.weight(1f)) {
                        ThreadTitle(if (novel) "In the novel" else "In nature", 17, FontWeight.Medium)
                        ThreadTitle(if (novel) "The River Gate · Ch. 2" else "A World of Tides · Ch. 1", 14, color = gold)
                    }
                }
                PaperField(if (novel) guide.story else guide.science, false)
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            if (maxWidth >= 530.dp) Row(horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                entry(0, Modifier.weight(1f))
                entry(1, Modifier.weight(1f))
            } else Column { entry(0, Modifier.fillMaxWidth()); entry(1, Modifier.fillMaxWidth()) }
        }
    } else {
        ThreadTitle("Test yourself", 15, color = gold)
        PaperField(question.question, false)
        if (guide.revealed) PaperField(question.answer, false)
        Link(WpIcons.eye, if (guide.revealed) "Hide answer" else "Reveal answer") { guide.revealed = !guide.revealed }
        Link(WpIcons.lightbulb, "Review this card") { n.review(c) }
    }
    Link(WpIcons.type, "Text view", false) { d.textOnly = true }
}
