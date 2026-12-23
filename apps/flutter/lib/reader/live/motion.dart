import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../voice/live.dart';

typedef _Pose = ({
  double open,
  double light,
  double waves,
  double orbit,
  double ink,
});

class LiveMotion extends ChangeNotifier {
  double _swing = 0;
  double time = 0,
      level = 0,
      open = 0,
      light = 0,
      waves = 0,
      orbit = 0,
      ink = 1;
  bool outward = false, still = false;
  LivePhase phase = LivePhase.connecting;

  static _Pose _pose(LivePhase phase) => switch (phase) {
    LivePhase.connecting => (open: .05, light: .3, waves: 0, orbit: 0, ink: 1),
    LivePhase.listening => (open: .1, light: .42, waves: 1, orbit: 0, ink: 1),
    LivePhase.thinking => (open: .2, light: .5, waves: 0, orbit: 1, ink: 1),
    LivePhase.speaking => (open: .74, light: .88, waves: 1, orbit: 0, ink: 1),
    LivePhase.interrupted => (
      open: .03,
      light: .22,
      waves: 1,
      orbit: 0,
      ink: 1,
    ),
    LivePhase.muted => (open: 0, light: 0, waves: 0, orbit: 0, ink: .42),
    LivePhase.reconnecting => (
      open: 0,
      light: .24,
      waves: 0,
      orbit: 0,
      ink: .62,
    ),
    LivePhase.ended => (open: 0, light: 0, waves: 0, orbit: 0, ink: .8),
  };

  void advance(
    double seconds,
    LivePhase next, {
    required double input,
    required double output,
  }) {
    phase = next;
    time += seconds;
    final speaking = next == LivePhase.speaking;
    if (speaking != outward &&
        (speaking ||
            next == LivePhase.listening ||
            next == LivePhase.interrupted)) {
      outward = speaking;
    }
    final heard = switch (next) {
      LivePhase.speaking => output,
      LivePhase.listening || LivePhase.interrupted => input,
      _ => 0.0,
    };
    final rise = heard > level ? 22.0 : 9.0;
    level += (heard.clamp(0.0, 1.0) - level) * math.min(1, seconds * rise);
    final goal = _pose(next);
    if (still) {
      open = goal.open;
      _swing = 0;
    } else {
      final aim = goal.open + (speaking ? (level - .4) * .13 : 0);
      final stiff = next == LivePhase.interrupted ? 260.0 : 74.0;
      final damp = next == LivePhase.interrupted ? 26.0 : 13.5;
      _swing += ((aim - open) * stiff - _swing * damp) * seconds;
      open = (open + _swing * seconds).clamp(-.02, 1.0);
    }
    double near(double from, double to, double speed) =>
        from + (to - from) * math.min(1, seconds * speed);
    light = near(light, goal.light, 5);
    waves = near(waves, goal.waves, 7);
    orbit = near(orbit, goal.orbit, 5);
    ink = near(ink, goal.ink, 5);
    notifyListeners();
  }

  double get breath => still
      ? 0
      : switch (phase) {
          LivePhase.connecting ||
          LivePhase.reconnecting => math.sin(time * 2.6) * .5,
          _ => math.sin(time * 1.3) * .12,
        };
}
