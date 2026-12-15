package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*

/** Deterministic rehearsal of the edit contract. No audio, model, network or persistence. */
internal class EditTurn(val request: String, val reply: String) {
    var outcome by mutableStateOf("")
}

internal class EditSession {
    val message = TextFieldState()
    val turns = mutableStateListOf<EditTurn>()
    var expanded by mutableStateOf(false)
    var tagName by mutableStateOf("Time")
    var task by mutableStateOf("")
    var detail by mutableStateOf("")
    var before by mutableStateOf("")
    var after by mutableStateOf("")
    var heading by mutableStateOf(false)
    var offeredMove by mutableIntStateOf(0)
    var offeredQuestion by mutableStateOf(false)
    var offeredRewrite by mutableStateOf(false)
    var offeredLink by mutableStateOf(false)
    var offeredTag by mutableStateOf(false)
    var move by mutableIntStateOf(0)
    var previous by mutableStateOf<NoteBlock?>(null)
    var atTop by mutableStateOf(false)
    var picked by mutableStateOf<JournalPage?>(null)
    var chooseLink by mutableStateOf(false)
    var check by mutableStateOf(false)
    var questionText by mutableStateOf(JournalEdit.QUESTION)
    var addedTitle by mutableStateOf<NoteBlock?>(null)
    var appliedText by mutableStateOf(false)
    var changedPosition by mutableStateOf(false)
    var notice by mutableStateOf("")
    val concrete get() = task.isNotEmpty()
    val count get() = listOf(addedTitle != null, appliedText, changedPosition).count { it }
    fun needsReview(p: JournalPage): Boolean {
        val edit=p.edit
        return edit.target?.let { it !in p.order } == true ||
            edit.reviseWords && edit.anchor(p).text.text.toString()!=before ||
            move!=0 && p.order.indexOf(edit.anchor(p))+move !in p.order.indices
    }
    fun finish(outcome: String) {
        turns.lastOrNull()?.outcome = outcome
    }
    fun clearReceipt() {
        addedTitle=null
        appliedText=false
        changedPosition=false
    }
    fun propose(n: Journal, instruction: String) {
        val page=n.current
        val e=page.edit
        val raw=instruction.trim()
        if (raw.isEmpty()) return
        val words=raw.substringBefore(':').lowercase()
        val continuing=(e.pending || e.stage==VoiceStage.INTERRUPTED) && e.target in page.order
        val follow=continuing && listOf("also ","keep ","only ","just ","instead ","change that").any(words::startsWith)
        val b=if (follow) e.anchor(page) else page.draft.active
        if (continuing && words in listOf("cancel","stop","discard","never mind")) {
            e.interrupt()
            notice="Nothing changed."
            turns.add(EditTurn(raw,notice))
            message.setTextAndPlaceCursorAtEnd("")
            check=false
            return
        }
        if (continuing && words.startsWith("also ") && !needsReview(page)) {
            if (words.contains("question")) {
                e.question=true
                offeredQuestion=true
                questionText=raw.substringAfter(':',"").trim().ifBlank { "What evidence supports this?" }
                turns.add(EditTurn(raw,"Keep the proposal and add “$questionText”"))
                e.stage=VoiceStage.REVISED
                notice=""
                message.setTextAndPlaceCursorAtEnd("")
                check=false
                return
            }
        }
        val phrase=raw.substringAfter(':',"").trim()
        task=raw
        if (e.pending) finish("Revised")
        val priorTitle = detail
        before=b.text.text.toString()
        val selection=b.text.selection
        val line=before.substring(selection.min,selection.max).ifBlank { before }.trim()
        val keyword=line.split(" ").firstOrNull { it.length>=5 }?.trim('.',',','?')
        val title=line.substringBefore(".").substringBefore("?").take(40).trim()
        notice=""
        picked=null
        chooseLink=false
        e.target=b
        e.link="link" in words || "connect" in words
        if ("tag" in words) {
            tagName=phrase.ifBlank { raw.substringAfter('#',"").trim() }
                .trimStart('#').ifBlank { if(page===n.first) "Time" else keyword ?: "Reading" }
        }
        e.topic="tag" in words && tagName !in page.topics
        e.question="question" in words || "study" in words
        heading="section" in words || "heading" in words || "organize" in words || "outline" in words
        move=when {
            ("move" in words || "shift" in words) && "up" in words -> -1
            ("move" in words || "shift" in words) && "down" in words -> 1
            else -> 0
        }
        if (move!=0 && page.order.indexOf(b)+move !in page.order.indices) {
            notice="That paragraph is already at the edge. Choose a different line."
            move=0
        }
        e.reviseWords=b.writable && ("rewrite" in words || "replace" in words || "rephrase" in words)
        val replacement=phrase.ifBlank { if (page===n.first && before==NOTE) suggested else "My interpretation — "+line }
        after=if (selection.collapsed) replacement else before.replaceRange(selection.min,selection.max,replacement)
        detail = when {
            !heading -> ""
            phrase.isNotBlank() -> phrase
            "keep" in words && priorTitle.isNotEmpty() -> priorTitle
            else -> title.ifBlank { "Notes and questions" }
        }
        questionText=if (e.question && !heading && !e.reviseWords && phrase.isNotEmpty()) phrase
            else if (keyword!=null) "What evidence supports the idea about “$keyword”?"
            else "What evidence would change my mind?"
        if (e.link) {
            picked=n.library.firstOrNull { it!==page && it.name.lowercase() in words }
                ?: n.library.firstOrNull { it!==page && keyword!=null && it.searchable().any { x -> x.contains(keyword,true) } }
                ?: n.related()
        }
        offeredMove=move
        offeredQuestion=e.question
        offeredRewrite=e.reviseWords
        offeredLink=e.link
        offeredTag=e.topic
        if (e.count==0 && !heading && move==0 && notice.isEmpty())
            notice="Try “Make a section”, “Move up”, “Link a note”, “Tag: Memory”, “Add a question” or “Rewrite: your text”."
        val summary = listOfNotNull(
            if (heading) "Heading “$detail”" else null,
            if (move != 0) "Move " + if (move > 0) "down" else "up" else null,
            if (e.link) "Link to “${picked?.name}”" else null,
            if (e.question) questionText else null,
            if (e.reviseWords) "New wording “$after”" else null,
            if (e.topic) "Tag as $tagName" else null
        )
        turns.add(EditTurn(raw, notice.ifEmpty { summary.joinToString(" · ") }))
        e.stage=if (notice.isEmpty()) VoiceStage.PROPOSED else VoiceStage.LISTENING
        message.setTextAndPlaceCursorAtEnd("")
        check=false
        if(e.pending) page.draft.jump(b)
    }
    fun apply(p: JournalPage,b: NoteBlock,blocks: MutableList<NoteBlock>) {
        if (move!=0) {
            val i=blocks.indexOf(b)
            previous=blocks.getOrNull(i-1)
            atTop=i==0
            blocks.add(i+move,blocks.removeAt(i))
            changedPosition=true
        }
        if (heading) {
            addedTitle=blockOf("Heading",detail).also { blocks.add(blocks.indexOf(b),it) }
        }
        if(p.edit.reviseWords && b.text.text.toString()==before) {
            b.text.setTextAndPlaceCursorAtEnd(after)
            appliedText=true
        }
    }
    fun undo(b: NoteBlock,blocks: MutableList<NoteBlock>) {
        addedTitle?.let {
            if(it.text.text.toString()==detail) blocks.remove(it)
            else notice="Kept the heading you edited."
        }
        if(changedPosition && b in blocks && (atTop || previous in blocks)) {
            blocks.remove(b)
            blocks.add(if(atTop) 0 else blocks.indexOf(previous)+1,b)
        }
        if (appliedText && b in blocks) {
            if(b.text.text.toString()==after) b.text.setTextAndPlaceCursorAtEnd(before)
            else notice="Kept your later wording. Earlier text was “"+before+"”"
        }
        clearReceipt()
    }
}
