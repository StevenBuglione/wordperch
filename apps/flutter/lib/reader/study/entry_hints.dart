import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../domain/study_forms.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/editor/manuscript.dart';
import '../../ui/whole_label.dart';
import '../i18n/language.dart';

class EntryHints extends StatelessWidget {
  const EntryHints({
    required this.prompt,
    required this.field,
    required this.promptFocus,
    required this.fieldFocus,
    required this.manuscript,
    required this.draft,
    required this.tags,
    required this.people,
    required this.offerTags,
    required this.marker,
    required this.keep,
    required this.onKeep,
    super.key,
  });
  final TextEditingController prompt, field;
  final FocusNode promptFocus, fieldFocus;
  final Manuscript? manuscript;
  final StudyEntry Function() draft;
  final List<String> tags, people;
  final bool offerTags, keep;
  final String marker;
  final ValueChanged<bool>? onKeep;

  @override
  Widget build(BuildContext context) {
    final buffer = manuscript;
    return ListenableBuilder(
      listenable: Listenable.merge([
        prompt,
        field,
        promptFocus,
        fieldFocus,
        buffer?.state.selectionNotifier,
      ]),
      builder: (c, _) {
        final w = c.words;
        final entry = draft();
        final front = entry.format != EntryFormat.note && promptFocus.hasFocus;
        final target = front ? prompt : field;
        final editor = front ? null : buffer;
        final cursor = editor?.plainCursor ?? target.selection.extentOffset;
        final topics = tags
            .where(
              (s) => !const {
                'explanation',
                'recap',
                'reflection',
                'flashcard',
              }.contains(s),
            )
            .toList();
        final hint = entryHint(target.text, cursor, people, topics);
        final body = entry.body;
        final used = noteTags(body);
        final choices =
            hint?.choices ??
            [
              if (offerTags)
                for (final tag
                    in topics.where((t) => !used.contains(t)).take(5))
                  '#$tag',
            ];
        void insert(String choice) {
          final before = target.text;
          final value = hint == null
              ? '${before.trimRight()} $choice'.trimLeft()
              : before.replaceRange(hint.from, hint.to, '$choice ');
          final offset = hint == null
              ? value.length
              : hint.from + choice.length + 1;
          if (editor != null) {
            unawaited(editor.replacePlain(value, offset));
          } else {
            target.value = TextEditingValue(
              text: value,
              selection: TextSelection.collapsed(offset: offset),
            );
          }
          (front ? promptFocus : fieldFocus).requestFocus();
        }

        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (entry.format == EntryFormat.note && marker.isNotEmpty)
              SwitchListTile.adaptive(
                contentPadding: EdgeInsets.zero,
                title: Text(w.studyKeepAsSaved(marker)),
                value: keep,
                onChanged: onKeep,
              ),
            if (choices.isNotEmpty)
              Wrap(
                spacing: 6,
                children: [
                  for (final option in choices)
                    ActionChip(
                      materialTapTargetSize: MaterialTapTargetSize.padded,
                      visualDensity: VisualDensity.standard,
                      label: FitLine(Text(option)),
                      onPressed: onKeep == null ? null : () => insert(option),
                    ),
                ],
              ),
            if (people.isNotEmpty &&
                hint == null &&
                choices.isNotEmpty &&
                displayOf(c).mobile)
              gap(8),
            if (people.isNotEmpty && hint == null)
              text(
                w.studyMentionHint,
                14,
                color: Tones.of(c).secondary,
                phone: PhoneText.second,
              ),
            if (body.length > 7500)
              text(
                w.studyCharactersCount(
                  body.length,
                  MaterialLocalizations.of(c).formatDecimal(8000),
                ),
                14,
                color: Tones.of(c).secondary,
                phone: PhoneText.second,
              ),
          ],
        );
      },
    );
  }
}
