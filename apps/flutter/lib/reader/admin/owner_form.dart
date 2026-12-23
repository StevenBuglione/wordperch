import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoDatePicker, CupertinoDatePickerMode;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/reader_sheet.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';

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
    this.hint,
  });
  final String key, label, value;
  final String? hint;
  final bool secret, optional, multiline, date, exact;
}

Future<Map<String, String>?> ownerForm(
  BuildContext context,
  String title,
  List<OwnerField> fields, {
  String? ok,
  String? detail,
}) {
  final values = {for (final field in fields) field.key: field.value};
  final save = ok ?? context.words.commonSave;
  final cancel = context.words.commonCancel;
  final phone = displayOf(context).readerChrome;
  String? expanded;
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
      final ready = fields.every(
        (f) => f.optional || values[f.key]!.trim().isNotEmpty,
      );
      final controls = [
        for (final f in fields)
          if (phone && f.date)
            Column(
              children: [
                PhoneRow(
                  f.label,
                  value: values[f.key]!.isEmpty ? '—' : values[f.key]!,
                  disclosure: false,
                  trailing: Icon(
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
              child: TextFormField(
                key: ValueKey(f.key),
                initialValue: f.value,
                obscureText: f.secret,
                autocorrect: false,
                enableSuggestions: !f.secret,
                maxLines: f.multiline ? 5 : 1,
                textInputAction: f.multiline
                    ? TextInputAction.newline
                    : f == fields.last
                    ? TextInputAction.done
                    : TextInputAction.next,
                decoration: InputDecoration(
                  labelText: f.label,
                  helperText: f.hint,
                  helperMaxLines: 4,
                  border: phone ? InputBorder.none : null,
                  filled: phone ? false : null,
                  contentPadding: phone ? EdgeInsets.zero : null,
                ),
                onChanged: (v) =>
                    rebuild(() => values[f.key] = f.exact ? v : v.trim()),
              ),
            ),
      ];
      final action = FilledButton(
        style: phone
            ? FilledButton.styleFrom(
                minimumSize: const Size(44, 50),
                visualDensity: VisualDensity.standard,
                textStyle: type(17, bold: true),
              )
            : null,
        onPressed: ready ? () => Navigator.pop(c, values) : null,
        child: Text(save, textAlign: TextAlign.center),
      );
      if (!phone) {
        return AlertDialog(
          scrollable: true,
          title: Text(title),
          content: SizedBox(
            width: 440,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [if (detail != null) Text(detail), ...controls],
            ),
          ),
          actions: [
            TextButton(onPressed: () => Navigator.pop(c), child: Text(cancel)),
            action,
          ],
        );
      }
      return Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(c).bottom),
        child: SafeArea(
          top: false,
          child: SingleChildScrollView(
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const SheetGrip(),
                SettingsHeading(
                  title,
                  leading: circle(
                    cancel,
                    Icons.close_rounded,
                    () => Navigator.pop(c),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
                  child: PhoneGroup(controls, elevated: true, footer: detail),
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  child: action,
                ),
              ],
            ),
          ),
        ),
      );
    },
  );
  if (!phone) return showDialog(context: context, builder: form);
  return showReaderSheet<Map<String, String>>(
    context: context,
    backgroundColor: Tones.of(context).raised,
    rounded: true,
    timing: SheetMotion.form,
    builder: form,
  );
}
