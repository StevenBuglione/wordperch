import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/catalog.dart';
import '../../../domain/returning.dart';
import '../../library_session.dart';

class LastStop extends ChangeNotifier {
  LastStop(this.session, {required this.seen}) {
    session.readingSpot.addListener(_read);
    session.waiting?.arrived.addListener(_arrived);
  }
  final LibrarySession session;
  final bool Function() seen;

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

  void _arrived() {
    final book = session.waiting?.arrived.value?.book;
    if (book != null && book == _book?.id && seen()) unawaited(_ask());
  }

  Future<void> _ask() async {
    final (source, book) = (session.catchUps, _book?.id);
    if (source == null || book == null) return;
    final asked = ++_asked;
    try {
      final found = await source.look(book);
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
    session.waiting?.arrived.removeListener(_arrived);
    super.dispose();
  }
}
