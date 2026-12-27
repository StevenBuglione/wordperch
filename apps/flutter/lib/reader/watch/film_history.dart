import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/films.dart';
import '../../domain/film_days.dart';

typedef SeenCard = SeenFilm<VideoCard>;

class FilmHistory extends ChangeNotifier {
  FilmHistory(this.films) {
    films.addListener(_moved);
    unawaited(more());
  }
  final Films films;

  var _seen = <VideoWatched>[];
  Object? problem;
  bool _ended = false, _busy = false, _closed = false;
  int _run = 0;

  bool get waiting => _seen.isEmpty && !_ended && problem == null;
  bool get ended => _ended;
  late List<(DateTime, List<SeenCard>)> days = _days();

  List<(DateTime, List<SeenCard>)> _days() => filmDays([
    for (final one in _seen)
      (
        card: one.card,
        work: one.card.work,
        at: DateTime.fromMillisecondsSinceEpoch(one.startedAt * 1000),
      ),
  ]);

  void _moved() => unawaited(_read(again: true));

  Future<void> more() => _read();

  void retry() {
    problem = null;
    notifyListeners();
    unawaited(more());
  }

  Future<void> _read({bool again = false}) async {
    if (!again && (_busy || _ended || problem != null)) return;
    final run = ++_run;
    _busy = true;
    try {
      final held = _seen.length;
      final fresh = again ? <VideoWatched>[] : [..._seen];
      List<VideoWatched> page;
      do {
        page = await films.history(before: fresh.lastOrNull?.startedAt);
        if (_closed || run != _run) return;
        fresh.addAll(page);
      } while (page.isNotEmpty && fresh.length < held);
      _seen = fresh;
      _ended = page.isEmpty;
      problem = null;
    } on Object catch (error) {
      if (_closed || run != _run) return;
      if (_seen.isEmpty) problem = error;
    } finally {
      if (run == _run) {
        _busy = false;
        days = _days();
        notifyListeners();
      }
    }
  }

  Future<void> forget() async {
    await films.forgetHistory();
    _run++;
    _busy = false;
    _seen = [];
    _ended = true;
    days = const [];
    notifyListeners();
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    films.removeListener(_moved);
    super.dispose();
  }
}
