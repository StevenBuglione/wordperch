import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/conversations.dart';
import '../../domain/chat_memory.dart';
import '../components.dart' show humanError;

class BookMemory extends ChangeNotifier {
  BookMemory(this.remote, Stream<Json>? events) {
    _events = events?.listen(_heard);
  }
  final Conversations remote;
  StreamSubscription<Json>? _events;
  final _spaces = <String, BookSpace>{};
  final _problems = <String, String>{};
  final _asked = <String, int>{};
  final _changing = <String, int>{};
  final _soon = <String, Timer>{};
  String? watching;
  bool _closed = false;

  BookSpace? of(String book) => _spaces[book];
  String? problem(String book) => _problems[book];

  void want(String book) {
    if (!_asked.containsKey(book)) unawaited(load(book));
  }

  void _heard(Json event) {
    final book = switch (event['type']) {
      'space' => event['book'] as String,
      'thread' => (event['thread'] as Json)['book'] as String?,
      'connected' => watching,
      _ => null,
    };
    if (book == null || !_asked.containsKey(book)) return;
    _soon[book]?.cancel();
    _soon[book] = Timer(
      const Duration(milliseconds: 140),
      () => unawaited(load(book)),
    );
  }

  Future<void> load(String book) async {
    final turn = _asked[book] = (_asked[book] ?? 0) + 1;
    try {
      final found = BookSpace((await remote.space(book)).toJson());
      if (_late(book, turn)) return;
      _spaces[book] = found;
      _problems.remove(book);
    } on Object catch (error) {
      if (_late(book, turn)) return;
      if (error is ApiFailure && error.status == 404) _spaces.remove(book);
      _problems[book] = humanError(error);
    }
    notifyListeners();
  }

  bool _late(String book, int turn) =>
      _closed || turn != _asked[book] || (_changing[book] ?? 0) > 0;

  Future<void> correct(String book, String id, String words) => _change(
    book,
    (space) => space.knowing([
      for (final line in space.known)
        line.id == id ? line.corrected(words) : line,
    ]),
    () => remote.correct(id, words),
  );

  Future<void> forget(String book, String id) => _change(
    book,
    (space) => space.knowing([
      for (final line in space.known)
        if (line.id != id) line,
    ]),
    () => remote.forget(id),
  );

  Future<void> forgetAll(String book) => _change(
    book,
    (space) => space.knowingNothing(),
    () => remote.forgetBook(book),
  );

  Future<void> _change(
    String book,
    BookSpace Function(BookSpace space) next,
    Future<void> Function() send,
  ) async {
    final before = _spaces[book];
    _changing[book] = (_changing[book] ?? 0) + 1;
    if (before != null) {
      _spaces[book] = next(before);
      notifyListeners();
    }
    try {
      await send();
    } on Object catch (error) {
      final gone = error is ApiFailure && error.status == 404;
      if (!_closed && before != null && !gone) {
        _spaces[book] = before;
        notifyListeners();
      }
      if (!gone) rethrow;
    } finally {
      _changing[book] = _changing[book]! - 1;
      if (!_closed) unawaited(load(book));
    }
  }

  @override
  void dispose() {
    _closed = true;
    for (final timer in _soon.values) {
      timer.cancel();
    }
    unawaited(_events?.cancel());
    super.dispose();
  }
}
