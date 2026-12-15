package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import kotlinx.coroutines.launch
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

internal val audioSummaries = listOf(
    "A lighthouse keeper sets out across the bay with an old chart and one night to reach the other shore.",
    "A pilot retraces the route of a forgotten expedition through the mountains.",
    "In a remote cabin, a winter spent recording birdsong becomes an unexpected lesson in stillness.",
    "Musicians revisit the overlooked tracks that changed how they listen.",
    "Stories from people whose working day starts after the city goes to sleep.",
    "A field guide to the night sky, one discovery at a time."
)

/** Blur a small crop of the actual selected cover before enlarging it to fill the device. */
@Composable
internal fun CoverLight(id: Int, audio: Boolean) {
    val typeset = !audio && id >= firstTypeset
    val bitmap=when { audio -> albums; id==0 || typeset -> cover; else -> bookAtlas(id) }
    val single=!audio && id==0
    val i=if (audio) id else (id-1) % 6
    val width=bitmap.width/(if (single) 1 else 3)
    val height=bitmap.height/(if (single) 1 else 2)
    val src=if (single) IntOffset.Zero else IntOffset(i%3*width,i/3*height)
    val base=canvas
    val dark=wp.mode==Mode.DARK
    Box(Modifier.fillMaxSize().clipToBounds().background(base),Alignment.Center) {
        Canvas(Modifier.fillMaxSize(.20f).graphicsLayer { scaleX=6.6f;scaleY=6.6f;alpha=if(dark) .95f else .43f }
            .blur(12.dp)) {
            if (typeset) drawJacketArt(id) else drawImage(bitmap,src,IntSize(width,height),dstSize=IntSize(size.width.toInt(),size.height.toInt()),
                filterQuality=FilterQuality.Medium)
        }
        Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
            0f to base.copy(.17f),.42f to Color.Transparent,.77f to base.copy(.78f),1f to base)))
        Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
            0f to base.copy(.42f),.44f to Color.Transparent,.56f to Color.Transparent,1f to base.copy(.42f))))
    }
}


internal val titleInset @Composable get() = when {
    wp.isTv -> 108.dp
    view.wide -> (view.w * .055f).dp
    view.split -> 46.dp
    view.short -> 70.dp
    else -> 22.dp
}

internal val titleGap @Composable get() = when {
    wp.isTv -> 38.dp
    view.split -> 29.dp
    else -> 22.dp
}

@Composable
internal fun TitleStage(c: Conversation, audio: Boolean) {
    val j = c.journey
    key(if (audio) j.volume else j.book) { EditionPage(c, j.titleContent(audio)) }
}

@Composable
private fun EditionPage(c: Conversation, data: TitleContent) {
    val j = c.journey
    val returning = remember {
        val credit = j.returnCredit
        j.returnCredit = null
        if (j.revealCast) data.knownCharacters.firstOrNull()?.let { people[it].name } else credit
    }
    val scroll = j.shelfScroll("detail/${data.audio}/${data.id}")
    val cast = remember { FocusRequester() }
    val castTop = remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) { if (returning == null && !j.revealCast) scroll.scrollTo(0) }
    val tv = wp.isTv
    val section = j.detailSection
    val base = canvas
    val still = wp.reduceMotion
    val intro = remember(data.id) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(intro) { if (!still) intro.animateTo(1f, tween(480, easing = FastOutSlowInEasing)) }
    val density = LocalDensity.current
    val height = with(density) { view.h.dp.toPx() }
    val heroHeight = remember { mutableIntStateOf(0) }
    val depth by remember(scroll, height) {
        derivedStateOf { ((scroll.value / height - .115f) / .205f).coerceIn(0f, 1f) }
    }
    // Let the full-size title clear the toolbar before its compact counterpart appears.
    val compact by remember(scroll, height) {
        derivedStateOf { ((scroll.value / height - .42f) / .07f).coerceIn(0f, 1f) }
    }
    val panel by animateFloatAsState(if (section == 0) 0f else 1f, tween(if (still) 0 else 180))
    val raised = maxOf(depth, panel)
    val focus = remember { FocusRequester() }
    val lower = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    val top = view.top.dp + if (tv) 96.dp else if (view.short) 48.dp else 60.dp
    Box(Modifier.fillMaxSize().background(base)) {
        Box(Modifier.fillMaxWidth().fillMaxHeight(if (view.short) 1f else .88f).graphicsLayer {
            alpha = (.68f + intro.value * .32f) * (1f - raised * .58f)
        }) { CoverLight(data.id, data.audio) }
        if (section == 0) {
            Column(Modifier.fillMaxSize().verticalScroll(scroll)
                .padding(bottom = view.bottom.dp + titleGap * 2)) {
                fun settle(offset: Int) {
                    if (tv && scroll.value != offset) scope.launch {
                        if (still) scroll.scrollTo(offset) else scroll.animateScrollTo(offset, tween(340))
                    }
                }
                fun reveal() {
                    if (tv) cast.requestFocus()
                    val y = (castTop.intValue - with(density) { top.roundToPx() }).coerceAtLeast(0)
                    scope.launch { if (still) scroll.scrollTo(y) else scroll.animateScrollTo(y, tween(330)) }
                }
                LaunchedEffect(j.revealCast, castTop.intValue) {
                    if (j.revealCast && castTop.intValue > 0 && data.knownCharacters.isNotEmpty()) {
                        reveal()
                        j.revealCast = false
                    }
                }
                val actions = Modifier.focusRequester(focus).onFocusChanged { if (it.hasFocus) settle(0) }
                    .then(if (tv) Modifier.focusProperties { down = lower } else Modifier)
                val anchor = Modifier.focusRequester(lower).onFocusChanged {
                    if (it.isFocused) settle((heroHeight.intValue - with(density) { top.roundToPx() }).coerceAtLeast(0))
                }.then(if (tv) Modifier.focusProperties { up = focus } else Modifier)
                Column(Modifier.onSizeChanged { castTop.intValue = it.height }) {
                    Box(Modifier.onSizeChanged { heroHeight.intValue = it.height }) {
                        TitleHero(c, data, actions, lower, returning, ::reveal) { intro.value }
                    }
                    Spacer(Modifier.height(if (tv) 19.dp else titleGap))
                    if (data.parts.isNotEmpty()) PartsShelf(c, data, anchor, lower)
                }
                CastShelf(c, data, Modifier.focusRequester(cast), returning)
                TitleShelves(c, data, anchor)
            }
        } else key(section) {
            val entry = remember { Animatable(if (still) 1f else 0f) }
            LaunchedEffect(entry) { if (!still) entry.animateTo(1f, tween(260)) }
            Box(Modifier.fillMaxSize().padding(top = top).graphicsLayer {
                alpha = entry.value
                translationY = (1f - entry.value) * 28.dp.toPx()
            }) { TitlePanel(c, data) }
        }
        TitleToolbar(c, data, raised, maxOf(panel, compact), top)
    }
}

@Composable
private fun TitleToolbar(c: Conversation, data: TitleContent, raised: Float, caption: Float, top: Dp) {
    val j = c.journey
    val size = if (wp.isTv) 72 else 44
    val saved = if (data.audio) "saved" + data.id else "savedBook" + data.id
    val bg = canvas
    val safe = view.top.dp
    Box(Modifier.fillMaxWidth().height(top + 16.dp)) {
        Spacer(Modifier.fillMaxSize().alpha(raised).background(Brush.verticalGradient(
            0f to bg, (top / (top + 16.dp)) to bg, 1f to Color.Transparent)))
        Row(Modifier.fillMaxWidth().padding(top = safe).height(top - safe).padding(horizontal = titleInset),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (wp.isTv) 16.dp else 9.dp)) {
            GlassControl(WpIcons.chevronLeft, "Back", size) { c.back() }
            if (caption > 0f) {
                val balance = if (data.audio || view.w < 500) 0.dp else size.dp + (if (wp.isTv) 16.dp else 9.dp)
                WpText(data.title, if (wp.isTv) 51f else 18f, ink,
                    Modifier.weight(1f).padding(start = balance).alpha(caption), weight = FontWeight.SemiBold,
                    book = wp.isTv, align = TextAlign.Center, maxLines = 1)
            } else Spacer(Modifier.weight(1f))
            GlassControl(if (j.enabled(saved)) WpIcons.check else WpIcons.plus,
                if (j.enabled(saved)) "Remove saved title" else if (data.podcast) "Follow" else "Save",
                size) { j.toggle(saved) }
            if (!data.audio) GlassControl(WpIcons.ellipsis, "Book options", size) { c.visit(BOOK_MENU) }
        }
    }
}

@Composable
private fun Modifier.frost(): Modifier {
    val dark = wp.mode == Mode.DARK
    val tint = if (dark) Color(0xff29292b) else Color.White
    return background(Brush.verticalGradient(listOf(tint.copy(.82f), tint.copy(.61f))), pill)
        .border(1.dp, Brush.linearGradient(listOf(ink.copy(.27f), ink.copy(.04f), ink.copy(.16f))), pill)
}

@Composable
private fun GlassControl(icon: WpIcon, label: String, size: Int, click: () -> Unit) {
    Box(Modifier.size(size.dp).action(label, click = click).frost(), Alignment.Center) {
        WpIconView(icon, size * .49f, ink)
    }
}

@Composable
private fun TitleHero(c: Conversation, data: TitleContent, actions: Modifier, below: FocusRequester, returnTo: String?, showCast: () -> Unit, intro: () -> Float) {
    val wide = view.wide || view.short
    val tv = wp.isTv
    val byline = remember { FocusRequester() }
    val pad = when {
        tv -> 34.dp
        view.short -> 18.dp
        wide -> 47.dp
        else -> 64.dp
    }
    val height = view.h * when {
        view.short -> .40f
        wide -> .415f
        view.split -> .375f
        else -> .322f
    }
    val width = (height * when { data.audio -> 1f; data.id == 0 -> .71f; else -> .68f }).toInt()
    val entry = Modifier.graphicsLayer {
        val t = ((intro() - .16f) / .84f).coerceIn(0f, 1f)
        alpha = t
        translationY = (1f - t) * 18.dp.toPx()
    }
    val posterTop = view.top.dp + pad
    Box(Modifier.fillMaxWidth().padding(horizontal = titleInset)) {
        val moving = remember(data.id) { c.journey.motion.active != null }
        Box(Modifier.align(Alignment.TopCenter).padding(top = posterTop).coverStop()
            .semantics { contentDescription = "Selected cover" }.graphicsLayer {
                val t = if (moving) 1f else intro()
                scaleX = .84f + .16f * t
                scaleY = scaleX
                translationY = (1f - t) * 28.dp.toPx()
                rotationY = (1f - t) * -10f
                cameraDistance = density * 14f
            }.shadow((width * .15f).dp, androidx.compose.foundation.shape.RoundedCornerShape((width * .045f).dp), clip = false)) {
            if (data.audio) Album(data.id, width) else Jacket(data.id, width)
        }
        if (wide) {
            val captionWidth = (view.w.dp - width.dp) / 2 - titleInset - 19.dp
            val start = (view.h * when { tv -> .415f; view.short -> .33f; view.h <= 650 -> .32f; else -> .41f }).dp
            Column(entry.padding(top = start).width((view.w * .47f).dp)) {
                Box(Modifier.width(captionWidth).heightIn(min = (posterTop + height.dp - start).coerceAtLeast(0.dp)),
                    contentAlignment = Alignment.BottomStart) { TitleLockup(data, false) }
                Synopsis(data)
                TitleActions(c, data, actions, returnTo == null, byline)
            }
            Column(entry.align(Alignment.BottomEnd).widthIn(max = (view.w * .396f).dp),
                horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(if (tv) 9.dp else 5.dp)) {
                if (data.audio) {
                    data.subtitle?.let {
                        WpText(it, if (tv) 28f else if (view.short) 14f else 17f, ink)
                    }
                } else {
                    val route = if (tv && data.knownCharacters.isEmpty()) Modifier.focusProperties { down = below } else Modifier
                    TitleCredits(c, data, route.focusRequester(byline), returnTo, showCast)
                }
            }
        } else {
            Column(entry.fillMaxWidth().padding(top = posterTop + height.dp + 18.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                TitleLockup(data, true)
                if (!data.audio) TitleCredits(c, data, Modifier, returnTo, showCast)
                PositionCaption(data)
                TitleActions(c, data, actions, returnTo == null, byline)
                Column(Modifier.widthIn(max = 635.dp)) { Synopsis(data) }
            }
        }
    }
}

@Composable
private fun TitleLockup(data: TitleContent, center: Boolean) {
    val tv = wp.isTv
    val type = when { tv -> 89f; view.short -> 33f; view.wide -> view.w * .046f; view.split -> 61f; else -> 40f }
    val align = if (center) TextAlign.Center else TextAlign.Start
    val series = data.series
    Column(Modifier.fillMaxWidth()) {
        if (series != null && !view.short) {
            WpText(series.name.uppercase() + "   ·   BOOK " + series.number?.toInt(), if (tv) 23f else if (view.split) 15f else 12f,
                ink, Modifier.fillMaxWidth().padding(bottom = if (tv) 6.dp else 4.dp), FontWeight.SemiBold,
                align = align, letterSpacing = if (tv) 3.2f else 1.6f)
        }
        WpText(data.title, type, ink, Modifier.fillMaxWidth().semantics { heading() },
            weight = FontWeight.Medium, book = true, align = align, lineHeight = 1.07f, letterSpacing = -type * .025f)
        val facts = if (center && data.audio) listOfNotNull(data.subtitle) + data.facts else data.facts
        WpText(facts.joinToString(if (small) "  ·  " else "   ·   "), when {
            tv -> 30f; small -> 14f; view.split -> 18f; else -> 16f
        }, ink, Modifier.fillMaxWidth().padding(top = if (tv) 11.dp else 6.dp), align = align, lineHeight = 1.32f)
    }
}

@Composable
internal fun PositionCaption(data: TitleContent) {
    val current = data.current ?: return
    val part = data.active ?: return
    WpText(data.partName + " " + (current + 1) + "   ·   " + part.name,
        if (wp.isTv) 27f else if (small) 14f else 17f, wp.colors.text2,
        Modifier.padding(top = if (view.wide || view.short) 0.dp else 5.dp))
}

@Composable
private fun Synopsis(data: TitleContent) {
    val text = data.summary ?: return
    WpText(text, when { wp.isTv -> 31f; view.short -> 15f; view.split -> 20f; else -> 17f },
        ink, Modifier.fillMaxWidth().padding(top = if (wp.isTv) 19.dp else if (view.short) 9.dp else 16.dp),
        lineHeight = 1.38f)
}

@Composable
private fun TitleActions(c: Conversation, data: TitleContent, modifier: Modifier, initial: Boolean, byline: FocusRequester) {
    val tv = wp.isTv
    val j = c.journey
    val compact = small || (view.wide && view.w < 1100)
    val height = when { tv -> 86; view.split -> 56; else -> 48 }
    val type = when { tv -> 30f; view.split -> 18f; else -> 16f }
    val label = when {
        data.audio -> if (j.listening) "Pause" else "Play"
        j.finished(data.id) -> "Read again"
        data.started -> "Resume"
        else -> "Read"
    }
    val symbol = when {
        !data.audio -> WpIcons.bookOpen
        j.listening -> WpIcons.pause
        else -> WpIcons.play
    }
    val book = data.edition?.book
    val remaining = book?.minutesLeft
    val duration = if (data.audio) data.active?.minutes else remaining
    val space = when { tv -> 22.dp; compact -> 8.dp; else -> 12.dp }
    Row(modifier.padding(top = if (tv) 32.dp else if (view.short) 14.dp else 20.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space)) {
        Row(Modifier.height(height.dp).action(label, initial = initial) {
            if (data.audio) j.listening = !j.listening else c.visit(PAGE)
        }.background(ink, pill).padding(horizontal = when { tv -> 38.dp; view.w < 380 -> 11.dp; compact -> 15.dp; else -> 22.dp }),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space * .75f)) {
            WpIconView(symbol, type + 4, canvas)
            if (duration == null || !compact || data.audio) WpText(label, type, canvas, weight = FontWeight.SemiBold)
            if (remaining != null) {
                val progress = book.progressPercent.coerceIn(0, 100) / 100f
                Box(Modifier.width(if (tv) 102.dp else if (view.w < 380) 29.dp else if (compact) 35.dp else 55.dp).height(if (tv) 9.dp else 5.dp)
                    .background(canvas.copy(.22f), pill).semantics { progressBarRangeInfo = ProgressBarRangeInfo(progress, 0f..1f) }) {
                    Spacer(Modifier.fillMaxWidth(progress).fillMaxHeight().background(canvas, pill))
                }
            }
            if (duration != null) WpText(durationText(duration) + if (data.audio || view.w < 380) "" else " left",
                if (tv) 27f else if (compact) 14f else 16f, canvas, weight = FontWeight.Medium, maxLines = 1)
        }
        if (data.audio) {
            ShelfLink(listOf("1×","1.25×","1.5×","2×")[j.pick("audioRate")], WpIcons.audioLines) { j.cycle("audioRate", 4) }
        } else {
            GlassControl(WpIcons.headphones, "Listen", height) { c.visit(PLAYER) }
            Row(Modifier.height(height.dp).then(if (tv) Modifier.focusProperties { right = byline } else Modifier).action("Discover") { j.detailSection = 2 }.frost()
                .padding(horizontal = if (tv) 28.dp else if (compact) 10.dp else 16.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 6.dp)) {
                WpIconView(WpIcons.sparkles, type + 3, gold)
                WpText("Discover", type - 1, ink, weight = FontWeight.Medium)
            }
        }
    }
}
