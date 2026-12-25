class AloudTime {
  const AloudTime._(this.hours, this.minutes);
  final int hours, minutes;

  static const wordsAnHour = 9300;

  static AloudTime? of(int? words) {
    if (words == null || words <= 0) return null;
    final minutes = words / wordsAnHour * 60;
    if (minutes >= 55) return AloudTime._((minutes / 60).round(), 0);
    return AloudTime._(0, minutes < 5 ? 5 : (minutes / 5).round() * 5);
  }
}
