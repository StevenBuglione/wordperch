package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

private data class Destination(val page: Place, val icon: WpIcon, val group: String? = null)

private fun destinations(admin: Boolean, owner: Boolean) = with(WpIcons) {
    if (admin) listOf(
        Destination(ADMIN, server), Destination(READERS, users), Destination(AUTH, lock),
        Destination(LIBRARIES, library, "Collection"), Destination(HOME_POLICY, house),
        Destination(AI_POLICY, sparkles), Destination(REGISTRY, puzzle),
        Destination(JOBS, history, "Operations"), Destination(FEEDBACK, messageCircle),
        Destination(KEYS, link), Destination(HOST, settings)
    ) else buildList {
        if (owner) add(Destination(ADMIN, server))
        add(Destination(READING_PREFS, bookOpen))
        add(Destination(APPEARANCE, layoutGrid))
        add(Destination(INTELLIGENCE, sparkles))
        add(Destination(VOICE_PREFS, audioLines))
        add(Destination(NOTE_PREFS, notebookPen))
        add(Destination(SPOILERS, scanText))
        add(Destination(ACCESS, accessibility))
        add(Destination(STATS, history, "My library"))
        add(Destination(DEVICES, monitorSmartphone))
        add(Destination(NOTIFICATIONS, bell))
        add(Destination(SERVER, library))
        add(Destination(LINKS, link))
        add(Destination(PRIVACY, shieldCheck, "Personal"))
        add(Destination(IDENTITY, userRound))
        add(Destination(ABOUT, info))
    }
}

private fun Place.navLabel() = if (this == ADMIN) "Overview" else label

/** Selection belongs to the workspace, so a device change never resets the active section. */
@Composable
internal fun Preferences(c: Conversation, place: Place) {
    val j = c.journey
    val admin = place.adminOnly
    val root = if (admin) ADMIN else SETTINGS
    val split = view.split || view.short
    val tv = wp.isTv
    val index = !split && place == root
    val selected = if (admin) j.adminPage else j.settingsPage
    val active = if (place != root) place else selected
    val nav = destinations(admin, j.isAdmin)
    val rail = when { tv -> 470.dp; view.short -> 229.dp; view.w < 1000 -> 246.dp; else -> 292.dp }
    val inset = when { tv -> 58.dp; view.short -> 18.dp; view.w < 1000 -> 20.dp; else -> 38.dp }
    val margin = when { tv -> 40.dp; view.short -> 4.dp; view.w < 1000 -> 20.dp; else -> 34.dp }
    val visible = if (admin) "Administration" else "Settings"
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=margin),
        horizontalAlignment=Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max=if (tv) 1540.dp else 1170.dp).fillMaxSize()) {
            Top(c, if (split || index) visible else active.label) {
                if (split || (index && !admin)) WpText(if (admin) j.serverName.text.toString().take(16) else j.profileName,
                    meta,wp.colors.text2,Modifier.widthIn(max=if (index) 78.dp else rail * .8f))
                Button(WpIcons.house,"Home",size=if(tv) 64 else 44,glyph=if(tv) 30 else 20) { c.visit(HOME) }
            }
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            Row(Modifier.fillMaxSize()) {
                if (index && admin) {
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical=gap),
                        verticalArrangement=Arrangement.spacedBy(10.dp)) {
                        Operations(c,ADMIN)
                        Section("Administration")
                        nav.drop(1).forEach { c.to(it.page,icon=it.icon) }
                    }
                    return@Row
                }
                if (split || index) {
                    val scrolling = if(admin) j.adminScroll else j.settingsScroll
                    Column((if (split) Modifier.width(rail) else Modifier.fillMaxWidth())
                        .verticalScroll(scrolling).padding(top=inset*.6f, bottom=gap, end=if (split) inset*.48f else 0.dp),
                        verticalArrangement=Arrangement.spacedBy(if(tv) 10.dp else 4.dp)) {
                        if (index) WpText(if (j.isAdmin) "Administrator" else "Reader",meta,gold,Modifier.padding(start=14.dp,bottom=10.dp))
                        nav.forEach { (p,icon,group) ->
                            if (group != null) WpText(group,meta,wp.colors.text2,
                                Modifier.padding(start=14.dp,top=gap*.8f,bottom=6.dp))
                            val title = if (admin) p.navLabel() else if (p == ADMIN) "Admin" else p.label
                            val on = !index && active == p
                            Row(Modifier.fillMaxWidth().action(title,shape,initial=on) {
                                when {
                                    !split || p == ACCESS || (!admin && p == ADMIN) || (tv && p.privateOnTv()) -> c.visit(p)
                                    else -> j.selectSection(p)
                                }
                            }.background(if(on) ink.copy(.105f) else Color.Transparent,shape)
                                .heightIn(min=if (tv) 78.dp else if (index) 56.dp else 48.dp)
                                .padding(horizontal=if(tv) 22.dp else 13.dp,vertical=9.dp),
                                horizontalArrangement=Arrangement.spacedBy(if(tv) 20.dp else 13.dp),
                                verticalAlignment=Alignment.CenterVertically) {
                                WpIconView(icon,if(tv) 32f else 20f,if(on) gold else wp.colors.text2)
                                WpText(title,if(tv) 27f else if (view.w < 1000) 16f else 17f,ink,
                                    Modifier.weight(1f),weight=if(on) FontWeight.SemiBold else FontWeight.Normal)
                                if (index || (!admin && p == ADMIN)) WpIconView(WpIcons.chevronRight,meta,dim)
                            }
                        }
                    }
                    if (split) Spacer(Modifier.fillMaxHeight().width(1.dp).background(hairline))
                }
                if (index) return@Row
                key(active) {
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())
                        .padding(start=if(split) inset else 0.dp,top=inset,bottom=gap*2),
                        verticalArrangement=Arrangement.spacedBy(if(tv) 14.dp else 10.dp)) {
                        if (split) WpText(active.navLabel(),if(tv) 56f else if(view.short) 28f else 36f,
                            ink,Modifier.padding(bottom=gap*.45f),book=true,lineHeight=1.14f)
                        if (admin) Operations(c,active) else ReaderPreferences(c,active)
                    }
                }
            }
        }
    }
}

@Composable
internal fun Journey.cycleRow(key: String, label: String, vararg values: String) {
    val selected = values[pick(key)]
    Row(Modifier.fillMaxWidth().action(label,shape) { cycle(key,values.size) }
        .background(ink.copy(.046f),shape).heightIn(min=if(wp.isTv) 80.dp else 56.dp)
        .padding(horizontal=gap,vertical=10.dp),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(12.dp)) {
        WpText(label,bodySize,ink,Modifier.weight(1f),weight=FontWeight.Medium)
        WpText(selected,meta,wp.colors.text2,Modifier.weight(1.1f,fill=false))
        WpIconView(WpIcons.rotateCw,meta,dim)
    }
}

@Composable
internal fun ReadingSample(j: Journey) {
    val size = bodySize + 3f + j.pick("font") * 3 + if (j.enabled("Larger type")) 4 else 0
    val art = !j.enabled("Plain page")
    Box(Modifier.fillMaxWidth().clip(shape).background(tile)) {
        if (art) {
            Art(3,Modifier.matchParentSize())
            Spacer(Modifier.matchParentSize().background(Brush.horizontalGradient(listOf(canvas.copy(.98f), canvas.copy(.89f), canvas.copy(.56f)))))
        }
        Column(Modifier.fillMaxWidth(if(small) 1f else .8f).padding(gap)) {
            WpText("Chapter 7   ·   The crossing",meta,gold)
            Spacer(Modifier.height(gap*.5f))
            WpText("Mara traced the tide lines on the map, counting the hours as her mother had taught her.",
                size,ink,book=j.pick("face") == 0,lineHeight=if(j.enabled("More line spacing")) 1.7f else 1.35f)
        }
    }
}

@Composable
private fun ReaderPreferences(c: Conversation, p: Place) {
    val j = c.journey
    when (p) {
        READING_PREFS, TYPEFACE -> {
            ReadingSample(j)
            j.cycleRow("face","Typeface","Book serif","Sans serif")
            j.cycleRow("font","Text size","Regular","Large","Extra large")
            j.switch("More line spacing")
            if (p == READING_PREFS) {
                c.to(TYPEFACE,"Page style and font library",WpIcons.type)
                Section("Reading modes")
                Item("Focus speed", j.wordsPerMinute.toString() + " words per minute", WpIcons.wholeWord) {
                    j.wordsPerMinute = readingSpeeds.firstOrNull { it > j.wordsPerMinute } ?: readingSpeeds.first()
                }
                c.to(DISPLAY,"Pivot and progress colors",WpIcons.eye)
                c.to(SOUND,"Voice, music and speed",WpIcons.headphones)
            } else {
                j.switch("Plain page")
                j.switch("Sample font installed","Serif · Regular and italic")
            }
        }
        APPEARANCE -> {
            c.to(PERSONALIZE,"Collections, seasons and audio",WpIcons.house)
            j.switch("Plain page","Remove artwork behind text samples")
            j.switch("Hide suggestions","Keep Home focused on my library")
            j.switch("Reduce motion")
            c.to(ACCESS,icon=WpIcons.accessibility)
        }
        INTELLIGENCE -> {
            c.to(ACCOUNTS,if (j.linked.isEmpty()) "Connect your first account" else j.linked.joinToString { providers[it] },WpIcons.plug)
            c.to(MODELS,"Default and per-book choices",WpIcons.sparkles)
            c.to(BUDGET,"Plans, limits and receipts",WpIcons.history)
            c.to(PREFERENCES,icon=WpIcons.messageCircle)
            c.to(ACTIVITY,icon=WpIcons.audioLines)
            c.to(SPOILERS,icon=WpIcons.eye)
        }
        VOICE_PREFS -> {
            c.to(SOUND,"Listen and read along",WpIcons.headphones)
            j.cycleRow("voiceInput","Input","Push to talk","Hands free after starting")
            j.switch("Show transcript")
            j.switch("Confirm changes aloud")
            c.to(COMMAND,"Try saving a bookmark",WpIcons.mic)
        }
        NOTE_PREFS -> {
            c.to(TRANSFER,"Bring in a backup or save a copy",WpIcons.download)
            j.cycleRow("noteSort","Order","Last edited","Book order","Newest first")
            c.to(SUGGESTIONS,icon=WpIcons.sparkles)
            c.to(OUTBOX,icon=WpIcons.cloudOff)
            c.to(AUTOMATION,icon=WpIcons.refreshCw)
        }
        SPOILERS -> {
            Prose("Answers stop at the last passage you’ve read. A jump ahead doesn’t count as reading.")
            j.switch("Hide character hints")
            j.switch("Keep notes out of answers")
            j.switch("Exclude this book",BOOK)
            c.to(EVIDENCE,"See how a missing source appears",WpIcons.bookOpen)
        }
        DEVICES -> {
            c.to(PAIR_DEVICE,"Connect with a short code",WpIcons.tv)
            j.switch("Living room TV","Ask before sharing")
            c.to(APPROVAL,icon=WpIcons.shieldCheck)
            c.to(SEND,icon=WpIcons.smartphone)
            c.to(OFFLINE,icon=WpIcons.download)
        }
        NOTIFICATIONS -> {
            c.to(ALERTS,if(j.unread==0) "All caught up" else "Two unread",WpIcons.bell)
            j.switch("Daily reading reminder")
            if (j.enabled("Daily reading reminder")) j.cycleRow("remind","Time","8 pm","7 am","Noon")
            j.switch("Review cards")
            j.switch("Library updates")
            j.switch("Quiet during playback")
        }
        SERVER -> {
            c.to(SOURCES,"Priority and matching",WpIcons.library)
            c.to(SYNC,icon=WpIcons.refreshCw)
            c.to(PLUGINS,icon=WpIcons.puzzle)
            c.to(INBOX,icon=WpIcons.download)
            c.to(FIX,icon=WpIcons.serverOff)
            if (j.isAdmin) c.to(ADMIN,icon=WpIcons.server)
        }
        PRIVACY -> {
            j.switch("Keep my reading history private")
            j.switch("Exclude this book", BOOK)
            c.to(SPOILERS,icon=WpIcons.eye)
            c.to(TOKEN,icon=WpIcons.lock)
            c.to(RECEIPT,"Review what a model received",WpIcons.history)
            j.confirm("Forget this book","Remove its sample history from this profile.","History removed")
        }
        LINKS -> {
            c.to(LINK_LIBRARY,"Kavita · Reconnect",WpIcons.library)
            c.to(ACCOUNTS,icon=WpIcons.sparkles)
            c.to(SYNC_SERVICE,"E-readers and reading apps",WpIcons.refreshCw)
            c.to(TOKEN,"Review or remove app access",WpIcons.lock)
        }
        IDENTITY -> {
            Prose(j.profileName + if (j.isAdmin) "   ·   Administrator" else "   ·   Reader")
            c.to(FAMILY,icon=WpIcons.users)
            listOf("Sign out","Change server","Delete profile").forEachIndexed { i,title ->
                Item(title,icon=if(i==2) WpIcons.trash2 else WpIcons.userRound) { j.choose("leave",i);c.visit(DEPART) }
            }
        }
        ABOUT -> {
            Prose("Beta   ·   Design preview")
            c.to(WELCOME,"Get started",WpIcons.bookOpen)
            c.to(FIX,"Troubleshoot a connection",WpIcons.info)
            c.to(ACCESS,icon=WpIcons.accessibility)
            Field(j.feedback,"What could be better?",3,WpIcons.messageCircle)
            j.confirm("Review feedback","Only this message would be shared with your administrator.","Feedback saved")
        }
        STATS -> {
            val goal = listOf(25,30,45)[j.pick("daily")]
            WpText("18 of $goal minutes",titleSize*.82f,ink,book=true)
            Meter(18f / goal)
            j.cycleRow("daily","Daily goal","25 minutes","30 minutes","45 minutes")
            c.to(YEAR,icon=WpIcons.star)
            c.to(FINISHED,"Record a finish",WpIcons.bookOpen)
            c.to(GOAL,icon=WpIcons.check)
        }
        else -> error("Unknown preference $p")
    }
}

@Composable
internal fun Meter(fraction: Float) {
    Box(Modifier.fillMaxWidth().height(if(wp.isTv) 9.dp else 6.dp).background(ink.copy(.1f),pill)) {
        Spacer(Modifier.fillMaxWidth(fraction.coerceIn(0f,1f)).fillMaxHeight().background(gold,pill))
    }
}
