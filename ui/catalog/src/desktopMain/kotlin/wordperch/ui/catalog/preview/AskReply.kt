package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.BOOKS
import wordperch.ui.catalog.preview.Place.PAGE
import wordperch.ui.kit.*
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import wordperch.ui.catalog.preview.AskTurn.*

internal val AskTurn.hasFigure get() = this in listOf(DISCOVER, BOND, TIME, WHAT_IF, COMPARE, QUIZ, GUIDE)
internal val AskTurn.recap get() = this in listOf(RETURN, WATCH, HAND)

@Composable
internal fun AskBody(c: Conversation, modifier: Modifier, companion: Boolean = false) {
    val turn = c.askTurn ?: return
    val thread = c.askThread
    val tv = wp.isTv
    val short = view.short
    val ms = if (wp.reduceMotion) 0 else 285
    val dock = !tv && !short && (!companion || view.h <= 650) && turn.hasFigure
    val room = (tv || short) && turn.hasFigure
    if (turn.recap) return AskRecap(c, turn, modifier)
    val show = remember(turn) { Animatable(if (ms == 0) 1f else 0f) }
    LaunchedEffect(turn) { show.animateTo(1f, tween(ms)) }
    val entry = Modifier.graphicsLayer {
        translationY = (1f-show.value) * if (tv) 24.dp.toPx() else 9.dp.toPx()
        alpha = show.value
    }
    @Composable fun words(compact: Boolean) {
        val heading = when { tv -> 66f; short -> 24f; view.split -> 37f; else -> 27f }
        val body = when { tv -> if (room) 36f else 45f; short -> 16f; view.split -> 20f; else -> 17f }
        val space = if (tv) 28.dp else if (short) 6.dp else 15.dp
        val text = thread.prompt
        if (!tv && thread.latest.clips.isNotEmpty() && turn !in listOf(WAIT, OFFLINE)) {
            WpText(thread.latest.clips, 15f, gold, Modifier.padding(bottom = 8.dp))
        }
        if (tv || short) WpText(text, if (tv) 32f else 15f, wp.colors.text2)
        else {
            if (thread.messages.size > 1) {
                Link(if (thread.expanded) WpIcons.chevronDown else WpIcons.chevronRight,
                    if (thread.expanded) "Hide earlier messages" else "Earlier messages", false) {
                    thread.expanded = !thread.expanded
                }
                if (thread.expanded) for (i in 0 until thread.messages.lastIndex) {
                    Question(thread.messages[i].question, view.wide)
                    WpText(thread.messages[i].answer, body, wp.colors.text2, Modifier.padding(vertical = 16.dp), lineHeight = 1.45f)
                }
            }
            Question(text, view.wide)
        }
        Spacer(Modifier.height(space))
        val stopped = turn == OFFLINE && c.ask.stopped
        if (turn != WHY && turn != WAIT) WpText(if (stopped) "Stopped" else thread.latest.heading, heading, ink,
            Modifier.padding(bottom=space), book = true, lineHeight = 1.14f)
        if (turn == WHAT_IF) WpText("Hypothetical", if (tv) 28f else 15f, gold, Modifier.padding(bottom=space))
        if (turn == DISCOVER && thread.latest.books.library && (tv || companion || short)) {
            val active = thread.event
            Column(verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp)) {
                val reasons = if (short) listOf("Mara has until high tide.", "A missing light calls a keeper home.",
                    "The Moon pulls on the ocean.") else listOf("The tide gives Mara a deadline at the river gate.",
                    "In The Last Light, the missing beacon draws a daughter home.",
                    "A World of Tides explains how the Moon sets the water in motion.")
                reasons.forEachIndexed { i, reason ->
                    Row(Modifier.fillMaxWidth().action("Inspect " + titles[thread.latest.books.matches[i]], shape) {
                        thread.event = i
                    }.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        WpText((i + 1).toString(), if (tv) 27f else 15f, if (i == active) gold else dim,
                            Modifier.width(if (tv) 46.dp else 25.dp))
                        WpText(reason, body, if (i == active) gold else wp.colors.text2, Modifier.weight(1f), book = tv, lineHeight = 1.34f)
                    }
                }
            }
        } else WpText(when {
            stopped -> "Your question and attachment are still here."
            turn == DISCOVER && thread.latest.books.library -> "The sea sets a deadline, calls a keeper home and follows the pull of the Moon."
            else -> thread.latest.answer
        }, body, ink, book = tv, lineHeight = if (tv) 1.28f else 1.45f)
        if (!tv && turn !in listOf(CLIPS, DISCOVER, WAIT, OFFLINE, FREE, RESULT, QUIZ, WHAT_IF, BOND, TIME)) {
            Spacer(Modifier.height(5.dp))
            Link(WpIcons.bookOpen, if (turn == COMPARE || turn == GUIDE) "Chapter 2 · The map" else "Chapter 6 · The river gate") {
                c.topic = if (turn == COMPARE || turn == GUIDE) Topic.MAP else Topic.KEY
                c.panel = Panel.SOURCE
            }
        }
        if (turn == WHY && !tv && !short && c.scope != "This passage only") {
            Spacer(Modifier.height(10.dp))
            Row(Modifier.height(IntrinsicSize.Min)) {
                Spacer(Modifier.width(2.dp).fillMaxHeight().background(gold))
                Column(Modifier.padding(start=15.dp)) {
                    WpText("Your note from Chapter 3",14f,dim)
                    WpText(NOTE,if(view.wide) 23f else 19f,ink,Modifier.padding(top=6.dp),book=true,italic=true)
                }
            }
        }
        if (!tv && !compact && turn.hasFigure && (!view.wide || !thread.figureHidden)) {
            val tablet = view.portraitTablet
            Spacer(Modifier.height(if (tablet) 22.dp else 12.dp))
            AskFigure(c, Modifier.fillMaxWidth().clip(shape).background(ink.copy(.04f))
                .padding(if (tablet) 30.dp else 14.dp), inline = true)
        }
        if (!tv) {
            Spacer(Modifier.height(space))
            if (!dock) AskActions(c)
            if (turn !in listOf(WAIT, OFFLINE)) {
                Link(if (thread.activity) WpIcons.chevronDown else WpIcons.chevronRight,
                    models[thread.latest.model].first + "  ·  " + if (turn == FREE) "Answer details" else "Sources & steps", false) {
                    thread.activity = !thread.activity
                }
                if (thread.activity) {
                    WpText(models[thread.latest.model].second + "   ·   2.4 s",15f,wp.colors.text2)
                    WpText(when (turn) {
                        DISCOVER -> thread.latest.books.matches.joinToString("\n") { titles[it] + " · " + c.journey.limit(it) }
                        CLIPS, RESULT -> thread.latest.clips.ifEmpty { thread.latest.books.label }
                        FREE -> "No book included."
                        COMPARE, GUIDE -> "Compared the map lesson with the opening of A World of Tides."
                        else -> "Checked your place. Read the map lesson and the scene at the gate."
                    },16f,ink, Modifier.padding(top=7.dp))
                }
            }
        }
    }
    key(turn, thread.messages.size) {
        if (dock) {
            Column(modifier.then(entry)) {
                AnswerLayout(Modifier.weight(1f).fillMaxWidth(), room, tv, c, companion) { words(it) }
                Box(Modifier.fillMaxWidth().padding(vertical = 9.dp)) { AskActions(c) }
            }
        } else AnswerLayout(modifier.then(entry), room, tv, c, companion) { words(it) }
    }
}

@Composable
private fun AnswerLayout(modifier: Modifier, room: Boolean, tv: Boolean, c: Conversation,
                         companion: Boolean, words: @Composable (Boolean) -> Unit) {
    Box(modifier, contentAlignment=Alignment.Center) {
        if (room) {
            Row(Modifier.fillMaxSize(), horizontalArrangement=Arrangement.spacedBy(if (tv) 94.dp else 22.dp),
                verticalAlignment=Alignment.CenterVertically) {
                Column(Modifier.weight(.91f).verticalScroll(c.askThread.latest.scroll)) { words(true) }
                AskFigure(c, Modifier.weight(1.09f).fillMaxHeight())
            }
        } else {
            val measure = when { tv -> 1210.dp; view.portraitTablet -> 650.dp; else -> 716.dp }
            Column(Modifier.widthIn(max=measure).fillMaxSize().verticalScroll(c.askThread.latest.scroll)
                .padding(vertical=when {tv -> 8.dp; view.short -> 4.dp; else -> 16.dp}),
                verticalArrangement=if (tv || view.portraitTablet && !c.askThread.expanded) Arrangement.Center else Arrangement.Top) {
                words(companion)
            }
        }
    }
}

@Composable
internal fun AskActions(c: Conversation) {
    val t = c.askTurn ?: return
    val thread = c.askThread
    val tv = wp.isTv
    var initial = true
    Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment=Alignment.CenterVertically,
        horizontalArrangement=Arrangement.spacedBy(if (tv) 22.dp else 10.dp)) {
        @Composable fun option(name: String, icon: WpIcon, press: () -> Unit) {
            if (tv) TvButton(icon, name, if (t == QUIZ && thread.choice != 1) false else if (c.ask.focus.isEmpty()) initial else c.ask.focus == name) {
                c.ask.focus = name
                press()
            } else if (initial) ChoicePill(name, solid=true, icon=icon, click=press)
            else Row(Modifier.heightIn(min = 46.dp).action(name, click=press).padding(horizontal=6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                WpIconView(icon,18f,wp.colors.text2)
                WpText(name,16f,wp.colors.text2)
            }
            initial = false
        }
        @Composable fun save() {
            if (thread.saved) option(if (tv) "Saved on phone" else "Open Notebook", WpIcons.check) {
                if (tv) c.ask.privateView = true else c.phoneTab(BOOKS)
            } else option(if (tv) "Save on phone" else "Save to Notebook", WpIcons.bookmark) { c.askSave() }
        }
        val changed = thread.latest.books != c.askBooks && t !in listOf(WAIT, OFFLINE)
        if (changed) {
            if (!tv) WpText("Next question · " + c.askBooks.label, 15f, gold)
        } else when(t) {
            RETURN, WATCH -> option("Next", WpIcons.chevronRight) { c.advanceAsk(if (t == RETURN) WATCH else HAND) }
            HAND -> option("Resume reading", WpIcons.bookOpen) { c.resumeFromAsk() }
            WHY -> {
                if (tv) option("Read passage", WpIcons.bookOpen) { c.topic = Topic.KEY; c.panel=Panel.SOURCE }
                option("Show connections", WpIcons.users) { c.advanceAsk(BOND) }
                if (!tv) save()
            }
            BOND -> option("Timeline", WpIcons.history) { c.advanceAsk(TIME) }
            TIME -> {
                option("What if?", WpIcons.lightbulb) { c.advanceAsk(WHAT_IF) }
                save()
            }
            WHAT_IF -> option("Back to the story", WpIcons.rotateCcw) { c.back() }
            DISCOVER -> {
                if (thread.latest.books.library || thread.latest.books == AskBooks.tides) option("Compare the tides", WpIcons.bookOpen) { c.advanceAsk(COMPARE) }
                else option("Change books", WpIcons.bookOpen) { c.pickBooks() }
            }
            COMPARE -> option("Quiz me", WpIcons.lightbulb) { c.advanceAsk(QUIZ) }
            QUIZ -> {
                if (thread.choice == 1) option("Make study guide", WpIcons.notebookPen) { c.advanceAsk(GUIDE) }
                else option("Review books", WpIcons.chevronLeft) { c.advanceAsk(COMPARE) }
            }
            GUIDE -> save()
            WAIT -> option("Stop", WpIcons.square) { c.ask.stopped = true; c.advanceAsk(OFFLINE) }
            OFFLINE -> option("Retry", WpIcons.refreshCw) { c.retryAsk() }
            CLIPS, RESULT, FREE -> Unit
        }
        if (!changed && t.recap && t != HAND) option("Resume reading", WpIcons.bookOpen) { c.resumeFromAsk() }
        if (tv && (changed || !t.recap) && t != WAIT) {
            option("Follow up", WpIcons.mic) { c.askVoice() }
            option("Type", keyboard) { c.typing = true }
        }
    }
}

internal fun Conversation.resumeFromAsk() {
    rememberThread()
    if (askTurn?.recap == true) journey.book = 0
    journey.playing = false
    visit(PAGE)
}

internal fun Conversation.retryAsk() {
    ask.retrySample = false
    advanceAsk(RESULT)
}

@Composable
internal fun ReviewNote(c: Conversation) {
    val a = c.ask
    Box(Modifier.fillMaxSize().background(Color.Black.copy(.62f)).pointerInput(Unit) {
        detectTapGestures { a.reviewSave = false }
    }, contentAlignment = Alignment.Center) {
        Column(Modifier.then(view.safe).padding(12.dp).widthIn(max = 530.dp).fillMaxWidth().clip(shape)
            .background(sheet).pointerInput(Unit) { detectTapGestures {} }.verticalScroll(rememberScrollState()).padding(22.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            WpText("Save to Notebook",15f,gold)
            WpText(c.askThread.title,32f,ink,book=true)
            if (c.askTurn == GUIDE) {
                Option("Keep interactive guide", "Two passages, editable comparison and self-test",
                    WpIcons.bookOpen, selected = a.fullGuide) { a.fullGuide = !a.fullGuide }
                if (a.fullGuide) Quote("Test yourself", guidePrompt)
            }
            var choosing by remember { mutableStateOf(false) }
            val journal=c.journey.journal
            Option("Destination",a.destination?.let { it.name+" · At the cursor" } ?: "New page",WpIcons.notebookPen) {
                choosing=!choosing
            }
            if (choosing) {
                val search=androidx.compose.foundation.text.input.rememberTextFieldState()
                Field(search,"Find a page")
                Option("New page",selected=a.destination==null) { a.destination=null;choosing=false }
                val pages=listOf(journal.current)+journal.library.filterNot { it===journal.current }
                for(page in pages.filter { it.name.contains(search.text,true) }.take(8))
                    Option(page.name,page.location,selected=a.destination===page) { a.destination=page;choosing=false }
            }
            Field(a.guide, "Note", 4, WpIcons.penLine)
            WpText(if(c.askTurn == GUIDE) "The River Gate · Ch. 2   /   A World of Tides · Ch. 1"
                else "The River Gate · Chapters 2 and 6",15f,dim)
            Row(horizontalArrangement=Arrangement.spacedBy(16.dp)) {
                ChoicePill("Save",solid=true,icon=WpIcons.check) { c.keepAsk() }
                Link(WpIcons.x,"Cancel",false) { a.reviewSave = false }
            }
        }
    }
}
