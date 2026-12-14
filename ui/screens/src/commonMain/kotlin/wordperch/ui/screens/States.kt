package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_loading_home
import wordperch.ui.screens.i18n.stringResource

/**
 * A problem or empty state as the prototype draws it: a round glyph, a short title, one or two
 * sentences, and the way forward. Phones stack the actions full width.
 */
@Composable
fun Problem(
    icon: WpIcon,
    title: String,
    body: String,
    modifier: Modifier = Modifier,
    primary: StateAction? = null,
    secondary: StateAction? = null,
    footnote: String? = null,
) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val short = LocalShortPhone.current
    val glyph = if (short) 42.dp else if (tv) 112.dp else if (phone) 72.dp else 64.dp
    Box(modifier.fillMaxWidth().padding(top = if (short) 10.dp else if (tv) 220.dp else if (phone) 96.dp else 150.dp), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier.widthIn(max = if (tv) 900.dp else if (short) 600.dp else if (phone) 362.dp else 520.dp).padding(horizontal = if (phone) 20.dp else 0.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(if (short) 8.dp else if (tv) 24.dp else 14.dp),
        ) {
            Box(Modifier.size(glyph).clip(CircleShape).background(c.fill1), contentAlignment = Alignment.Center) {
                WpIconView(icon, if (tv) 48f else if (short) 22f else 30f, c.text2)
            }
            WpText(title, if (tv) 48f else if (phone) 24f else 22f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold,
                letterSpacing = if (phone) -0.4f else 0f, align = TextAlign.Center)
            // A problem replaces a wait, so its reason is read out as it appears (#31).
            WpText(body, if (tv) 28f else 15f, c.text3, Modifier.widthIn(max = if (tv) 760.dp else if (short) 520.dp else if (phone) 320.dp else 400.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
                lineHeight = if (tv) 40f / 28f else 21f / 15f, align = TextAlign.Center)
            if (primary != null || secondary != null) {
                if (phone && !short) {
                    Column(Modifier.fillMaxWidth().padding(top = 14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        primary?.let { WpButton(it.label, it.onClick, Modifier.fillMaxWidth(), icon = it.icon, lifted = true) }
                        secondary?.let { WpButton(it.label, it.onClick, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, icon = it.icon) }
                    }
                } else {
                    Row(Modifier.padding(top = if (tv) 16.dp else 8.dp), horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 10.dp)) {
                        primary?.let { WpButton(it.label, it.onClick, icon = it.icon, lifted = true) }
                        secondary?.let { WpButton(it.label, it.onClick, kind = ButtonKind.SECONDARY, icon = it.icon) }
                    }
                }
            }
            footnote?.let { WpText(it, if (tv) 24f else 13f, c.text4, align = TextAlign.Center) }
        }
    }
}

/** A grey stand-in for text or a control while the home loads. */
@Composable
private fun Bone(width: Dp, height: Dp, modifier: Modifier = Modifier) {
    Box(modifier.width(width).height(height).clip(RoundedCornerShape(height / 2)).background(wp.colors.fill2))
}

@Composable
private fun Slab(width: Dp, height: Dp, radius: Dp, modifier: Modifier = Modifier) {
    Box(modifier.width(width).height(height).clip(RoundedCornerShape(radius)).background(wp.colors.fill2))
}

/** The home's shape while it loads: cover, title, place, actions and the rows below, without content. */
@Composable
fun HomeSkeleton(modifier: Modifier = Modifier) {
    if (!afterAMoment()) return
    val label = stringResource(Res.string.app_loading_home)
    Box(modifier.fillMaxSize().semantics { contentDescription = label }) {
        when {
            wp.isTv -> TvHomeSkeleton()
            wp.isPhone -> PhoneHomeSkeleton()
            else -> TabletHomeSkeleton()
        }
    }
}

@Composable
private fun CardBones(width: Dp?, height: Dp, label: Dp, gap: Dp, pad: Dp, radius: Dp, count: Int, modifier: Modifier = Modifier) {
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(gap)) {
        repeat(count) { n ->
            Column(
                (if (width != null) Modifier.width(width) else Modifier.weight(1f)).height(height).clip(RoundedCornerShape(radius))
                    .background(wp.colors.fill1).padding(horizontal = pad + 2.dp, vertical = pad),
                verticalArrangement = if (wp.isTv) Arrangement.SpaceBetween else Arrangement.spacedBy(10.dp),
            ) {
                Bone(label * listOf(1f, 0.65f, 0.72f, 0.8f)[n % 4], if (wp.isTv) 15.dp else 8.dp)
                Box(Modifier.fillMaxWidth().height(if (wp.isTv) 19.dp else 11.dp).clip(RoundedCornerShape(6.dp)).background(wp.colors.fill2))
            }
        }
    }
}

@Composable
private fun PhoneHomeSkeleton() {
    if (LocalShortPhone.current) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp), verticalArrangement = Arrangement.spacedBy(26.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                Slab(116.dp, 168.dp, 8.dp)
                Column(verticalArrangement = Arrangement.spacedBy(15.dp)) {
                    Bone(160.dp, 26.dp)
                    Bone(104.dp, 12.dp)
                    Bone(240.dp, 10.dp)
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Slab(180.dp, 48.dp, 24.dp)
                        Slab(104.dp, 48.dp, 24.dp)
                    }
                }
            }
            Slab(630.dp, 60.dp, 14.dp)
            Bone(166.dp, 16.dp)
            Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) { repeat(4) { Slab(105.dp, 44.dp, 22.dp) } }
        }
        return
    }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        Slab(150.dp, 225.dp, 8.dp, Modifier.padding(top = 46.dp))
        Column(Modifier.padding(top = 15.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Bone(88.dp, 27.dp)
            Bone(104.dp, 10.dp)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Bone(90.dp, 4.dp)
                Bone(210.dp, 9.dp)
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 23.dp, start = 20.dp, end = 20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Box(Modifier.weight(1f).height(50.dp).clip(CircleShape).background(wp.colors.fill2), contentAlignment = Alignment.Center) { Bone(128.dp, 10.dp) }
            Box(Modifier.width(92.dp).height(50.dp).clip(CircleShape).background(wp.colors.fill2), contentAlignment = Alignment.Center) { Bone(60.dp, 9.dp) }
        }
        Column(Modifier.fillMaxWidth().padding(top = 26.dp, start = 20.dp), verticalArrangement = Arrangement.spacedBy(21.dp)) {
            Bone(171.dp, 11.dp)
            CardBones(230.dp, 118.dp, 91.dp, 16.dp, 16.dp, 14.dp, 4)
            Bone(108.dp, 11.dp, Modifier.padding(top = 5.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) { repeat(4) { Slab(100.dp, 150.dp, 6.dp) } }
        }
    }
}

@Composable
private fun TabletHomeSkeleton() {
    Column(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(463.dp)) {
            Slab(250.dp, 375.dp, 11.dp, Modifier.align(Alignment.TopEnd).padding(top = 88.dp, end = 40.dp))
            Column(Modifier.padding(start = 40.dp, top = 108.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                Bone(136.dp, 42.dp)
                Bone(117.dp, 11.dp, Modifier.padding(top = 22.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) { Bone(130.dp, 4.dp); Bone(240.dp, 10.dp) }
                Column(Modifier.width(459.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Box(Modifier.fillMaxWidth().height(12.dp).clip(RoundedCornerShape(6.dp)).background(wp.colors.fill2))
                    Bone(189.dp, 8.dp)
                }
                Row(Modifier.padding(top = 24.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Box(Modifier.width(190.dp).height(46.dp).clip(CircleShape).background(wp.colors.fill2), contentAlignment = Alignment.Center) { Bone(128.dp, 10.dp) }
                    Box(Modifier.width(126.dp).height(46.dp).clip(CircleShape).background(wp.colors.fill2), contentAlignment = Alignment.Center) { Bone(64.dp, 10.dp) }
                }
            }
        }
        Column(Modifier.padding(start = 40.dp, top = 53.dp), verticalArrangement = Arrangement.spacedBy(23.dp)) {
            Bone(171.dp, 11.dp)
            CardBones(266.dp, 116.dp, 91.dp, 16.dp, 16.dp, 14.dp, 4)
        }
    }
}

@Composable
private fun TvHomeSkeleton() {
    Box(Modifier.fillMaxSize()) {
        Slab(380.dp, 540.dp, 10.dp, Modifier.align(Alignment.TopEnd).padding(top = 170.dp, end = 210.dp))
        Column(Modifier.padding(start = 90.dp, top = 190.dp).width(1100.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
            Bone(264.dp, 82.dp)
            Bone(221.dp, 21.dp)
            Bone(280.dp, 6.dp)
            Bone(390.dp, 16.dp)
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) { Bone(595.dp, 21.dp); Bone(348.dp, 15.dp) }
            Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Box(Modifier.width(300.dp).height(64.dp).clip(CircleShape).background(wp.colors.fill2))
                Box(Modifier.width(220.dp).height(64.dp).clip(CircleShape).background(wp.colors.fill2))
            }
        }
        Column(Modifier.padding(start = 90.dp, end = 90.dp, top = 790.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(24.dp)) {
            Bone(285.dp, 19.dp)
            CardBones(null, 206.dp, 168.dp, 30.dp, 30.dp, 22.dp, 4, Modifier.fillMaxWidth())
        }
    }
}

