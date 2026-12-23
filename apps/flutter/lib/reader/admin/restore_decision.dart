import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class RestoreDecision extends StatelessWidget {
  const RestoreDecision(this.warning, {this.title, super.key});
  final List<String> warning;
  final String? title;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(title ?? w.backupsRestoreTitle, 23, bold: true),
        ),
        for (final part in warning) ...[
          gap(14),
          text(part, PhoneType.row, tracking: -.12, height: 1.35),
        ],
        gap(26),
        FilledButton(
          onPressed: () => Navigator.pop(context, true),
          child: Text(w.backupsRestoreConfirm),
        ),
        gap(8),
        TextButton(
          onPressed: () => Navigator.pop(context, false),
          child: Text(w.commonCancel),
        ),
      ],
    );
  }
}
