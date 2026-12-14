package wordperch.ui.kit

import org.jetbrains.compose.resources.stringResource
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.kit_on
import wordperch.ui.kit.resources.kit_off
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.Key
import androidx.compose.runtime.setValue

import androidx.compose.runtime.getValue

import androidx.compose.runtime.mutableStateOf

import androidx.compose.runtime.remember

import androidx.compose.runtime.LaunchedEffect

import androidx.compose.ui.focus.onFocusChanged

import androidx.compose.ui.focus.focusProperties

import androidx.compose.ui.focus.focusRequester

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.focus.FocusDirection







import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Kit "List row": a book with its small cover, title and where the reader is. */
@Composable
fun WpListRow(
    title: String,
    meta: String?,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    cover: (@Composable BoxScope.() -> Unit)? = null,
    trailing: WpIcon? = WpIcons.chevronRight,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction()
    val shape = RoundedCornerShape(wp.sizes.radiusRow.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .wpTap(i, onClick)
            .heightIn(min = m.listRowHeight.dp)
            .clip(shape)
            .background(if (selected || i.focused) c.selected else Color.Transparent)
            .padding(horizontal = m.listRowPadX.dp),
        horizontalArrangement = Arrangement.spacedBy(m.listRowGap.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (cover != null) {
            Box(
                Modifier.size(m.listRowCoverWidth.dp, m.listRowCoverHeight.dp)
                    .clip(RoundedCornerShape(wp.sizes.radiusCoverSmall.dp))
                    .background(c.high)
                    .border(1.dp, c.hairline, RoundedCornerShape(wp.sizes.radiusCoverSmall.dp)),
                content = cover,
            )
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(m.listRowTextGap.dp)) {
            WpText(title, wp.sizes.typeLabelSize, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
            if (meta != null) WpText(meta, wp.sizes.typeSmallSize, c.text3, maxLines = 1)
        }
        if (trailing != null && onClick != null) WpIconView(trailing, m.listRowIcon, c.text3)
    }
}

sealed interface SettingTrailing {
    data class Chevron(val value: String? = null) : SettingTrailing
    data class Value(val value: String) : SettingTrailing
    data class Switch(val checked: Boolean) : SettingTrailing
    data class Action(val label: String, val kind: ButtonKind = ButtonKind.SECONDARY, val onClick: () -> Unit) : SettingTrailing
}

/** Kit "Settings row". A switch row toggles when the whole row is selected. */
@Composable
fun WpSettingsRow(
    label: String,
    trailing: SettingTrailing,
    modifier: Modifier = Modifier,
    description: String? = null,
    onClick: (() -> Unit)? = null,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction()
    val lit = wp.isTv && i.focused && onClick != null
    val shape = RoundedCornerShape(wp.sizes.radiusRow.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .wpTap(i, onClick, role = if (trailing is SettingTrailing.Switch) Role.Switch else Role.Button)
            .heightIn(min = m.settingsRowHeight.dp)
            .clip(shape)
            .background(if (lit) c.primary else c.fill2)
            .focusEdge(i, shape, onPrimary = lit)
            .padding(horizontal = m.settingsRowPadX.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(m.settingsRowGap.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val ink = if (lit) c.textOnPrimary else c.text1
        val quiet = if (lit) c.textOnPrimary.copy(alpha = 0.7f) else c.text3
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(label, wp.sizes.typeLabelSize, ink, maxLines = 2)
            if (description != null) WpText(description, wp.sizes.typeSmallSize, quiet, maxLines = 3)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            when (trailing) {
                is SettingTrailing.Chevron -> {
                    trailing.value?.let { WpText(it, wp.sizes.typeLabelSize, quiet, maxLines = 1) }
                    WpIconView(WpIcons.chevronRight, m.settingsRowIcon, quiet)
                }
                is SettingTrailing.Value -> WpText(trailing.value, wp.sizes.typeLabelSize, quiet, maxLines = 1)
                is SettingTrailing.Switch -> if (wp.isTv) {
                    WpText(stringResource(if (trailing.checked) Res.string.kit_on else Res.string.kit_off), wp.sizes.typeLabelSize, quiet)
                } else WpSwitch(trailing.checked)
                is SettingTrailing.Action -> WpButton(trailing.label, trailing.onClick, kind = trailing.kind)
            }
        }
    }
}

/**
 * Kit "Search field", also used for plain text entry with [icon] set to null. A secret field masks
 * its text and keeps it out of suggestions and the clipboard.
 */
@Composable
fun WpField(
    state: TextFieldState,
    placeholder: String,
    modifier: Modifier = Modifier,
    icon: WpIcon? = WpIcons.search,
    secret: Boolean = false,
    keyboard: KeyboardType = KeyboardType.Text,
    onDone: (() -> Unit)? = null,
    /** Overrides for forms whose fields are drawn larger than the search field. */
    height: Dp? = null,
    radius: Dp? = null,
    textSize: Float? = null,
    /** Several lines for writing, as a note; the field grows up to [lines] before it scrolls. */
    lines: Int = 1,
    /** Takes the keyboard as it appears, for a sheet opened to type in. Never on TV, where typing is chosen. */
    autoFocus: Boolean = false,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction(keepFocus = true)
    val shape = RoundedCornerShape(radius ?: m.searchRadius.dp)
    val type = textSize ?: wp.sizes.typeLabelSize
    val style = TextStyle(color = c.text1, fontSize = type.sp, fontFamily = wp.ui)
    val options = KeyboardOptions(
        keyboardType = if (secret) KeyboardType.Password else keyboard,
        autoCorrectEnabled = false,
        imeAction = if (onDone != null) ImeAction.Done else ImeAction.Default,
    )
    // The latest [onDone]: text fields and key handlers can hold on to the one from their first
    // composition, which would see the form as it was before anything was typed.
    val done by rememberUpdatedState(onDone)
    val action = KeyboardActionHandler { done?.invoke() }
    // On a remote, a text field that takes focus opens the keyboard at once, which traps the
    // remote in it on the way past and hands it the select key. So on TV the field focuses like a
    // button, and selecting it moves focus into the text and opens the keyboard.
    val tv = wp.isTv
    var editing by remember { mutableStateOf(false) }
    val text = remember { FocusRequester() }
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    LaunchedEffect(editing) { if (editing) text.requestFocus() }
    LaunchedEffect(Unit) { if (autoFocus && !tv) runCatching { text.requestFocus() } }
    val entry = if (tv && !editing) Modifier.wpTap(i, { editing = true }) else Modifier
    // A caret on a field the remote is only passing over reads as "typing here"; show it only
    // once the reader has chosen to type.
    val caret = SolidColor(if (tv && !editing) Color.Transparent else c.text1)
    // The placeholder names the field for screen readers, as a visible label would ("Your Kavita username").
    val select = Modifier.focusRequester(text).semantics { contentDescription = placeholder }
        .focusProperties { canFocus = !tv || editing }
        .onFocusChanged { if (editing && !it.isFocused) editing = false }
        // A hardware Enter submits a one-line field. Compose for the web doesn't turn Enter in a masked
        // field into its keyboard action, so a password or setup code couldn't be sent with Enter.
        .onPreviewKeyEvent { e ->
            // Tab leaves a note field for the next control, as it does every other field, rather than typing a tab.
            if (lines > 1 && e.key == Key.Tab) {
                if (e.type == KeyEventType.KeyDown) focus.moveFocus(if (e.isShiftPressed) FocusDirection.Previous else FocusDirection.Next)
                return@onPreviewKeyEvent true
            }
            val enter = e.key == Key.Enter || e.key == Key.NumPadEnter
            val submit = done
            if (submit != null && lines <= 1 && enter) { if (e.type == KeyEventType.KeyDown) submit(); true } else false
        }
    Row(
        modifier = modifier
            .then(entry)
            .heightIn(min = height ?: m.searchHeight.dp)
            .clip(shape)
            .background(c.fill2)
            .border(2.dp, if (i.focused) c.focusRing else Color.Transparent, shape)
            .padding(horizontal = m.searchPadX.dp),
        horizontalArrangement = Arrangement.spacedBy(m.searchGap.dp),
        verticalAlignment = if (lines > 1) Alignment.Top else Alignment.CenterVertically,
    ) {
        if (icon != null) WpIconView(icon, m.searchIcon, c.text3)
        Box(Modifier.weight(1f).then(if (lines > 1) Modifier.padding(vertical = 12.dp) else Modifier),
            contentAlignment = if (lines > 1) Alignment.TopStart else Alignment.CenterStart) {
            if (state.text.isEmpty()) WpText(placeholder, type, c.text3, maxLines = 1)
            if (secret) {
                BasicSecureTextField(
                    state = state, modifier = Modifier.fillMaxWidth().then(select), textStyle = style, keyboardOptions = options,
                    onKeyboardAction = action, interactionSource = i.source, cursorBrush = caret,
                )
            } else {
                BasicTextField(
                    state = state, modifier = Modifier.fillMaxWidth().then(select), textStyle = style, keyboardOptions = options,
                    onKeyboardAction = action, interactionSource = i.source,
                    lineLimits = if (lines > 1) TextFieldLineLimits.MultiLine(minHeightInLines = minOf(3, lines), maxHeightInLines = lines) else TextFieldLineLimits.SingleLine,
                    cursorBrush = caret,
                )
            }
        }
    }
}
