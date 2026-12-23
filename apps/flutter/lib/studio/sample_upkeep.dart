import '../data/api.dart';
import 'sample_copies.dart';

class SampleUpkeep {
  static const _day = 86400;

  final int _start = DateTime.now().millisecondsSinceEpoch ~/ 1000;
  final _alerts = <Json>[], _setAside = <Json>[];
  final _saved = <Json>[];
  final _copies = SampleCopies();
  final Json? Function() storagePlugin;
  Json? _restore, _running;
  int _number = 0;
  int? _fetched;

  SampleUpkeep({required this.storagePlugin}) {
    for (final (days, origin) in [
      (0, 'nightly'),
      (1, 'nightly'),
      (2, 'manual'),
      (3, 'before-restore'),
      (9, 'nightly'),
    ]) {
      _add(origin, _start - days * _day - 5 * 3600);
    }
    _saved.sort((a, b) => (b['at'] as int).compareTo(a['at'] as int));
    _alerts.addAll([
      _alert('backup_failed', action: 'back_up'),
      _alert('disk_full', name: '93%', action: 'open_backups'),
      _alert('library_silent', name: 'Kavita', action: 'open_libraries'),
      _alert('approval_waiting', name: 'Maps', action: 'open_plugins'),
      _alert('server_update', name: '0.2.0', action: 'open_update'),
    ]);
  }

  Json _alert(String kind, {required String action, String name = ''}) => {
    'id': kind,
    'kind': kind,
    'since': _start - 7200,
    'name': name,
    'action': action,
  };

  void _add(String origin, int at) => _saved.insert(0, {
    'name': 'sample-backup-${++_number}',
    'origin': origin,
    'at': at,
    'bytes': 1240000000 + _number * 2500000,
  });

  void backUp() {
    _running = {'state': 'running', 'done': 0, 'total': 4};
    for (final list in [_alerts, _setAside]) {
      list.removeWhere((a) => a['kind'] == 'backup_failed');
    }
  }

  Json _care() => {
    'alerts': [..._alerts],
    'setAside': [..._setAside],
  };

  Json _backups() => {
    'backups': [..._saved],
    'running': _running,
    'nightly': true,
    'restore': _restore,
    'storage': _copies.state,
    'storagePlugin': storagePlugin(),
    'fetching': _fetched == null
        ? null
        : {'done': _fetched! * 310000000, 'total': 1240000000},
  };

  void _step() {
    if (_running case final running?) {
      final done = (running['done'] as int) + 1;
      _running = done > 4 ? null : {...running, 'done': done};
      if (done > 4) {
        _add('manual', _start + _number);
        _copies.send();
      }
    }
    _copies.step(_start);
    if (_fetched case final fetched?) {
      _fetched = fetched < 4 ? fetched + 1 : null;
      if (fetched == 4) _putBack('sample-copy');
      return;
    }
    if (_restore case final restore?) {
      _restore = {
        ...restore,
        'state': restore['state'] == 'preparing' ? 'restarting' : 'done',
        'accessKept': true,
        'passwords': ['Ann', 'Bea'],
        'passkeys': ['Bea'],
      };
    }
  }

  void _putBack(String name) {
    _add('before-restore', _start + _number);
    _restore = {'backup': name, 'state': 'preparing', 'at': _start + _number};
  }

  Json? reply(String method, String path) {
    if (_copies.reply(method, path, _backups, _start) case final answer?) {
      return answer;
    }
    final parts = path.split('/');
    switch ((method, parts)) {
      case ('GET', ['admin', 'backups']):
        final found = _backups();
        _step();
        return found;
      case ('GET', ['admin', 'backups', _]):
        return {
          'passwords': ['Ann', 'Bea'],
          'passkeys': ['Bea'],
        };
      case ('DELETE', ['admin', 'backups', final name]):
        _saved.removeWhere((b) => b['name'] == name);
        return _backups();
      case ('POST', ['admin', 'backups', final name, 'restore']):
        _putBack(name);
        return _backups();
      case ('POST', ['admin', 'backup-storage', 'copy']):
        backUp();
        return _backups();
      case ('POST', ['admin', 'backup-storage', 'restore']):
        _fetched = 0;
        return _backups();
      case ('GET', ['admin', 'alerts']):
        return _care();
      case ('POST', ['admin', 'alerts', final id, 'snooze']):
        _setAside.addAll(_alerts.where((a) => a['id'] == id));
        _alerts.removeWhere((a) => a['id'] == id);
        return _care();
      case ('GET', ['admin', 'server-update']):
        return {
          'current': '0.1.0',
          'latest': '0.2.0',
          'newer': true,
          'notes': 'https://example.test/notes',
          'checkedAt': _start - 7200,
          'checks': true,
          'install': 'container',
        };
    }
    return null;
  }
}
