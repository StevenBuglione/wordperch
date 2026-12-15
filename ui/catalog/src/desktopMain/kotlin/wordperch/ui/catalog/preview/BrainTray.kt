package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

@Composable
internal fun BrainTray(c: Conversation,tray: Tray) {
    val lab=c.lab
    key(tray) {
        Column(Modifier.widthIn(max=if (wp.isTv) 980.dp else 630.dp).fillMaxWidth()
            .verticalScroll(rememberScrollState()).padding(vertical=gap),
            verticalArrangement=Arrangement.spacedBy(gap*.48f)) {
            when(tray) {
                Tray.MENU -> {
                    Heading("This conversation","Explore")
                    Item("Save discovery","Keep this answer with its sources",WpIcons.bookmark) { lab.proposeSave() }
                    Item("Earlier ideas","Return to a step",WpIcons.history,true) { lab.tray=Tray.HISTORY }
                    Item("Discoveries","Saved in this example",WpIcons.bookmark) { lab.go(DISCOVERIES) }
                    Item("Look beyond the book","Review the search first",WpIcons.search) { lab.go(RESEARCH) }
                    Item("Suggestion settings",icon=WpIcons.settings) { lab.go(NUDGE) }
                    Item("Text only","Preview a missing visual",WpIcons.bookOpen) { lab.go(UNAVAILABLE) }
                }
                Tray.PROMPTS -> {
                    Heading("Preview questions","Where next?")
                    if (lab.input.text.isNotBlank()) Prose("This demo understands a few sample questions. Your draft is still here.")
                    val prompts=listOf("Who does Mara trust?","Who is her mother?","Show the timeline",
                        "What if Jory had left?","Compare books","Show me a subscription model",
                        "Challenge my assumptions","Write a plan","Quiz me")
                    prompts.forEachIndexed { i,q ->
                        Item(q,first=i==0) { lab.input.setTextAndPlaceCursorAtEnd(""); lab.ask(q) }
                    }
                }
                Tray.HISTORY -> {
                    Heading("Conversation","Earlier ideas")
                    lab.history.indices.reversed().forEach { i ->
                        val step=lab.history[i]
                        Item(ideaTitle(step),step.question.ifEmpty { "Step "+(i+1) },first=i==lab.history.lastIndex) {
                            lab.revisit(i)
                        }
                    }
                }
                Tray.SAVE -> {
                    Heading("Discoveries","Save this idea?", "Keep this version with its sources and edits until you restart the example.")
                    Field(lab.saveName,"Discovery name",icon=WpIcons.bookmark)
                    if (lab.saveName.text.isNotBlank()) ChoicePill("Save",true,true,WpIcons.check) { lab.save() }
                }
                Tray.REMOVE -> {
                    Heading("Remove discovery",lab.saved[lab.removing].title,"Remove only this saved version from the example?")
                    ChoicePill("Remove",true,true,WpIcons.trash2) {
                        lab.saved.removeAt(lab.removing)
                        lab.tray=null
                    }
                }
                Tray.VOICE -> error("Voice shares the visual workspace")
            }
            Link(WpIcons.chevronLeft,"Return to discussion") { lab.back() }
        }
    }
}

@Composable
internal fun VoiceDock(c: Conversation) {
    val lab=c.lab
    val question=when(lab.page) {
        KINSHIP -> "Show me the timeline."
        THREADLINE -> "What if Jory had left?"
        SIMULATE -> "What if churn drops to 5%?"
        CRITIQUE -> "Write a plan."
        FORK -> "Compare books."
        CONTRAST -> "Look up local tide tables."
        else -> "Who was her mother?"
    }
    LaunchedEffect(lab.voiceRunning) {
        if (lab.voiceRunning) {
            delay(3100)
            if (lab.voiceRunning && lab.tray==Tray.VOICE) lab.ask(question)
        }
    }
    Column(Modifier.widthIn(max=if (wp.isTv) 1040.dp else 700.dp).fillMaxWidth().frost(shape)
        .padding(horizontal=gap,vertical=gap*.5f),horizontalAlignment=Alignment.CenterHorizontally) {
        WpText(if (lab.voiceRunning) "Simulated speech…" else "Voice sample   ·   Mic off",meta,accent)
        WpText("“"+question+"”",bodySize,ink,Modifier.padding(vertical=6.dp),book=true)
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            Button(WpIcons.x,"Exit voice preview") { lab.back() }
            Ribbon(c,Modifier.weight(1f).height(if (wp.isTv) 72.dp else 48.dp))
            if (lab.voiceRunning) ChoicePill("Stop",true,true,WpIcons.square) { lab.voiceRunning=false }
            else ChoicePill("Play sample",true,true,WpIcons.audioLines) { lab.voiceRunning=true }
        }
    }
}
