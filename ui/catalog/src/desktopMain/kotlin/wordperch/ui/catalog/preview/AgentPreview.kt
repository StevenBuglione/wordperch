package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

private val variants = listOf(Topic.KEY.answer,
    "Mara has seen Jory keep his word. He stayed at his post an hour beyond his watch, when he could have gone home.",
    "The key changes hands because Jory has already proven trustworthy. Staying late was his choice.")
private val contextOptions = listOf("Chapter 7 · Selection","Chapter 6 · The gate","Highlight · A promise","Note · Trust",
    "Book · A World of Tides","Image · Harbour map")

internal fun Journey.matchingChats(query: CharSequence): List<Int> {
    val result = history.indices.filter { i ->
        val item = session(i)
        val searchable = listOf(history[i], item.question.orEmpty(), item.topic.answer).plus(item.turns).joinToString(" ")
        searchable.contains(query, true) &&
            (pick("chatFilter") == 3) == enabled("Archived " + i) &&
            (pick("accountFilter")==0 || pick("accountFilter")==i%2 + 1) &&
            (!enabled("With study cards") || i>=2) &&
            (pick("chatFilter") != 2 || i >= 2) && !enabled("Deleted " + i)
    }
    val ordered = when(pick("chatSort")) {
        1 -> result.sortedBy { history[it] }
        2 -> result.reversed()
        else -> result.sortedByDescending { it == recentThread }
    }
    return ordered.sortedByDescending { enabled("Pin " + it) }
}

@Composable
private fun Conversations(c: Conversation) {
    if (!topTabs) {
        PhoneChat(c, art = true, visual = false)
        return
    }
    val j = c.journey
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
        AppHeader(c, CHATS)
        Column(Modifier.widthIn(max = 830.dp).fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
            .padding(vertical = gap), verticalArrangement = Arrangement.spacedBy(gap * .64f)) {
            Field(j.chatQuery, "Search conversations")
            if (c.lab.parked && j.chatQuery.text.isBlank()) {
                Item("Continue book chat", c.lab.origin, WpIcons.messageCircle) { c.resumeDiscussion() }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                val filters = listOf("All chats","This book","Study","Archived")
                Action(WpIcons.list, filters[j.pick("chatFilter")]) { j.cycle("chatFilter",4) }
                Action(WpIcons.lock, if (j.enabled("Private")) "Private" else "Temporary") { j.toggle("Private") }
            }
            Item("Sort and filter",listOf("Last updated","Title","Oldest first")[j.pick("chatSort")],WpIcons.list) { j.toggle("filters") }
            if (j.enabled("filters")) {
                j.cycleRow("chatSort","Sort","Last updated","Title","Oldest first")
                j.cycleRow("accountFilter","Account","All","ChatGPT","Claude")
                j.switch("With study cards")
            }
            if (j.enabled("Private")) {
                Prose("A temporary conversation stays out of history.")
                Link(WpIcons.messageCircle, "Start temporary chat") { c.startTemporary() }
            }
            val results = j.matchingChats(j.chatQuery.text)
            if (results.isEmpty()) Prose("No conversations match this view.")
            results.forEach { i ->
                val pinned = j.enabled("Pin " + i)
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Row(Modifier.weight(1f).action(j.history[i], shape) {
                        c.openSession(i)
                    }.padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(gap)) {
                        if (pinned) WpIconView(WpIcons.star, 22f, gold) else Cover(32)
                        Column(Modifier.weight(1f)) {
                            WpText((if(j.enabled("unread$i")) "•  " else "") + j.history[i], bodySize, ink, weight = FontWeight.Medium)
                            WpText((if (pinned) "Pinned" else if (i < 2) "Today" else "Yesterday") + "   ·   " + BOOK, meta-1, dim)
                        }
                    }
                    Button(WpIcons.ellipsis, "Options for " + j.history[i], flat = true) { j.thread = i; c.visit(MANAGE_CHAT) }
                }
            }
            Section("In this book")
            Item("Brainstorm together",BOOK,WpIcons.sparkles) { c.brainstorm(IDEAS) }
            Item("Discoveries","Reopen a saved idea",WpIcons.bookmark) { c.brainstorm(DISCOVERIES) }
            c.to(COMPOSE, "Choose what to include", WpIcons.plus)
            c.to(MODELS, models[c.model].first, WpIcons.sparkles)
        }
    }
}

@Composable
internal fun AgentTools(c: Conversation, p: Place) {
    val j = c.journey
    val i = j.thread
    when (p) {
        CHATS -> Conversations(c)
        MANAGE_CHAT -> Shell(c, "Conversation", j.history[i], "Only this thread will change.", WpIcons.messageCircle) {
            Item(if (j.enabled("Pin " + i)) "Unpin" else "Pin to top", icon = WpIcons.star, first = true) { j.toggle("Pin " + i) }
            Item(if (j.enabled("Archived " + i)) "Restore" else "Archive", icon = WpIcons.history) { j.toggle("Archived " + i); c.visit(CHATS) }
            Item("Rename",icon=WpIcons.penLine) {
                j.chatName.setTextAndPlaceCursorAtEnd(j.history[i])
                j.toggle("renaming")
            }
            if (j.enabled("renaming")) {
                Field(j.chatName,"Conversation title",icon=WpIcons.messageCircle)
                if(j.chatName.text.isNotBlank()) Action(WpIcons.check,"Save name") {
                    j.history[i]=j.chatName.text.toString().trim()
                    j.toggle("renaming")
                }
            }
            Item(if(j.enabled("unread$i")) "Mark read" else "Mark unread",icon=WpIcons.bell) { j.toggle("unread$i") }
            j.confirm("Export this chat","Markdown with source links. Private account details stay out.","Markdown ready")
            Item("Duplicate", icon = WpIcons.copy) {
                j.sessions[j.history.size] = j.session(i)
                j.history.add(j.history[i] + " · Copy")
                c.visit(CHATS)
            }
            c.to(TURNS, "See earlier answers", WpIcons.messageCircle)
            if (j.enabled("Remove")) {
                Prose("Remove this sample chat from your history?")
                Action(WpIcons.trash2, "Confirm removal") { j.toggle("Deleted " + i); j.toggle("Remove"); c.visit(CHATS) }
            } else Item("Remove chat", icon = WpIcons.trash2) { j.toggle("Remove") }
        }
        COMPOSE -> Shell(c, "New message", "What should I use?", "Only selected material through your place is included.",
            lead = {
                Row(verticalAlignment=Alignment.CenterVertically, horizontalArrangement=Arrangement.spacedBy(gap)) {
                    Cover(if (small) 50 else 84)
                    Column {
                        WpText(BOOK,bodySize+4,ink,book=true)
                        WpText(if (j.attached.isEmpty()) "No sources selected" else
                            j.attached.size.toString() + " selected   ·   Through Chapter 7",meta,gold)
                    }
                }
            }) {
            Field(j.contextQuery, "Find a book, note or passage")
            if (contextOptions.none { it.contains(j.contextQuery.text,true) }) Prose("No matching sources. Try a chapter or note.")
            contextOptions.filter { it.contains(j.contextQuery.text,true) }.forEachIndexed { n, text ->
                Item(text, first = n == 0, checked = text in j.attached) { if (!j.attached.remove(text)) j.attached.add(text) }
            }
            Action(WpIcons.messageCircle, "Add to chat", true) {
                val draft = c.draft
                c.discuss()
                c.draft = draft
                c.context = j.attached.joinToString("  ·  ")
            }
            Section("Start with a question")
            Link(WpIcons.users,"Explore a character") { c.study.browse() }
            Link(WpIcons.lightbulb, "Quiz on this book") { c.open(Topic.QUIZ) }
            c.to(PREFERENCES, icon = WpIcons.settings)
        }
        TURNS -> Shell(c, "Conversation", j.excerpt.text.toString(), "Through Chapter 7", WpIcons.textQuote) {
            val v = j.pick("version")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Button(WpIcons.chevronLeft,"Previous version", initial = true) { j.choose("version",(v+2)%3) }
                WpText("Answer " + (v+1) + " of 3", meta, gold, Modifier.padding(horizontal = gap))
                Button(WpIcons.chevronRight,"Next version") { j.cycle("version",3) }
            }
            Prose(variants[v])
            if(j.enabled("continued$v")) Prose("The watch had already ended. Jory was free to leave.")
            if(!j.enabled("continued$v")) Link(WpIcons.plus,"Continue answer",false) { j.toggle("continued$v") }
            Item("Use this answer",if(j.enabled("copied$v")) "Copied in preview" else "Copy, quote or give feedback",WpIcons.ellipsis) { j.toggle("answerTools") }
            if(j.enabled("answerTools")) {
                Item("Copy answer",icon=WpIcons.copy) { if(!j.enabled("copied$v")) j.toggle("copied$v") }
                Item("Quote in a new message",icon=WpIcons.textQuote) { c.discuss();c.context=variants[v] }
                j.cycleRow("feedback$v","Private feedback","None","Helpful","Missed the point")
                j.confirm("Remove answer","Keep later follow-ups in the conversation.","Answer removed")
            }
            Cite(c.study,1)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Action(WpIcons.refreshCw, "Regenerate") { j.cycle("version",3) }
                Action(WpIcons.penLine, "Edit") { c.visit(REWRITE) }
            }
            Item("Fork this conversation", icon = WpIcons.copy) { j.history.add("Mara and the key · Branch"); c.visit(CHATS) }
            c.to(COMPARE, icon = WpIcons.sparkles)
            c.to(RECEIPT, icon = WpIcons.info)
        }
        REWRITE -> Shell(c, "Edit message", "Ask it another way", "Keep the earlier answer in Versions.", WpIcons.penLine) {
            Field(j.excerpt, "Your question", 4, WpIcons.penLine)
            Action(WpIcons.check,"Save edit", true) { c.visit(TURNS) }
            Action(WpIcons.refreshCw,"Update and rerun") { j.cycle("version",3); c.visit(TURNS) }
        }
        RECEIPT -> Shell(c, "Turn usage", models[c.model].first, "Illustrative receipt · No request sent", WpIcons.info) {
            Section("Model and account")
            Prose(models[c.model].second)
            Quote("Plan allowance", "One answer   ·   2.8 seconds")
            Prose("184 input tokens   ·   76 output tokens")
            c.to(TRACE, "Two passages used", WpIcons.bookOpen, true)
            c.to(ACCOUNTS, icon = WpIcons.plug)
        }
        COMPARE -> Shell(c, "Compare answers", "Why did Mara trust Jory?", "Two saved answers · No new request",
            lead = { Quote("Version 1   ·   " + BOOK, variants[1]) }) {
            Quote("Version 2   ·   " + BOOK, variants[2])
            Cite(c.study,1)
            j.options("preferred",listOf("Keep first","Keep second"))
            c.to(APPROVAL, "Review before another request", WpIcons.shieldCheck, label = "Ask a different model")
        }
        ACTIVITY -> Shell(c, "Activity", if (j.enabled("Stopped")) "Ready when you are" else "Reading Chapter 7",
            "You can leave this screen and come back.", WpIcons.sparkles) {
            val stopped = j.enabled("Stopped")
            Section("Current task")
            Prose(if (stopped) "Stopped · Your draft is saved" else "Finding passages for a recap")
            Action(if (stopped) WpIcons.refreshCw else WpIcons.square, if (stopped) "Try again" else "Stop", true) { j.toggle("Stopped") }
            c.to(TRACE, "View sources and actions", WpIcons.list)
            Section("Earlier")
            c.to(TURNS, "Mara and the key", WpIcons.circleCheck)
            c.to(RECOVER, "Translation · Connection lost", WpIcons.wifiOff)
        }
        TRACE -> Shell(c, "How this answer was made", "Two passages used", "Only material through your place was searched.", WpIcons.list) {
            Item("Source activity",if(j.enabled("trace")) "Hide steps" else "Show two steps",WpIcons.list) { j.toggle("trace") }
            if(j.enabled("trace")) Prose("Looked for the end of the watch, then checked who held the key. No later chapters were used.")
            Item("Searched Chapter 6", "Found Jory on watch", WpIcons.circleCheck, true) { c.study.show(StudyPage.PASSAGE,1) }
            Item("Checked Chapter 7", "Found the key", WpIcons.circleCheck) { c.study.show(StudyPage.PASSAGE,2) }
            Item("Explore Mara and Jory",icon=WpIcons.users) { c.study.show(StudyPage.BOND) }
            c.to(TURNS, "Return to the answer", WpIcons.messageCircle)
        }
        RECOVER -> Shell(c, "Translation", "Your place is safe", "The connection stopped before the answer arrived. Your draft and selection are here.", WpIcons.cloudOff) {
            Quote("Kept on this device", PASSAGE)
            c.to(WORD, "Works without a connection", WpIcons.bookOpen, true, "Use dictionary")
            c.to(APPROVAL, "Check what would be sent", WpIcons.refreshCw, label = "Retry translation")
        }
        COMMAND -> Shell(c, "Voice", if (j.enabled("Bookmarked")) "Bookmark added" else "Bookmark this page?",
            "Chapter 7   ·   " + BOOK, lead = { Ribbon(c, Modifier.fillMaxWidth().height(104.dp)) }) {
            Quote("You said", "Please add a bookmark here.")
            val done = j.enabled("Bookmarked")
            Action(if (done) WpIcons.rotateCcw else WpIcons.bookmark,if (done) "Undo" else "Add bookmark",true) { j.toggle("Bookmarked") }
            Action(WpIcons.x,if (done) "End voice" else "Cancel") { c.visit(AFTER) }
        }
        AFTER -> Shell(c, "Voice ended", "Keep this conversation?", "Temporary by default. Save only the conversation you choose.", WpIcons.micOff) {
            Action(WpIcons.messageCircle,"Save to Chats", true) {
                if ("At the river gate" !in j.history) j.history.add("At the river gate")
                c.visit(CHATS)
            }
            Action(WpIcons.x,"Discard") { c.visit(PAGE) }
        }
        MODELS -> Shell(c, "Intelligence", "How should I answer?", "Choose a default. You can change it for a single chat.", WpIcons.sparkles) {
            Item("Automatic", "Use the default on my connected plan", WpIcons.check, true, !j.enabled("Manual")) {
                if (j.enabled("Manual")) j.toggle("Manual")
                c.model = 0
            }
            models.forEachIndexed { n, m -> Item(m.first,m.second,checked = j.enabled("Manual") && c.model == n) {
                if (!j.enabled("Manual")) j.toggle("Manual")
                c.model = n
            } }
            if (c.model !in listOf(2,3)) Item("Thinking", c.effort, WpIcons.lightbulb) {
                c.effort = when (c.effort) { "Medium" -> "High"; "High" -> "Low"; else -> "Medium" }
            }
            j.switch("Only for this book")
            c.to(ACCOUNTS,icon = WpIcons.plug)
        }
        PREFERENCES -> Shell(c,"Chat", "Writing preferences","Use the keyboard the way you like.", WpIcons.settings) {
            Item("Enter sends","Use Shift and Enter for the other action",first=true,checked=!j.enabled("newline")) { j.toggle("newline") }
            j.switch("Queue while answering")
            j.switch("Show source activity")
            c.to(MODELS,icon = WpIcons.sparkles)
        }
        else -> error("Unknown agent tool")
    }
}
