import 'package:flutter/widgets.dart';

import '../data/progress.dart';
import 'contents/names.dart';
import 'i18n/language.dart';
import 'library_offer.dart';
import 'reading_session.dart';
import 'two_places.dart';

Future<void> settleOtherCopy(
  BuildContext context,
  ReadingSession r,
  GoTo go,
) async {
  final there = r.edition.placeElsewhere;
  if (there == null) return;
  final section = r.edition.chapters.indexOf(there.href);
  if (section < 0) return;
  final choice = await askPlace(context, (w) => _said(w, r, there), [
    ((w) => w.placeGoThere, WhichPlace.there),
    ((w) => w.placeKeepHere, WhichPlace.here),
  ]);
  if (choice == null || !context.mounted) return;
  try {
    if (choice == WhichPlace.there) {
      await go(section, there.offset);
      if (r.section != section) return;
    }
    r.changed = true;
    await r.save();
  } on Object catch (_) {}
}

String _said(ReaderStrings words, ReadingSession r, Checkpoint there) {
  final names = BookNames(r, words);
  final section = names.section(there.href);
  if (section == r.section) {
    return there.offset > r.offset
        ? words.placeOtherCopyFurther
        : words.placeOtherCopyEarlier;
  }
  return words.placeOtherCopy(
    names.chapterAt(section, there.offset),
    names.chapterAt(r.section, r.offset),
  );
}
