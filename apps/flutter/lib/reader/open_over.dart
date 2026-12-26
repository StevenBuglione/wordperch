import 'package:flutter/foundation.dart';

class OpenOver extends ChangeNotifier {
  final _closers = <Object, VoidCallback>{};
  final _above = <Object>{};
  final asking = ValueNotifier(false);

  bool get any => _closers.isNotEmpty;
  bool get crowds => _closers.keys.any((owner) => !_above.contains(owner));

  void show(
    Object owner, {
    required bool open,
    required VoidCallback close,
    bool above = false,
  }) {
    final before = _closers.length;
    above ? _above.add(owner) : _above.remove(owner);
    if (!open) {
      _closers.remove(owner);
    } else if (!_closers.containsKey(owner)) {
      _closers[owner] = close;
    }
    if (_closers.length != before) notifyListeners();
  }

  void forget(Object owner) {
    _closers.remove(owner);
    _above.remove(owner);
  }

  bool closeTopmost() {
    if (_closers.isEmpty) return false;
    final owner = _closers.keys.last;
    _closers.remove(owner)?.call();
    notifyListeners();
    return true;
  }
}
