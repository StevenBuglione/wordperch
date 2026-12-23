import 'dart:math' as math;

class Growth {
  const Growth({required this.start, required this.each, required this.every});
  final double start, each, every;

  double after(double time) =>
      start * math.pow(math.max(0, each) / 2, time / every);
}

typedef Tally = ({int level, double points});

Tally tally(double count) {
  var level = 0;
  var points = math.max(0, count).toDouble();
  while (points >= 1000 && level < 3) {
    points /= 1000;
    level++;
  }
  return (level: level, points: points);
}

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
