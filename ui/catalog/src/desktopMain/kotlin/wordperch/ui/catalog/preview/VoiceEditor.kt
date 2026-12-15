package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

import wordperch.ui.catalog.preview.VoiceStage.*

@Composable
internal fun VoiceStrip(c: Conversation, reopen: (() -> Unit)? = null) {
    val desk = c.journey.journal.desk
    Row(Modifier.padding(vertical = 5.dp).frost().padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (reopen != null) Row(Modifier.action("Return to voice editor", click = reopen).height(44.dp).padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpIconView(WpIcons.audioLines, 20f, gold)
            ThreadTitle(if (desk.muted) "Muted" else "Voice editor", 15)
        }
        Button(if (desk.muted) WpIcons.micOff else WpIcons.mic, if (desk.muted) "Unmute" else "Mute", flat = true) {
            desk.muted = !desk.muted
        }
        Button(WpIcons.square, "End session", solid = true, size = 38, glyph = 16) {
            desk.stop()
            desk.show(null)
        }
    }
}


@Composable
internal fun RevisionMark(n: Journal, before: Boolean = false) {
    val p=n.current
    val e=p.edit
    val s=e.session
    if (before && !s.heading && s.move != -1) return
    if (!before && e.count>0 && !e.link && !e.question && !e.topic && !e.reviseWords && s.move!=1) return
    Column(Modifier.fillMaxWidth().padding(vertical=6.dp).background(gold.copy(.08f),shape).padding(14.dp),
        verticalArrangement=Arrangement.spacedBy(6.dp)) {
        ThreadTitle("Proposed changes",14,FontWeight.Medium,color=gold)
        if (before) {
            if (s.heading) WpText(s.detail,23f,ink,book=true)
            if (s.move<0) ThreadTitle("↑  Move this paragraph up",16)
        } else {
            if (s.move>0) ThreadTitle("↓  Move this paragraph down",16)
            if (e.reviseWords) WpText(if (s.concrete) s.after else suggested,17f,ink)
            if (e.link) ThreadTitle("↗  "+(s.picked ?: n.editorLink()).name,17)
            if (e.question) WpText(s.questionText,17f,ink,book=true)
            if (e.topic) ThreadTitle("+  "+s.tagName,16)
            if (e.count==0) ThreadTitle("No changes selected",16)
        }
    }
}

@Composable
private fun CheckChange(label: String, checked: Boolean, toggle: () -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min=44.dp).action(label,shape,click=toggle),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(10.dp)) {
        WpIconView(if(checked) WpIcons.circleCheck else WpIcons.square,19f,if(checked) gold else dim)
        WpText(label,16f,ink,Modifier.weight(1f))
    }
}

@Composable
internal fun VoiceEditor(c: Conversation) {
    val n=c.journey.journal
    val d=n.desk
    val p=n.current
    val e=p.edit
    val s=e.session
    val live=d.live==p
    val compact=view.h<700 || !view.split || view.portraitTablet
    val original=p===n.first && !s.concrete
    val anchor=if (e.pending) e.anchor(p) else p.draft.active
    val other=s.picked ?: n.editorLink()
    fun request(text:String) {
        val edit=if (e.stage==APPLIED || e.stage==UNDONE) p.nextProposal() else e
        edit.session.propose(n,text)
    }
    Column(Modifier.fillMaxWidth(), verticalArrangement=Arrangement.spacedBy(if (compact) 6.dp else 10.dp)) {
        if (d.offline) {
            WpText("Offline · You can keep writing.",18f,ink)
            Link(WpIcons.refreshCw,"Reconnect") { d.offline=false }
            return
        }
        if (compact && e.pending && s.check) return
        if(live) {
            Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
                ThreadTitle(when {
                    d.muted -> "Muted"
                    e.pending -> "Review together"
                    else -> "Listening"
                },16,FontWeight.Medium,Modifier.weight(1f))
                VoiceStrip(c)
            }
            if (!d.muted && !compact) Ribbon(c,Modifier.fillMaxWidth().height(if(e.pending) 46.dp else 70.dp))
        }
        if (!e.pending && !live) {
            WpText(if(e.stage==READY) "Let’s work on this page" else "Edit with Ask",25f,ink,book=true)
            ChoicePill("Start voice editor",solid=true,icon=WpIcons.audioLines) { d.start(p) }
            WpText("Voice rehearsal · Your microphone stays off.",14f,dim)
        }
        if (e.pending) {
            val where = p.order.indexOf(anchor)+1
            ThreadTitle("Block $where  ·  "+anchor.kind,14,FontWeight.Medium,color=gold)
            WpText(anchor.label.take(150),17f,ink,book=true,lineHeight=1.3f)
            if(s.task.isNotEmpty()) WpText("“"+s.task+"”",16f,wp.colors.text2)
            if(s.detail.isNotEmpty()) CheckChange("Insert heading above · "+s.detail,s.heading) { s.heading=!s.heading }
            if(s.offeredMove!=0) CheckChange(if(s.offeredMove==-1) "Move up one block" else "Move down one block",s.move!=0) { s.move=if(s.move==0) s.offeredMove else 0 }
            if(s.offeredRewrite) CheckChange("Replace with “"+s.after+"”",e.reviseWords) { e.reviseWords=!e.reviseWords }
            if (s.offeredLink || !s.concrete) {
                if (p.parts.none { it.linked==other }) CheckChange("Link “"+other.name+"”",e.link) { e.link=!e.link }
                if(e.link) {
                    Link(WpIcons.bookOpen,if(s.chooseLink) "Hide pages" else "Choose another page",false) { s.chooseLink=!s.chooseLink }
                    if(s.chooseLink) {
                        val search=rememberTextFieldState()
                        Field(search,"Find another note")
                        for(page in n.library.filter { it!==p && it.name.contains(search.text,true) }.take(5))
                            Link(WpIcons.link,page.name,false) { s.picked=page;s.chooseLink=false }
                    }
                }
            }
            if (original || s.offeredQuestion) {
                CheckChange("Add a question",e.question) { e.question=!e.question }
                if (e.question) WpText(s.questionText,16f,wp.colors.text2)
            }
            if (original && p.text.text.toString()==NOTE && p.previous==null && e.stage==PROPOSED) {
                CheckChange("Suggest wording",e.reviseWords) { e.reviseWords=!e.reviseWords }
                if (e.reviseWords) WpText(suggested,16f,ink)
            }
            if (s.tagName !in p.topics && (!s.concrete || s.offeredTag)) CheckChange("Add "+s.tagName,e.topic) { e.topic=!e.topic }
            if (original && e.stage==PROPOSED) WpText("Elin measures time on the map. Jory gives his time to Mara. Could that be the connection?",16f,wp.colors.text2)
            if (e.pending) Link(WpIcons.audioLines,"Interrupt",false) { e.interrupt(); s.check=false }
        } else {
            if (e.stage==INTERRUPTED) {
                WpText("Your page is unchanged. What should I keep?",17f,ink)
                if (!s.concrete) ChoicePill("Revise proposal",solid=true) { e.revise() }
            }
            if (e.stage==APPLIED || e.stage==UNDONE) {
                WpText(if(e.stage==APPLIED) "Changes applied" else "Changes undone",22f,ink,book=true)
                if(e.stage==APPLIED) {
                    e.linked?.let { ThreadTitle("Linked to "+it.name,16) }
                    if(e.tagged) ThreadTitle("Added "+s.tagName,16)
                    Link(WpIcons.rotateCcw,"Undo these changes") { e.undo(p) }
                } else if(p.accepted.isNotEmpty()) {
                    Link(WpIcons.rotateCcw,"Undo previous edit") { p.edit=p.accepted.removeLast(); p.edit.undo(p) }
                }
                if(p.source.isNotBlank()) Link(WpIcons.bookOpen,"Check the passage",false) { n.sources=true }
            }
            if(s.notice.isNotEmpty()) WpText(s.notice,16f,gold)
            val line=p.draft.selected.ifBlank { anchor.label }
            ThreadTitle(if (p.draft.selected.isNotBlank()) "Selected text" else "Working on block "+(p.order.indexOf(anchor)+1),14,color=gold)
            WpText(line.take(120),17f,ink,book=true)
            if (live && !d.muted && e.stage==LISTENING && s.notice.isBlank()) {
                WpText(if(original) "“Find the connection to Elin’s map.”" else "“Help me organize this paragraph.”",16f,wp.colors.text2)
                ChoicePill("Preview changes",solid=true) {
                    if(original) {
                        e.target=anchor
                        e.link=p.parts.none { it.linked==other }
                        e.topic=false; e.reviseWords=false; e.question=true
                        e.stage=PROPOSED
                        s.turns.add(EditTurn("Connect this thought to Elin’s map.","Link the map and add a question."))
                    } else request("Make a section and add a question")
                }
            }
        }
        if (!s.check) {
            Row(verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(6.dp)) {
                Box(Modifier.weight(1f)) { Field(s.message,"Ask for an edit",3,WpIcons.penLine) }
                if (s.message.text.isNotBlank()) Button(WpIcons.arrowUp,"Send instruction",solid=true) { request(s.message.text.toString()) }
            }
            if(!e.pending) {
                for (action in listOf("Make a section","Add a question","Link a note") +
                    (if (p.order.indexOf(anchor)>0) listOf("Move up") else if(p.order.size>1) listOf("Move down") else emptyList()))
                    Link(WpIcons.plus,action,false) { request(action) }
            }
            if(s.turns.isNotEmpty()) {
                Link(WpIcons.history,"Conversation · "+s.turns.size,false) { s.expanded=!s.expanded }
                if(s.expanded) for (turn in s.turns) {
                    Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                    WpText("“"+turn.request+"”",17f,ink,book=true)
                    WpText(turn.reply,16f,wp.colors.text2)
                    if(turn.outcome.isNotBlank()) ThreadTitle(turn.outcome,14,color=gold)
                }
            }
            if (!live) Link(WpIcons.messageCircle,"Continue in Ask",false) { d.show(null);c.discussNote() }
        }
    }
}

@Composable
internal fun VoiceDecisions(n: Journal) {
    val p=n.current
    val e=p.edit
    val s=e.session
    val compact=!view.split || view.portraitTablet || view.h<700
    val stale=if (s.concrete) s.needsReview(p) else e.reviseWords && p.text.text.toString()!=NOTE
    val other=s.picked ?: n.editorLink()
    val labels = listOfNotNull(
        if(s.heading) "Heading · "+s.detail else null,
        if(s.move!=0) "Move paragraph "+if(s.move>0) "down" else "up" else null,
        if(e.reviseWords) "Rewrite · "+(if(s.concrete) s.after else suggested) else null,
        if(e.link) "Link · "+other.name else null,
        if(e.question) "Question · "+s.questionText else null,
        if(e.topic) "Topic · "+s.tagName else null)
    Column(Modifier.fillMaxWidth().background(sheet,shape).padding(horizontal=10.dp,vertical=5.dp)) {
        if (stale) {
            WpText("This paragraph changed. Check your latest wording.",15f,gold)
            if (s.concrete && e.target in p.order) Link(WpIcons.refreshCw,"Review latest text") {
                p.draft.jump(e.anchor(p))
                s.propose(n,s.task)
            }
        }
        if (compact && s.check) {
            Column(Modifier.heightIn(max=if(view.short) 156.dp else 282.dp).verticalScroll(rememberScrollState()),
                verticalArrangement=Arrangement.spacedBy(10.dp)) {
                ThreadTitle("At block "+(p.order.indexOf(e.anchor(p))+1),14,color=gold)
                WpText(e.anchor(p).label,16f,wp.colors.text2)
                for(label in labels) WpText(label,16f,ink,Modifier.padding(top=5.dp))
            }
        }
        Row(horizontalArrangement=Arrangement.spacedBy(6.dp),verticalAlignment=Alignment.CenterVertically) {
            if (!stale && labels.isNotEmpty()) {
                if(compact && !s.check) ChoicePill("Review · "+labels.size,solid=true) { s.check=true }
                else ChoicePill("Apply selected",solid=true) { e.apply(p,other);s.check=false }
            }
            if (s.check) Link(WpIcons.chevronLeft,"Edit",false) { s.check=false }
            else Link(WpIcons.x,"Discard",false) { s.finish("Discarded"); p.nextProposal().stage=if(n.desk.live==p) LISTENING else READY }
        }
    }
}
