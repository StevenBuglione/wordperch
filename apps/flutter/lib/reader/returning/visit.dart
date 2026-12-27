import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/catch_ups.dart';
import '../../domain/catch_up.dart';
import '../../domain/returning.dart';
import '../reading_session.dart';

class ReturnVisit extends ChangeNotifier {
  ReturnVisit(
    this.r,
    this.book,
    this.source, {
    required this.resumed,
    this.prepared,
    DateTime Function() clock = DateTime.now,
  }) : _clock = clock;
  final ReadingSession r;
  final String book;
  final CatchUps source;
  final bool resumed;
  final Future<void> Function()? prepared;
  final DateTime Function() _clock;

  static const _prompt = Duration(milliseconds: 500), _near = 3000;

  BookReturn? _found;
  CatchUpSize _size = CatchUpSize.nothing;
  Duration _away = Duration.zero;
  BookSpot? _about;
  bool _leaf = false, _arrives = false, _held = false;
  bool _asking = false, _asked = false, _closed = false;

  BookReturn? get found => _found;
  Duration get away => _away;
  bool get leaf => _leaf;
  bool get arrives => _arrives;
  bool get offered => switch (_found) {
    null => false,
    final found => !found.again && !found.story.empty,
  };
  bool get asking => _asking;
  bool get failed =>
      _asked && !_asking && _found?.answer == CatchUpAnswer.failed;
  bool get askable => _asking || (_found?.askable ?? false);
  bool get told => _size != CatchUpSize.nothing && _fresh;

  bool get _fresh => switch (_about) {
    final about? =>
      about.chapter == r.stopped.place.chapter &&
          (about.offset - r.stopped.place.offset).abs() < _near,
    null => false,
  };

  Future<void> begin() async {
    final from = (chapter: r.section, offset: r.offset);
    final waited = Stopwatch()..start();
    final preparing = prepared?.call();
    if (!await _look() || !resumed) return;
    final now = _clock();
    _away = _found!.awayAt(now);
    _size = offered ? _found!.sizeAt(now) : CatchUpSize.nothing;
    if (_size == CatchUpSize.leaf) {
      await preparing;
      if (_closed) return;
    }
    final still = from == (chapter: r.section, offset: r.offset);
    if (_size == CatchUpSize.leaf && still && !r.playing && !r.listening) {
      _show(arrives: waited.elapsed > _prompt);
    }
    notifyListeners();
  }

  void held() {
    if (_held || _size == CatchUpSize.nothing || !_fresh) return;
    _held = true;
    if (_found!.answer == CatchUpAnswer.unasked) unawaited(_ask());
  }

  Future<void> open() async {
    if (!offered) return;
    _show(arrives: true);
    await ask();
  }

  Future<void> ask() async {
    if (!_leaf || _asking) return;
    if (!_fresh && await _saved()) await _look();
    if (_leaf) await _ask();
  }

  void close() {
    if (!_leaf) return;
    _leaf = false;
    notifyListeners();
  }

  void _show({required bool arrives}) {
    _leaf = true;
    _arrives = arrives;
    notifyListeners();
  }

  Future<bool> _saved() async {
    try {
      return await r.save();
    } on Object catch (_) {
      return false;
    }
  }

  Future<bool> _look() async {
    final about = r.stopped.place;
    try {
      final found = await source.look(book);
      if (_closed) return false;
      _found = found;
      _about = about;
      if (found.again) r.stopped.unmark();
      notifyListeners();
      return true;
    } on Object catch (_) {
      return false;
    }
  }

  Future<void> _ask() async {
    if (_asking || _closed || !(_found?.askable ?? false)) return;
    _asking = _asked = true;
    notifyListeners();
    try {
      await for (final next in source.ask(book)) {
        if (_closed) return;
        _found = next;
        notifyListeners();
      }
    } on Object catch (_) {
      if (!_closed) _found = _found!.unanswered;
    } finally {
      _asking = false;
      _settle();
      if (!_closed) notifyListeners();
    }
  }

  void _settle() {
    if (_found?.answer == CatchUpAnswer.making) _found = _found!.unanswered;
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
