import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';

import '../data/progress.dart';
import '../ui/adaptive.dart';
import '../ui/dialog_choice.dart';
import '../ui/typography.dart' show dialogWords;
import 'contents/names.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

enum WhichPlace { here, there }

String _said(BuildContext context, ReadingSession r, Checkpoint there) {
  final words = context.words, names = BookNames(r, words);
  final far = names.chapterAt(names.section(there.href), there.offset);
  final near = names.chapterAt(r.section, r.offset);
  if (r.journal.begun) {
    return far == near ? words.placeBegunSaid : words.placeBegunBody(far, near);
  }
  return switch ((there.device, far == near)) {
    (final device?, true) => words.tvPlaceOnNamed(device),
    (null, true) => words.tvPlaceOn,
    (final device?, false) => words.placeTwoNamed(device, far, near),
    (null, false) => words.placeTwoBody(far, near),
  };
}

Future<WhichPlace?> askWhichPlace(
  BuildContext context,
  ReadingSession r,
) async {
  final there = r.journal.remote;
  if (there == null) return WhichPlace.here;
  final words = context.words;
  return askPlace(context, _said(context, r, there), [
    (
      r.journal.begun ? words.placeBegunGo : words.placeKeepThere,
      WhichPlace.there,
    ),
    (words.placeKeepHere, WhichPlace.here),
  ]);
}

Future<WhichPlace?> askPlace(
  BuildContext context,
  String said,
  List<(String, WhichPlace)> choices,
) {
  final words = context.words;
  if (displayOf(context).mobile) {
    return showCupertinoDialog<WhichPlace>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: dialogWords(words.tvPlaceTwo),
        content: dialogWords(said),
        actions: [
          for (final (label, choice) in choices)
            DialogChoice(
              isDefaultAction: choice == WhichPlace.there,
              onPressed: () => Navigator.of(c).pop(choice),
              child: dialogWords(label),
            ),
        ],
      ),
    );
  }
  return showDialog<WhichPlace>(
    context: context,
    builder: (c) => AlertDialog(
      title: Text(words.tvPlaceTwo),
      content: Text(said),
      actions: [
        for (final (label, choice) in choices)
          TextButton(
            autofocus: choice == WhichPlace.there,
            onPressed: () => Navigator.pop(c, choice),
            child: Text(label),
          ),
      ],
    ),
  );
}
