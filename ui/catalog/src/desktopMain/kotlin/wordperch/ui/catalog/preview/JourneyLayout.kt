package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

internal val pageWidth @Composable get() = when { wp.isTv -> 1520.dp; view.wide -> 1170.dp; else -> 710.dp }
internal val gutter @Composable get() = when { wp.isTv -> 20.dp; view.wide -> if (view.w < 1200) 38.dp else 64.dp; view.split -> 44.dp; view.short -> 8.dp; else -> 20.dp }
internal val titleSize @Composable get() = when { wp.isTv -> 68f; view.split -> 41f; view.short -> 29f; else -> 33f }
internal val bodySize @Composable get() = when { wp.isTv -> 30f; view.split -> 18f; else -> 17f }
internal val shape = RoundedCornerShape(20.dp)
private val privateViews = setOf(ADMIN, CHATS, COMPOSE, MODELS, PREFERENCES, EDITOR, OUTLINE, BLOCK, PROPOSE, CONFLICT, EXPORT, ANCHOR, CONNECT, REVOKE, APPROVAL,
    REWRITE, RECEIPT, MANAGE_CHAT, SOURCES, INBOX, CORRECT, SEND, SYNC, FAMILY, FIX)
internal val Place.adminOnly get() = this == ADMIN || shelf == Shelf.OPERATIONS || this in listOf(INVITE, CLAIM)
internal fun Place.privateOnTv() = this in privateViews || adminOnly ||
    (shelf == Shelf.ACCOUNT && this !in listOf(JOIN, PAIR_DEVICE, HIDDEN)) ||
    this in listOf(PRIVACY, IDENTITY, LINKS, NOTE_PREFS, DEBRIEF, REVISIONS, SUGGESTIONS, OUTBOX, QUOTE_CARD, SAVED_VIEW, REQUEST)

@Composable
internal fun JourneyView(c: Conversation, route: Place) {
    val search = c.journey.catalogSearch
    // Preserve the shelf's composition, scroll and entrance animation while the web field opens.
    val lookup = route == FIND && view.web && search.quick && !search.voice && !search.phone
    val place = if (lookup) search.origin else route
    val tv = wp.isTv
    val ms = if (wp.reduceMotion) 0 else 225
    val group = when {
        place.adminOnly && place != INVITE && place != CLAIM -> ADMIN
        place.shelf == Shelf.PERSONAL -> SETTINGS
        else -> place
    }
    val expansion = remember(group) { Animatable(if (lookup) 1f else 0f) }
    LaunchedEffect(group, lookup, ms) {
        val target = if (lookup) 1f else 0f
        if (ms == 0) expansion.snapTo(target)
        else if (target != expansion.value) expansion.animateTo(target,
            tween(if (lookup) 265 else 190, easing = FastOutSlowInEasing))
    }
    val showLookup = lookup || expansion.value > 0f
    val entering = remember(group) { Animatable(if (ms == 0) 1f else 0f) }
    LaunchedEffect(group) { if (ms != 0) entering.animateTo(1f, tween(ms)) }
    Box(Modifier.fillMaxSize().background(canvas).onGloballyPositioned { c.journey.motion.root = it }) {
        val j = c.journey
        val trip = j.motion.active
        if (trip != null && ms > 0) {
            // Keep the jacket's light behind the transition while the destination settles.
            Box(Modifier.matchParentSize().graphicsLayer { alpha = (1f - entering.value) * .72f }) {
                CoverLight(trip.id, trip.audio)
            }
        }
        val full = place == AUTHOR
        val ownLight = place in listOf(HOME, MIX, DETAIL, AUDIO, PODCAST, PLAYER, CHATS, SERIES, FIND)
        if (!ownLight) {
            Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (full) .87f else .36f }) {
                CoverLight(j.book, false)
            }
        }
        CompositionLocalProvider(LocalTarget provides tv, LocalCovers provides j.motion,
            LocalLookupExpansion provides expansion.value.takeIf { showLookup }) {
            key(group) {
                val behind = if (showLookup) Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false } else Modifier
                Box(Modifier.fillMaxSize().then(behind).graphicsLayer {
                    alpha = entering.value
                    translationY = 9.dp.toPx() * (1f - entering.value)
                }) {
                    when {
                        place.adminOnly && !c.journey.isAdmin -> Preferences(c, SETTINGS)
                        tv && place.privateOnTv() -> Handoff(c, place)
                        place == HOME || place == MIX -> Discover(c, place == MIX)
                        place == AUDIO || place == PODCAST -> TitleStage(c,audio=true)
                        place == COLLECTION || place == PERSONALIZE -> CollectionView(c, place)
                        place == LIBRARY -> LibraryPage(c)
                        place == DETAIL -> TitleStage(c, audio = false)
                        place.shelf == Shelf.READ -> ReadingPage(c, place)
                        place.shelf == Shelf.LEARN -> ReadingTools(c, place)
                        place.shelf == Shelf.WRITE -> Writing(c, place)
                        place.shelf == Shelf.PRACTISE -> Training(c, place)
                        place.shelf == Shelf.AGENT -> AgentTools(c, place)
                        place == SETTINGS || place == ADMIN || place.shelf in listOf(Shelf.PERSONAL,Shelf.OPERATIONS) -> Preferences(c, place)
                        place.shelf == Shelf.ACCOUNT -> SetupFlow(c, place)
                        place.shelf == Shelf.CATALOG -> MoreTools(c, place)
                        place.shelf == Shelf.MANAGE -> AccountTools(c, place)
                        else -> LibraryTools(c, place)
                    }
                }
            }
            if (showLookup) SearchPage(c, expansion.value, lookup)
            MovingCover(j, route)
            if (c.journey.profileOpen) ProfileMenu(c)
        }
    }
}

@Composable
internal fun Handoff(c: Conversation, place: Place) {
    val ready = c.link == PhoneLink.CONNECTED
    val approved = place == APPROVAL && c.journey.enabled("Approved")
    if (place == CHATS && !ready) {
        CoverLight(c.journey.book, false)
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal=gutter)) {
            AppHeader(c, CHATS)
            Column(Modifier.weight(1f).padding(start=32.dp),verticalArrangement=Arrangement.Center) {
                StageTitle(c)
                Spacer(Modifier.height(46.dp))
                Row(horizontalArrangement=Arrangement.spacedBy(20.dp)) {
                    TvButton(WpIcons.smartphone,"Ask with phone",true) { c.discuss(); c.link=PhoneLink.INVITED }
                    TvButton(keyboard,"Ask with remote") { c.discuss(); c.typing=true }
                    TvButton(WpIcons.users,"Book explorer") { c.study.browse() }
                    TvButton(WpIcons.sparkles,"Brainstorm") { c.brainstorm() }
                }
            }
            Column(Modifier.padding(start=32.dp,bottom=24.dp)) {
                WpText("Conversation history stays on your phone.",meta,wp.colors.text2)
                Spacer(Modifier.height(gap*.6f))
                TvButton(WpIcons.history,"Open private history") {
                    c.journey.privateTask=CHATS
                    c.link=PhoneLink.CONNECTED
                }
            }
        }
        return
    }
    if (ready) LaunchedEffect(place) { c.journey.privateTask = place }
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = 84.dp),
        verticalArrangement = Arrangement.Center) {
        WpIconView(if (approved) WpIcons.shieldCheck else WpIcons.smartphone, 72f, gold)
        Spacer(Modifier.height(42.dp))
        Heading(place.label, if (approved) "Request approved" else "Continue on your phone",
            when {
                approved -> "Only this request was approved."
                ready -> "Your private details stay on your phone. You can keep reading here."
                else -> "Open WordPerch on your phone to continue privately."
            })
        Spacer(Modifier.height(44.dp))
        if (!ready) TvButton(WpIcons.smartphone, "Use phone", true) { c.journey.privateTask = place; c.link = PhoneLink.CONNECTED }
        else TvButton(WpIcons.chevronLeft, "Back to the book", true) { c.endPersonalView() }
    }
}

@Composable
internal fun Top(c: Conversation, label: String, root: Boolean = false, extra: @Composable RowScope.() -> Unit = {}) {
    val size = if (wp.isTv) 62 else 44
    Row(Modifier.fillMaxWidth().padding(vertical = if (view.short) 4.dp else 10.dp),
        horizontalArrangement = Arrangement.spacedBy(if (small) 9.dp else 18.dp), verticalAlignment = Alignment.CenterVertically) {
        if (!root) Button(WpIcons.chevronLeft, "Back", size = size, glyph = size / 2) {
            c.back()
        }
        WpText(label, if (root) meta + 6 else meta + 2, ink, Modifier.weight(1f),
            weight = FontWeight.SemiBold, book = root, lineHeight = 1.16f)
        extra()
    }
}

@Composable
internal fun Shell(c: Conversation, label: String, title: String, subtitle: String? = null,
                   icon: WpIcon? = null, lead: (@Composable ColumnScope.() -> Unit)? = null,
                   body: @Composable ColumnScope.() -> Unit) {
    val coverPage = c.journey.current in listOf(COPIES,LOAN,CORRECT,SEND)
    val split = !coverPage && (view.wide || view.short)
    val heading = @Composable {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap * .65f),
            horizontalAlignment = if (coverPage) Alignment.CenterHorizontally else Alignment.Start) {
            if (lead != null) lead()
            else if (icon != null && split && !view.short) WpIconView(icon, titleSize * .88f, gold)
            WpText(title, titleSize, ink, book = true, lineHeight = 1.11f)
            if (subtitle != null) WpText(subtitle, bodySize, wp.colors.text2, lineHeight = 1.4f)
        }
    }
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter),
        horizontalAlignment = Alignment.CenterHorizontally) {
        if (topTabs && c.journey.current == BOOKS) AppHeader(c, BOOKS)
        else Top(c, label) {
            Button(WpIcons.house, "Home", size = if (wp.isTv) 62 else 44, glyph = if (wp.isTv) 28 else 20) { c.visit(HOME) }
        }
        Box(Modifier.widthIn(max = if (coverPage) 740.dp else pageWidth).fillMaxWidth().weight(1f), Alignment.Center) {
            if (split) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap * 2.35f),
                verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(.83f).verticalScroll(rememberScrollState()).padding(vertical = gap)) { heading() }
                Column(Modifier.weight(1.17f).verticalScroll(rememberScrollState()).padding(vertical = gap),
                    verticalArrangement = Arrangement.spacedBy(gap * .55f), content = body)
            } else Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(vertical = gap),
                verticalArrangement = Arrangement.spacedBy(gap * .55f)) {
                heading()
                Spacer(Modifier.height(gap))
                body()
            }
        }
    }
}

@Composable
internal fun Section(text: String) {
    WpText(text, meta, gold, Modifier.padding(top = gap * .55f, bottom = 4.dp), FontWeight.Medium)
}

@Composable
internal fun Prose(text: String, book: Boolean = false) {
    WpText(text, if (book) bodySize * 1.19f else bodySize, if (book) ink else wp.colors.text2,
        Modifier.padding(vertical = gap * .27f), book = book, lineHeight = 1.4f)
}

@Composable
internal fun Item(label: String, detail: String? = null, icon: WpIcon? = null, first: Boolean = false,
                  checked: Boolean? = null, click: () -> Unit) {
    Row(Modifier.fillMaxWidth().action(label, shape, initial = first, click = click)
        .background(ink.copy(alpha = if (checked == true) .095f else .046f), shape)
        .heightIn(min = if (wp.isTv) 80.dp else 52.dp)
        .padding(horizontal = gap, vertical = gap * .57f), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(gap * .57f)) {
        if (icon != null) WpIconView(icon, meta + 6, if (checked == true) gold else ink)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(label, bodySize, ink, weight = FontWeight.Medium)
            if (detail != null) WpText(detail, meta, wp.colors.text2, lineHeight = 1.32f)
        }
        when (checked) {
            null -> WpIconView(WpIcons.chevronRight, meta + 1, dim)
            true -> WpIconView(WpIcons.circleCheck, meta + 6, gold)
            false -> Spacer(Modifier.size((meta + 4).dp).border(1.5.dp, dim.copy(.62f), pill))
        }
    }
}

@Composable
internal fun Conversation.to(place: Place, detail: String? = null, icon: WpIcon? = null, first: Boolean = false,
                             label: String = place.label) {
    Item(label, detail, icon, first) { visit(place) }
}

@Composable
internal fun Journey.switch(label: String, detail: String? = null, first: Boolean = false) {
    Item(label, detail, first = first, checked = enabled(label)) { toggle(label) }
}

@Composable
internal fun Journey.options(key: String, labels: List<String>, initial: Boolean = true) {
    labels.forEachIndexed { i, label -> Item(label, first = initial && i == pick(key),
        checked = i == pick(key)) { choose(key, i) } }
}

@Composable
internal fun Field(state: TextFieldState, hint: String, lines: Int = 1, icon: WpIcon = WpIcons.search,
                   searchFocus: FocusRequester? = null) {
    val inputModifier = if (searchFocus == null) Modifier else Modifier.focusRequester(searchFocus)
        .heightIn(min = if (wp.isTv) 60.dp else 44.dp)
    Row(Modifier.fillMaxWidth().background(ink.copy(.07f), shape)
        .padding(horizontal = gap, vertical = if (searchFocus == null) 14.dp else 3.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpIconView(icon, meta + 5, dim)
        BasicTextField(state, inputModifier.weight(1f).semantics { contentDescription = hint },
            lineLimits = if (lines == 1) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = lines),
            textStyle = TextStyle(ink, bodySize.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
            decorator = { field -> Box(contentAlignment = if (searchFocus == null) Alignment.TopStart else Alignment.CenterStart) {
                if (state.text.isEmpty()) WpText(hint, bodySize, dim)
                field()
            } })
        if (state.text.isNotEmpty() && lines == 1) Button(WpIcons.x, "Clear", flat = true) { state.setTextAndPlaceCursorAtEnd("") }
    }
}

@Composable
internal fun Quote(label: String, text: String, click: (() -> Unit)? = null) {
    Row(Modifier.fillMaxWidth().then(if (click == null) Modifier else Modifier.action(label, shape, click = click))
        .padding(vertical = 10.dp).height(IntrinsicSize.Min)) {
        Spacer(Modifier.width(3.dp).fillMaxHeight().background(gold, pill))
        Column(Modifier.padding(start = gap, end = 6.dp)) {
            WpText(label, meta, gold, weight = FontWeight.Medium)
            Prose(text, true)
        }
    }
}
