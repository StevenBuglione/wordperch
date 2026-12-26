class AboutTime {
  const AboutTime._(this.hours, this.minutes);
  final int hours, minutes;

  static AboutTime? of(int? minutes) {
    if (minutes == null || minutes <= 0) return null;
    if (minutes >= 55) return AboutTime._((minutes / 60).round(), 0);
    return AboutTime._(0, minutes < 5 ? 5 : (minutes / 5).round() * 5);
  }
}
