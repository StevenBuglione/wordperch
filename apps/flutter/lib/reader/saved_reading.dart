import 'dart:async';

import '../data/api.dart';
import '../data/offline/downloads.dart';
import '../data/offline/left_places.dart';
import '../data/progress.dart';
import '../data/reading_journal.dart';
import '../domain/waiting_writes.dart';
import 'reading_session.dart';

class SavedReading {
  SavedReading(this.r);
  final ReadingSession r;
  Future<Json?>? details;
  Future<List<Json>?>? marks;
  Future<void>? caching;
  bool unsent = false;
  static const patience = Duration(seconds: 3);
  WaitsHere? _unanswered;
  ({Location to, bool begins, Future<bool> answer})? _sending;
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
      reading: r.journal.reading,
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
    final reading = r.journal.reading;
    if (!await storage.books.place(
      r.bookId,
      r.edition.id,
      local,
      waiting: true,
      unnamed: unnamed,
      reading: r.journal.reading,
      asked: r.journal.asked,
    )) {
      if (unnamed || !await _leave(storage, local)) return false;
    }
    unsent = true;
    _unanswered = (place: local, reading: reading);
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
        reading: r.journal.reading,
        asked: r.journal.asked,
      );
      return true;
    } on Object catch (_) {
      return false;
    }
  }

  Future<bool?> _send(Downloads? storage, Location place) async {
    if (storage == null && r.waiting == null) return r.journal.save(place);
    if (_silent && await _keepHere(storage, place)) return null;
    final before = _unanswered, begins = r.journal.reading.begins;
    final sending = _once(place);
    try {
      return await sending.timeout(patience);
    } on TimeoutException {
      _silent = true;
      if (!await _keepHere(storage, place)) return sending;
      unawaited(_answered(storage, place, before, sending, begins: begins));
      return null;
    }
  }

  Future<bool> _once(Location place) {
    final begins = r.journal.reading.begins;
    if (_sending case final sending?
        when sending.to == place && sending.begins == begins) {
      return sending.answer;
    }
    late final Future<bool> answer;
    answer = r.journal.save(place).whenComplete(() {
      _silent = false;
      if (_sending?.answer == answer) _sending = null;
    });
    _sending = (to: place, begins: begins, answer: answer);
    return answer;
  }

  Future<bool> _keepHere(Downloads? storage, Location place) async =>
      r.waiting != null || await _keepUnsent(storage!, place);

  Future<void> _answered(
    Downloads? storage,
    Location place,
    WaitsHere? before,
    Future<bool> sending, {
    required bool begins,
  }) async {
    try {
      if (await sending) {
        await _arrived(storage, place, before, begins: begins, late: true);
      }
    } on Object catch (_) {}
  }

  Future<void> _arrived(
    Downloads? storage,
    Location place,
    WaitsHere? before, {
    required bool begins,
    bool late = false,
  }) async {
    final saved = r.journal.saved, local = _unanswered;
    r.waiting?.serverTime(saved?.at);
    await r.waiting?.sent(
      r.bookId,
      href: place.href,
      offset: place.offset,
      begins: begins,
    );
    if (local != null &&
        !identical(local, before) &&
        (place != (href: local.place.href, offset: local.place.offset) ||
            local.reading.begins && !begins)) {
      return;
    }
    unsent = false;
    if (storage == null || saved == null) return;
    try {
      await storage.books.place(
        r.bookId,
        r.edition.id,
        saved,
        waiting: false,
        replacing: late ? local?.place : null,
        instead: late ? local?.reading : null,
        reading: r.journal.reading,
      );
      if (local != null) await storage.left.settled(r.bookId, local);
      if (!late) {
        await storage.left.arrived(
          r.bookId,
          began: r.journal.progress.began,
          begins: begins,
        );
      }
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
      reading: journal.reading,
      asked: journal.asked,
    );
    final before = _unanswered, begins = journal.reading.begins;
    bool ok;
    try {
      final answer = await _send(storage, place);
      if (answer == null) return true;
      ok = answer;
    } on ApiFailure catch (e) {
      if (waiting != null && e.unavailable) return true;
      if (storage == null || !e.unavailable && !holdsForAll(e)) rethrow;
      final kept = await _keepUnsent(storage, place);
      if (!kept || !e.unavailable && !e.libraryRejected) rethrow;
      return true;
    }
    if (ok) await _arrived(storage, place, before, begins: begins);
    if (ok && place == (href: r.href, offset: r.offset)) r.changed = false;
    if (!ok && journal.begun && r.editions.saved != null && storage != null) {
      await _keepUnsent(storage, place);
      r.changed = true;
    }
    return ok;
  }

  Future<void> leave(Checkpoint? there) async {
    await r.waiting?.sent(r.bookId);
    if (_unanswered case final local?) {
      await r.downloads?.left.settled(r.bookId, local);
    }
    final copy = await r.downloads?.cached(r.bookId, edition: r.edition.id);
    if (copy == null || !copy.waiting) return;
    await r.downloads!.books.place(
      r.bookId,
      r.edition.id,
      there ??
          (
            href: r.edition.chapters.first,
            offset: 0,
            revision: 0,
            device: null,
            at: null,
          ),
      waiting: false,
      replacing: copy.place,
      reading: (known: r.journal.progress.began, begins: false),
    );
  }
}
