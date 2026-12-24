import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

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
    DateTime Function() clock = DateTime.now,
  }) : _clock = clock;
  final ReadingSession r;
  final String book;
  final CatchUps source;
  final bool resumed;
  final DateTime Function() _clock;

  static const _prompt = Duration(milliseconds: 500), _near = 3000;

  BookReturn? _found;
  CatchUpSize _size = CatchUpSize.nothing;
  Duration _away = Duration.zero;
  BookSpot? _about;
  bool _leaf = false, _arrives = false, _held = false;
  bool _asking = false, _closed = false;

  BookReturn? get found => _found;
  Duration get away => _away;
  bool get leaf => _leaf;
  bool get arrives => _arrives;
  bool get offered => switch (_found) {
    null => false,
    final found => !found.again && !found.story.empty,
  };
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
    if (!await _look() || !resumed) return;
    final now = _clock();
    _away = _found!.awayAt(now);
    _size = offered ? _found!.sizeAt(now) : CatchUpSize.nothing;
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
    if (_fresh) return;
    if (await _saved()) await _look();
    if (_leaf) unawaited(_ask());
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
    if (_fresh) unawaited(_ask());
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
    _asking = true;
    try {
      await for (final next in source.ask(book, const Uuid().v4())) {
        if (_closed) return;
        _found = next;
        notifyListeners();
      }
    } on Object catch (_) {
    } finally {
      _asking = false;
      _settle();
    }
  }

  void _settle() {
    final found = _found;
    if (_closed || found?.answer != CatchUpAnswer.making) return;
    _found = found!.unanswered;
    notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
