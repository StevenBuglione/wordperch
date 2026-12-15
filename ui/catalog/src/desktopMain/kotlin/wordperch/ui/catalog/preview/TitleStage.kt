package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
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
    val bitmap=when { audio -> albums; id==0 -> cover; else -> bookAtlas(id) }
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
            drawImage(bitmap,src,IntSize(width,height),dstSize=IntSize(size.width.toInt(),size.height.toInt()),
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
    val scroll = rememberScrollState()
    val tv = wp.isTv
    val section = j.detailSection
    val dark = wp.mode == Mode.DARK
    val base = canvas
    val still = wp.reduceMotion
    val intro = remember(data.id) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(intro) { if (!still) intro.animateTo(1f, tween(480, easing = FastOutSlowInEasing)) }
    val collapsed by remember { derivedStateOf { scroll.value > 150 } }
    val raised by animateFloatAsState(if (section != 0 || collapsed) 1f else 0f, tween(if (still) 0 else 180))
    val focus = remember { FocusRequester() }
    val lower = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    val top = view.top.dp + if (tv) 96.dp else if (view.short) 48.dp else 60.dp
    Box(Modifier.fillMaxSize().background(base)) {
        Box(Modifier.fillMaxWidth().fillMaxHeight(if (view.short) 1f else .86f).graphicsLayer {
            alpha = (1f - raised * .84f) * (.68f + intro.value * .32f)
        }) {
            CoverLight(data.id, data.audio)
            Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
                0f to base.copy(if (dark) .24f else .06f),
                .30f to Color.Transparent, .69f to base.copy(.53f), 1f to base
            )))
        }
        if (section == 0) {
            Column(Modifier.fillMaxSize().verticalScroll(scroll)
                .padding(bottom = view.bottom.dp + titleGap * 2)) {
                StageCover(data, intro)
                val wide = view.wide || view.short
                val text = Modifier.padding(horizontal = titleInset)
                val actions = Modifier.focusRequester(focus).onFocusChanged {
                    if (it.hasFocus && tv && scroll.value > 0) scope.launch {
                        if (still) scroll.scrollTo(0) else scroll.animateScrollTo(0, tween(280))
                    }
                }.then(if (tv) Modifier.focusProperties { down = lower } else Modifier)
                if (wide) {
                    Row(Modifier.fillMaxWidth().then(text), horizontalArrangement = Arrangement.spacedBy(titleGap)) {
                        Column(Modifier.weight(1f)) {
                            TitleLockup(data, false)
                            Synopsis(data)
                        }
                        Column(actions.width(when {
                            tv -> 660.dp
                            view.short -> 304.dp
                            else -> (view.w * .365f).dp.coerceIn(368.dp, 502.dp)
                        }).padding(top = if (tv) 18.dp else 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            ReadingPosition(data)
                            TitleActions(c, data)
                        }
                    }
                } else {
                    Column(Modifier.fillMaxWidth().then(text), horizontalAlignment = Alignment.CenterHorizontally) {
                        TitleLockup(data, true)
                        Column(actions.widthIn(max = 486.dp).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                            TitleActions(c, data)
                            ReadingPosition(data)
                        }
                        Synopsis(data)
                    }
                }
                TitleShelves(c, data, lower, focus)
            }
        } else key(section) {
            val entry = remember { Animatable(if (still) 1f else 0f) }
            LaunchedEffect(entry) { if (!still) entry.animateTo(1f, tween(260)) }
            Box(Modifier.fillMaxSize().padding(top = top).graphicsLayer {
                alpha = entry.value
                translationY = (1f - entry.value) * 28.dp.toPx()
            }) { TitlePanel(c, data) }
        }
        TitleToolbar(c, data, raised, top)
    }
}

@Composable
private fun TitleToolbar(c: Conversation, data: TitleContent, raised: Float, top: Dp) {
    val j = c.journey
    val size = if (wp.isTv) 72 else 44
    val glyph = if (wp.isTv) 34 else 22
    val saved = if (data.audio) "saved" + data.id else "savedBook" + data.id
    val bg = canvas
    val safe = view.top.dp
    Box(Modifier.fillMaxWidth().height(top + 16.dp)) {
        Spacer(Modifier.fillMaxSize().alpha(raised).background(Brush.verticalGradient(
            0f to bg, .78f to bg.copy(.97f), 1f to Color.Transparent)))
        Row(Modifier.fillMaxWidth().padding(top = safe).height(top - safe).padding(horizontal = titleInset),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (wp.isTv) 16.dp else 9.dp)) {
            Button(WpIcons.chevronLeft, "Back", size = size, glyph = glyph) { c.back() }
            if (raised > 0f) WpText(data.title, if (wp.isTv) 34f else 18f, ink, Modifier.weight(1f).alpha(raised),
                weight = FontWeight.SemiBold, maxLines = 1)
            else Spacer(Modifier.weight(1f))
            Button(if (j.enabled(saved)) WpIcons.check else WpIcons.plus,
                if (j.enabled(saved)) "Remove saved title" else if (data.podcast) "Follow" else "Save",
                size = size, glyph = glyph) { j.toggle(saved) }
            if (!data.audio) Button(WpIcons.ellipsis, "Book options", size = size, glyph = glyph) { c.visit(BOOK_MENU) }
        }
    }
}

@Composable
private fun StageCover(data: TitleContent, intro: Animatable<Float, AnimationVector1D>) {
    val height = when {
        wp.isTv -> 378
        view.short -> 123
        view.wide -> (view.h * .40f).toInt()
        view.split -> (view.h * .37f).toInt()
        else -> (view.h * .308f).toInt().coerceAtMost(305)
    }
    val width = if (data.audio) height else (height * if (data.id == 0) .71f else .68f).toInt()
    val pad = when {
        wp.isTv -> 21.dp
        view.short -> 9.dp
        view.split -> 34.dp
        view.w < 500 -> 63.dp
        else -> 40.dp
    }
    Box(Modifier.fillMaxWidth().padding(top = view.top.dp + pad, bottom = if (view.short) 10.dp else minOf(pad * .56f, 21.dp)),
        Alignment.Center) {
        Box(Modifier.semantics { contentDescription = "Selected cover" }.graphicsLayer {
            val t = intro.value
            scaleX = .88f + .12f * t
            scaleY = scaleX
            translationY = (1f - t) * 24.dp.toPx()
            rotationY = (1f - t) * -10f
            cameraDistance = density * 14f
        }.shadow((width * .13f).dp, androidx.compose.foundation.shape.RoundedCornerShape((width * .045f).dp), clip = false)) {
            if (data.audio) Album(data.id, width) else Jacket(data.id, width)
        }
    }
}

@Composable
private fun TitleLockup(data: TitleContent, center: Boolean) {
    val tv = wp.isTv
    val type = when { tv -> 96f; view.short -> 32f; view.wide -> view.w * .05f; view.split -> 58f; else -> 39f }
    val align = if (center) TextAlign.Center else TextAlign.Start
    val series = data.series
    if (series != null && !view.short) {
        WpText(series.name.uppercase() + "   ·   BOOK " + series.number?.toInt(), if (tv) 24f else if (view.split) 16f else 12f,
            gold, Modifier.fillMaxWidth().padding(bottom = if (tv) 8.dp else 5.dp), FontWeight.SemiBold,
            align = align, letterSpacing = if (tv) 3.2f else 1.6f)
    }
    WpText(data.title, type, ink, Modifier.fillMaxWidth().semantics { heading() },
        weight = FontWeight.Medium, book = true, align = align, lineHeight = 1.07f, letterSpacing = -type * .025f)
    val line = listOfNotNull(data.subtitle) + data.facts
    Row(Modifier.fillMaxWidth().padding(top = if (tv) 12.dp else 6.dp),
        horizontalArrangement = if (center) Arrangement.Center else Arrangement.Start) {
        WpText(line.joinToString(if (small) "  ·  " else "   ·   "), when {
            tv -> 30f; small -> 14f; view.split -> 19f; else -> 16f
        }, wp.colors.text2, align = align, lineHeight = 1.32f)
    }
}

@Composable
private fun Synopsis(data: TitleContent) {
    val text = data.summary ?: return
    WpText(text, when { wp.isTv -> 31f; view.short -> 15f; view.split -> 20f; else -> 17f },
        ink, Modifier.fillMaxWidth().padding(top = if (wp.isTv) 22.dp else if (view.short) 10.dp else 17.dp),
        lineHeight = 1.42f)
}

@Composable
private fun ReadingPosition(data: TitleContent) {
    val tv = wp.isTv
    val wide = view.wide || view.short
    val b = data.edition?.book
    val current = data.current
    val part = data.active
    val caption = when {
        part != null && current != null -> data.partName + " " + (current + 1) + "   ·   " + part.name
        data.started -> "Chapter " + b?.chapter
        else -> null
    } ?: return
    val time = when {
        data.audio && part != null -> durationText(part.minutes)
        b?.minutesLeft != null -> durationText(checkNotNull(b.minutesLeft)) + " left"
        else -> null
    }
    val inset = if (tv) 30.dp else if (view.short) 11.dp else 16.dp
    Column(Modifier.fillMaxWidth().padding(top = if (!wide) inset else 0.dp, bottom = if (wide) inset else 0.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 17.dp else 9.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpText(caption, if (tv) 29f else if (small) 14f else 17f, ink,
                Modifier.weight(1f), FontWeight.Medium, maxLines = 1)
            if (time != null) WpText(time, if (tv) 27f else if (small) 14f else 16f, wp.colors.text2)
        }
        if (b != null && b.progressPercent > 0) {
            val portion = b.progressPercent.coerceIn(0,100) / 100f
            Box(Modifier.fillMaxWidth().height(if (tv) 7.dp else 4.dp).background(ink.copy(.19f), pill)
                .semantics { progressBarRangeInfo = ProgressBarRangeInfo(portion, 0f..1f) }) {
                Spacer(Modifier.fillMaxWidth(portion).fillMaxHeight().background(gold, pill))
            }
        }
    }
}

@Composable
private fun TitleActions(c: Conversation, data: TitleContent) {
    val tv = wp.isTv
    val j = c.journey
    val height = if (tv) 86 else if (view.split) 58 else 50
    val type = if (tv) 31f else if (view.split) 19f else 17f
    val label = when {
        data.audio -> if (j.listening) "Pause" else "Play"
        data.started -> "Resume"
        else -> "Read"
    }
    val symbol = when {
        !data.audio -> WpIcons.bookOpen
        j.listening -> WpIcons.pause
        else -> WpIcons.play
    }
    Row(Modifier.fillMaxWidth().padding(top = if (view.wide || view.short) 0.dp else 19.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp)) {
        Row(Modifier.weight(1f).height(height.dp).action(label, initial = true) {
            if (data.audio) j.listening = !j.listening else c.visit(PAGE)
        }.background(ink, pill), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tv) 15.dp else 9.dp, Alignment.CenterHorizontally)) {
            WpIconView(symbol, type + 4, canvas)
            WpText(label, type, canvas, weight = FontWeight.SemiBold)
        }
        if (data.audio) {
            ShelfLink(listOf("1×","1.25×","1.5×","2×")[j.pick("audioRate")], WpIcons.audioLines) { j.cycle("audioRate", 4) }
        } else {
            Button(WpIcons.headphones, "Listen", size = height, glyph = height / 2) { c.visit(PLAYER) }
            Row(Modifier.height(height.dp).action("Discover") { j.detailSection = 2 }.glass()
                .padding(horizontal = if (tv) 32.dp else 15.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(if (tv) 13.dp else 7.dp)) {
                WpIconView(WpIcons.sparkles, type + 3, gold)
                WpText("Discover", type - 1, ink, weight = FontWeight.Medium)
            }
        }
    }
}
