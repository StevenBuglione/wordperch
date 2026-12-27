import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/catalog.dart';
import '../../../domain/catch_up.dart';
import '../../../domain/evening.dart';
import '../../../domain/returning.dart';
import '../../../domain/test_me.dart';
import '../../couch/book_notes.dart';
import '../../library_session.dart';
import '../../previously/open.dart';
import '../../test_me/open.dart';
import 'last_stop.dart';

class EveningDesk extends ChangeNotifier {
  EveningDesk(this.session, {required bool Function() seen})
    : stop = LastStop(session, seen: seen) {
    stop.addListener(_stopped);
    session.pages.addListener(_notesChanged);
  }
  final LibrarySession session;
  final LastStop stop;
  CatalogBook? _book;
  TestRound? _round;
  StoppedAt? _tested;
  bool _hasNotes = false, _gone = false;

  TestRound? get round => _round;

  void show(CatalogBook? book) {
    if (book?.id != _book?.id) {
      _hasNotes = false;
      _round = null;
      _tested = null;
    }
    _book = book;
    stop.show(book);
    unawaited(_askNotes());
    unawaited(askRound());
  }

  bool leads(CatalogBook book) => book.id == _book?.id;

  List<EveningChoice> choicesAt(DateTime now) {
    final at = stop.at;
    return Evening(
      back: at?.sizeAt(now) ?? CatchUpSize.nothing,
      chapterDone: _chapterDone,
      canCatchUp: _catchesUp,
      canTest: _round != null,
      hasNotes: _hasNotes,
    ).choices;
  }

  bool get _chapterDone =>
      atChapterStart(stop.at?.stopped, last: stop.at?.story.lastLines);

  bool get _catchesUp => switch (_book) {
    final book? => session.catchUpOn != null && canCatchUp(session, book),
    null => false,
  };

  void _stopped() {
    notifyListeners();
    final at = stop.at?.stopped;
    if (at == _tested) return;
    _tested = at;
    _round = null;
    unawaited(askRound());
  }

  Future<void> askRound() async {
    final (book, at) = (_book, _tested);
    if (_gone || book == null || !_chapterDone) return;
    final found = await testRoundFor(session, book, unanswered: _round);
    if (_gone || at != _tested || book.id != _book?.id) return;
    _round = found;
    notifyListeners();
  }

  void _notesChanged() => scheduleMicrotask(() => unawaited(_askNotes()));

  Future<void> _askNotes() async {
    final book = _book?.id;
    if (_gone || book == null || session.offline) return;
    var found = false;
    try {
      found = await bookHasNotes(session, book);
    } on Object catch (_) {
      found = false;
    }
    if (_gone || book != _book?.id || found == _hasNotes) return;
    _hasNotes = found;
    notifyListeners();
  }

  @override
  void dispose() {
    _gone = true;
    session.pages.removeListener(_notesChanged);
    stop
      ..removeListener(_stopped)
      ..dispose();
    super.dispose();
  }
}
