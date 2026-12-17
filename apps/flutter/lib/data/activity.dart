import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show FinishChange, GoalsChange;
import 'discovery.dart';

class ReadingActivity {
  ReadingActivity.fromJson(Json json)
    : today = json['today'] as int,
      zone = json['zone'] as String,
      minutes = json['minutesToday'] as int? ?? 0,
      streak = (json['streak'] as Json?)?['days'] as int? ?? 0,
      speed = json['wordsPerMinute'] as int?,
      days = items(json, 'days'),
      books = items(json, 'books'),
      goals = json['goals'] as Json? ?? {},
      periods = {
        for (final period in ['week', 'month', 'year'])
          period: json[period] as Json? ?? {},
      };
  final int today, minutes, streak;
  final String zone;
  final int? speed;
  final Json goals;
  final Map<String, Json> periods;
  final List<Json> days, books;
  int get revision => goals['revision'] as int? ?? 0;
  DateTime day(int number) => DateTime.utc(1970, 1, 1 + number);
}

class Activity {
  const Activity(this.api);
  final Api api;
  String get offset {
    final minutes = DateTime.now().timeZoneOffset.inMinutes;
    String two(int n) => n.toString().padLeft(2, '0');
    return '${minutes < 0 ? '-' : '+'}${two(minutes.abs() ~/ 60)}:${two(minutes.abs() % 60)}';
  }

  Future<ReadingActivity> read() async => ReadingActivity.fromJson(
    await api.get(Operation.readingStats, query: {'zone': offset}),
  );
  Future<void> goals(int revision, {int? minutes, int? books}) async {
    await ApiCalls(api).setReadingGoals(
      body: GoalsChange(
        revision: revision,
        minutesPerDay: minutes,
        booksPerYear: books,
      ),
    );
  }

  Future<void> finish(String id, {int? at, DateTime? date}) async {
    if (at == null && date == null) throw ArgumentError('Choose a finish');
    final noon = date == null
        ? null
        : DateTime.utc(
                date.year,
                date.month,
                date.day,
                12,
              ).millisecondsSinceEpoch ~/
              1000;
    await ApiCalls(api).changeFinish(
      body: FinishChange(bookId: id, at: at, to: noon),
    );
  }
}
