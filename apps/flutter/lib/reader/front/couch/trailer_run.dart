import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/book_trailers.dart';
import '../../../data/film_screen.dart';

enum TrailerSight { hidden, shown, leaving }

class TrailerRun extends ChangeNotifier {
  TrailerRun(this.films) {
    screen.heard = _heard;
  }
  final HomeTrailers films;
  FilmScreen get screen => films.screen;

  static const rest = Duration(milliseconds: 2500);
  static const _patience = Duration(seconds: 12);

  final _broken = <String>{};
  String? _book, _work;
  Timer? _waiting;
  TrailerSight _sight = TrailerSight.hidden;
  bool _allowed = false, _played = false, _open = false, _gone = false;
  int _turn = 0;

  TrailerSight get sight => _sight;

  void card(String book, String? work, {required bool allowed}) {
    final other = book != _book || work != _work;
    if (other) {
      _stop(at: TrailerSight.leaving);
      _book = book;
      _work = work;
      _played = false;
    }
    if (allowed != _allowed) {
      _allowed = allowed;
      if (!allowed) _stop(at: TrailerSight.leaving);
      _settle();
    } else if (other) {
      _settle();
    }
  }

  void moved() {
    _stop(at: TrailerSight.leaving);
    _settle();
  }

  void leave({required TrailerSight at}) {
    _allowed = false;
    _played = false;
    _stop(at: at);
  }

  void faded() {
    if (_sight == TrailerSight.leaving) _see(TrailerSight.hidden);
  }

  void _see(TrailerSight next) {
    if (_gone) return;
    if (next == TrailerSight.hidden) _close();
    if (next == _sight) return;
    _sight = next;
    notifyListeners();
  }

  void _close() {
    if (!_open) return;
    _open = false;
    unawaited(screen.close());
  }

  void _stop({required TrailerSight at}) {
    _turn++;
    _waiting?.cancel();
    _see(_sight == TrailerSight.hidden ? TrailerSight.hidden : at);
  }

  void _settle() {
    final work = _work;
    _waiting?.cancel();
    if (_gone || work == null || !_allowed || _played) return;
    if (_broken.contains(work)) return;
    _waiting = Timer(rest, () => unawaited(_start(work)));
  }

  Future<void> _start(String work) async {
    final turn = ++_turn;
    try {
      if (!await screen.ready() || turn != _turn) return;
      final address = await films.open(work);
      if (turn != _turn) return;
      if (_sight == TrailerSight.leaving) _see(TrailerSight.hidden);
      _open = true;
      _waiting = Timer(_patience, () => _heard(FilmMoment.failed));
      await screen.open(address);
    } on Object catch (_) {
      if (turn == _turn) _heard(FilmMoment.failed);
    }
  }

  void _heard(FilmMoment moment) {
    if (_gone) return;
    switch (moment) {
      case FilmMoment.shown:
        if (!_open || _sight != TrailerSight.hidden) return;
        _waiting?.cancel();
        _played = true;
        _see(TrailerSight.shown);
      case FilmMoment.ended:
        _stop(at: TrailerSight.leaving);
      case FilmMoment.failed:
        if (_work case final work?) _broken.add(work);
        _stop(at: TrailerSight.leaving);
    }
  }

  @override
  void dispose() {
    _turn++;
    _waiting?.cancel();
    _close();
    _gone = true;
    if (screen.heard == _heard) screen.heard = null;
    super.dispose();
  }
}
