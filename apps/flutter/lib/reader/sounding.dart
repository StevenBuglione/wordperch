import 'package:flutter/foundation.dart';

import 'listen_controller.dart';
import 'listening/heard_book.dart';
import 'listening_dock.dart';

class Sounding extends ChangeNotifier {
  ListeningDock? _dock;
  ValueListenable<bool>? _calling;
  HeardBook? _player;
  List<Listenable> _heard = const [];
  bool _on = false;
  final item = ValueNotifier<ListeningItem?>(null);
  late final Listenable changes = Listenable.merge([this, item]);

  bool? get plays => item.value == null ? null : _playing;

  bool get on => _on;

  void hush() {
    final player = _player;
    player?.pause();
    final music = switch (player) {
      ListenController(:final r) => r.music,
      _ => player?.music,
    };
    music?.pause();
  }

  void follow(ListeningDock dock, ValueListenable<bool> calling) {
    assert(_dock == null);
    _dock = dock..addListener(_docked);
    _calling = calling..addListener(_look);
    _docked();
  }

  void leave() {
    _hear(null);
    item.value = null;
    _dock?.removeListener(_docked);
    _calling?.removeListener(_look);
    _dock = null;
    _calling = null;
  }

  void _hear(HeardBook? next) {
    if (next == _player) return;
    for (final before in _heard) {
      before.removeListener(_look);
    }
    _player = next;
    _heard = switch (next) {
      null => const [],
      ListenController(:final r) => [r.speaking, ?r.music],
      _ => [next],
    };
    for (final now in _heard) {
      now.addListener(_look);
    }
  }

  bool get _playing => switch (_player) {
    null => false,
    ListenController(:final r) =>
      r.speaking.value || (r.music?.playing ?? false),
    final recorded => recorded.playing || (recorded.music?.playing ?? false),
  };

  void _docked() {
    final docked = _dock?.item;
    _hear(docked?.player);
    item.value = docked;
    _look();
  }

  void _look() {
    final now = (_calling?.value ?? false) || _playing;
    if (now == _on) return;
    _on = now;
    notifyListeners();
  }

  @override
  void dispose() {
    item.dispose();
    super.dispose();
  }
}
