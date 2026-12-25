import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/catalog.dart';
import '../../../data/catch_ups.dart';
import '../../../domain/returning.dart';
import '../../library_session.dart';

class LastStop extends ChangeNotifier {
  LastStop(this.session) {
    session.readingSpot.addListener(_read);
  }
  final LibrarySession session;

  static const _saving = Duration(seconds: 2);

  CatalogBook? _book;
  BookReturn? _at;
  Timer? _again;
  int _asked = 0;
  bool _gone = false;

  BookReturn? get at => _at;

  static bool _asks(CatalogBook? book) =>
      book != null &&
      book.loan == null &&
      book.percent > 0 &&
      book.percent < 100;

  void show(CatalogBook? book) {
    final next = !session.offline && _asks(book) ? book : null;
    if (next?.id != _book?.id) _set(null);
    _book = next;
    _again?.cancel();
    if (next != null) unawaited(_ask());
  }

  void _read() {
    final book = _book;
    if (book == null || session.readingSpot.value?.book.id != book.id) return;
    unawaited(_ask());
    _again?.cancel();
    _again = Timer(_saving, () => unawaited(_ask()));
  }

  Future<void> _ask() async {
    final asked = ++_asked;
    final book = _book!.id;
    try {
      final found = await ServerCatchUps(
        session.api,
        session.reader.id,
      ).look(book);
      if (asked == _asked && book == _book?.id) _set(found);
    } on Object catch (_) {
      return;
    }
  }

  void _set(BookReturn? found) {
    if (_gone || found == _at) return;
    _at = found;
    notifyListeners();
  }

  @override
  void dispose() {
    _gone = true;
    _again?.cancel();
    session.readingSpot.removeListener(_read);
    super.dispose();
  }
}
