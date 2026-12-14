package wordperch.ui.screens.ai

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.study.AiTask
import wordperch.study.AiTaskStatus
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.tokens.Motion
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_activity_empty
import wordperch.ui.screens.resources.ai_activity_title
import wordperch.ui.screens.resources.ai_indicator_done
import wordperch.ui.screens.resources.ai_stop_failed
import wordperch.ui.screens.resources.ai_stopping
import wordperch.ui.screens.resources.ai_usage_link

/**
 * The activity indicator (#211): how many AI tasks are running or waiting, beside the Inbox. It shows "Done" when
 * something finished since the reader last opened Activity, and nothing at all when there's nothing to say.
 * A screen reader hears "2 AI tasks running", and hears it again when the count changes.
 */
@Composable
internal fun AiIndicator(model: AppModel, modifier: Modifier = Modifier) {
    val feed = model.aiActivity ?: return
    val tasks by feed.tasks.collectAsState()
    val tally = tasks.tally(model.aiSeenAt)
    if (!tally.visible) return
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val ink = if (lit) c.textOnPrimary else c.text1
    Row(
        modifier.height(when { tv -> 56; wp.isPhone -> 34; else -> 36 }.dp).clip(CircleShape)
            .semantics(mergeDescendants = true) {
                contentDescription = tally.spoken
                role = Role.Button
                liveRegion = LiveRegionMode.Polite
            }
            .wpTap(i, model::openAiActivity).background(if (lit) c.primary else c.avatar)
            .padding(horizontal = if (tv) 20.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp),
    ) {
        val icon = if (tv) 26f else 16f
        val quiet = Modifier.clearAndSetSemantics { }
        if (tally.badge > 0) Spinner(icon, ink, quiet) else WpIconView(WpIcons.check, icon, ink, quiet)
        WpText(if (tally.badge > 0) tally.badge.toString() else stringResource(Res.string.ai_indicator_done), if (tv) 24f else 14f, ink, quiet,
            weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** A turning ring for work under way. Like a system activity indicator, it keeps turning under Reduce Motion (#75). */
@Composable
internal fun Spinner(size: Float, tint: Color, modifier: Modifier = Modifier) {
    val turn by rememberInfiniteTransition().animateFloat(0f, 360f,
        infiniteRepeatable(tween(Motion.SPIN, easing = LinearEasing), RepeatMode.Restart))
    WpIconView(WpIcons.loaderCircle, size, tint, modifier.graphicsLayer { rotationZ = turn })
}

/**
 * Activity (#211): every AI task the reader has running, waiting or recently finished, with Stop on what is still
 * going. A bottom sheet on a phone, a panel at the right on TV, and a panel under the indicator elsewhere.
 * Opening it clears the indicator's "Done".
 */
@Composable
internal fun AiActivitySheet(model: AppModel) {
    val feed = model.aiActivity ?: return
    val tasks by feed.tasks.collectAsState()
    val phone = wp.isPhone
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    // Elapsed times tick while anything runs.
    var now by remember { mutableLongStateOf(epochMillis()) }
    val ticking = tasks.any { !it.status.ended }
    LaunchedEffect(ticking) { while (ticking) { delay(1000); now = epochMillis() } }
    fun cancel(task: AiTask) {
        if (busy != null) return
        busy = task.id
        scope.launch {
            note = try { feed.cancel(task.id); null }
            catch (e: CancellationException) { throw e }
            catch (_: Throwable) { tr(Res.string.ai_stop_failed) }
            finally { busy = null }
        }
    }
    val act: (AiTask, AiRowAction) -> Unit = { task, action ->
        when (action) {
            AiRowAction.STOP, AiRowAction.CANCEL -> cancel(task)
            AiRowAction.OPEN -> { model.closeAiActivity(); model.openAiThread?.invoke(task) }
            AiRowAction.REVIEW -> { model.closeAiActivity(); task.refused().fix?.let(model::openAiFix) ?: model.openAiSettings() }
        }
    }
    WpModal(model::closeAiActivity, dim = if (phone || tv) null else 0.18f) {
        BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = when {
            phone -> Alignment.BottomCenter
            tv -> Alignment.CenterEnd
            else -> Alignment.TopEnd
        }) {
            val frame = when {
                phone -> Modifier.fillMaxWidth().heightIn(max = maxHeight * 0.92f)
                tv -> Modifier.width(760.dp).fillMaxHeight()
                else -> Modifier.padding(top = 64.dp, end = 24.dp).width(460.dp).heightIn(max = maxHeight - 96.dp)
            }
            WpSheet(stringResource(Res.string.ai_activity_title), frame) {
                ActivityBody(model, tasks, now, busy, note, act)
            }
        }
    }
}

@Composable
private fun ActivityBody(model: AppModel, tasks: List<AiTask>, now: Long, busy: String?, note: String?, act: (AiTask, AiRowAction) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val small = if (tv) 24f else 15f
    val tally = tasks.tally(Long.MAX_VALUE)
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 4.dp)) {
        summary(tally, tasks)?.let { WpText(it, small, c.text2, Modifier.padding(bottom = 8.dp), lineHeight = 1.35f) }
        note?.let { WpText(it, small, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f) }
        val sections = tasks.sections()
        // On a remote, focus starts on the first thing that can be done (#211 focus order), not on the sheet's edge.
        val canOpen = model.openAiThread != null
        val first = sections.flatMap { it.second }.firstOrNull { it.action(canOpen, !tv) != null }?.id
        val entry = remember { FocusRequester() }
        if (tv && first != null) LaunchedEffect(Unit) { runCatching { entry.requestFocus() } }
        if (sections.isEmpty()) WpText(stringResource(Res.string.ai_activity_empty),
            small, c.text2, lineHeight = 1.35f)
        for ((section, rows) in sections) {
            WpText(stringResource(section.title), if (tv) 22f else 14f, c.text3,
                Modifier.padding(top = if (tv) 16.dp else 12.dp, bottom = 4.dp).semantics { heading() }, weight = FontWeight.Medium)
            for (task in rows) key(task.id) {
                AiActivityRow(task, now, task.action(canOpen, !tv), busy == task.id,
                    if (task.id == first) Modifier.focusRequester(entry) else Modifier) { act(task, it) }
            }
        }
        if (!tv) UsageLink { model.closeAiActivity(); model.openAiSettings() }
    }
}

/** One task: what it is, how it stands, and the one thing that can be done about it. */
@Composable
internal fun AiActivityRow(task: AiTask, now: Long, action: AiRowAction?, busy: Boolean, actionModifier: Modifier = Modifier,
                           onAction: (AiRowAction) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val amber = c.accent("amber") ?: c.text2
    val (line, tone) = task.detail(now)
    val (icon, tint) = when (task.status) {
        AiTaskStatus.RUNNING -> null to c.text1
        AiTaskStatus.QUEUED -> WpIcons.hourglass to amber
        AiTaskStatus.DONE -> WpIcons.check to c.text2
        AiTaskStatus.STOPPED -> WpIcons.square to c.text2
        AiTaskStatus.FAILED -> WpIcons.circleAlert to c.error
        AiTaskStatus.REFUSED -> WpIcons.lock to amber
    }
    Row(Modifier.fillMaxWidth().padding(vertical = if (tv) 10.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp)) {
        Row(Modifier.weight(1f).semantics(mergeDescendants = true) { },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp)) {
            val badge = if (tv) 56.dp else 40.dp
            Box(Modifier.size(badge).clip(CircleShape).background(c.control), contentAlignment = Alignment.Center) {
                val size = if (tv) 26f else 20f
                if (icon == null) Spinner(size, tint) else WpIconView(icon, size, tint)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 2.dp)) {
                WpText(task.title, if (tv) 28f else 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                WpText(line, if (tv) 22f else 14f, when (tone) { Tone.PLAIN -> c.text2; Tone.WAITING -> amber; Tone.PROBLEM -> c.error },
                    maxLines = 2, lineHeight = 1.3f)
            }
        }
        if (action != null) WpButton(stringResource(if (busy) Res.string.ai_stopping else action.label), { onAction(action) }, actionModifier,
            kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
    }
}

@Composable
private fun UsageLink(onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(Modifier.fillMaxWidth().padding(top = 12.dp).clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).wpTap(i, onClick)
        .background(if (i.focused || i.hovered) c.fill2 else Color.Transparent).padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText(stringResource(Res.string.ai_usage_link), 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
        WpIconView(WpIcons.chevronRight, 18f, c.text2)
    }
}
