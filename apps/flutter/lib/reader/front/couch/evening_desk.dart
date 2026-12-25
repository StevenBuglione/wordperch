import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/catalog.dart';
import '../../../domain/catch_up.dart';
import '../../../domain/evening.dart';
import '../../couch/book_notes.dart';
import '../../library_session.dart';
import 'last_stop.dart';

class EveningDesk extends ChangeNotifier {
  EveningDesk(this.session) : stop = LastStop(session) {
    stop.addListener(notifyListeners);
    session.pages.addListener(_notesChanged);
  }
  final LibrarySession session;
  final LastStop stop;
  CatalogBook? _book;
  bool _hasNotes = false, _gone = false;

  void show(CatalogBook? book) {
    if (book?.id != _book?.id) _hasNotes = false;
    _book = book;
    stop.show(book);
    unawaited(_askNotes());
  }

  bool leads(CatalogBook book) => book.id == _book?.id;

  List<EveningChoice> choicesAt(DateTime now) {
    final at = stop.at;
    return Evening(
      back: at?.sizeAt(now) ?? CatchUpSize.nothing,
      chapterDone: atChapterStart(at?.stopped),
      hasNotes: _hasNotes,
    ).choices;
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
      ..removeListener(notifyListeners)
      ..dispose();
    super.dispose();
  }
}
