import 'package:flutter/foundation.dart';

import '../../domain/focus_turn.dart';

enum TurnChoice { proceed, stay, review, close }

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
  VoidCallback? go;
  bool _dark = false;
  bool get active => _turn != null;
  bool get dark => _dark;

  void show(FocusTurn turn, TurnActs acts) {
    _turn = turn;
    _acts = acts;
    _dark = false;
    notifyListeners();
  }

  void darken({required bool dark}) {
    if (_dark == dark || _turn == null) return;
    _dark = dark;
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
