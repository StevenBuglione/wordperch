enum PaceGrade {
  beginner(150, 300, 250),
  intermediate(300, 600, 350),
  expert(600, 1200, 750);

  const PaceGrade(this.low, this.high, this.entry);
  final int low, high, entry;
  static PaceGrade forSpeed(int speed) =>
      values.firstWhere((grade) => speed <= grade.high, orElse: () => expert);
}

class FocusPace {
  const FocusPace(this.maximum);
  final int maximum;
  static const minimum = 150;
  static const step = 10;
  static const dragInterval = 16.0;

  List<PaceGrade> get grades => [
    for (final grade in PaceGrade.values)
      if (grade.low < maximum) grade,
  ];

  int ceiling(PaceGrade grade) => grade.high.clamp(minimum, maximum);

  int shift(int speed, int steps) {
    if (steps == 0) return speed;
    final origin = steps > 0 ? speed ~/ step : (speed / step).ceil();
    return ((origin + steps) * step).clamp(minimum, maximum);
  }

  int drag(int start, double dy) => shift(start, -(dy / dragInterval).round());

  int at(PaceGrade grade, double fraction) {
    final span = ceiling(grade) - grade.low;
    return grade.low + (fraction.clamp(0.0, 1.0) * span / step).round() * step;
  }
}
