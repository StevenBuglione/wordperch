package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.*
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

internal const val voiceSample = "The book about a lighthouse I read last winter"

internal fun Conversation.phoneSearch() {
    link = PhoneLink.CONNECTED
    journey.catalogSearch.apply {
        phoneInput = TextFieldState(query.text.toString())
        phone = true
    }
}

internal fun Conversation.sendPhoneSearch() {
    journey.catalogSearch.apply {
        val text = phoneInput.text.toString().trim()
        if (text.isEmpty()) return
        back()
        type(text)
    }
    link = PhoneLink.OFF
}

@Composable
internal fun SearchCompanion(c: Conversation) {
    val s = c.journey.catalogSearch
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(top = 40.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)) {
        WpText("Search on TV", 32f, ink, book = true)
        WpText("Only the words you send will appear on the TV.", 17f, wp.colors.text2)
        Field(s.phoneInput, "Title or description", searchFocus = remember { FocusRequester() })
        if (s.phoneInput.text.isBlank()) {
            ShelfLink("What comes after Signal Fire?", WpIcons.search) {
                s.phoneInput = TextFieldState("What comes after Signal Fire?")
            }
        } else ChoicePill("Show on TV", solid = true, icon = WpIcons.tv) { c.sendPhoneSearch() }
    }
}

@Composable
internal fun SearchPrompt(c: Conversation) {
    val s = c.journey.catalogSearch
    val tv = wp.isTv
    Column(Modifier.fillMaxSize().then(view.safe).verticalScroll(rememberScrollState())
        .padding(horizontal = gutter, vertical = gap),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        if (s.voice) {
            WpText("Voice search preview", meta, wp.colors.text2)
            Ribbon(c, Modifier.widthIn(max = if (tv) 840.dp else 480.dp).fillMaxWidth()
                .height(if (tv) 195.dp else if (view.short) 61.dp else 128.dp))
            WpText("“$voiceSample”", if (tv) 58f else if (view.short) 25f else 32f, ink,
                Modifier.widthIn(max = if (tv) 1100.dp else 490.dp), book = true, align = TextAlign.Center)
            Spacer(Modifier.height(gap))
            ChoicePill("Search", first = true, solid = true, icon = WpIcons.search) {
                s.voice = false
                s.type(voiceSample)
                s.submit()
            }
        } else {
            WpIconView(WpIcons.smartphone, 74f, gold)
            Spacer(Modifier.height(gap))
            WpText("Search from your phone", 64f, ink, book = true)
            WpText("Type on your phone, then choose Show on TV.", 30f, wp.colors.text2,
                Modifier.padding(vertical = 22.dp))
        }
        Spacer(Modifier.height(8.dp))
        ChoicePill("Cancel", first = s.phone) { c.back() }
    }
}

@Composable
internal fun QueryBar(c: Conversation, matches: List<LibraryMatch>, quick: Boolean = false, active: Boolean = true) {
    val s = c.journey.catalogSearch
    val tv = wp.isTv
    val manager = LocalFocusManager.current
    val request = remember { FocusRequester() }
    val size = if (tv) 66 else 44
    val blank = s.query.text.isEmpty()
    val hint = if (s.seriesOnly) "Search series" else "Books, series, authors, audio"
    val field = when {
        s.seriesOnly -> hint
        view.w < 380 -> "Find a book…"
        quick || view.w < 600 -> "Search your library"
        else -> "Title, author or description"
    }
    fun submit() {
        manager.clearFocus()
        val selected = matches.getOrNull(s.highlighted)
        if (selected != null) s.open(c, selected) else s.submit()
    }
    Row(Modifier.fillMaxWidth().padding(vertical = when {
        quick -> 0.dp
        view.short -> 4.dp
        tv -> 19.dp
        else -> 10.dp
    }),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 6.dp)) {
        if (!quick) Button(WpIcons.chevronLeft, "Back", flat = !tv, size = size, glyph = size / 2) { c.back() }
        val radius = RoundedCornerShape(if (quick) 16.dp else 26.dp)
        Row(Modifier.weight(1f).background(ink.copy(if (tv || quick) 0f else .083f), radius)
            .padding(start = if (quick) 44.dp else 13.dp, end = 3.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 8.dp)) {
            val longQuery = view.w < 650 && !s.editing && s.query.text.length > 21
            if (!quick && !longQuery) WpIconView(WpIcons.search, if (tv) 38f else 20f, wp.colors.text2)
            val textSize = when { tv -> 42f; quick -> 18f; longQuery -> 16f; else -> 17f }
            BasicTextField(s.query, Modifier.weight(1f).heightIn(min = size.dp)
                .padding(vertical = if (view.w < 650 && !s.editing && !blank) 6.dp else 0.dp).focusRequester(request)
                .onFocusChanged { if (it.isFocused && !tv) s.editing = true }
                .semantics { contentDescription = hint }
                .onPreviewKeyEvent {
                    if (it.type != KeyEventType.KeyDown || tv) return@onPreviewKeyEvent false
                    when (it.key) {
                        Key.DirectionDown, Key.DirectionUp -> {
                            val end = if (quick) minOf(3, matches.lastIndex) else matches.lastIndex
                            if (blank || end < 0) return@onPreviewKeyEvent false
                            s.highlighted = (s.highlighted + if (it.key == Key.DirectionDown) 1 else -1).coerceIn(-1, end)
                            true
                        }
                        Key.Enter, Key.NumPadEnter -> { submit(); true }
                        else -> false
                    }
                },
                lineLimits = if (longQuery)
                    TextFieldLineLimits.MultiLine(maxHeightInLines = 4) else TextFieldLineLimits.SingleLine,
                textStyle = TextStyle(ink, textSize.sp, fontFamily = wp.ui),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), onKeyboardAction = { submit() },
                cursorBrush = SolidColor(gold), decorator = { inner ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (blank) WpText(field, textSize, wp.colors.text2, maxLines = 1)
                        inner()
                    }
                })
            if (!blank) Button(WpIcons.x, "Clear", flat = true, size = size, glyph = size / 2) {
                s.type("")
                if (!tv) request.requestFocus()
            }
            if (!s.seriesOnly && (blank || tv)) Button(WpIcons.mic, "Voice search", flat = true, size = size, glyph = size / 2) {
                manager.clearFocus()
                s.voice = true
            }
            if (quick && blank) Button(WpIcons.x, "Close search", flat = true, glyph = 18) { c.back() }
        }
        if (tv && !s.seriesOnly) Button(WpIcons.smartphone, "Type on phone", size = size, glyph = 32) { c.phoneSearch() }
        if (!quick) Button(if (s.options) WpIcons.x else WpIcons.ellipsis, "Search options", flat = !tv, size = size, glyph = size / 2) {
            manager.clearFocus()
            s.options = !s.options
        }
    }
    LaunchedEffect(active) {
        if (active && (c.journey.focusQuery || quick) && !tv) {
            c.journey.focusQuery = false
            request.requestFocus()
        }
    }
}

@Composable
internal fun RemoteKeys(s: CatalogSearch) {
    val first = remember { s.selected == null }
    val keys = if (s.digits) "1234567890" else "abcdefghijklmnopqrstuvwxyz"
    @Composable fun key(label: String, width: Int, initial: Boolean = false, action: () -> Unit) {
        var active by remember { mutableStateOf(false) }
        val radius = RoundedCornerShape(17.dp)
        Box(Modifier.size(width.dp, 62.dp).onFocusChanged { active = it.isFocused }
            .action(label, radius, initial, action).background(if (active) ink else ink.copy(0f), radius),
            Alignment.Center) {
            WpText(label, if (width < 80) 35f else 26f, if (active) canvas else ink,
                weight = if (active) FontWeight.SemiBold else FontWeight.Normal)
        }
    }
    Column(Modifier.width(466.dp).padding(top = 22.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.width(408.dp).background(ink.copy(.065f), pill).padding(4.dp)) {
            listOf("ABC", "123").forEachIndexed { i, label ->
                Box(Modifier.weight(1f).height(54.dp).action(label) { s.digits = i == 1 }
                    .background(ink.copy(if (s.digits == (i == 1)) .13f else 0f), pill), Alignment.Center) {
                    WpText(label, 25f, if (s.digits == (i == 1)) ink else wp.colors.text2)
                }
            }
        }
        for (row in keys.chunked(6)) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (ch in row) key(ch.toString(), 61, first && ch == keys.first()) {
                s.type(s.query.text.toString() + ch)
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            key("Space", 140) {
                val text = s.query.text.toString()
                if (text.isNotEmpty() && !text.endsWith(' ')) s.type("$text ")
            }
            key("Delete", 130) { s.type(s.query.text.toString().dropLast(1)) }
            key("Clear all", 116) { s.type("") }
        }
    }
}
