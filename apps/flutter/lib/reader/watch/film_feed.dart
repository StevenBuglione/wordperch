import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/films.dart';

class FilmFeed extends ChangeNotifier {
  FilmFeed(this.films, {this.kind, this.order = FilmOrder.title}) {
    films.addListener(_moved);
    unawaited(_fill());
  }
  final Films films;
  final VideoKind? kind;
  final FilmOrder order;

  static const _ahead = 40, _page = 60;

  var _works = <VideoCard>[];
  String? _after;
  Object? problem;
  int _wanted = 0, _run = 0;
  bool _ended = false, _busy = false, _closed = false;

  int get count => _works.length;
  bool get empty => _works.isEmpty;
  bool get waiting => empty && !_ended && problem == null;
  VideoCard at(int index) => _works[index];
  String Function(int index) get shown {
    final works = _works;
    return (index) => works[index].work;
  }

  int? placeOf(Key key) {
    final place = _works.indexWhere((card) => ValueKey(card.work) == key);
    return place < 0 ? null : place;
  }

  void reached(int index) {
    _wanted = index;
    unawaited(_fill());
  }

  void retry() {
    problem = null;
    notifyListeners();
    unawaited(_fill());
  }

  void _moved() => unawaited(_again());

  Future<VideoShelf> _next(String? after) =>
      films.shelf(kind: kind, order: order, after: after, limit: _page);

  Future<void> _fill() async {
    if (_busy || problem != null) return;
    _busy = true;
    final run = _run;
    try {
      while (!_closed && !_ended && _works.length < _wanted + _ahead) {
        final page = await _next(_after);
        if (_closed || run != _run) return;
        _works.addAll(page.works);
        _after = page.after;
        _ended = page.after == null;
        notifyListeners();
      }
    } on Object catch (error) {
      if (_closed || run != _run) return;
      problem = error;
      notifyListeners();
    } finally {
      if (run == _run) _busy = false;
    }
  }

  Future<void> _again() async {
    final run = ++_run, held = _works.length;
    final fresh = <VideoCard>[];
    String? after;
    _busy = true;
    try {
      do {
        final page = await _next(after);
        if (_closed || run != _run) return;
        fresh.addAll(page.works);
        after = page.after;
      } while (after != null && fresh.length < held);
      _works = fresh;
      _after = after;
      _ended = after == null;
      problem = null;
    } on Object catch (error) {
      if (run == _run && empty) problem = error;
    } finally {
      if (run == _run) {
        _busy = false;
        notifyListeners();
      }
    }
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
