import 'server_care.dart';
import 'wire_values.dart';

class ServerNights {
  ServerNights.from(Json data)
    : running = _backups(data)['running'] == true,
      last = _backups(data)['last'] as int?,
      next = _backups(data)['next'] as int?,
      missed = _backups(data)['missedNights'] as int? ?? 0,
      _now = _clock(data)['now'] as int,
      _offset = _clock(data)['offset'] as int;

  static Json _backups(Json data) => data['backups'] as Json;
  static Json _clock(Json data) => data['clock'] as Json;

  static const _day = 86400, _morning = 6;

  final bool running;
  final int? last, next;
  final int missed;
  final int _now, _offset;

  bool get lastNight => switch (last) {
    final at? =>
      _sameClock(at) &&
          _hour(at) < _morning &&
          (at + _offset) ~/ _day == (_now + _offset) ~/ _day,
    null => false,
  };

  bool get nextTonight => switch (next) {
    final at? => _sameClock(at) && _hour(at) < _morning && at - _now < _day,
    null => false,
  };

  int _hour(int at) => (at + _offset) % _day ~/ 3600;

  bool _sameClock(int at) => [_now, at].every(
    (moment) =>
        DateTime.fromMillisecondsSinceEpoch(
          moment * 1000,
        ).timeZoneOffset.inSeconds ==
        _offset,
  );
}

class ServerGlance {
  ServerGlance.from(Json data)
    : alerts = ServerAlert.all(data),
      setAside = ServerAlert.setAside(data),
      messages = data['messages'] as int,
      people = data['people'] as int,
      invited = data['invited'] as int,
      devices = data['devices'] as int?,
      books = data['books'] as int?,
      musicFolders = data['musicFolders'] as int?,
      plugins = data['plugins'] as int,
      nights = ServerNights.from(data);

  final List<ServerAlert> alerts, setAside;
  final int messages, people, invited, plugins;
  final int? devices, books, musicFolders;
  final ServerNights nights;
}
