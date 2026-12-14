package wordperch.ui.kit

import org.jetbrains.compose.resources.stringResource
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.kit_back_to
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

class NavTab(val id: String, val label: String, val icon: WpIcon)

/** Kit "Nav pill": the floating top navigation on TV, web and tablet. */
@Composable
fun WpNavPill(tabs: List<NavTab>, selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    val m = wp.metrics
    val c = wp.colors
    Row(
        modifier = modifier.height(m.navHeight.dp).clip(RoundedCornerShape(wp.sizes.navRadius.dp)).background(c.glassNav).padding(m.navInset.dp),
        horizontalArrangement = Arrangement.spacedBy(m.navGap.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (tab in tabs) {
            val i = rememberInteraction()
            val on = tab.id == selected
            val lit = wp.isTv && i.focused
            Box(
                modifier = Modifier
                    .semantics { this.selected = on }
                    .wpTap(i, { onSelect(tab.id) }, role = Role.Tab)
                    .height(m.navTabHeight.dp)
                    .clip(RoundedCornerShape(m.navTabRadius.dp))
                    .background(if (lit) c.primary else if (on) c.selected else Color.Transparent)
                    .padding(horizontal = m.navTabPadX.dp),
                contentAlignment = Alignment.Center,
            ) {
                WpText(
                    tab.label, wp.sizes.typeLabelSize, if (lit) c.textOnPrimary else if (on) c.text1 else c.text3,
                    weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1,
                )
            }
        }
    }
}

/** Kit "Tab bar": the floating bottom navigation on phones. */
@Composable
fun WpTabBar(tabs: List<NavTab>, selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    Row(
        modifier = modifier.height(wp.sizes.navHeight.dp).clip(RoundedCornerShape(wp.sizes.navRadius.dp)).background(c.glassNav)
            .border(1.dp, c.hairline, RoundedCornerShape(wp.sizes.navRadius.dp)).padding(horizontal = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (tab in tabs) {
            val i = rememberInteraction()
            val on = tab.id == selected
            val ink = if (on) c.text1 else c.text3
            Column(
                modifier = Modifier.semantics { this.selected = on }.wpTap(i, { onSelect(tab.id) }, role = Role.Tab).width(68.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                WpIconView(tab.icon, 22f, ink)
                WpText(tab.label, wp.sizes.typeTabLabelSize, ink, weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** Kit "Large title": a page title with an optional back control. */
@Composable
fun WpLargeTitle(title: String, modifier: Modifier = Modifier, back: String? = null, onBack: (() -> Unit)? = null) {
    val c = wp.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (back != null && onBack != null) {
            val i = rememberInteraction()
            val backLabel = stringResource(Res.string.kit_back_to, back)
            Row(
                modifier = Modifier.semantics { contentDescription = backLabel }.wpTap(i, onBack).height(44.dp)
                    .clip(CircleShape).background(if (i.focused) c.selected else Color.Transparent).padding(end = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                WpIconView(WpIcons.chevronLeft, 24f, c.text1)
                WpText(back, wp.sizes.typeBackSize, c.text1, maxLines = 1)
            }
        }
        // A page whose own heading is further down passes an empty title and gets just the way back.
        if (title.isNotEmpty()) WpText(
            title, wp.sizes.typePageTitleSize, c.text1, Modifier.semantics { heading() },
            weight = FontWeight(wp.sizes.typePageTitleWeight), maxLines = 2,
        )
    }
}

/**
 * The safe area the app keeps clear of system bars. Null means the platform's own; the catalog
 * renderer sets the prototype's status bar and home indicator here.
 */
val LocalSafeInsets = staticCompositionLocalOf<WindowInsets?> { null }

/** Kit "Sheet": a bottom sheet on phones, a side panel on TV, a centered panel elsewhere. */
@Composable
fun WpSheet(title: String, modifier: Modifier = Modifier, onDismiss: (() -> Unit)? = LocalSheetDismiss.current, editing: Boolean = false,
            back: StateAction? = null, content: @Composable ColumnScope.() -> Unit) {
    val c = wp.colors
    val m = wp.metrics
    val r = wp.sizes.radiusSheet.dp
    val shape = when {
        wp.isPhone -> RoundedCornerShape(topStart = r, topEnd = r)
        wp.isTv -> RoundedCornerShape(topStart = r, bottomStart = r)
        else -> RoundedCornerShape(r)
    }
    // Dock the surface to the screen. Only the controls avoid the cutout and home indicator.
    // windowInsetsPadding consumes any space the host has already reserved (including the IME).
    val contentInsets = if (wp.isPhone) Modifier.windowInsetsPadding(
        (LocalSafeInsets.current ?: WindowInsets.safeDrawing).only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)
    ) else Modifier
    // A page inside the sheet is one Back step of its own: Back, Escape and a swipe return to the sheet's first page.
    BackLayer(active = back != null) { back?.onClick?.invoke() }
    Column(
        modifier = modifier.pullToDismiss(onDismiss).clip(shape).background(c.raised).then(contentInsets)
            .padding(horizontal = m.sheetPadding.dp, vertical = if (editing) 6.dp else m.sheetPadding.dp),
        verticalArrangement = Arrangement.spacedBy(if (editing) 6.dp else m.sheetGap.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (wp.isPhone && !editing) Box(Modifier.size(36.dp, 5.dp).clip(CircleShape).background(c.control))
        if (!editing) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically) {
            if (back != null) WpIconButton(WpIcons.chevronLeft, back.label, back.onClick)
            WpText(title, wp.sizes.typeEchoSize, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
        }
        content()
    }
}

/** Kit "Popover": a short list of choices with a check on the current one. */
@Composable
fun WpPopover(title: String, options: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val m = wp.metrics
    val shape = RoundedCornerShape(wp.sizes.radiusSheet.dp)
    Column(
        modifier = modifier.width(m.popoverWidth.dp).clip(shape).background(c.popover).border(1.dp, c.popoverEdge, shape).padding(m.popoverPadding.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        WpText(title, wp.sizes.typeLabelSize, c.text1, Modifier.padding(horizontal = 16.dp, vertical = 8.dp), weight = FontWeight.SemiBold)
        options.forEachIndexed { index, option ->
            val i = rememberInteraction()
            val on = index == selected
            Row(
                modifier = Modifier.fillMaxWidth().wpTap(i, { onSelect(index) }, role = Role.RadioButton).height(m.popoverItemHeight.dp)
                    .clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (on || i.focused) c.selected else Color.Transparent)
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                WpText(option, wp.sizes.typeLabelSize, c.text1, Modifier.weight(1f), maxLines = 1)
                if (on) WpIconView(WpIcons.check, m.buttonIcon, c.text1)
            }
        }
    }
}
