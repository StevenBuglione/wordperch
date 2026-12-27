import 'dart:async';

import '../data/api.dart';
import '../data/offline/downloads.dart';
import '../data/progress.dart';
import '../data/reading_journal.dart';
import 'reading_session.dart';

class SavedReading {
  SavedReading(this.r);
  final ReadingSession r;
  Future<Json?>? details;
  Future<List<Json>?>? marks;
  Future<void>? caching;
  bool unsent = false;
  ({String href, bool placed})? _kept;

  void keep(Checkpoint place) {
    final current = r.book, storage = r.downloads;
    if (r.editions.saved != null ||
        current == null ||
        storage == null ||
        r.original ||
        r.href != place.href) {
      return;
    }
    final now = (href: place.href, placed: r.journal.saved != null);
    if (now == _kept) return;
    _kept = now;
    caching = storage.keepCurrent(
      current,
      r.edition,
      place,
      source: r.text,
      details: details,
      markup: marks,
      placed: r.journal.saved != null,
    );
  }

  Future<bool> _unnamed(Downloads storage) async =>
      r.editions.saved?.unnamed == true &&
      (await storage.books.open(r.bookId))?.unnamed == true;

  Future<bool> _keepUnsent(
    Downloads storage,
    Location place, {
    bool unnamed = false,
  }) async {
    final local = (
      href: place.href,
      offset: place.offset,
      revision: r.journal.revision,
      device: null,
      at: null,
    );
    if (!await storage.books.place(
      r.bookId,
      r.edition.id,
      local,
      waiting: true,
      unnamed: unnamed,
    )) {
      if (unnamed || !await _leave(storage, local)) return false;
    }
    unsent = true;
    if (place == (href: r.href, offset: r.offset)) r.changed = false;
    return true;
  }

  Future<bool> _leave(Downloads storage, Checkpoint place) async {
    final print = r.print;
    try {
      await storage.left.leave(
        r.bookId,
        r.edition.id,
        place,
        order: r.edition.chapters,
        finished:
            print?.comic == true && place.href == print!.pages.lastOrNull?.href,
      );
      return true;
    } on Object catch (_) {
      return false;
    }
  }

  Future<bool> save() async {
    r.stopped.follow();
    if (!r.changed || r.stopped.lookingBack) return true;
    final journal = r.journal, storage = r.downloads;
    final place = (href: r.href, offset: r.offset);
    if (storage != null && await _unnamed(storage)) {
      if (!await _keepUnsent(storage, place, unnamed: true)) return false;
      unawaited(storage.sendPlaces());
      return true;
    }
    final waiting = r.waiting;
    await waiting?.keep(
      r.bookId,
      edition: r.edition.id,
      href: place.href,
      offset: place.offset,
      revision: journal.revision,
    );
    bool ok;
    try {
      ok = await journal.save(place);
    } on ApiFailure catch (e) {
      if (waiting != null && e.unavailable) return true;
      if (storage == null || !e.unavailable) rethrow;
      if (!await _keepUnsent(storage, place)) rethrow;
      return true;
    }
    if (ok) {
      unsent = false;
      waiting?.serverTime(journal.saved?.at);
      await waiting?.sent(r.bookId, href: place.href, offset: place.offset);
    }
    if (ok && storage != null && journal.saved != null) {
      final checkpoint = journal.saved!;
      try {
        await storage.books.place(
          r.bookId,
          r.edition.id,
          checkpoint,
          waiting: false,
        );
        await storage.left.arrived(r.bookId);
        keep(checkpoint);
      } on Object catch (_) {}
    }
    if (ok && place == (href: r.href, offset: r.offset)) r.changed = false;
    return ok;
  }
}
