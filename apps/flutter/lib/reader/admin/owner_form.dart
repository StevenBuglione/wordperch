import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoDatePicker, CupertinoDatePickerMode;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/takes_keyboard.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../password_field.dart';
import '../settings/phone_rows.dart';
import 'fixed_sheet.dart';

class OwnerField {
  const OwnerField(
    this.key,
    this.label, {
    this.value = '',
    this.secret = false,
    this.date = false,
    this.optional = false,
    this.multiline = false,
    this.exact = false,
    this.wraps = false,
    this.hint,
  });
  final String key, value;
  final Worded label;
  final Worded? hint;
  final bool secret, optional, multiline, date, exact, wraps;
}

Future<Map<String, String>?> ownerForm(
  BuildContext context,
  Worded title,
  List<OwnerField> fields, {
  Worded? ok,
  Worded? detail,
  Future<Retold?> Function(Map<String, String> values)? send,
}) {
  final values = {for (final field in fields) field.key: field.value};
  final phone = displayOf(context).readerChrome;
  final shown = <String>{};
  String? expanded;
  Retold? problem;
  var busy = false;
  void assign(OwnerField field, DateTime date) {
    final day = date.toIso8601String().split('T').first;
    values[field.key] = day;
    if (field.key == 'starts' &&
        values['ends']?.isNotEmpty == true &&
        values['ends']!.compareTo(day) < 0) {
      values['ends'] = day;
    }
  }

  Widget form(BuildContext context) => StatefulBuilder(
    builder: (c, rebuild) {
      final w = c.words;
      final save = ok?.call(w) ?? w.commonSave, cancel = w.commonCancel;
      final note = detail?.call(w);
      bool ready() =>
          fields.every((f) => f.optional || values[f.key]!.trim().isNotEmpty);
      Future<void> finish() async {
        if (send == null) return Navigator.pop(c, values);
        if (!fields.first.secret) FocusScope.of(c).unfocus();
        rebuild(() {
          busy = true;
          problem = null;
        });
        final refusal = await holdPage(c, () => send(values));
        if (!c.mounted) return;
        if (refusal == null) return leavePage(c, values);
        rebuild(() {
          busy = false;
          problem = refusal;
        });
      }

      final controls = [
        for (final f in fields)
          if (phone && f.date)
            Column(
              children: [
                PhoneRow(
                  f.label(w),
                  value: values[f.key]!.isEmpty ? '—' : values[f.key]!,
                  disclosure: false,
                  trailing: WpGlyph(
                    expanded == f.key ? Icons.expand_less : Icons.expand_more,
                  ),
                  onTap: () {
                    FocusScope.of(c).unfocus();
                    rebuild(() {
                      expanded = expanded == f.key ? null : f.key;
                      if (expanded == f.key && values[f.key]!.isEmpty) {
                        assign(
                          f,
                          DateTime.tryParse(values['starts'] ?? '') ??
                              DateTime.now(),
                        );
                      }
                    });
                  },
                ),
                if (expanded == f.key) ...[
                  SizedBox(
                    height: 184,
                    child: CupertinoDatePicker(
                      mode: CupertinoDatePickerMode.date,
                      initialDateTime: DateTime.parse(values[f.key]!),
                      minimumDate: f.optional
                          ? DateTime.tryParse(values['starts'] ?? '')
                          : null,
                      onDateTimeChanged: (v) => rebuild(() => assign(f, v)),
                    ),
                  ),
                  if (f.optional)
                    TextButton(
                      onPressed: () => rebuild(() {
                        values[f.key] = '';
                        expanded = null;
                      }),
                      child: Text(c.words.adminClear),
                    ),
                ],
              ],
            )
          else
            Padding(
              padding: phone
                  ? const EdgeInsets.symmetric(vertical: 10, horizontal: 20)
                  : const EdgeInsets.only(top: 16),
              child: TakesKeyboard(
                ready: !busy && f == fields.first && f.secret,
                builder: (focus) => TextFormField(
                  focusNode: focus,
                  key: ValueKey(f.key),
                  initialValue: f.value,
                  enabled: !busy,
                  obscureText: f.secret && !shown.contains(f.key),
                  autocorrect: false,
                  enableSuggestions: !f.secret,
                  minLines: f.wraps ? 1 : null,
                  maxLines: f.multiline
                      ? 5
                      : f.wraps
                      ? 3
                      : 1,
                  textInputAction: f.multiline
                      ? TextInputAction.newline
                      : f == fields.last
                      ? f.secret
                            ? TextInputAction.go
                            : TextInputAction.done
                      : TextInputAction.next,
                  decoration: InputDecoration(
                    labelText: WholeLabel.of(c, f.label(w)).$1,
                    label: WholeLabel.of(c, f.label(w)).$2,
                    helperText: f.hint?.call(w),
                    helperMaxLines: phone ? 12 : 4,
                    helperStyle: phone
                        ? type(
                            PhoneType.note,
                            color: Tones.of(c).secondary,
                            tracking: -.1,
                            height: 1.25,
                          )
                        : null,
                    border: phone ? InputBorder.none : null,
                    filled: phone ? false : null,
                    contentPadding: phone ? EdgeInsets.zero : null,
                    suffixIcon: f.secret
                        ? PasswordEye(
                            shown: shown.contains(f.key),
                            onTap: () => rebuild(
                              () => shown.remove(f.key) || shown.add(f.key),
                            ),
                          )
                        : null,
                  ),
                  onEditingComplete: f.secret && f == fields.last
                      ? () => ready() && !busy ? unawaited(finish()) : null
                      : null,
                  onChanged: (v) =>
                      rebuild(() => values[f.key] = f.exact ? v : v.trim()),
                ),
              ),
            ),
      ];
      if (!phone) {
        return AlertDialog(
          scrollable: true,
          title: Text(title(w)),
          content: SizedBox(
            width: 440,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (note != null) Text(note),
                ...controls,
                if (problem?.call(w) case final said?) ...[
                  gap(16),
                  SheetProblem(said),
                ],
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: busy ? null : () => Navigator.pop(c),
              child: Text(cancel),
            ),
            FilledButton(
              onPressed: ready() && !busy ? finish : null,
              child: busy
                  ? const SizedBox.square(
                      dimension: 22,
                      child: CircularProgressIndicator.adaptive(),
                    )
                  : Text(save, textAlign: TextAlign.center),
            ),
          ],
        );
      }
      return FixedSheet(
        title(w),
        [
          gap(18),
          PhoneGroup(controls, elevated: true, footer: note),
          if (problem?.call(w) case final said?) SheetProblem(said),
        ],
        busy: busy,
        main: (label: save, run: ready() ? finish : null),
        second: (label: cancel, run: busy ? null : () => Navigator.pop(c)),
      );
    },
  );
  if (!phone) return showSpokenDialog(context: context, builder: form);
  return showFixedSheet<Map<String, String>>(
    context,
    Builder(builder: form),
    timing: SheetMotion.form,
  );
}
