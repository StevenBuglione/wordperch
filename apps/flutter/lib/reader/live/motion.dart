import 'dart:math' as math;

import 'package:flutter/animation.dart' show Curves;
import 'package:flutter/foundation.dart';

import '../../ui/orb_light.dart';
import '../voice/live.dart';

class LiveMotion extends ChangeNotifier {
  LiveMotion(this.colors) : _from = colors, _to = colors;
  static const _blends = .7;
  OrbColors colors, _from, _to;
  double _blend = 1;
  double time = 0, level = 0, life = .5;
  double hush = 0;
  double _tail = 0, _outward = 0, _drift = 3, _spin = 0, _gather = 0;
  bool still = false;
  (OrbPose, double, double, OrbColors)? _shown;
  LivePhase phase = LivePhase.connecting;

  void wear(OrbColors next) {
    if (next == _to) return;
    _from = colors;
    _to = next;
    _blend = 0;
  }

  static double _life(LivePhase phase) => switch (phase) {
    LivePhase.muted || LivePhase.ended => 0,
    LivePhase.connecting => .7,
    LivePhase.reconnecting => .34,
    _ => 1,
  };

  bool advance(
    double seconds,
    LivePhase next, {
    required double input,
    required double output,
    bool muted = false,
  }) {
    phase = next;
    time += seconds;
    double near(double from, double to, double speed) {
      final now = from + (to - from) * (1 - math.exp(-seconds * speed));
      return (to - now).abs() < .001 ? to : now;
    }

    final heard = switch (next) {
      LivePhase.speaking => output,
      LivePhase.listening ||
      LivePhase.thinking ||
      LivePhase.interrupted => input,
      _ => 0.0,
    }.clamp(0.0, 1.0);
    level = near(level, heard, heard > level ? 20 : 4.2);
    _tail = near(_tail, level, 6);
    _outward = near(_outward, next == LivePhase.speaking ? 1 : 0, 5);
    final off = muted || next == LivePhase.muted;
    hush = near(hush, off ? 1 : 0, 9);
    life = near(
      life,
      off && next != LivePhase.speaking ? 0 : _life(next) * (off ? .5 : 1),
      6,
    );
    final waiting =
        next == LivePhase.thinking ||
        next == LivePhase.connecting ||
        next == LivePhase.reconnecting;
    _gather = near(_gather, waiting ? 1 : 0, 3.5);
    final pace = still ? .2 : 1.0;
    _drift += seconds * (.58 + .75 * level) * life * pace;
    if (!still) {
      final turn = .55 + .55 * level + .95 * _gather;
      _spin = (_spin + seconds * turn * life) % (2 * math.pi);
    }
    if (_blend < 1) {
      _blend = math.min(1, _blend + seconds / _blends);
      colors = _blend == 1
          ? _to
          : blendOrb(_from, _to, Curves.easeInOut.transform(_blend));
    }
    final now = (pose, scale, hush, colors);
    if (now == _shown) return false;
    _shown = now;
    notifyListeners();
    return true;
  }

  bool get lively =>
      level > .04 || _gather > .05 || phase == LivePhase.speaking;

  double get breath => .5 - .5 * math.cos(time * 1.15);

  double get scale =>
      still ? 1 : 1 + .05 * level + .008 * breath * life * (1 - level);

  OrbPose get pose {
    final rest = .07 * breath * life;
    return (
      drift: _drift,
      core: (rest + _tail + (level - _tail) * _outward).clamp(0.0, 1.0),
      rim: (rest * .6 + level + (_tail - level) * _outward).clamp(0.0, 1.0),
      spin: _spin,
      gather: _gather,
      life: life,
    );
  }
}
