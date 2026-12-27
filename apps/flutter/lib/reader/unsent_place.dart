import 'package:flutter/widgets.dart';

import '../data/progress.dart';
import '../data/waiting_places.dart';
import '../data/which_reading.dart';
import 'contents/names.dart';
import 'i18n/language.dart';
import 'library_offer.dart';
import 'reading_session.dart';
import 'two_places.dart';

typedef _Left = ({String href, int offset, Future<void> Function() leave});

Future<void> settleUnsentPlace(
  BuildContext context,
  ReadingSession r,
  GoTo go,
) async {
  if (r.editions.saved != null) return;
  try {
    final earlier = await _earlier(r);
    if (!context.mounted) return;
    await (earlier == null
        ? _settleUnnamed(context, r, go)
        : _settleEarlier(context, r, go, earlier));
  } on Object catch (_) {}
}

Future<_Left?> _earlier(ReadingSession r) async {
  final edition = r.edition.id, book = r.bookId, storage = r.downloads;
  bool over(WhichReading reading, int revision) =>
      reading.isOver(r.journal.progress.began, revision: revision);
  final waiting = await r.waiting?.of(book);
  if (waiting != null &&
      waiting.edition == edition &&
      over(waiting.reading, waiting.revision) &&
      !WaitingPlaces.ours(waiting, r.journal.initial)) {
    return (
      href: waiting.href,
      offset: waiting.offset,
      leave: () => r.saving.leave(r.journal.initial),
    );
  }
  if (storage == null) return null;
  final copy = await storage.cached(book, edition: edition);
  if (copy != null && copy.isEarlier(r.journal.progress.began)) {
    return (
      href: copy.place!.href,
      offset: copy.place!.offset,
      leave: () => r.saving.leave(r.journal.initial),
    );
  }
  final left = await storage.left.of(book);
  if (left == null ||
      left.edition != edition ||
      !over(readingIn(left.row), left.revision)) {
    return null;
  }
  return (
    href: left.href,
    offset: left.offset,
    leave: () => storage.left.remove(left.row),
  );
}

Future<void> _settleEarlier(
  BuildContext context,
  ReadingSession r,
  GoTo go,
  _Left left,
) async {
  final words = context.words;
  final section = r.edition.chapters.indexOf(left.href);
  if (section < 0) return left.leave();
  final names = BookNames(r, words);
  final said = words.placeBegunLeft(
    names.chapterAt(r.section, r.offset),
    names.chapterAt(section, left.offset),
  );
  final choice = await askPlace(context, said, [
    (words.placeBegunKeep, WhichPlace.there),
    (words.placeBegunEarlier, WhichPlace.here),
  ]);
  if (choice == null || !context.mounted) return;
  if (choice == WhichPlace.here) {
    await go(section, left.offset);
    if (r.section != section) return;
    r.changed = true;
    if (!await r.save()) return;
  }
  await left.leave();
}

Future<void> _settleUnnamed(
  BuildContext context,
  ReadingSession r,
  GoTo go,
) async {
  final storage = r.downloads, saved = r.journal.initial;
  if (storage == null || saved == null) return;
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
      reading: r.journal.reading,
    );
  }
}

String _said(BuildContext context, ReadingSession r, Checkpoint left) {
  final words = context.words, names = BookNames(r, words);
  final far = names.chapterAt(names.section(left.href), left.offset);
  final near = names.chapterAt(r.section, r.offset);
  return far == near ? words.placeUnsentHere : words.placeUnsentBody(far, near);
}
