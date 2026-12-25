import 'dart:async';

class KeyPace {
  Timer? _resting;

  bool step(int milliseconds) {
    if (_resting?.isActive ?? false) return false;
    begin(milliseconds);
    return true;
  }

  void begin(int milliseconds) {
    _resting?.cancel();
    _resting = Timer(Duration(milliseconds: milliseconds), () {});
  }

  void dispose() => _resting?.cancel();
}
