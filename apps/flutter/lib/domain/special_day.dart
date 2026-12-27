class SpecialDay {
  const SpecialDay({
    required this.id,
    required this.title,
    required this.starts,
    required this.ends,
    this.yearly = false,
  });

  factory SpecialDay.read(Map<String, dynamic> date) {
    final starts = _day(DateTime.parse(date['starts'] as String));
    return SpecialDay(
      id: date['id'] as String,
      title: date['title'] as String,
      starts: starts,
      ends: _day(DateTime.parse(date['ends'] as String)),
      yearly: date['yearly'] == true,
    );
  }

  final String? id;
  final String title;
  final DateTime starts, ends;
  final bool yearly;

  static const shortest = 2, longest = 40;

  static DateTime _day(DateTime at) => DateTime.utc(at.year, at.month, at.day);

  static bool named(String title) =>
      title.trim().length >= shortest && title.trim().length <= longest;

  Duration get _length => ends.difference(starts);
  bool get single => ends == starts;

  SpecialDay moved(DateTime to) {
    final day = _day(to);
    return SpecialDay(
      id: id,
      title: title,
      starts: day,
      ends: day.add(_length),
      yearly: yearly,
    );
  }

  SpecialDay called(String title, {required bool yearly}) => SpecialDay(
    id: id,
    title: title.trim(),
    starts: starts,
    ends: ends,
    yearly: yearly,
  );

  static DateTime _inYear(DateTime day, int year) {
    final last = DateTime.utc(year, day.month + 1, 0).day;
    return DateTime.utc(year, day.month, day.day > last ? last : day.day);
  }

  DateTime? next(DateTime today) {
    final now = _day(today);
    if (!ends.isBefore(now)) return starts;
    if (!yearly) return null;
    for (var year = now.year - 1; ; year++) {
      final from = _inYear(starts, year);
      if (!from.add(_length).isBefore(now)) return from;
    }
  }

  static List<SpecialDay> inOrder(List<SpecialDay> days, DateTime today) {
    final far = DateTime.utc(9999);
    return [...days]..sort((a, b) {
      final first = a.next(today), second = b.next(today);
      if (first == null && second == null) return b.starts.compareTo(a.starts);
      return (first ?? far).compareTo(second ?? far);
    });
  }

  Map<String, dynamic> get sent => {
    'title': title,
    'starts': _written(starts),
    'ends': _written(ends),
    'yearly': yearly,
  };

  static String _written(DateTime day) =>
      day.toIso8601String().split('T').first;
}
