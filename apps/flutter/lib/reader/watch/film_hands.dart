import 'dart:async';

import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

class FilmHands extends ChangeNotifier {
  FilmHands({required this.single});
  final bool single;
  final key = GlobalKey(debugLabel: 'the running film');
  final _seats = <Object>[];
  bool _staged = false, _closed = false;
  Rect? _rests;
  VoidCallback? _left;

  static const stage = #stage, pocket = #pocket;
  static const _changing = 3;

  bool get staged => _staged;
  bool get pocketed => _front == pocket;
  Rect? get rests => _rests;
  Object get _front => _staged ? stage : _seats.lastOrNull ?? pocket;

  bool shows(Object who) => single ? _front == who : who != pocket;

  void whenLeft(VoidCallback done) => _left = done;

  void lift() => _stage(true);
  void land() => _stage(false);

  void _stage(bool staged) {
    if (_staged == staged) return;
    _staged = staged;
    _tell();
  }

  void stow({Rect? at}) {
    if (_seats.isEmpty) return;
    _seats.clear();
    _rests = at;
    _tell();
    if (single && at != null) unawaited(_shrink());
  }

  Future<void> _shrink() async {
    for (var i = 0; i < _changing; i++) {
      await SchedulerBinding.instance.endOfFrame;
    }
    if (_closed || _rests == null) return;
    _rests = null;
    notifyListeners();
  }

  void take(Object seat) {
    if (_seats.lastOrNull == seat) return;
    _seats
      ..remove(seat)
      ..add(seat);
    _tell();
  }

  void drop(Object seat) {
    if (_seats.remove(seat)) _tell();
  }

  void _tell() {
    if (!single || _closed) return;
    if (SchedulerBinding.instance.schedulerPhase !=
        SchedulerPhase.persistentCallbacks) {
      return notifyListeners();
    }
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!_closed) notifyListeners();
    });
  }

  @override
  void dispose() {
    _closed = true;
    _left?.call();
    super.dispose();
  }
}
