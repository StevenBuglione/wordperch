import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../../ui/dialog_choice.dart';
import '../../ui/spoken_barrier.dart';
import '../i18n/language.dart';

Future<bool?> ownerReceipt(
  BuildContext context, {
  required String title,
  required Widget content,
  required String secondary,
  VoidCallback? copy,
  bool dismissible = true,
}) {
  final done = context.words.commonDone;
  Widget build(BuildContext c) {
    void finish() => Navigator.pop(c, false);
    void more() {
      if (copy == null) {
        Navigator.pop(c, true);
      } else {
        copy();
      }
    }

    if (displayOf(c).readerChrome) {
      return CupertinoAlertDialog(
        title: Text(title),
        content: Material(
          type: MaterialType.transparency,
          child: Padding(
            padding: const EdgeInsets.only(top: 10),
            child: DefaultTextStyle.merge(
              textAlign: TextAlign.center,
              style: TextStyle(
                fontSize: 15,
                color: CupertinoColors.label.resolveFrom(c),
              ),
              child: content,
            ),
          ),
        ),
        actions: [
          DialogChoice(onPressed: more, child: Text(secondary)),
          DialogChoice(
            isDefaultAction: true,
            onPressed: finish,
            child: Text(done),
          ),
        ],
      );
    }
    return AlertDialog(
      scrollable: true,
      title: Text(title),
      content: content,
      actions: [
        TextButton(onPressed: more, child: Text(secondary)),
        FilledButton(onPressed: finish, child: Text(done)),
      ],
    );
  }

  if (displayOf(context).readerChrome) {
    return showCupertinoDialog<bool>(
      context: context,
      barrierDismissible: dismissible,
      builder: build,
    );
  }
  return showSpokenDialog<bool>(
    context: context,
    barrierDismissible: dismissible,
    builder: build,
  );
}
