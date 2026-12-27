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
  static const patience = Duration(seconds: 3);
  Checkpoint? _unanswered;
  ({Location to, Future<bool> answer})? _sending;
  bool _silent = false;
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
    _unanswered = local;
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

  Future<bool?> _send(Downloads? storage, Location place) async {
    if (storage == null && r.waiting == null) return r.journal.save(place);
    if (_silent && await _keepHere(storage, place)) return null;
    final before = _unanswered, sending = _once(place);
    try {
      return await sending.timeout(patience);
    } on TimeoutException {
      _silent = true;
      if (!await _keepHere(storage, place)) return sending;
      unawaited(_answered(storage, place, before, sending));
      return null;
    }
  }

  Future<bool> _once(Location place) {
    if (_sending case (:final to, :final answer) when to == place) {
      return answer;
    }
    final answer = r.journal.save(place).whenComplete(() {
      _silent = false;
      if (_sending?.to == place) _sending = null;
    });
    _sending = (to: place, answer: answer);
    return answer;
  }

  Future<bool> _keepHere(Downloads? storage, Location place) async =>
      r.waiting != null || await _keepUnsent(storage!, place);

  Future<void> _answered(
    Downloads? storage,
    Location place,
    Checkpoint? before,
    Future<bool> sending,
  ) async {
    try {
      if (await sending) await _arrived(storage, place, before);
    } on Object catch (_) {}
  }

  Future<void> _arrived(
    Downloads? storage,
    Location place,
    Checkpoint? before,
  ) async {
    final saved = r.journal.saved, local = _unanswered;
    r.waiting?.serverTime(saved?.at);
    await r.waiting?.sent(r.bookId, href: place.href, offset: place.offset);
    if (local != null &&
        !identical(local, before) &&
        place != (href: local.href, offset: local.offset)) {
      return;
    }
    unsent = false;
    if (storage == null || saved == null) return;
    try {
      await storage.books.place(r.bookId, r.edition.id, saved, waiting: false);
      await storage.left.arrived(r.bookId);
      if (!r.closed) keep(saved);
    } on Object catch (_) {}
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
    final before = _unanswered;
    bool ok;
    try {
      final answer = await _send(storage, place);
      if (answer == null) return true;
      ok = answer;
    } on ApiFailure catch (e) {
      if (waiting != null && e.unavailable) return true;
      if (storage == null || !e.unavailable) rethrow;
      if (!await _keepUnsent(storage, place)) rethrow;
      return true;
    }
    if (ok) await _arrived(storage, place, before);
    if (ok && place == (href: r.href, offset: r.offset)) r.changed = false;
    return ok;
  }
}
