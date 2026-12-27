import 'package:flutter/foundation.dart';

class StillHeard extends ChangeNotifier implements ValueListenable<bool> {
  StillHeard(this._sound, this._plays, {bool watching = true})
    : _watching = watching {
    _sound.addListener(_look);
    _look();
  }
  final Listenable _sound;
  final bool? Function() _plays;
  bool _watching, _value = false;

  @override
  bool get value => _value;

  set watching(bool on) {
    _watching = on;
    _look();
  }

  void _look() {
    final plays = _watching ? _plays() : null;
    final next = plays != null && (_value || plays);
    if (next == _value) return;
    _value = next;
    notifyListeners();
  }

  @override
  void dispose() {
    _sound.removeListener(_look);
    super.dispose();
  }
}
