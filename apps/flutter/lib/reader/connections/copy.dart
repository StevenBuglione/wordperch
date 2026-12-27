import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

class CopyValue extends StatelessWidget {
  const CopyValue(this.name, this.value, {super.key});
  final String name, value;
  Future<void> copy(BuildContext context) async {
    try {
      await Clipboard.setData(ClipboardData(text: value));
      if (context.mounted) toast(context, context.words.connectCopied(name));
    } on Object catch (_) {
      if (context.mounted) {
        toast(context, context.words.clientSelectTheTextToCopyIt);
      }
    }
  }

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
              onPressed: () => copy(context),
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

Future<void> revealOnce(
  BuildContext context,
  String title,
  String field,
  String value, {
  String? login,
  String? help,
}) => showSpokenDialog<void>(
  context: context,
  barrierDismissible: false,
  builder: (c) => AlertDialog(
    scrollable: true,
    title: Text(title),
    content: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(help ?? c.words.connectOnce),
        if (login != null) CopyValue(c.words.settingsUsername, login),
        CopyValue(field, value),
      ],
    ),
    actions: [
      FilledButton(
        onPressed: () => Navigator.pop(c),
        child: Text(c.words.commonDone),
      ),
    ],
  ),
);
