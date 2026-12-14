package wordperch.ui.screens.study

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.client.noteTags
import wordperch.ui.kit.*
import wordperch.ui.screens.notebook.noteSuggestion
import wordperch.ui.screens.shortTyping
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_characters_count
import wordperch.ui.screens.resources.study_keep_as_saved
import wordperch.ui.screens.resources.study_mention_hint
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number

internal class StudyEditor(
    private val initial: String, private val format: MutableState<String>,
    val front: TextFieldState, val back: TextFieldState,
    private val keepSaved: MutableState<Boolean>,
) {
    var mode: StudyForm
        get() = StudyForm.valueOf(format.value)
        set(value) { format.value = value.name }
    val saved = studyDraft(initial).saved
    var keep by keepSaved
    val draft get() = StudyDraft(mode, front.text.toString(), back.text.toString(), saved?.takeIf { keep && mode == StudyForm.Note })
    val dirty get() = draft.let {
        it.body.trim() != initial.trim() && (it.front.isNotBlank() || it.back.isNotBlank() || initial.isNotBlank())
    }
}

@Composable
internal fun rememberStudyEditor(initial: String): StudyEditor {
    val original = remember(initial) { studyDraft(initial) }
    val format = rememberSaveable(initial) { mutableStateOf(original.mode.name) }
    val front = rememberTextFieldState(original.front)
    val back = rememberTextFieldState(original.back)
    val keep = rememberSaveable(initial) { mutableStateOf(true) }
    return remember(initial, format, front, back, keep) { StudyEditor(initial, format, front, back, keep) }
}

/** The notebook and a passage sheet render exactly the same catalog and preserve both inputs. */
@Composable
internal fun StudyFields(
    editor: StudyEditor, forms: Map<StudyForm, List<StudyField>>, people: List<String>, tags: List<String>, autoFocus: Boolean,
) {
    val c = wp.colors
    val front = editor.front
    val back = editor.back
    val mode = editor.mode
    val draft = editor.draft
    val typed = draft.body
    var second by remember { mutableStateOf(false) }
    val text = if (second && mode != StudyForm.Note) back else front
    val formats = forms.keys.toList()
    val first = remember { FocusRequester() }
    val last = remember { FocusRequester() }
    val typing = if (second && mode != StudyForm.Note) last else first
    if (!shortTyping()) WpSegmented(formats.map { it.label }, formats.indexOf(mode), { at ->
        val next = formats[at]
        if (next != mode) {
            if (next == StudyForm.Note) {
                front.setTextAndPlaceCursorAtEnd(listOf(draft.front, draft.back).filter(String::isNotBlank).joinToString("\n\n"))
                back.setTextAndPlaceCursorAtEnd("")
                second = false
            } else if (mode == StudyForm.Note) {
                val split = draft.front.split("\n\n", limit = 2)
                front.setTextAndPlaceCursorAtEnd(split.first())
                back.setTextAndPlaceCursorAtEnd(split.getOrNull(1).orEmpty())
            }
            editor.mode = next
        }
    }, Modifier.fillMaxWidth())
    val slots = forms.getValue(mode)
    for (field in slots) {
        if (field == StudyField.Tags) continue
        val lower = field == StudyField.Answer || field == StudyField.Reason
        val state = if (lower) back else front
        if (mode != StudyForm.Note) WpText(stringResource(field.heading), 15f, c.text2, weight = FontWeight.SemiBold)
        WpField(state, stringResource(field.label), Modifier.fillMaxWidth().focusRequester(if (lower) last else first)
            .onFocusChanged { if (it.hasFocus) second = lower }, icon = null, lines = if (mode == StudyForm.Note) 7 else 4, textSize = 18f, autoFocus = autoFocus && !lower)
    }
    val topics = tags.filterNot { it in studyMarkers }
    val hint = noteSuggestion(text.text.toString(), text.selection.end, people, topics)
    if (mode == StudyForm.Note && editor.saved != null) {
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .toggleable(editor.keep, role = Role.Switch, onValueChange = { editor.keep = it }),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(stringResource(Res.string.study_keep_as_saved, editor.saved.tag), 16f, c.text1, Modifier.weight(1f))
            WpSwitch(editor.keep)
        }
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (hint != null) hint.choices.forEach { choice ->
            WpChip(choice, false, {
                text.edit {
                    replace(hint.from, hint.to, "$choice ")
                    selection = androidx.compose.ui.text.TextRange(hint.from + choice.length + 1)
                }
                runCatching { typing.requestFocus() }
            })
        } else if (StudyField.Tags in slots) topics.filterNot { it in noteTags(typed) }.take(5).forEach { tag ->
            WpChip("#$tag", false, { text.setTextAndPlaceCursorAtEnd((text.text.toString().trimEnd() + " #$tag").trimStart()) })
        }
    }
    if (people.isNotEmpty() && hint == null) WpText(stringResource(Res.string.study_mention_hint), 14f, c.text2)
    if (typed.length > 7500) WpText(stringResource(Res.string.study_characters_count, typed.length, number(8_000)), 14f, c.text2)
}
