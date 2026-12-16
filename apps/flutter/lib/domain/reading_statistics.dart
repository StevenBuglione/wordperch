const wordsPerPage = 300;
const minimumSpeedMinutes = 10;
typedef Streak = ({int days, int longest, bool readToday});
Streak readingStreak(Iterable<int> active, int today) {
  final days = active.where((n) => n <= today).toSet().toList()..sort();
  var run = 0, longest = 0;
  int? prior;
  for (final day in days) {
    run = prior != null && day - prior <= 2 ? run + 1 : 1;
    if (run > longest) longest = run;
    prior = day;
  }
  return (
    days: prior != null && today - prior <= 2 ? run : 0,
    longest: longest,
    readToday: prior == today,
  );
}

int finishAtNoon(int day) => day * 86400 + 43200;
DateTime civilDate(int day) =>
    DateTime.fromMillisecondsSinceEpoch(day * 86400000, isUtc: true);
int weekday(int day) => (day + 3) % 7;
bool validGoals(int? books, int? minutes) =>
    (books == null || books >= 1 && books <= 1000) &&
    (minutes == null || minutes >= 1 && minutes <= 1440);
bool validFinish(String bookId, int? at, int? to) =>
    bookId.isNotEmpty && bookId.length <= 200 && (at != null || to != null);

abstract final class SeriesVolumes {
  static List<int> missing(Iterable<num?> owned, [int? expected]) {
    final numbers = owned
        .whereType<num>()
        .where((v) => v.isFinite && v >= 0)
        .toSet();
    if (numbers.isEmpty) return [];
    final highest = numbers.reduce((a, b) => a > b ? a : b).toInt();
    if (highest > 1000) return [];
    final last = expected != null && expected > highest && expected <= 1000
        ? expected
        : highest;
    final gaps = [
      for (var i = 1; i <= last; i++)
        if (!numbers.contains(i)) i,
    ];
    return gaps.length > 100 ? [] : gaps;
  }

  static List<int> skipped(num? from, num? to, Iterable<int> gaps) =>
      from == null || to == null || from >= to
      ? []
      : (gaps.where((v) => v > from && v < to).toList()..sort());
  static String? skippedText(List<int> numbers, [String noun = 'Book']) {
    if (numbers.isEmpty) return null;
    final sorted = numbers.toList()..sort();
    if (sorted.length == 1) {
      return "$noun ${sorted.single} isn't in your library";
    }
    final range =
        sorted.length > 2 && sorted.last - sorted.first == sorted.length - 1;
    final which = range
        ? '${sorted.first} to ${sorted.last}'
        : '${sorted.take(sorted.length - 1).join(", ")} and ${sorted.last}';
    return "${noun}s $which aren't in your library";
  }

  static String summary(int owned, int missing, int read) {
    final count = missing > 0
        ? '$owned of ${owned + missing} owned'
        : owned == 1
        ? '1 book'
        : '$owned books';
    return read > 0 ? '$count · $read read' : count;
  }
}
