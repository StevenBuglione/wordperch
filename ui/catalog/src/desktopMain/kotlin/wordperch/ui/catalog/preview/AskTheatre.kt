package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.AskTurn.*

@Composable
internal fun AskTheatre(c: Conversation) {
    val desk = c.ask
    val linked = c.link == PhoneLink.CONNECTED
    val invite = c.link == PhoneLink.INVITED
    val landing = c.askLanding
    val turn = c.askTurn
    val books = c.askBooks
    if (c.panel == Panel.SCOPE && desk.picker == BookPicker.BOOKS) return AskBookPicker(c)
    val tvPrivate = desk.privateView || desk.reviewSave || c.panel != null && c.panel != Panel.SOURCE ||
        !landing && (turn == null || c.temporary)
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=42.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        if (landing && !invite && !c.typing && !tvPrivate) AppHeader(c, Place.CHATS)
        else Row(Modifier.fillMaxWidth().height(106.dp),verticalAlignment=Alignment.CenterVertically) {
            if (!tvPrivate) {
                TvButton(WpIcons.bookOpen, books.label) { c.pickBooks() }
                Spacer(Modifier.width(18.dp))
                TvButton(WpIcons.penLine, "New chat") { c.newAsk() }
            }
            Spacer(Modifier.weight(1f))
            if (linked) WpText(if (desk.sharePreview != null) "Reviewing on phone" else "Phone connected",25f,gold,Modifier.padding(end=32.dp))
            TvButton(WpIcons.chevronLeft,"Back") { c.back() }
        }
        val center = Modifier.weight(1f).fillMaxWidth()
        when {
            tvPrivate -> Column(center, horizontalAlignment=Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center) {
                WpIconView(WpIcons.smartphone,76f,gold)
                WpText("Continue on your phone",65f,ink,Modifier.padding(vertical=30.dp),book=true)
                WpText("Your personal messages and notes stay off the TV.",32f,wp.colors.text2)
                Spacer(Modifier.height(46.dp))
                TvButton(WpIcons.chevronLeft,"Return to Ask",first=true) {
                    if (turn == null && !landing || c.temporary) c.newAsk() else c.back()
                }
            }
            invite -> TvInvite(c)
            c.typing -> TvKeyboard(c)
            c.panel == Panel.SOURCE -> TvSource(c)
            landing -> {
                Column(center, horizontalAlignment=Alignment.CenterHorizontally,verticalArrangement=Arrangement.Center) {
                    AskJackets(books, 200)
                    WpText(if (books.free) "What’s on your mind?" else books.label, 76f, ink,
                        Modifier.padding(top=25.dp), book=true, letterSpacing=(-1.4f))
                    Row(Modifier.action("Reading context") { c.pickBooks() }.padding(20.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                        WpText(if (books.free) "Choose books" else books.detail(c.journey),29f,wp.colors.text2)
                        WpIconView(WpIcons.chevronDown, 26f, gold)
                    }
                    Spacer(Modifier.height(16.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                        TvButton(WpIcons.audioLines, if (books.ids.size == 1) "Ask about this book" else "Start voice", desk.focus == "") { c.askVoice() }
                        TvButton(keyboard, "Type", desk.focus == "type") { desk.focus = "type"; c.typing=true }
                        TvButton(WpIcons.smartphone, if (desk.sharePreview != null) "Reviewing on phone" else if (linked) "Phone connected" else "Use phone",desk.focus=="phone") {
                            desk.focus="phone"
                            if(linked) c.disconnect() else c.link=PhoneLink.INVITED
                        }
                    }
                }
                Row(Modifier.padding(bottom=26.dp),horizontalArrangement = Arrangement.spacedBy(26.dp),
                    verticalAlignment=Alignment.CenterVertically) {
                    @Composable fun suggestion(label: String, icon: WpIcon, turn: AskTurn) {
                        Row(Modifier.action(label) { c.advanceAsk(turn) }.padding(horizontal = 28.dp, vertical = 21.dp),
                            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                            WpIconView(icon, 29f, gold)
                            WpText(label, 29f, wp.colors.text2)
                        }
                    }
                    if (books == AskBooks.current) {
                        suggestion("Catch me up", WpIcons.history, RETURN)
                        suggestion("Why did Mara trust Jory?", WpIcons.users, WHY)
                    } else TvButton(WpIcons.lightbulb, c.samplePrompt) { c.advanceAsk(c.sampleTurn, c.samplePrompt) }
                    if (!books.library) TvButton(WpIcons.library, "My library") { c.chooseBooks(AskBooks.all) }
                    if (books != AskBooks.current && !books.free) TvButton(WpIcons.penLine, "New chat") { c.newAsk() }
                }
            }
            else -> {
                AskBody(c, center.padding(horizontal=54.dp))
                key(turn, c.askThread.choice) {
                    Box(Modifier.padding(bottom=24.dp)) { AskActions(c) }
                }
            }
        }
    }
}

@Composable
internal fun AskTalk(c: Conversation) {
    val tv = wp.isTv
    val short = view.short
    val wide = view.wide
    val desk = c.ask
    val end = desk.showVoiceEnd
    val speaking = c.speaking && !c.muted
    val question = if (speaking) c.samplePrompt else if(c.muted) "Muted"
        else if(c.link == PhoneLink.CONNECTED) "Listening on your phone" else "Listening"
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=gutter,vertical=if(short) 0.dp else 18.dp),
        horizontalAlignment=Alignment.CenterHorizontally) {
        if (!short) Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            ThreadTitle(c.askBooks.label, if (wp.isTv) 36 else 19, modifier = Modifier.weight(1f, fill = false))
            Spacer(Modifier.weight(1f))
            if (c.link==PhoneLink.CONNECTED) WpIconView(WpIcons.smartphone,if(tv) 36f else 22f,gold)
        }
        Column(Modifier.weight(1f).widthIn(max=if(tv) 1300.dp else 800.dp)
            .verticalScroll(rememberScrollState()), horizontalAlignment=Alignment.CenterHorizontally,
            verticalArrangement=Arrangement.Center) {
            val h = when {tv -> 63f;short -> 25f;wide -> 43f;else -> 30f}
            if (end) {
                WpText("Keep this conversation?", h,ink,book=true,align=TextAlign.Center)
                WpText("Voice is temporary unless you save it.", if(tv) 32f else 17f,wp.colors.text2,
                    Modifier.padding(vertical=20.dp),align=TextAlign.Center)
            } else {
                WpText(question, if(tv) 35f else 19f,wp.colors.text2,align=TextAlign.Center)
                if (speaking) WpText(when (c.sampleTurn) {
                    WHY -> "He stayed at the gate long after his watch ended. She knew he’d keep his word."
                    DISCOVER -> c.askBooks.answer
                    else -> c.sampleTurn.answer
                },
                    h,ink,Modifier.padding(top=if(short) 8.dp else 22.dp),book=true,align=TextAlign.Center,lineHeight=1.2f)
                Ribbon(c,Modifier.fillMaxWidth().height(when {tv -> 264.dp;short -> 76.dp;wide -> 173.dp;else -> 130.dp}))
                WpText(if(c.muted) "Microphone off" else if(speaking) "Speaking" else "Voice preview",
                    if(tv) 29f else 15f,dim)
            }
        }
        Row(Modifier.padding(bottom=10.dp).horizontalScroll(rememberScrollState()),
            horizontalArrangement=Arrangement.spacedBy(if(tv) 24.dp else 8.dp), verticalAlignment=Alignment.CenterVertically) {
            @Composable fun button(label: String, icon: WpIcon, primary: Boolean, action: ()->Unit) {
                if (tv) TvButton(icon, label, primary, action)
                else if (primary || end) ChoicePill(label,solid=primary,icon=icon,click=action)
                else Button(icon,label,click=action)
            }
            if (end) {
                button("Save to Chats",WpIcons.bookmark,true) { c.finishAskVoice(true) }
                button("Discard",WpIcons.x,false) { c.finishAskVoice(false) }
            } else {
                button(if (c.muted) "Unmute" else "Mute",if(c.muted) WpIcons.micOff else WpIcons.mic,false) { c.muted=!c.muted }
                button(if (speaking) "Interrupt" else "Finish question",if(speaking) WpIcons.square else WpIcons.check,true) {
                    c.speaking=!speaking
                    c.muted=false
                }
                button("End voice",WpIcons.x,false) {
                    if(c.speaking) desk.showVoiceEnd=true else c.finishAskVoice(false)
                }
            }
        }
    }
}

/** Sharing requires an explicit send. The remote shares state, never a copy of a private draft. */
@Composable
internal fun AskRemote(c: Conversation) {
    val desk=c.ask
    val linked=c.link == PhoneLink.CONNECTED
    val voice=c.surface==Surface.VOICE
    if (desk.reviewSave && linked) { ReviewNote(c); return }
    Column(Modifier.fillMaxSize().background(canvas).then(view.safe).padding(horizontal=20.dp)
        .verticalScroll(rememberScrollState()),horizontalAlignment=Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(),verticalAlignment=Alignment.CenterVertically) {
            WpIconView(WpIcons.tv,24f,gold)
            WpText("Living Room TV",19f,ink,Modifier.weight(1f).padding(start=12.dp))
            Button(WpIcons.x, "Disconnect") { c.disconnect() }
        }
        Spacer(Modifier.height(42.dp))
        if (desk.pairedSource) {
            Column(Modifier.padding(16.dp)) { SourceText(c) }
            Link(WpIcons.chevronLeft,"Return to remote") { desk.pairedSource=false }
        } else {
            AskJackets(c.askBooks, 114)
            WpText(c.askBooks.label,34f,ink,Modifier.padding(top=20.dp),book=true)
            WpText(c.askBooks.detail(c.journey),16f,dim)
            Spacer(Modifier.height(32.dp))
            if (!linked) {
                WpText("Only questions you send and their answers appear on TV. Your notes stay private.",18f,
                    wp.colors.text2,align=TextAlign.Center,lineHeight=1.4f)
                Spacer(Modifier.height(24.dp))
                ChoicePill("Connect to TV", solid=true, icon=WpIcons.tv) { c.link=PhoneLink.CONNECTED }
            } else if (desk.sharePreview != null) {
                Quote("Ready to show on TV", desk.sharePreview.orEmpty())
                Spacer(Modifier.height(18.dp))
                ChoicePill("Send to TV", solid = true, icon = WpIcons.arrowUp) { c.sendToTv() }
                Link(WpIcons.penLine, "Edit question") { desk.sharePreview = null }
                Link(WpIcons.audioLines, "Talk instead") { c.askVoice() }
            } else if (voice && desk.showVoiceEnd) {
                WpText("Keep this conversation?", 25f, ink, book = true)
                Spacer(Modifier.height(24.dp))
                ChoicePill("Save to Chats", solid = true, icon = WpIcons.bookmark) { c.finishAskVoice(true) }
                Link(WpIcons.x, "Discard") { c.finishAskVoice(false) }
            } else if (voice) {
                Ribbon(c,Modifier.fillMaxWidth().height(100.dp))
                WpText(if(c.speaking) c.samplePrompt else "Listening",18f,ink)
                if (c.speaking) {
                    if (c.askBooks == AskBooks.current) Link(WpIcons.bookOpen,"Check passage privately") { desk.pairedSource=true }
                    Link(WpIcons.bookmark,"Save to Chats") { c.finishAskVoice(true) }
                } else Link(WpIcons.check,"Finish question") { c.speaking=true }
                Row(horizontalArrangement=Arrangement.spacedBy(16.dp)) {
                    Button(if(c.muted) WpIcons.micOff else WpIcons.mic, "Toggle microphone") { c.muted=!c.muted }
                    Button(WpIcons.x,"End voice") {
                        if (c.speaking) desk.showVoiceEnd = true else c.finishAskVoice(false)
                    }
                }
            } else {
                if(c.askTurn!=null) {
                    WpText(c.askThread.latest.answer,18f,ink, lineHeight=1.4f)
                    if (c.askBooks == AskBooks.current) Link(WpIcons.bookOpen,"Check passage privately") { desk.pairedSource=true }
                }
                ChoicePill("Talk",solid=true,icon=WpIcons.audioLines) { c.askVoice() }
                Spacer(Modifier.height(24.dp))
                Field(c.phoneDraft,"Ask on TV",2,WpIcons.messageCircle)
                if (c.phoneDraft.text.isNotBlank()) Link(WpIcons.arrowUp, "Preview on phone") { c.previewTvQuestion() }
            }
        }
    }
}
