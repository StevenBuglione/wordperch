import 'dart:math' as math;

class Growth {
  const Growth({required this.start, required this.each, required this.every});
  final double start, each, every;

  double after(double time) =>
      start * math.pow(math.max(0, each) / 2, time / every);

  List<double> bands(double count) {
    final times = each / 2;
    if (times <= 1.001 || start <= 0) return [count];
    final ends = <double>[];
    for (var end = start; end < count && ends.length < 64; end *= times) {
      ends.add(end);
    }
    return ends..add(count);
  }
}

double crowdReach(double count, double fits) =>
    count >= fits ? 1 : math.pow(math.max(0, count) / fits, .32).toDouble();

String spoken(double count) {
  if (count >= 999500000) return '${_short(count / 1e9)} billion';
  if (count >= 999500) return '${_short(count / 1e6)} million';
  final whole = count >= 10000 ? (count / 100).round() * 100 : count.round();
  final digits = '$whole';
  final out = StringBuffer();
  for (var i = 0; i < digits.length; i++) {
    if (i > 0 && (digits.length - i) % 3 == 0) out.write(',');
    out.write(digits[i]);
  }
  return '$out';
}

String _short(double value) => value >= 10 || value == value.roundToDouble()
    ? '${value.round()}'
    : value.toStringAsFixed(1).replaceFirst('.0', '');
