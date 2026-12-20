import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';

class OwnerField {
  const OwnerField(
    this.key,
    this.label, {
    this.value = '',
    this.secret = false,
    this.optional = false,
    this.multiline = false,
    this.hint,
  });
  final String key, label, value;
  final String? hint;
  final bool secret, optional, multiline;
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
  Widget form(BuildContext context) => StatefulBuilder(
    builder: (c, rebuild) {
      final ready = fields.every(
        (f) => f.optional || values[f.key]!.trim().isNotEmpty,
      );
      final controls = [
        for (final f in fields)
          Padding(
            padding: phone
                ? const EdgeInsets.symmetric(vertical: 10, horizontal: 18)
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
              onChanged: (v) => rebuild(() => values[f.key] = v.trim()),
            ),
          ),
      ];
      final action = FilledButton(
        style: phone
            ? FilledButton.styleFrom(
                minimumSize: const Size(44, 50),
                textStyle: type(18, bold: true, optical: true),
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
  return showModalBottomSheet<Map<String, String>>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    showDragHandle: false,
    backgroundColor: Tones.of(context).raised,
    shape: const RoundedRectangleBorder(
      borderRadius: BorderRadius.vertical(top: Radius.circular(32)),
    ),
    clipBehavior: Clip.antiAlias,
    sheetAnimationStyle: AnimationStyle(
      duration: motion(context, 385),
      reverseDuration: motion(context, 290),
    ),
    builder: form,
  );
}
