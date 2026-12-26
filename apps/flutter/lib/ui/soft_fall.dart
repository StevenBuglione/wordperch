import 'package:flutter/widgets.dart';

abstract final class SoftFall {
  static const _steps = 32;

  static double at(List<double> stops, List<double> values, double place) {
    if (place <= stops.first) return values.first;
    if (place >= stops.last) return values.last;
    final next = stops.indexWhere((stop) => stop > place), here = next - 1;
    final span = stops[next] - stops[here];
    final t = (place - stops[here]) / span, back = 1 - t;
    return values[here] * back * back * (1 + 2 * t) +
        _slope(stops, values, here) * span * t * back * back +
        values[next] * t * t * (3 - 2 * t) -
        _slope(stops, values, next) * span * t * t * back;
  }

  static double _slope(List<double> stops, List<double> values, int i) {
    if (i == 0 || i == stops.length - 1) return 0;
    double rise(int from) =>
        (values[from + 1] - values[from]) / (stops[from + 1] - stops[from]);
    final before = rise(i - 1), after = rise(i);
    return before * after <= 0 ? 0 : 2 * before * after / (before + after);
  }

  static LinearGradient gradient(
    Color color,
    List<double> alphas,
    List<double> stops, {
    Alignment begin = Alignment.topCenter,
    Alignment end = Alignment.bottomCenter,
  }) => LinearGradient(
    begin: begin,
    end: end,
    colors: [
      for (var i = 0; i <= _steps; i++)
        color.withValues(alpha: at(stops, alphas, i / _steps)),
    ],
    stops: [for (var i = 0; i <= _steps; i++) i / _steps],
  );
}
