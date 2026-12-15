package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

/** One destination. Only the supporting material is allowed to change the reading measure. */
@Composable
internal fun AskWorkspace(c: Conversation) {
    val tv = wp.isTv
    val phone = view.device == Device.PHONE
    val ms = if (wp.reduceMotion) 0 else 280
    val desk = c.ask
    SideEffect { desk.onTv = tv }
    val landing = c.askLanding
    val voice = c.surface == Surface.VOICE
    val backdrop by animateFloatAsState(when {
        voice || c.scope == "No book" -> 0f
        landing -> 1f
        c.askTurn?.recap == true -> .54f
        tv -> .29f
        else -> .17f
    }, tween(if (wp.reduceMotion) 0 else 490))
    val light = rememberWpGlass()
    val overlay = c.panel
    val drawer = !tv && overlay == Panel.HISTORY
    val beside = view.wide && !tv
    val source = overlay == Panel.SOURCE && beside && !c.askThread.figureFull
    val thread = c.askThread
    val visual = c.askTurn?.hasFigure == true
    val figure = visual && !thread.figureHidden
    val companion = beside && !landing && (source || figure)
    val history = !tv && !phone && (drawer || desk.historyPinned && beside && (!companion || view.w >= 1250))
    val normalPhone = phone && !voice
    if (normalPhone) {
        Box(Modifier.fillMaxSize()) {
            PhoneChat(c, false)
            if (desk.reviewSave) ReviewNote(c)
        }
        return
    }
    Box(Modifier.fillMaxSize().background(canvas)) {
        Box(Modifier.matchParentSize().wpGlassSource(light).graphicsLayer { alpha = backdrop }) {
            CoverLight(c.journey.book, false)
        }
        CompositionLocalProvider(LocalGlass provides light, LocalTarget provides tv) {
            when {
                voice -> AskTalk(c)
                tv -> AskTheatre(c)
                figure && thread.figureFull -> Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter),
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    Row(Modifier.fillMaxWidth().height(70.dp), verticalAlignment = Alignment.CenterVertically) {
                        Button(WpIcons.chevronLeft, "Back to conversation", flat = true) { thread.figureFull = false }
                        ThreadTitle(c.askTurn!!.title, 20, FontWeight.SemiBold)
                    }
                    AskFigure(c, Modifier.widthIn(max = 880.dp).fillMaxSize().padding(32.dp))
                }
                else -> Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter)) {
                    Box(Modifier.fillMaxWidth()) {
                        AppHeader(c, CHATS)
                        if (view.w >= 760) {
                            Row(Modifier.align(Alignment.CenterStart), horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                if (!landing) Button(WpIcons.chevronLeft, "Back", flat = true) { c.back() }
                                Button(menu, "Chat history", flat = !history) {
                                    if (history) { c.panel = null; desk.historyPinned = false }
                                    else c.panel = Panel.HISTORY
                                }
                            }
                        }
                    }
                    Row(Modifier.weight(1f).padding(bottom = if (view.h < 700) 5.dp else 22.dp),
                        horizontalArrangement = Arrangement.spacedBy(if (view.w < 1100) 16.dp else 28.dp)) {
                        AnimatedVisibility(history && beside, enter = fadeIn(tween(ms)) + expandHorizontally(tween(ms), Alignment.Start),
                            exit = fadeOut(tween(ms/2)) + shrinkHorizontally(tween(ms), Alignment.Start)) {
                            AskHistory(c, Modifier.width(if (view.w < 1150) 256.dp else 294.dp))
                        }
                        Column(Modifier.weight(1f).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
                            if (view.w < 760) Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
                                if (!landing) Button(WpIcons.chevronLeft, "Back", flat = true) { c.back() }
                                Button(menu, "Chat history", flat = true) { c.panel = Panel.HISTORY }
                            }
                            val measure = Modifier.widthIn(max = 716.dp).fillMaxWidth()
                            if (landing) {
                                AskEntrance(c, measure.weight(1f))
                            } else {
                                Row(measure.heightIn(min = if (view.h <= 650) 48.dp else 66.dp),
                                    verticalAlignment = Alignment.CenterVertically) {
                                    Box(Modifier.weight(1f)) { AskContext(c, compact = true) }
                                    if (visual && (thread.figureHidden || !beside)) {
                                        Button(expand, if (thread.figureHidden) "Show visual" else "Expand visual", flat = true) {
                                            if (thread.figureHidden) thread.figureHidden = false else thread.figureFull = true
                                        }
                                    }
                                    Button(WpIcons.ellipsis, "Chat options", flat = true) { c.panel = Panel.CHAT_MENU }
                                }
                                if (c.askTurn != null) AskBody(c, measure.weight(1f), companion)
                                else Transcript(c, measure.weight(1f))
                                Composer(c)
                            }
                        }
                        AnimatedVisibility(companion, enter = expandHorizontally(tween(ms)) + fadeIn(tween(ms)),
                            exit = shrinkHorizontally(tween(ms)) + fadeOut(tween(ms/2))) {
                            Box(Modifier.width((view.w * when {
                                history -> .32f
                                source -> .36f
                                else -> .48f
                            }).dp).fillMaxHeight().clip(shape).background(ink.copy(.047f)).border(1.dp, hairline, shape)) {
                                if (source) PanelContent(c, Panel.SOURCE)
                                else if (figure) {
                                    AskFigure(c, Modifier.fillMaxSize().padding(horizontal = if (view.w < 1120) 16.dp else 30.dp)
                                        .padding(top = 48.dp, bottom = 12.dp))
                                    Row(Modifier.align(Alignment.TopEnd).padding(6.dp)) {
                                        Button(expand, "Expand visual", flat = true, glyph = 18) { thread.figureFull = true }
                                        Button(WpIcons.x, "Hide visual", flat = true, glyph = 18) { thread.figureHidden = true }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if (!tv && !source && overlay != null && !(drawer && beside)) Overlay(c, overlay)
            if (!tv && desk.reviewSave) ReviewNote(c)
            if (c.journey.profileOpen) ProfileMenu(c)
        }
    }
}

@Composable
internal fun AskContext(c: Conversation, compact: Boolean = false) {
    val j = c.journey
    val free = c.scope == "No book"
    Row(Modifier.action("Reading context") { c.panel = Panel.SCOPE }
        .heightIn(min = 46.dp).padding(horizontal = 9.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (compact && !free) Jacket(j.book, 28)
        else WpIconView(if (free) WpIcons.library else WpIcons.bookOpen, 17f, gold)
        if (compact && !free) Column(Modifier.weight(1f, fill = false)) {
            ThreadTitle(titles[j.book], 18, FontWeight.SemiBold)
            ThreadTitle(c.scope, 14, color = wp.colors.text2)
        } else WpText(if (free) "Add a book" else c.scope, 16f, wp.colors.text2)
        WpIconView(WpIcons.chevronDown, 16f, wp.colors.text2)
    }
}

@Composable
private fun AskEntrance(c: Conversation, modifier: Modifier) {
    val short = view.h < 700
    val free = c.scope == "No book"
    val book = c.journey.book
    val size = when { short -> 85; view.portraitTablet -> 176; view.h >= 900 -> 150; else -> 117 }
    Column(modifier.verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center) {
        if (!free) {
            Jacket(book, size, Modifier.action("Book details", shape) { c.visit(DETAIL) })
            Spacer(Modifier.height(if (short) 12.dp else 24.dp))
        }
        WpText(when {
            c.temporary -> "Temporary chat"
            free -> "What’s on your mind?"
            else -> titles[book]
        }, if (short) 38f else if (view.wide) 57f else 47f, ink, book = true, align = TextAlign.Center)
        AskContext(c)
        Spacer(Modifier.height(if (short) 8.dp else 24.dp))
        Composer(c)
        Spacer(Modifier.height(if (short) 2.dp else 12.dp))
        AskStarters(c)
        if (view.h >= 795 && !free) {
            val i = c.journey.matchingChats("").firstOrNull()
            if (i != null) Row(Modifier.padding(top = if (view.portraitTablet) 54.dp else 22.dp)
                .heightIn(min = 46.dp).action("Continue conversation") { c.openSession(i) }.padding(horizontal=16.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                WpIconView(WpIcons.history, 16f, dim)
                WpText("Continue", 15f, dim)
                ThreadTitle(c.journey.history[i], 15, modifier = Modifier.weight(1f, fill = false))
                WpIconView(WpIcons.chevronRight, 14f, dim)
            }
        }
    }
}

@Composable
internal fun AskStarters(c: Conversation) {
    val phone = view.device == Device.PHONE
    val gap = if (phone) 9.dp else 20.dp
    Row(Modifier.horizontalScroll(rememberScrollState()).padding(bottom = if (phone) 16.dp else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(gap)) {
        @Composable fun option(name: String, icon: WpIcon, turn: AskTurn) {
            Row(Modifier.heightIn(min = 46.dp).action(name) { c.advanceAsk(turn) }
                .padding(horizontal = if (phone) 4.dp else 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                WpIconView(icon, if (phone) 16f else 18f, gold)
                WpText(name, if (phone) 14f else 16f, wp.colors.text2)
            }
        }
        if (c.scope == "No book") option("How do I remember more?", WpIcons.lightbulb, AskTurn.FREE)
        else {
            option("Catch me up", WpIcons.history, AskTurn.RETURN)
            option(if (phone) "People" else "Who’s who", WpIcons.users, AskTurn.BOND)
            option(if (phone) "Study" else "Compare books", WpIcons.bookOpen, AskTurn.COMPARE)
        }
    }
}

@Composable
internal fun AskHistory(c: Conversation, modifier: Modifier) {
    val j = c.journey
    val query = j.chatQuery
    Column(modifier.fillMaxHeight().clip(shape).background(sheet).padding(14.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            WpText("Chats", 27f, ink, Modifier.weight(1f), book=true)
            if (view.wide) Button(WpIcons.star, if (c.ask.historyPinned) "Unpin history" else "Pin history",
                flat = !c.ask.historyPinned, glyph = 18) {
                c.ask.historyPinned = !c.ask.historyPinned
            }
            Button(WpIcons.x,"Close history", flat=true) { c.panel = null; c.ask.historyPinned = false }
        }
        Spacer(Modifier.height(12.dp))
        Field(query, "Search chats")
        Row(Modifier.fillMaxWidth(),horizontalArrangement=Arrangement.SpaceBetween) {
            Link(adjust, "Filters", false) { c.panel = Panel.FILTERS }
            Button(WpIcons.penLine, "New chat", flat = true) { c.newAsk() }
        }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            val items = j.matchingChats(query.text)
            if (items.isEmpty()) WpText("No matches", 16f, dim)
            if (c.lab.parked) Link(WpIcons.messageCircle, "Continue book chat") { j.away=true; c.resumeDiscussion() }
            var section = ""
            for (i in items) {
                val label = if (j.enabled("Pin $i")) "Pinned" else if (i < 2 || j.recentThread == i) "Today" else "Earlier"
                if (section != label) {
                    WpText(label, 14f, dim, Modifier.padding(top = 22.dp, bottom = 6.dp))
                    section = label
                }
                Row(Modifier.fillMaxWidth().background(ink.copy(if (i == c.activeThread) .08f else 0f), shape),
                    verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).action(j.history[i], shape) { c.openSession(i) }.padding(8.dp)) {
                        ThreadTitle(j.history[i], 16)
                        ThreadTitle(BOOK, 13, color = dim)
                    }
                    Button(WpIcons.ellipsis, "Options for " + j.history[i], flat = true, glyph = 17) {
                        j.thread = i
                        c.visit(MANAGE_CHAT)
                    }
                }
            }
        }
        Link(WpIcons.lock, "Temporary chat", false) { c.startTemporary() }
    }
}
