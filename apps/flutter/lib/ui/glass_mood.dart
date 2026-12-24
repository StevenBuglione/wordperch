import 'dart:math' as math;

import '../domain/glass_tone.dart';

class GlassMood {
  GlassMood({required double rest, required this.pale})
    : mean = rest,
      seen = rest,
      _aim = rest,
      _sight = rest,
      paleness = pale ? 1 : 0;

  static const settling = .09, turningTime = .3;

  double mean, seen, paleness;
  bool pale;
  double _aim, _sight;
  var _met = false;

  void see(double grey, {double? veiled, GlassSwitch? turning}) {
    _aim = grey;
    _sight = veiled ?? grey;
    if (turning != null) pale = turning.next(pale: pale, mean: grey);
    if (_met) return;
    _met = true;
    _arrive();
  }

  void _arrive() {
    mean = _aim;
    seen = _sight;
    paleness = pale ? 1 : 0;
  }

  bool step(Duration since, {required bool still}) {
    final wanted = pale ? 1.0 : 0.0;
    if (mean == _aim && seen == _sight && paleness == wanted) return false;
    if (still) {
      _arrive();
      return true;
    }
    final seconds = since.inMicroseconds.clamp(0, 50000) / 1e6;
    final share = 1 - math.exp(-seconds / settling);
    double near(double from, double to) {
      final next = from + (to - from) * share;
      return (next - to).abs() < .003 ? to : next;
    }

    mean = near(mean, _aim);
    seen = near(seen, _sight);
    final by = seconds / turningTime;
    paleness = pale ? math.min(1, paleness + by) : math.max(0, paleness - by);
    return true;
  }

  double get shown => paleness * paleness * (3 - 2 * paleness);
}
