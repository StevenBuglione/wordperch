package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import kotlin.math.*

/** A silent, periodic illustration. No audio input, playback or real session. */
@Composable
private fun Ribbon(c: Conversation, modifier: Modifier) {
    val moving = !wp.reduceMotion
    val time = if (moving) rememberInfiniteTransition().animateFloat(0f, 1f,
        infiniteRepeatable(tween(8000, easing = LinearEasing))) else rememberUpdatedState(0f)
    val energy by animateFloatAsState(if (c.muted) .12f else if (c.speaking) 1f else .50f,
        tween(if (moving) 420 else 0))
    val goldLine = remember { Brush.horizontalGradient(
        0f to Color.Transparent, .20f to Color(0xffe4ceae), .36f to Color(0xffffdbad),
        .58f to Color(0xfffff0d5), .73f to Color(0xffffbc5c), 1f to Color.Transparent) }
    val blueLine = remember { Brush.horizontalGradient(
        0f to Color.Transparent, .23f to Color(0xff6499b3), .56f to Color(0xff604c3a),
        .84f to Color(0xff55819e), 1f to Color.Transparent) }
    val path = remember { Path() }
    Canvas(modifier) {
        val t = 2f * PI.toFloat() * time.value
        val w = size.width
        val h = min(size.height * .91f, w * .37f)
        val a = energy * (.88f + .09f * cos(3*t) + .03f * sin(7*t))
        val steps = (w / 4).toInt().coerceIn(96, 320)
        // Interpolate a fan of fine silk strands between three travelling curves. Denser near the crest.
        fun trace(fraction: Float, blue: Boolean) {
            path.reset()
            for (i in 0..steps) {
                val x = i.toFloat() / steps
                val u = x * PI.toFloat()
                val fold = .54f * sin(t) + .24f * sin(2*t + u)
                val main = -.147f * cos(2.85f*u - 1.22f + fold) + .029f * sin(2*u + 3*t)
                val outer = if (blue) .255f * sin(2.62f*u - 2.09f - .56f*sin(2*t))
                    else -.309f * sin(3.20f*u - .56f - .60f*sin(t))
                val taper = (sin(u) * 1.85f).coerceIn(0f, 1f)
                val y = size.height / 2 + h*a*(main + (outer - main)*fraction*taper)
                if (i == 0) path.moveTo(0f, y) else path.lineTo(x*w, y)
            }
        }
        val unit = (w / 430f).coerceAtLeast(.7f)
        for (blue in listOf(true, false)) {
            val brush = if (blue) blueLine else goldLine
            for (i in 26 downTo 1) {
                val s = i / 26f
                trace(s*s, blue)
                drawPath(path, brush, alpha = if (blue) .205f else .32f, style = Stroke(.66f*unit))
            }
        }
        trace(0f, false)
        for (i in 16 downTo 1) {
            drawPath(path, goldLine, alpha = .036f * (1f - i/18f), style = Stroke(i*i*.145f*unit))
        }
        drawPath(path, goldLine, style = Stroke(1.18f*unit))
        val glow = Offset(w*(.68f + .10f*sin(t)), size.height/2 - .035f*h)
        drawCircle(Brush.radialGradient(listOf(Color(0x21ffa534), Color.Transparent), glow, h*.365f),
            radius = h*.365f, center = glow)
    }
}

@Composable
internal fun Voice(c: Conversation) {
    val short = view.short
    val big = view.split
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = if (big) 36.dp else 18.dp,
        vertical = if (big) 20.dp else 6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Button(WpIcons.chevronLeft, "Back to chat") { c.back() }
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                WpText(BOOK, if (big) 22f else 18f, ink, weight = FontWeight.SemiBold)
                WpText(c.scope, 14f, dim)
            }
            Button(adjust, "Voice settings") { c.panel = Panel.VOICE }
        }
        val transcript = @Composable { modifier: Modifier ->
            Column(modifier.verticalScroll(rememberScrollState()).padding(horizontal = 4.dp)) {
                Question(c.topic.prompt, big)
                Spacer(Modifier.height(if (short) 14.dp else 28.dp))
                val text = when (c.topic) {
                    Topic.KEY -> "He stayed at the gate long after his watch ended. She knew he’d keep his word."
                    else -> c.topic.answer.substringBefore("\n")
                }
                WpText(text, when { short -> 18f; big -> 26f; else -> 21f }, ink, lineHeight = 1.36f,
                    spans = if (c.topic != Topic.KEY) emptyList() else listOf(
                        (text.indexOf("keep") until text.length) to SpanStyle(gold, fontWeight = FontWeight.SemiBold)))
                Spacer(Modifier.height(8.dp))
                SourceLink(c)
            }
        }
        val wave = @Composable { modifier: Modifier ->
            Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                Ribbon(c, Modifier.widthIn(max = 840.dp).fillMaxWidth().heightIn(max = if (big) 245.dp else 156.dp)
                    .weight(1f, fill = false).aspectRatio(2.8f))
                val status = when { c.muted -> "Muted"; c.speaking -> "Speaking"; else -> "Listening" }
                WpText(status, if (big) 18f else 15f, dim, Modifier.action("Switch voice state") {
                    c.muted = false
                    c.speaking = !c.speaking
                }.padding(12.dp))
            }
        }
        if (short && c.showText && c.speaking) {
            Row(Modifier.fillMaxWidth().weight(1f).padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                transcript(Modifier.weight(1.1f))
                wave(Modifier.weight(1f))
            }
        } else {
            if (c.showText && c.speaking) {
                Spacer(Modifier.height(if (wp.isTv) 18.dp else if (big) 42.dp else 28.dp))
                transcript(Modifier.widthIn(max = 690.dp).fillMaxWidth().heightIn(max = if (big) 290.dp else 274.dp))
            }
            wave(Modifier.fillMaxWidth().weight(1f))
        }
        Row(Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(bottom = if (short) 0.dp else 10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(15.dp)) {
            Row(Modifier.weight(1f).height(54.dp).action("Type instead") { c.back() }.glass().padding(horizontal = 18.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WpIconView(keyboard, 23f, ink)
                WpText("Type instead", 16f, ink)
            }
            Button(if (c.muted) WpIcons.micOff else WpIcons.mic, if (c.muted) "Unmute" else "Mute",
                size = 56, glyph = 25, initial = true) { c.muted = !c.muted }
            Button(WpIcons.x, "End voice", solid = true, size = 56, glyph = 28) { c.back() }
        }
    }
}
