import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/dialog_choice.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/typography.dart';
import '../i18n/language.dart';

Future<bool?> ownerDecision(
  BuildContext context,
  Worded title,
  Worded body,
  Worded confirm, {
  Worded? alternative,
  Worded? dismiss,
  required bool destructive,
}) {
  String cancel(ReaderStrings w) => dismiss?.call(w) ?? w.commonCancel;
  if (displayOf(context).readerChrome) {
    return showCupertinoDialog<bool>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: dialogWords(title(c.words)),
        content: dialogWords(body(c.words)),
        actions: [
          DialogChoice(
            isDefaultAction: destructive,
            onPressed: () => Navigator.pop(c),
            child: dialogWords(cancel(c.words)),
          ),
          if (alternative != null)
            DialogChoice(
              onPressed: () => Navigator.pop(c, false),
              child: dialogWords(alternative(c.words)),
            ),
          DialogChoice(
            isDefaultAction: !destructive,
            isDestructiveAction: destructive,
            onPressed: () => Navigator.pop(c, true),
            child: dialogWords(confirm(c.words)),
          ),
        ],
      ),
    );
  }
  return showSpokenDialog<bool>(
    context: context,
    builder: (c) => AlertDialog(
      scrollable: true,
      title: Text(title(c.words)),
      content: Text(body(c.words)),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(c),
          child: Text(cancel(c.words)),
        ),
        if (alternative != null)
          TextButton(
            onPressed: () => Navigator.pop(c, false),
            child: Text(alternative(c.words)),
          ),
        FilledButton(
          onPressed: () => Navigator.pop(c, true),
          child: Text(confirm(c.words)),
        ),
      ],
    ),
  );
}
