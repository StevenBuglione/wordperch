import 'dart:async';

import '../../domain/wire_values.dart';

class LaterTries {
  LaterTries(this._again);
  static const _first = Duration(seconds: 2), _longest = Duration(minutes: 15);
  final void Function() _again;
  Duration _pause = _first;
  Timer? _next;

  void after(ApiFailure? refusal) {
    _next?.cancel();
    if (refusal == null) {
      _pause = _first;
      return;
    }
    final told = refusal.wait ?? Duration.zero;
    _next = Timer(told > _pause ? told : _pause, _again);
    final longer = _pause * 2;
    _pause = longer > _longest ? _longest : longer;
  }

  void dispose() => _next?.cancel();
}
