import 'news.dart';

class AlertPolicy {
  AlertPolicy(this.form, this.values);
  final String form;
  final Values values;
  static const types = {
    'newBooks': {'book', 'books'},
    'xray': {'xray'},
    'admin': {'admin', 'reply'},
    'helpers': {'helper'},
  };
  static const preferences = [
    'notify.newBooks',
    'notify.xray',
    'notify.admin',
    'notify.helpers',
    'notify.quiet',
    'notify.whileReading',
    'notify.reminder',
  ];

  String? _choice(String name) => values['alerts.pref.notify.$name'];
  bool get enabled => values['alerts.device'] == 'on';
  Set<String> get routed => {
    for (final item in types.entries)
      if (_choice(item.key) == 'every' ||
          _choice(item.key) == 'phone' && form == 'phone')
        ...item.value,
  };
  bool held({required bool reading, required int hour}) {
    if (reading && _choice('whileReading') != 'alert') return true;
    final quiet = (_choice('quiet') ?? '22-7')
        .split('-')
        .map(int.tryParse)
        .toList();
    if (quiet case [final int from, final int to]) {
      return from > to ? hour >= from || hour < to : hour >= from && hour < to;
    }
    return false;
  }

  ({List<News> show, int seen})? fresh(
    List<News> items, {
    required bool reading,
    required int hour,
  }) {
    final seen = int.tryParse(values['alerts.seen'] ?? '');
    if (seen == null || !enabled) return null;
    final kinds = routed;
    final fresh =
        items
            .where(
              (n) =>
                  n.unread &&
                  n.at > seen &&
                  (n.security || kinds.contains(n.kind)),
            )
            .toList()
          ..sort((a, b) => a.at.compareTo(b.at));
    if (fresh.isEmpty) return null;
    return (
      seen: fresh.last.at,
      show: _latest(
        held(reading: reading, hour: hour)
            ? fresh.where((n) => n.security).toList()
            : fresh,
      ),
    );
  }

  static List<News> _latest(List<News> items) =>
      items.skip(items.length > 3 ? items.length - 3 : 0).toList();

  static int day(int seconds, int offsetMinutes) =>
      ((seconds + offsetMinutes * 60) / 86400).floor();
  List<int> reminders({
    required int now,
    required int offsetMinutes,
    int slackSeconds = 0,
  }) {
    final time = _choice('reminder');
    if (!enabled ||
        form == 'computer' ||
        time == null ||
        !const {'19:00', '20:00', '21:00', '22:00'}.contains(time)) {
      return [];
    }
    final today = day(now, offsetMinutes);
    final skip =
        values['alerts.readDay'] == '$today' ||
        values['alerts.remindedDay'] == '$today';
    final first =
        today * 86400 +
        int.parse(time.substring(0, 2)) * 3600 -
        offsetMinutes * 60;
    final result = <int>[];
    for (int i = skip ? 1 : 0; i <= 7 && result.length < 7; i++) {
      final at = first + i * 86400;
      if (at > now - slackSeconds) result.add(at > now + 5 ? at : now + 5);
    }
    return result;
  }
}
