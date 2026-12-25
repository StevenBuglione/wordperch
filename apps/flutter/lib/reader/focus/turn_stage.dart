import 'package:flutter/foundation.dart';

import '../../domain/focus_turn.dart';

enum TurnChoice { proceed, stay, review, test, close }

class TurnActs {
  const TurnActs({
    required this.advance,
    required this.begin,
    required this.leave,
  });
  final Future<bool> Function() advance;
  final VoidCallback begin;
  final ValueChanged<TurnChoice> leave;
}

class TurnStage extends ChangeNotifier {
  FocusTurn? get turn => _turn;
  FocusTurn? _turn;
  TurnActs? _acts;
  TurnActs? get acts => _acts;
  VoidCallback? go, hold;
  TurnChoice? _pointed;
  TurnChoice? get pointed => _pointed;
  bool get waiting => _waiting;

  List<TurnChoice> get choices => [
    TurnChoice.proceed,
    if (_turn?.canLookBack ?? false) TurnChoice.review,
    if (_tests) TurnChoice.test,
    TurnChoice.close,
  ];

  void point(TurnChoice? choice) {
    if (_pointed == choice) return;
    _pointed = choice;
    notifyListeners();
  }

  void offerTest() {
    if (_tests || _turn == null) return;
    _tests = true;
    notifyListeners();
  }

  bool _dark = false, _waiting = false, _tests = false;
  bool get active => _turn != null;
  bool get moving => active && (_dark || !_waiting);
  bool get dark => _dark;

  void show(FocusTurn turn, TurnActs acts) {
    _turn = turn;
    _acts = acts;
    _dark = false;
    _tests = false;
    _pointed = TurnChoice.proceed;
    _waiting = turn.waits || turn.ending;
    notifyListeners();
  }

  void darken({required bool dark}) {
    if (_dark == dark || _turn == null) return;
    _dark = dark;
    notifyListeners();
  }

  void wait() {
    if (_waiting || _turn == null) return;
    _waiting = true;
    notifyListeners();
  }

  void clear() {
    if (_turn == null) return;
    _turn = null;
    _acts = null;
    _dark = false;
    notifyListeners();
  }
}
