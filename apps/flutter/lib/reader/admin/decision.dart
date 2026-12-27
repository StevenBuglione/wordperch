import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/dialog_choice.dart';
import '../../ui/typography.dart';
import '../i18n/language.dart';

Future<bool?> ownerDecision(
  BuildContext context,
  String title,
  String body,
  String confirm, {
  String? alternative,
  String? dismiss,
  required bool destructive,
}) {
  final cancel = dismiss ?? context.words.commonCancel;
  if (displayOf(context).readerChrome) {
    return showCupertinoDialog<bool>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: dialogWords(title),
        content: dialogWords(body),
        actions: [
          DialogChoice(
            isDefaultAction: destructive,
            onPressed: () => Navigator.pop(c),
            child: dialogWords(cancel),
          ),
          if (alternative != null)
            DialogChoice(
              onPressed: () => Navigator.pop(c, false),
              child: dialogWords(alternative),
            ),
          DialogChoice(
            isDefaultAction: !destructive,
            isDestructiveAction: destructive,
            onPressed: () => Navigator.pop(c, true),
            child: dialogWords(confirm),
          ),
        ],
      ),
    );
  }
  return showDialog<bool>(
    context: context,
    builder: (c) => AlertDialog(
      scrollable: true,
      title: Text(title),
      content: Text(body),
      actions: [
        TextButton(onPressed: () => Navigator.pop(c), child: Text(cancel)),
        if (alternative != null)
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(alternative),
          ),
        FilledButton(
          onPressed: () => Navigator.pop(c, true),
          child: Text(confirm),
        ),
      ],
    ),
  );
}
