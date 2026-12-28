import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/wp_glyph.dart';
import '../admin/receipt.dart';
import '../components.dart';
import '../i18n/language.dart';

class CopyValue extends StatelessWidget {
  const CopyValue(this.name, this.value, {super.key});
  final String name, value;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Row(
        children: [
          Expanded(
            child: Text(name, style: Theme.of(context).textTheme.titleMedium),
          ),
          Tooltip(
            message: context.words.connectCopy(_within(name)),
            excludeFromSemantics: true,
            child: IconButton(
              onPressed: () => unawaited(_copy(context, name, value)),
              icon: WpGlyph(
                Icons.content_copy,
                semanticLabel: context.words.connectCopy(_within(name)),
              ),
            ),
          ),
        ],
      ),
      ReadableText(value),
      const SizedBox(height: 12),
    ],
  );
}

String _within(String name) =>
    name.length > 1 && name[1] == name[1].toUpperCase()
    ? name
    : name.toLowerCase();

Future<void> _copy(BuildContext context, String name, String value) async {
  try {
    await Clipboard.setData(ClipboardData(text: value));
    if (context.mounted) toast(context, context.words.connectCopied(name));
  } on Object catch (_) {
    if (context.mounted) {
      toast(context, context.words.clientSelectTheTextToCopyIt);
    }
  }
}

Future<void> revealOnce(
  BuildContext context,
  String title,
  String field,
  String value, {
  String? login,
  String? help,
}) => ownerReceipt(
  context,
  title: title,
  dismissible: false,
  secondary: context.words.connectCopy(_within(field)),
  copy: () => unawaited(_copy(context, field, value)),
  content: Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 12,
    children: [
      Text(help ?? context.words.connectOnce),
      if (login != null) _Shown(context.words.settingsUsername, login),
      _Shown(field, value),
    ],
  ),
);

class _Shown extends StatelessWidget {
  const _Shown(this.name, this.value);
  final String name, value;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(name, style: const TextStyle(fontWeight: FontWeight.w600)),
      ReadableText(value),
    ],
  );
}
