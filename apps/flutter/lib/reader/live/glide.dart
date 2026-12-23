import 'package:flutter/animation.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';

const _enough = Tolerance(distance: .05, velocity: 1);

class RectGlide extends ValueNotifier<Rect> {
  RectGlide(TickerProvider ticking, super.value) : _to = value {
    _ticker = ticking.createTicker(_tick);
  }
  late final Ticker _ticker;
  Rect _to;
  List<SpringSimulation> _ways = const [];
  double _at = 0;

  static final _spring = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 620),
  );

  static List<double> _parts(Rect rect) => [
    rect.center.dx,
    rect.center.dy,
    rect.width,
    rect.height,
  ];

  void aim(Rect to, {bool still = false}) {
    if (to == _to) return;
    _to = to;
    if (still) {
      _ticker.stop();
      _ways = const [];
      value = to;
      return;
    }
    final from = _parts(value), ends = _parts(to);
    _ways = [
      for (var i = 0; i < 4; i++)
        SpringSimulation(
          _spring,
          from[i],
          ends[i],
          _ways.isEmpty ? 0 : _ways[i].dx(_at),
          tolerance: _enough,
        ),
    ];
    _at = 0;
    _ticker.stop();
    _ticker.start().ignore();
  }

  void _tick(Duration since) {
    _at = since.inMicroseconds / 1e6;
    if (_ways.every((way) => way.isDone(_at))) {
      _ticker.stop();
      _ways = const [];
      value = _to;
      return;
    }
    final [x, y, wide, tall] = [for (final way in _ways) way.x(_at)];
    value = Rect.fromCenter(center: Offset(x, y), width: wide, height: tall);
  }

  @override
  void dispose() {
    _ticker.dispose();
    super.dispose();
  }
}
