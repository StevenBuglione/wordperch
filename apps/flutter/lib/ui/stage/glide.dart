import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import 'look.dart';

class Glide<K> {
  Glide(TickerProvider vsync)
    : clock = AnimationController(vsync: vsync, duration: StageLook.moving);
  final AnimationController clock;
  final _from = <K, double>{};
  final _to = <K, double>{};
  final _wait = <K, double>{};

  double of(K key, [double fallback = 0]) {
    final to = _to[key];
    if (to == null) return fallback;
    final wait = _wait[key] ?? 0;
    final t = wait >= 1
        ? 1.0
        : ((clock.value - wait) / (1 - wait)).clamp(0.0, 1.0);
    return lerpDouble(_from[key], to, StageLook.settle.transform(t))!;
  }

  double goal(K key, [double fallback = 0]) => _to[key] ?? fallback;

  void move(
    Map<K, double> next, {
    required bool still,
    Map<K, double> entering = const {},
    Map<K, double> waits = const {},
    Duration time = StageLook.moving,
  }) {
    if (!still &&
        next.isNotEmpty &&
        next.entries.every((goal) => _to[goal.key] == goal.value)) {
      return;
    }
    final now = {
      for (final key in {..._to.keys, ...next.keys})
        key: _to.containsKey(key) ? of(key) : entering[key] ?? next[key] ?? 0.0,
    };
    _from
      ..clear()
      ..addAll(now);
    _to
      ..clear()
      ..addAll({for (final key in now.keys) key: next[key] ?? now[key]!});
    _wait
      ..clear()
      ..addAll(waits);
    if (still) {
      clock.value = 1;
    } else {
      clock.duration = time;
      clock.forward(from: 0).ignore();
    }
  }

  void dispose() => clock.dispose();
}
