import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/conversations.dart';
import '../../domain/chat_memory.dart';
import '../../domain/chat_projects.dart';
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

  BookSpace? of(String place) => _spaces[place];
  String? problem(String place) => _problems[place];

  void want(String place) {
    if (!_asked.containsKey(place)) unawaited(load(place));
  }

  void _heard(Json event) {
    final place = switch (event) {
      {'type': 'space'} => event['book'] as String,
      {'type': 'project'} => projectPlace(event['project'] as String),
      {'type': 'thread', 'thread': {'project': final String project}} =>
        projectPlace(project),
      {'type': 'thread'} => (event['thread'] as Json)['book'] as String?,
      {'type': 'connected'} => watching,
      _ => null,
    };
    if (place == null || !_asked.containsKey(place)) return;
    _soon[place]?.cancel();
    _soon[place] = Timer(
      const Duration(milliseconds: 140),
      () => unawaited(load(place)),
    );
  }

  Future<void> load(String place) async {
    final turn = _asked[place] = (_asked[place] ?? 0) + 1;
    try {
      final found = BookSpace(switch (projectOf(place)) {
        final project? => (await remote.projectSpace(project)).toJson(),
        _ => (await remote.space(place)).toJson(),
      });
      if (_late(place, turn)) return;
      _spaces[place] = found;
      _problems.remove(place);
    } on Object catch (error) {
      if (_late(place, turn)) return;
      if (error is ApiFailure && error.status == 404) _spaces.remove(place);
      _problems[place] = humanError(error);
    }
    notifyListeners();
  }

  bool _late(String place, int turn) =>
      _closed || turn != _asked[place] || (_changing[place] ?? 0) > 0;

  Future<void> correct(String place, String id, String words) => _change(
    place,
    (space) => space.knowing([
      for (final line in space.known)
        line.id == id ? line.corrected(words) : line,
    ]),
    () => remote.correct(id, words),
  );

  Future<void> forget(String place, String id) => _change(
    place,
    (space) => space.knowing([
      for (final line in space.known)
        if (line.id != id) line,
    ]),
    () => remote.forget(id),
  );

  Future<void> forgetAll(String place) => _change(
    place,
    (space) => space.knowingNothing(),
    () => switch (projectOf(place)) {
      final project? => remote.forgetProject(project),
      _ => remote.forgetBook(place),
    },
  );

  Future<void> _change(
    String place,
    BookSpace Function(BookSpace space) next,
    Future<void> Function() send,
  ) async {
    final before = _spaces[place];
    _changing[place] = (_changing[place] ?? 0) + 1;
    if (before != null) {
      _spaces[place] = next(before);
      notifyListeners();
    }
    try {
      await send();
    } on Object catch (error) {
      final gone = error is ApiFailure && error.status == 404;
      if (!_closed && before != null && !gone) {
        _spaces[place] = before;
        notifyListeners();
      }
      if (!gone) rethrow;
    } finally {
      _changing[place] = _changing[place]! - 1;
      if (!_closed) unawaited(load(place));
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
