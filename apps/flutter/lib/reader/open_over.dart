import 'package:flutter/foundation.dart';

class OpenOver extends ChangeNotifier {
  final _closers = <Object, VoidCallback>{};

  bool get any => _closers.isNotEmpty;

  void show(Object owner, {required bool open, required VoidCallback close}) {
    final before = _closers.length;
    if (!open) {
      _closers.remove(owner);
    } else if (!_closers.containsKey(owner)) {
      _closers[owner] = close;
    }
    if (_closers.length != before) notifyListeners();
  }

  void forget(Object owner) => _closers.remove(owner);

  bool closeTopmost() {
    if (_closers.isEmpty) return false;
    final owner = _closers.keys.last;
    _closers.remove(owner)?.call();
    notifyListeners();
    return true;
  }
}
