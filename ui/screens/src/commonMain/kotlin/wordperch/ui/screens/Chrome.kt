package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.NavTab
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap

/** The phone's tabs, in the thumb's reach; Settings opens from the avatar. */
internal val phoneTabs = listOf(
    NavTab("home", "Home", WpIcons.house),
    NavTab("library", "Library", WpIcons.bookOpen),
    NavTab("search", "Search", WpIcons.search),
    NavTab("notebook", "Notebook", WpIcons.notebookPen),
)

/**
 * Tablet, web and TV: search as an icon first, then Home, three ways into the library, and the
 * notebook, the same places as the phone's bar. The microphone closes the pill.
 */
internal val topTabs = listOf(
    NavTab("search", "", WpIcons.search),
    NavTab("home", "Home", WpIcons.house),
    NavTab("series", "Series", WpIcons.layoutGrid),
    NavTab("authors", "Authors", WpIcons.users),
    NavTab("library", "Library", WpIcons.bookOpen),
    NavTab("notebook", "Notebook", WpIcons.notebookPen),
)

/** The phone's floating tab bar, measured from the prototype: 62 high, a lit pill on the current tab. */
@Composable
internal fun PhoneTabBar(selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    Row(
        modifier.width(298.dp).height(62.dp).clip(RoundedCornerShape(31.dp)).background(c.glassNav).padding(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        for (tab in phoneTabs) {
            val i = rememberInteraction()
            val on = tab.id == selected
            Column(
                Modifier.weight(1f).height(54.dp).semantics { this.selected = on }.wpTap(i, { onSelect(tab.id) }, role = Role.Tab)
                    .clip(RoundedCornerShape(27.dp)).background(if (on) c.glassControl else Color.Transparent),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
            ) {
                WpIconView(tab.icon, 22f, if (on) c.text1 else c.text2)
                WpText(tab.label, 13f, if (on) c.text1 else c.text2, weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** The top navigation pill on tablet and TV. On TV the focused tab turns white, as on tvOS. */
@Composable
internal fun TopNav(selected: String, onSelect: (String) -> Unit, modifier: Modifier = Modifier, onListen: (() -> Unit)? = null) {
    val c = wp.colors
    val tv = wp.isTv
    val height = if (tv) 64 else 54
    val inset = if (tv) 6 else 4
    val tabHeight = height - 2 * inset
    Row(
        modifier.height(height.dp).clip(RoundedCornerShape((height / 2).dp)).background(c.glassNav).padding(inset.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // The microphone closes the pill, as in the prototype.
        for (tab in if (onListen != null) topTabs + NavTab("listen", "", WpIcons.mic) else topTabs) {
            val i = rememberInteraction()
            val on = tab.id == selected
            val lit = tv && i.focused
            val iconOnly = tab.label.isEmpty()
            Box(
                Modifier
                    .semantics {
                        this.selected = on
                        if (iconOnly) contentDescription = if (tab.id == "listen") "Ask" else tab.id.replaceFirstChar { it.uppercase() }
                    }
                    .wpTap(i, { if (tab.id == "listen") onListen?.invoke() else onSelect(tab.id) }, role = if (tab.id == "listen") Role.Button else Role.Tab)
                    .height(tabHeight.dp)
                    .then(if (iconOnly) Modifier.width(if (tv) 62.dp else tabHeight.dp) else Modifier)
                    .clip(RoundedCornerShape((tabHeight / 2).dp))
                    .background(if (lit) c.primary else if (on) c.selected else Color.Transparent)
                    .padding(horizontal = if (iconOnly) 0.dp else if (tv) 28.dp else 18.dp),
                contentAlignment = Alignment.Center,
            ) {
                val ink = if (lit) c.textOnPrimary else if (on) c.text1 else if (tv) c.text3 else c.text2
                if (iconOnly) WpIconView(tab.icon, if (tv) 28f else 20f, ink)
                else WpText(tab.label, if (tv) 26f else 16f, ink, weight = if (on || lit) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** The phone's round microphone beside the tab bar, as in the prototype. */
@Composable
internal fun ListenButton(onClick: () -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(
        modifier.semantics { contentDescription = "Ask" }.wpTap(i, onClick).size(62.dp).clip(CircleShape).background(c.glassNav),
        contentAlignment = Alignment.Center,
    ) { WpIconView(WpIcons.mic, 24f, c.text1) }
}

/** The reader's initials; opens Settings. */
@Composable
internal fun AccountButton(name: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    val size = when { wp.isTv -> 56; wp.isPhone -> 34; else -> 36 }
    val lit = wp.isTv && i.focused
    val initials = name.split(' ', '-', '.').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }.ifEmpty { "?" }
    Box(
        modifier.semantics { contentDescription = "Settings" }.wpTap(i, onClick).size(size.dp).clip(CircleShape)
            .background(if (lit) c.primary else c.avatar),
        contentAlignment = Alignment.Center,
    ) {
        WpText(initials, if (wp.isTv) 22f else if (wp.isPhone) 13f else 14f, if (lit) c.textOnPrimary else c.text1,
            weight = if (wp.isTv) FontWeight.Bold else FontWeight.SemiBold)
    }
}
