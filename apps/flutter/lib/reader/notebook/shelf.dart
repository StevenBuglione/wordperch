import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/notebook/page_desk.dart';
import '../../domain/notebook/journal.dart';
import '../library_session.dart';
import '../notebook_index.dart';

class NotesShelf extends ChangeNotifier {
  NotesShelf(this.session) : cards = NotebookIndex(session.notebook) {
    desk.addListener(_stale);
    session.addListener(_stale);
    cards.addListener(_counted);
  }
  final LibrarySession session;
  final NotebookIndex cards;
  PageDesk get desk => session.pages;
  bool _closed = false, _wanted = false, _reading = false;
  bool unread = false;
  bool active = false;
  bool _late = true;
  final _asked = <String>{};
  final lost = <String>{};

  NotebookHome? get home => desk.lastHome;

  List<BookNotes> get books {
    final kept = home?.books ?? const <BookNotes>[];
    final reading = session.readingSpot.value?.book;
    if (reading == null) return kept;
    final own = kept.where((book) => book.book == reading.id).firstOrNull;
    return [
      own ??
          (
            book: reading.id,
            title: reading.title,
            pages: 0,
            notes: 0,
            changed: 0,
          ),
      for (final book in kept)
        if (book.book != reading.id) book,
    ];
  }

  Journal? journal(String book) => desk.lastJournal(book);
  List<Json> due = const [];
  bool settled = false;
  Timer? _patience;

  void _counted() {
    if (_closed) return;
    if (!cards.loading) {
      due = cards.due;
      settled = true;
    }
    notifyListeners();
  }

  void _told() {
    if (!_closed) notifyListeners();
  }

  void _stale() {
    _late = true;
    if (active) unawaited(refresh());
  }

  void show({required bool now}) {
    final came = now && !active;
    active = now;
    if (came && (_late || home == null || unread)) unawaited(refresh());
  }

  Future<void> refresh() async {
    if (_reading) {
      _wanted = true;
      return;
    }
    _reading = true;
    _late = false;
    cards.reset();
    unawaited(cards.load(all: true));
    if (!settled) {
      _patience ??= Timer(const Duration(milliseconds: 1500), () {
        settled = true;
        _told();
      });
    }
    try {
      await desk.home();
      unread = false;
    } on ApiFailure catch (_) {
      unread = settled = true;
    }
    _told();
    if (_closed) return;
    if (!session.api.isDisplay) await _readWay();
    if (_closed) return;
    for (final book in [..._asked]) {
      await _read(book);
      if (_closed) return;
    }
    _reading = false;
    if (_wanted) {
      _wanted = false;
      unawaited(refresh());
    }
  }

  Future<void> _readWay() async {
    try {
      await desk.way();
      _told();
    } on ApiFailure catch (_) {}
  }

  Future<void> openJournal(String book) {
    _asked.add(book);
    return _read(book);
  }

  void leaveJournal(String book) => _asked.remove(book);

  Future<void> _read(String book) async {
    try {
      await desk.journal(book);
      lost.remove(book);
    } on ApiFailure catch (_) {
      lost.add(book);
    }
    _told();
  }

  @override
  void dispose() {
    _closed = true;
    _patience?.cancel();
    desk.removeListener(_stale);
    session.removeListener(_stale);
    cards
      ..removeListener(_counted)
      ..dispose();
    super.dispose();
  }
}
