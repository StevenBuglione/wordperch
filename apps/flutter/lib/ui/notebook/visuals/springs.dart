import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../../../domain/notebook_visuals/spring.dart';

class SpringClock extends ChangeNotifier {
  SpringClock(TickerProvider vsync) {
    _ticker = vsync.createTicker(_tick);
  }
  late final Ticker _ticker;
  final List<Spring> springs = [];
  Duration _last = Duration.zero;
  bool still = false;

  Spring add(double value, {double pace = 11, double damping = 1}) {
    final spring = Spring(value, pace: pace, damping: damping);
    springs.add(spring);
    return spring;
  }

  void clear() {
    _ticker.stop();
    springs.clear();
  }

  void wake() {
    if (still) {
      for (final spring in springs) {
        spring.rest();
      }
      notifyListeners();
      return;
    }
    if (_ticker.isActive || springs.every((spring) => spring.resting)) return;
    _last = Duration.zero;
    _ticker.start();
  }

  void _tick(Duration now) {
    final seconds = ((now - _last).inMicroseconds / 1e6).clamp(0.0, .05);
    _last = now;
    var moving = false;
    for (final spring in springs) {
      if (spring.resting) continue;
      spring.step(seconds == 0 ? .001 : seconds);
      moving = moving || !spring.resting;
    }
    notifyListeners();
    if (!moving) _ticker.stop();
  }

  @override
  void dispose() {
    _ticker.dispose();
    super.dispose();
  }
}
