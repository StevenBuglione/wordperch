import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:material_ui/material_ui.dart';

import '../data/progress.dart';
import '../ui/adaptive.dart';
import '../ui/dialog_choice.dart';
import '../ui/spoken_barrier.dart';
import '../ui/typography.dart' show dialogWords;
import 'contents/names.dart';
import 'devices/words.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

enum WhichPlace { here, there }

String _said(ReaderStrings words, ReadingSession r, Checkpoint there) {
  final names = BookNames(r, words);
  final far = names.chapterAt(names.section(there.href), there.offset);
  final near = names.chapterAt(r.section, r.offset);
  if (r.journal.begun) {
    return far == near ? words.placeBegunSaid : words.placeBegunBody(far, near);
  }
  return switch ((deviceSaid(words, there.device), far == near)) {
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
  final begun = r.journal.begun;
  return askPlace(context, (w) => _said(w, r, there), [
    ((w) => begun ? w.placeBegunGo : w.placeKeepThere, WhichPlace.there),
    ((w) => w.placeKeepHere, WhichPlace.here),
  ]);
}

Future<WhichPlace?> askPlace(
  BuildContext context,
  Worded said,
  List<(Worded, WhichPlace)> choices,
) {
  if (displayOf(context).mobile) {
    return showCupertinoDialog<WhichPlace>(
      context: context,
      builder: (c) => CupertinoAlertDialog(
        title: dialogWords(c.words.tvPlaceTwo),
        content: dialogWords(said(c.words)),
        actions: [
          for (final (label, choice) in choices)
            DialogChoice(
              isDefaultAction: choice == WhichPlace.there,
              onPressed: () => Navigator.of(c).pop(choice),
              child: dialogWords(label(c.words)),
            ),
        ],
      ),
    );
  }
  return showSpokenDialog<WhichPlace>(
    context: context,
    builder: (c) => AlertDialog(
      title: Text(c.words.tvPlaceTwo),
      content: Text(said(c.words)),
      actions: [
        for (final (label, choice) in choices)
          TextButton(
            autofocus: choice == WhichPlace.there,
            onPressed: () => Navigator.pop(c, choice),
            child: Text(label(c.words)),
          ),
      ],
    ),
  );
}
