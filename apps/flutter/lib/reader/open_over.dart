import 'dart:ui';

class OpenOver {
  final _closers = <Object, VoidCallback>{};

  void show(Object owner, {required bool open, required VoidCallback close}) {
    if (!open) {
      _closers.remove(owner);
    } else if (!_closers.containsKey(owner)) {
      _closers[owner] = close;
    }
  }

  void forget(Object owner) => _closers.remove(owner);

  bool closeTopmost() {
    if (_closers.isEmpty) return false;
    final owner = _closers.keys.last;
    _closers.remove(owner)?.call();
    return true;
  }
}
