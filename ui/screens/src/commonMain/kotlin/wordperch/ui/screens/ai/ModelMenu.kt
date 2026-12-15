package wordperch.ui.screens.ai

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_any_free_model
import wordperch.ui.screens.resources.ai_model_context
import wordperch.ui.screens.resources.ai_model_favorites
import wordperch.ui.screens.resources.ai_model_free
import wordperch.ui.screens.resources.ai_model_free_section
import wordperch.ui.screens.resources.ai_model_no_match
import wordperch.ui.screens.resources.ai_model_paid_section
import wordperch.ui.screens.resources.ai_model_reasoning
import wordperch.ui.screens.resources.ai_model_recent
import wordperch.ui.screens.resources.ai_model_search
import wordperch.ui.screens.resources.ai_model_sheet_title
import wordperch.ui.screens.resources.ai_model_show_all
import wordperch.ui.screens.resources.ai_model_star
import wordperch.ui.screens.resources.ai_model_tools
import wordperch.ui.screens.resources.ai_model_unstar
import wordperch.ui.screens.resources.ai_model_vision

const val MODEL_MENU_TAG = "chat-model-menu"
internal const val MODEL_SEARCH_TAG = "chat-model-search"

/** How many of a section's models show before "Show all". */
private const val SHOWN = 6

/** One line of the menu, in order. */
internal sealed interface MenuLine {
    val key: String
    /** Favorites or Recent. */
    data class Heading(val recent: Boolean, override val key: String) : MenuLine
    data class Account(val account: AiModelAccount) : MenuLine { override val key get() = "account:" + account.id }
    /** An account's free or paid models, with why none of them can be picked now, when that is so. */
    data class Section(val paid: Boolean, val note: String?, override val key: String) : MenuLine
    /** A model; [named] says which account it belongs to, in Favorites, Recent and search across accounts. */
    data class Model(val account: AiModelAccount, val model: AiModel, val named: Boolean, override val key: String) : MenuLine
    data class More(val section: String, val count: Int, override val key: String) : MenuLine
    data class Empty(val query: String) : MenuLine { override val key get() = "empty" }
}

/**
 * The lines the model menu shows (#241), as LibreChat and ChatGPT list theirs: the reader's starred models, then the
 * ones they used last, then each account with its models in sections. A section shows a few until the reader asks for
 * all; the model in use always shows. A search lists every match by account, and nothing else.
 */
internal fun menuLines(models: AiModels, current: AiModelChoice?, query: String, open: Set<String>): List<MenuLine> {
    val words = query.trim().lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
    fun matches(account: AiModelAccount, m: AiModel) = words.all { w ->
        m.label.lowercase().contains(w) || m.id.lowercase().contains(w) || account.label.lowercase().contains(w) ||
            m.description?.lowercase()?.contains(w) == true
    }
    fun find(choice: AiModelChoice): Pair<AiModelAccount, AiModel>? {
        val account = models.accounts.firstOrNull { it.id == choice.account } ?: return null
        val model = account.models.firstOrNull { it.id == choice.model } ?: account.models.firstOrNull() ?: return null
        return account to model
    }
    return buildList {
        if (words.isNotEmpty()) {
            for (account in models.accounts) {
                val found = account.models.filter { matches(account, it) }.sortedBy { it.hint != null }
                if (found.isEmpty()) continue
                add(MenuLine.Account(account))
                for (m in found.take(60)) add(MenuLine.Model(account, m, false, "q:${account.id}/${m.id}"))
            }
            if (isEmpty()) add(MenuLine.Empty(query.trim()))
            return@buildList
        }
        val starred = models.favorites.mapNotNull(::find)
        if (starred.isNotEmpty()) {
            add(MenuLine.Heading(false, "h:favorites"))
            for ((a, m) in starred) add(MenuLine.Model(a, m, true, "f:${a.id}/${m.id}"))
        }
        val recent = models.recent.filterNot { it in models.favorites }.mapNotNull(::find).take(3)
        if (recent.isNotEmpty()) {
            add(MenuLine.Heading(true, "h:recent"))
            for ((a, m) in recent) add(MenuLine.Model(a, m, true, "r:${a.id}/${m.id}"))
        }
        for (account in models.accounts) {
            add(MenuLine.Account(account))
            val groups = account.models.groupBy { it.section }
            for ((section, list) in groups) {
                val key = listOf(account.id, section ?: "all").joinToString("/")
                if (section != null && groups.size > 1 || section == "paid") {
                    // A section the reader can't use yet says why once, rather than on every model in it.
                    val shared = list.map { it.hint }.distinct().singleOrNull()
                    add(MenuLine.Section(section == "paid", shared, "s:$key"))
                }
                val blocked = list.all { it.hint != null } && list.size > 1
                val limit = when {
                    key in open -> list.size
                    blocked -> 0
                    else -> SHOWN
                }
                val shown = list.take(limit).toMutableList()
                list.firstOrNull { it.id == current?.model && account.id == current.account }?.let { if (it !in shown) shown.add(it) }
                for (m in shown) add(MenuLine.Model(account, m, false, "m:${account.id}/${m.id}"))
                if (shown.size < list.size) add(MenuLine.More(key, list.size, "more:$key"))
            }
        }
    }
}

/**
 * The model menu (#241): every account the reader connected, each with its models, what it costs and where text
 * goes, searchable, with favourites and recent models first. The pick holds for this chat and becomes the default
 * for new chats of the same kind. On a TV the remote lands on the model in use; Back leaves it unchanged.
 */
@Composable
internal fun ModelMenu(models: AiModels, choice: AiModelChoice?, onClose: () -> Unit, onConnect: () -> Unit,
                       onFavor: (List<AiModelChoice>) -> Unit, onPick: (AiModelChoice) -> Unit) {
    val tv = wp.isTv
    val current = models.resolve(choice)?.let { (a, m) -> AiModelChoice(a.id, m?.id) }
    val search = rememberTextFieldState()
    var open by remember { mutableStateOf(emptySet<String>()) }
    val lines = menuLines(models, current, search.text.toString(), open)
    val list = rememberLazyListState()
    val landing = remember { FocusRequester() }
    val landingKey = lines.firstOrNull { it is MenuLine.Model && !it.named && it.account.id == current?.account && it.model.id == current.model }?.key
    LaunchedEffect(Unit) {
        val at = lines.indexOfFirst { it.key == landingKey }
        // The top of the menu (stars, recent) stays in view unless the model in use is further down than a screenful.
        if (at > 8) list.scrollToItem(at - 2)
        if (tv) runCatching { landing.requestFocus() }
    }
    fun pick(account: AiModelAccount, model: AiModel) { if (model.hint == null) onPick(AiModelChoice(account.id, model.id)) }
    fun star(c: AiModelChoice) = onFavor(if (c in models.favorites) models.favorites - c else (models.favorites + c).takeLast(24))
    WpModal(onClose) {
        val frame = when {
            wp.isPhone -> Modifier.fillMaxWidth()
            tv -> Modifier.size(width = 820.dp, height = 1080.dp)
            else -> Modifier.widthIn(max = 560.dp).heightIn(max = 720.dp)
        }
        // Escape closes it, as any menu on the web or a computer.
        Box(frame.testTag(MODEL_MENU_TAG).onPreviewKeyEvent { e ->
            (e.key == Key.Escape && e.type == KeyEventType.KeyDown).also { if (it) onClose() }
        }) {
            WpSheet(stringResource(Res.string.ai_model_sheet_title), Modifier.fillMaxWidth()) {
                WpField(search, stringResource(Res.string.ai_model_search), Modifier.fillMaxWidth().testTag(MODEL_SEARCH_TAG),
                    autoFocus = !tv && !wp.isPhone, onDone = {
                        // Return picks the first model that matches, as a command palette does.
                        lines.firstNotNullOfOrNull { (it as? MenuLine.Model)?.takeIf { l -> l.model.hint == null } }?.let { pick(it.account, it.model) }
                    })
                LazyColumn(Modifier.fillMaxWidth().weight(1f, fill = false).padding(top = 8.dp), state = list,
                    verticalArrangement = Arrangement.spacedBy(if (tv) 8.dp else 2.dp)) {
                    items(lines.size, key = { lines[it].key }) { index ->
                        when (val line = lines[index]) {
                            is MenuLine.Heading -> MenuHeading(stringResource(if (line.recent) Res.string.ai_model_recent else Res.string.ai_model_favorites))
                            is MenuLine.Account -> AccountHeader(line.account)
                            is MenuLine.Section -> SectionHeader(stringResource(if (line.paid) Res.string.ai_model_paid_section else Res.string.ai_model_free_section), line.note)
                            is MenuLine.Model -> {
                                val c = AiModelChoice(line.account.id, line.model.id)
                                ModelLine(line.account, line.model, line.named, on = current == c, starred = c in models.favorites,
                                    modifier = if (line.key == landingKey) Modifier.focusRequester(landing) else Modifier,
                                    onStar = if (tv || line.model.hint != null && c !in models.favorites) null else { { star(c) } },
                                    onPick = { pick(line.account, line.model) })
                            }
                            is MenuLine.More -> MoreLine(line.count) { open = open + line.section }
                            is MenuLine.Empty -> WpText(stringResource(Res.string.ai_model_no_match, line.query), if (tv) 24f else 15f,
                                wp.colors.text2, Modifier.padding(vertical = 24.dp, horizontal = 12.dp))
                        }
                    }
                }
                // Always in reach, below however long the list is.
                if (!tv) ConnectRow(onConnect)
            }
        }
    }
}

@Composable
private fun MenuHeading(text: String) {
    val tv = wp.isTv
    WpText(text.uppercase(), if (tv) 20f else 12f, wp.colors.text3, Modifier.padding(top = if (tv) 20.dp else 14.dp, bottom = 4.dp,
        start = if (tv) 24.dp else 12.dp).semantics { heading() }, weight = FontWeight.SemiBold)
}

@Composable
private fun AccountHeader(account: AiModelAccount) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.fillMaxWidth().padding(top = if (tv) 22.dp else 14.dp, bottom = 4.dp, start = if (tv) 8.dp else 4.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        ProviderBadge(account.monogram, if (tv) 48f else 32f)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(account.account?.let { "${account.label} · $it" } ?: account.label, if (tv) 26f else 16f, c.text1,
                Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            WpText(account.costLine, if (tv) 22f else 13f, c.text2)
            WpText(account.privacyLine, if (tv) 22f else 13f, if (account.free) c.accent("amber") ?: c.text2 else c.text3)
        }
    }
}

@Composable
private fun SectionHeader(text: String, note: String?) {
    val c = wp.colors
    val tv = wp.isTv
    Column(Modifier.fillMaxWidth().padding(top = if (tv) 12.dp else 8.dp, bottom = 2.dp, start = if (tv) 24.dp else 12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp)) {
        WpText(text, if (tv) 22f else 13f, c.text2, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        note?.let { WpText(it, if (tv) 20f else 12f, c.text3) }
    }
}

/** One model: its name, what it's good for, how much it reads, its price, what it can do, and a star. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ModelLine(account: AiModelAccount, model: AiModel, named: Boolean, on: Boolean, starred: Boolean, modifier: Modifier,
                      onStar: (() -> Unit)?, onPick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val usable = model.hint == null
    val lit = tv && i.focused
    val ink = when { lit -> c.textOnPrimary; usable -> c.text1; else -> c.text3 }
    val soft = if (lit) ink else c.text2
    val label = if (account.free && account.models.size == 1) stringResource(Res.string.ai_any_free_model) else model.label
    Row(modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 12.dp))
        .then(if (usable) Modifier.wpTap(i, onPick, role = Role.RadioButton) else Modifier)
        .background(if (lit) c.primary else if (on) c.selected else if (usable && (i.hovered || i.focused)) c.fill2 else Color.Transparent)
        .padding(horizontal = if (tv) 24.dp else 12.dp, vertical = if (tv) 14.dp else 9.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
        if (named) ProviderBadge(account.monogram, if (tv) 36f else 24f)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(if (named) "$label · ${account.label}" else label, if (tv) 26f else 15f, ink, weight = FontWeight.Medium, maxLines = 1)
            model.description?.let { WpText(it, if (tv) 20f else 13f, soft, maxLines = 1) }
            val facts = listOfNotNull(
                model.context?.let { stringResource(Res.string.ai_model_context, tokens(it)) },
                if (model.free) stringResource(Res.string.ai_model_free) else model.price,
            )
            if (facts.isNotEmpty() || model.reasoning || model.tools || model.vision) FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (facts.isNotEmpty()) WpText(facts.joinToString(" · "), if (tv) 20f else 12f, soft, Modifier.padding(end = 2.dp))
                if (model.reasoning) Badge(stringResource(Res.string.ai_model_reasoning), lit)
                if (model.tools) Badge(stringResource(Res.string.ai_model_tools), lit)
                if (model.vision) Badge(stringResource(Res.string.ai_model_vision), lit)
            }
            if (!usable && model.hint != null) WpText(model.hint!!, if (tv) 20f else 12f, c.accent("amber") ?: c.text2)
        }
        if (onStar != null) StarButton(label, starred, onStar)
        else if (starred && tv) WpIconView(WpIcons.star, 22f, if (lit) ink else c.accent("amber") ?: c.text2)
        if (on) WpIconView(WpIcons.check, if (tv) 26f else 18f, ink)
    }
}

@Composable
private fun Badge(text: String, lit: Boolean) {
    val c = wp.colors
    val tv = wp.isTv
    Box(Modifier.clip(RoundedCornerShape(6.dp)).background(if (lit) c.textOnPrimary.copy(alpha = 0.18f) else c.fill2)
        .padding(horizontal = 6.dp, vertical = 1.dp)) {
        WpText(text, if (tv) 18f else 11f, if (lit) c.textOnPrimary else c.text2, weight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
private fun StarButton(label: String, starred: Boolean, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val spoken = stringResource(if (starred) Res.string.ai_model_unstar else Res.string.ai_model_star, label)
    Box(Modifier.size(32.dp).clip(CircleShape).semantics { contentDescription = spoken }.wpTap(i, onClick)
        .background(if (i.focused || i.hovered) c.fill2 else Color.Transparent), contentAlignment = Alignment.Center) {
        WpIconView(WpIcons.star, 16f, if (starred) c.accent("amber") ?: c.text1 else c.text3)
    }
}

@Composable
private fun MoreLine(count: Int, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 12.dp)).wpTap(i, onClick)
        .background(if (lit) c.primary else if (i.hovered || i.focused) c.fill2 else Color.Transparent)
        .padding(horizontal = if (tv) 24.dp else 12.dp, vertical = if (tv) 14.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(stringResource(Res.string.ai_model_show_all, count), if (tv) 22f else 14f, if (lit) c.textOnPrimary else c.text2,
            Modifier.weight(1f), weight = FontWeight.Medium)
        WpIconView(WpIcons.chevronDown, if (tv) 20f else 14f, if (lit) c.textOnPrimary else c.text2)
    }
}

/** A context size as people say it: 131072 tokens is "131K", 1048576 is "1M". */
internal fun tokens(n: Int): String = when {
    n >= 1_000_000 -> {
        val tenths = (n + 50_000) / 100_000
        if (tenths % 10 == 0) "${tenths / 10}M" else "${tenths / 10}.${tenths % 10}M"
    }
    n >= 1_000 -> "${(n + 500) / 1_000}K"
    else -> n.toString()
}
