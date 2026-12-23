import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class DecisionSheet extends StatelessWidget {
  const DecisionSheet(this.title, this.parts, this.confirm, {super.key});
  final String title, confirm;
  final List<String> parts;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(header: true, child: text(title, 23, bold: true)),
        for (final part in parts) ...[
          gap(14),
          text(part, PhoneType.row, tracking: -.12, height: 1.35),
        ],
        gap(26),
        FilledButton(
          onPressed: () => Navigator.pop(context, true),
          child: Text(confirm),
        ),
        gap(8),
        TextButton(
          onPressed: () => Navigator.pop(context, false),
          child: Text(context.words.commonCancel),
        ),
      ],
    );
  }
}
