import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';

class CopyValue extends StatelessWidget {
  const CopyValue(this.name, this.value, {super.key});
  final String name, value;
  Future<void> copy(BuildContext context) async {
    try {
      await Clipboard.setData(ClipboardData(text: value));
      if (context.mounted) toast(context, '$name copied.');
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
            message: 'Copy ${name.toLowerCase()}',
            excludeFromSemantics: true,
            child: IconButton(
              onPressed: () => copy(context),
              icon: WpGlyph(
                Icons.content_copy,
                semanticLabel: 'Copy ${name.toLowerCase()}',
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

Future<void> revealOnce(
  BuildContext context,
  String title,
  String field,
  String value, {
  String? login,
  String help = 'Shown only once. Copy it now and keep it private.',
}) => showDialog<void>(
  context: context,
  barrierDismissible: false,
  builder: (c) => AlertDialog(
    scrollable: true,
    title: Text(title),
    content: Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(help),
        if (login != null) CopyValue(context.words.settingsUsername, login),
        CopyValue(field, value),
      ],
    ),
    actions: [
      FilledButton(
        onPressed: () => Navigator.pop(c),
        child: Text(context.words.commonDone),
      ),
    ],
  ),
);
