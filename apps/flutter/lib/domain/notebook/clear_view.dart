import 'dart:math' as math;

enum Sight { showing, above, below }

Sight sightOf({
  required double top,
  required double bottom,
  required double clearTop,
  required double clearBottom,
}) {
  if (top < clearTop - 1) return Sight.above;
  final tall = bottom - top > clearBottom - clearTop;
  final shown = tall ? top < clearTop + 1 : bottom <= clearBottom + 1;
  return shown ? Sight.showing : Sight.below;
}

double restingOffset({
  required double offset,
  required double most,
  required double clearTop,
  required double clearBottom,
  required List<double> tops,
  ({double top, double bottom})? show,
}) {
  final end = math.max<double>(0, most);
  var low = 0.0, high = end;
  if (show != null) {
    high = (show.top - clearTop).clamp(0, end);
    final tall = show.bottom - show.top > clearBottom - clearTop;
    low = tall ? high : (show.bottom - clearBottom).clamp(0, high);
    if (offset >= low && offset <= high) return offset;
  }
  final wanted = offset.clamp(low, high);
  var best = wanted;
  var least = double.infinity;
  for (final rest in [0.0, for (final top in tops) top - clearTop]) {
    if (rest < low || rest > high) continue;
    final away = (rest - wanted).abs();
    if (away >= least) continue;
    least = away;
    best = rest;
  }
  return best;
}
