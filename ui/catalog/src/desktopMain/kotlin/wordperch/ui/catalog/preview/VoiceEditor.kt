package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.VoiceStage.*

@Composable
internal fun RevisionMark(n: Journal) {
    val page = n.current
    val edit = page.edit
    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp).background(gold.copy(.07f), shape).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)) {
        ThreadTitle("Proposed changes", 14, FontWeight.Medium, color = gold)
        if (edit.link) ThreadTitle("↗  " + n.editorLink().name, 17)
        if (edit.reviseWords && page.text.text.toString() == NOTE) WpText(suggested, 17f, ink, book = true)
        if (edit.question) WpText(JournalEdit.QUESTION, 17f, ink, book = true)
        if (edit.topic) ThreadTitle("+  Time", 16)
        if (edit.count == 0) WpText("No changes selected", 16f, wp.colors.text2)
    }
}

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
internal fun VoiceEditor(c: Conversation) {
    val n = c.journey.journal
    val d = n.desk
    val p = n.current
    val other = n.editorLink()
    val edit = p.edit
    val live = d.live == p
    val proposed = edit.stage == PROPOSED || edit.stage == REVISED
    val pending = proposed || edit.stage == INTERRUPTED
    val original = p === n.first
    val compact = view.h < 700 || pending && (!view.split || view.portraitTablet)
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (compact) 8.dp else 13.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WpIconView(WpIcons.bookOpen, 16f, gold)
            ThreadTitle(if (original) "This book  ·  Through chapter 7" else "This note  ·  Chapter " + p.chapter, 14, color = gold)
        }
        if (d.offline && !live) {
            WpText("Voice is offline. You can keep writing.", 19f, ink, book = true)
            Link(WpIcons.refreshCw, "Reconnect") { d.offline = false }
            return
        }
        if (!live && edit.stage != APPLIED) {
            WpText("What would you like to work on?", 28f, ink, book = true, lineHeight = 1.23f)
            WpText("Talk through a connection or organize this page. Review each change before it goes into your notes.",
                16f, wp.colors.text2, lineHeight = 1.46f)
            ChoicePill("Start voice editor", solid = true, icon = WpIcons.audioLines) { d.start(p) }
            Link(WpIcons.messageCircle, "Continue in Ask", false) { d.show(null); c.discussNote() }
            WpText("Simulated conversation. Microphone stays off.", 14f, dim)
            return
        }
        if (live) {
            val state = when {
                d.muted -> "Muted"
                edit.stage == LISTENING || edit.stage == INTERRUPTED -> "Listening"
                pending -> "Review together"
                else -> "Here when you’re ready"
            }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                ThreadTitle(state, 17, FontWeight.Medium, Modifier.weight(1f))
                VoiceStrip(c)
            }
            if (edit.stage == PROPOSED && original) Link(WpIcons.audioLines, "Interrupt", false) { edit.interrupt() }
            if (!d.muted && !compact) Ribbon(c, Modifier.fillMaxWidth().height(if (pending) 54.dp else 95.dp))
        }
        if (edit.stage == LISTENING || pending) {
            val interrupted = edit.stage == INTERRUPTED || edit.stage == REVISED
            val request = when {
                interrupted -> "Keep my wording. Just link the pages."
                original -> "Find the connection to Elin’s map. What am I missing?"
                else -> "Find a connection for this page."
            }
            WpText("“" + request + "”", if (pending) 18f else 23f, ink, book = true, lineHeight = 1.32f)
            when (edit.stage) {
                LISTENING -> if (!d.muted) ChoicePill("Preview changes", solid = true) {
                    edit.link = p.parts.none { it.linked == other }
                    edit.topic = false
                    edit.reviseWords = false
                    edit.question = original
                    if (!edit.link && !original) edit.topic = "Time" !in p.topics
                    edit.stage = PROPOSED
                }
                INTERRUPTED -> if (!d.muted) ChoicePill("Revise proposal", solid = true) { edit.revise() }
                else -> Unit
            }
            if (proposed) {
                WpText(when {
                    edit.stage == REVISED -> "I’ll keep the text as written. You can still choose which changes to apply."
                    original -> "Elin measures time on the map. Jory gives his time to Mara. Could that be the connection?"
                    else -> "Compare this passage with " + other.name + ". Keep only the changes that help."
                }, 16f, wp.colors.text2, lineHeight = 1.4f)
                if (p.parts.none { it.linked == other }) CheckChange("Link “" + other.name + "”", edit.link) { edit.link = !edit.link }
                if (original) CheckChange("Add a question", edit.question) { edit.question = !edit.question }
                if (original && p.text.text.toString() == NOTE && p.previous == null && edit.stage == PROPOSED) {
                    CheckChange("Suggest wording", edit.reviseWords) { edit.reviseWords = !edit.reviseWords }
                    if (edit.reviseWords) WpText(suggested, 16f, wp.colors.text2, book = true)
                }
                if ("Time" !in p.topics) CheckChange("Add Time", edit.topic) { edit.topic = !edit.topic }
            }
        } else if (edit.stage == APPLIED) {
            WpText("Changes saved", 25f, ink, book = true)
            edit.linked?.let { WpText("Linked to " + it.name, 17f, ink) }
            if (edit.reviseWords && p.applied == suggested) WpText("Revised the selected sentence.", 16f, wp.colors.text2)
            if (edit.tagged) WpText("Added Time alongside your existing topics.", 16f, wp.colors.text2)
            if (edit.inserted != null) WpText("Added a question to your page.", 16f, wp.colors.text2)
            Link(WpIcons.rotateCcw, "Undo these changes") { edit.undo(p) }
            Link(WpIcons.bookOpen, "Check the passage", false) { n.sources = true }
        } else if (edit.stage == UNDONE) {
            WpText("Changes undone", 25f, ink, book = true)
            WpText("Your own writing is still here.", 17f, wp.colors.text2)
            Link(WpIcons.audioLines, "Keep talking") { d.start(p) }
        }
    }
}

@Composable
private fun CheckChange(label: String, checked: Boolean, toggle: () -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = 44.dp).action(label, shape, click = toggle),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        WpIconView(if (checked) WpIcons.circleCheck else WpIcons.plus, 20f, if (checked) gold else dim)
        WpText(label, 16f, ink, Modifier.weight(1f))
    }
}


@Composable
internal fun VoiceDecisions(n: Journal) {
    val d = n.desk
    val p = n.current
    val edit = p.edit
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically) {
        val wording = edit.reviseWords && p.text.text.toString() == NOTE && p.previous == null
        if (edit.question || (edit.link && p.parts.none { it.linked == n.editorLink() }) ||
            (edit.topic && "Time" !in p.topics) || wording) ChoicePill("Apply selected", solid = true) { edit.apply(p, n.editorLink()) }
        Link(WpIcons.x, "Discard", false) { d.stop(); edit.stage = READY }
    }
}
