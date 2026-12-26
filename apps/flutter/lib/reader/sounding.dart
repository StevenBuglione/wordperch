import 'package:flutter/foundation.dart';

import 'listen_controller.dart';
import 'listening_dock.dart';

class Sounding extends ChangeNotifier {
  ListeningDock? _dock;
  ValueListenable<bool>? _calling;
  ListenController? _player;
  bool _on = false;

  bool get on => _on;

  void hush() {
    _player?.pause();
    _player?.r.music?.pause();
  }

  void follow(ListeningDock dock, ValueListenable<bool> calling) {
    assert(_dock == null);
    _dock = dock..addListener(_docked);
    _calling = calling..addListener(_look);
    _docked();
  }

  void leave() {
    _hear(null);
    _dock?.removeListener(_docked);
    _calling?.removeListener(_look);
    _dock = null;
    _calling = null;
  }

  void _hear(ListenController? next) {
    if (next == _player) return;
    if (_player?.r case final before?) {
      before.speaking.removeListener(_look);
      before.music?.removeListener(_look);
    }
    _player = next;
    if (next?.r case final now?) {
      now.speaking.addListener(_look);
      now.music?.addListener(_look);
    }
  }

  void _docked() {
    _hear(_dock?.item?.player);
    _look();
  }

  void _look() {
    final now =
        (_calling?.value ?? false) ||
        (_player?.r.speaking.value ?? false) ||
        (_player?.r.music?.playing ?? false);
    if (now == _on) return;
    _on = now;
    notifyListeners();
  }
}
