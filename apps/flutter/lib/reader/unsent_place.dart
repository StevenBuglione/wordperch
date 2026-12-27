import 'package:flutter/widgets.dart';

import '../data/progress.dart';
import 'contents/names.dart';
import 'i18n/language.dart';
import 'library_offer.dart';
import 'reading_session.dart';
import 'two_places.dart';

Future<void> settleUnsentPlace(
  BuildContext context,
  ReadingSession r,
  GoTo go,
) async {
  final storage = r.downloads, saved = r.journal.initial;
  if (storage == null || saved == null || r.editions.saved != null) return;
  final copy = await storage.cached(r.bookId, edition: r.edition.id);
  if (copy == null || !copy.unnamed || !context.mounted) return;
  final left = copy.place!;
  final section = r.edition.chapters.indexOf(left.href);
  final choice = section >= 0 && copy.beyond(saved)
      ? await askPlace(context, _said(context, r, left), [
          (context.words.placeKeepThere, WhichPlace.there),
          (context.words.placeKeepHere, WhichPlace.here),
        ])
      : WhichPlace.here;
  if (choice == null || !context.mounted) return;
  try {
    if (choice == WhichPlace.there) {
      await go(section, left.offset);
      if (r.section != section) return;
      r.changed = true;
      await r.save();
    } else {
      await storage.books.place(
        r.bookId,
        r.edition.id,
        saved,
        waiting: false,
        replacing: left,
      );
    }
  } on Object catch (_) {}
}

String _said(BuildContext context, ReadingSession r, Checkpoint left) {
  final words = context.words, names = BookNames(r, words);
  final far = names.chapterAt(names.section(left.href), left.offset);
  final near = names.chapterAt(r.section, r.offset);
  return far == near ? words.placeUnsentHere : words.placeUnsentBody(far, near);
}
