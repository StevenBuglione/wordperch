package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device
import wordperch.ui.catalog.preview.Place.*

internal val topTabs @Composable get() = view.device != Device.PHONE
internal val headerSpace @Composable get() = when { wp.isTv -> 100.dp; view.short -> 60.dp; topTabs -> 76.dp; else -> 60.dp }
internal val LocalLookupExpansion = compositionLocalOf<Float?> { null }
internal val searchEndInset = 46.dp + 12.dp // Profile width and header spacing.
private val primaryTabs = listOf(HOME to "Home", LIBRARY to "Library", CHATS to "Ask", BOOKS to "Notebook")

@Composable
private fun Avatar(c: Conversation) {
    val j = c.journey
    val tv = wp.isTv
    val size = if (tv) 68.dp else 46.dp
    val returnTo = remember { FocusRequester() }
    val last = remember { mutableIntStateOf(j.menuReturn) }
    LaunchedEffect(j.menuReturn) {
        if (last.intValue != j.menuReturn) {
            last.intValue = j.menuReturn
            withFrameNanos { }
            returnTo.requestFocus()
        }
    }
    val active = !j.enabled("Stopped")
    val ring = if (active) Brush.sweepGradient(listOf(gold,Color(0xffef9179), Color(0xff879fde),gold))
        else Brush.linearGradient(listOf(hairline,hairline))
    Box(Modifier.size(size).focusRequester(returnTo).semantics {
        stateDescription = j.profileName + ", " + j.unread + " alerts, " + (if (active) "one task running" else "no running tasks")
    }.action("Profile") { j.profileOpen = true }.border(2.dp, ring, pill).padding(4.dp)
        .background(Brush.verticalGradient(listOf(Color(0xff5e718a),Color(0xff293548))),pill),Alignment.Center) {
        WpText(j.profileName.take(1), if (tv) 29f else 18f, Color.White, weight = FontWeight.Medium)
        if (j.unread > 0) Box(Modifier.align(Alignment.TopEnd).size(if (tv) 16.dp else 12.dp)
            .background(Color(0xff5fabff),pill).border(2.dp,canvas,pill))
    }
}

/** The header sits outside the vertical scroll region. Phone tabs sit directly on the page, below the content. */
@Composable
internal fun AppHeader(c: Conversation, selected: Place, tabFocus: FocusRequester? = null,
                       below: FocusRequester? = null) {
    val tv = wp.isTv
    val compact = view.w < 760 || view.short
    val viewForWeb = view.web
    val expansion = LocalLookupExpansion.current
    val tabOpacity = if (view == Viewport.COMPACT && expansion != null)
        (1f - expansion / .35f).coerceIn(0f, 1f) else 1f
    val sz = if (tv) 64 else 44
    val root = if (selected == MIX) HOME else selected
    Box(Modifier.fillMaxWidth().height(headerSpace),
        if (compact && topTabs) Alignment.CenterStart else Alignment.Center) {
        if (topTabs) Row(Modifier.alpha(tabOpacity).padding(if (tv) 7.dp else 5.dp)
            .then(if (below != null) Modifier.focusProperties { down = below } else Modifier),
            horizontalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 1.dp),verticalAlignment = Alignment.CenterVertically) {
            primaryTabs.forEach { (page,label) ->
                val chosen = root == page
                val edge = when { tv -> 35.dp; compact -> 12.dp; else -> 21.dp }
                val tab = if (chosen && tabFocus != null) Modifier.focusRequester(tabFocus) else Modifier
                Box(tab.height(if (tv) 60.dp else 46.dp).semantics { this.selected = chosen }.action(label) {
                    if (page == CHATS && c.journey.inAsk) c.newAsk() else c.phoneTab(page)
                }.padding(horizontal = edge), Alignment.Center) {
                    if (chosen) Spacer(Modifier.align(Alignment.BottomCenter).width(if (tv) 36.dp else 24.dp)
                        .height(if (tv) 4.dp else 2.dp).background(gold, pill))
                    WpText(label, if (tv) 26f else if (compact) 15f else 17f, if (chosen) ink else wp.colors.text2,
                        weight = if (chosen) FontWeight.SemiBold else FontWeight.Medium)
                }
            }
        }
        Row(Modifier.align(Alignment.CenterEnd),verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 12.dp)) {
            when(root) {
                BOOKS -> if (!tv) Button(WpIcons.penLine,"Write", flat=true, size=sz, glyph=sz/2) { c.newNote() }
                CHATS -> if (!tv) Button(WpIcons.penLine,"New chat", flat=true, size=sz, glyph=sz/2) { c.newAsk() }
                else -> if (expansion != null) Spacer(Modifier.size(sz.dp)) else {
                    val restore = remember { c.journey.returnToSearchButton }
                    LaunchedEffect(Unit) { c.journey.returnToSearchButton = false }
                    Button(WpIcons.search, "Search", flat = true, size = sz, glyph = sz / 2, initial = restore) {
                        c.journey.search(quick = viewForWeb)
                    }
                }
            }
            Avatar(c)
        }
    }
}

@Composable
internal fun ProfileMenu(c: Conversation) {
    val j = c.journey
    val tv = wp.isTv
    val radius = RoundedCornerShape(if (tv) 40.dp else 30.dp)
    val still = wp.reduceMotion
    val motion = remember { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(Unit) { motion.animateTo(1f, tween(if (still) 0 else 210)) }
    Box(Modifier.fillMaxSize().background(Color.Black.copy(.36f * motion.value))) {
        Spacer(Modifier.fillMaxSize().clickable(interactionSource = null, indication = null) { j.closeMenu() })
        Box(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter)
            .padding(top = if (view.short) 8.dp else headerSpace, bottom = 10.dp),Alignment.TopEnd) {
            Column(Modifier.width(if (tv) 530.dp else 352.dp)
                .graphicsLayer {
                    transformOrigin = TransformOrigin(.91f,0f)
                    scaleX = .92f + .08f * motion.value
                    scaleY = scaleX
                    alpha = motion.value
                }.focusProperties {
                    onExit = { cancelFocusChange() }
                }.focusGroup().shadow(26.dp,radius).clip(radius).background(sheet)
                .background(Brush.verticalGradient(listOf(ink.copy(.054f),Color.Transparent)))
                .border(1.dp,ink.copy(.15f),radius).pullToDismiss { j.closeMenu() }
                .verticalScroll(rememberScrollState()).padding(if (tv) 22.dp else 13.dp)) {
                @Composable fun line(icon: WpIcon, text: String, value: String? = null, first: Boolean = false, action: () -> Unit) {
                    Row(Modifier.fillMaxWidth().action(text,shape,initial=first,click=action)
                        .padding(horizontal=gap*.72f, vertical=gap*.85f), verticalAlignment=Alignment.CenterVertically,
                        horizontalArrangement=Arrangement.spacedBy(gap*.78f)) {
                        WpIconView(icon,meta+5,ink)
                        WpText(text,bodySize,ink,Modifier.weight(1f))
                        if (value != null) WpText(value,meta,gold)
                        else WpIconView(WpIcons.chevronRight,meta,dim)
                    }
                }
                Row(Modifier.padding(gap*.65f),verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(gap)) {
                    Box(Modifier.size(if (tv) 70.dp else 46.dp).background(Color(0xff43546b),pill),Alignment.Center) {
                        WpText(j.profileName.take(1),bodySize,Color.White)
                    }
                    Column {
                        WpText(j.profileName,bodySize+2,ink,weight=FontWeight.SemiBold)
                        WpText(if (j.isAdmin) "Administrator" else "Reader",meta,wp.colors.text2)
                    }
                }
                key(j.switching) {
                    if (j.switching) {
                        listOf("Alex","Robin").forEachIndexed { i,name ->
                            line(WpIcons.userRound,name,if (i == j.pick("reader")) "Current" else null,i == 0) {
                                j.choose("reader",i)
                                j.switching = false
                            }
                        }
                    } else {
                        line(WpIcons.users,"Switch profile",first = true) { j.switching = true }
                        Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                        line(WpIcons.bell,"Alerts", if (j.unread > 0) j.unread.toString() else null) { c.visit(ALERTS) }
                        line(WpIcons.sparkles,"AI activity",if (j.enabled("Stopped")) null else "1 running") { c.visit(ACTIVITY) }
                        line(WpIcons.settings,"Settings") { c.visit(SETTINGS) }
                    }
                }
            }
        }
    }
}

/** The active icon has its own small highlight. All four hit regions stay the same size. */
@Composable
internal fun PhoneTabs(c: Conversation, current: Place) {
    val icons = listOf(WpIcons.house, WpIcons.library, WpIcons.messageCircle, WpIcons.notebookPen)
    val duration = if (wp.reduceMotion) 0 else 175
    Box(Modifier.fillMaxWidth().height(50.dp), Alignment.Center) {
        Row(Modifier.widthIn(max = 328.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            primaryTabs.forEachIndexed { index, (page, label) ->
                val active = current == page
                val tint by animateColorAsState(if (active) ink else dim, tween(duration))
                val highlight by animateFloatAsState(if (active) .083f else 0f, tween(duration))
                Box(Modifier.weight(1f).height(48.dp).semantics {
                    selected = active
                    role = Role.Tab
                }.action(label) { c.phoneTab(page) }, Alignment.Center) {
                    Box(Modifier.width(68.dp).height(42.dp).background(ink.copy(highlight), pill), Alignment.Center) {
                        WpIconView(icons[index], 22f, tint)
                    }
                }
            }
        }
    }
}

/** Fade the last few pixels of scrolling content into the stationary phone controls. */
@Composable
internal fun Modifier.fadeEnd(color: Color): Modifier {
    if (view.device != Device.PHONE) return this
    return drawWithContent {
        drawContent()
        val start = (size.height - 22.dp.toPx()).coerceAtLeast(0f)
        drawRect(Brush.verticalGradient(listOf(color.copy(0f), color), startY = start))
    }
}
