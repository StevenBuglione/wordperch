import 'dart:math' as math;

class Growth {
  const Growth({
    required this.start,
    required this.each,
    required this.every,
    this.per = 1,
  });
  final double start, each, every, per;

  double after(double time) =>
      start * math.pow(math.max(0, each) / per, time / every);

  List<double> bands(double count) {
    final times = each / per;
    if (times <= 1.001 || start <= 0) return [count];
    final ends = <double>[];
    for (var end = start; end < count && ends.length < 64; end *= times) {
      ends.add(end);
    }
    return ends..add(count);
  }
}

const crowdLeast = 1200.0, crowdMost = 3000.0;

double crowdReach(double count) => count >= crowdLeast
    ? 1
    : math.pow(math.max(0, count) / crowdLeast, .22).toDouble();

typedef CrowdScale = ({double unit, double next});

CrowdScale crowdScale(double count) {
  var unit = 1.0;
  while (count / unit >= crowdMost) {
    unit *= 10;
  }
  final shown = count / unit;
  final next = math.log(math.max(1, shown) / 2250) / math.log(crowdMost / 2250);
  return (unit: unit, next: next.clamp(0.0, 1.0));
}

double crowdUnit(double count) {
  final (:unit, :next) = crowdScale(count);
  return next < .5 ? unit : unit * 10;
}

String spoken(
  double count, {
  String Function(String)? million,
  String Function(String)? billion,
}) {
  if (count >= 999500000) {
    final short = _short(count / 1e9);
    return billion?.call(short) ?? '$short billion';
  }
  if (count >= 999500) {
    final short = _short(count / 1e6);
    return million?.call(short) ?? '$short million';
  }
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
