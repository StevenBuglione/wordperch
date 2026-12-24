import '../data/api.dart';

class SampleUpdates {
  static const _news = [
    'Your notes from a book now open next to the page they came from.',
    'Listening picks up at the same sentence on every device.',
    'Large libraries open twice as fast.',
  ];
  static const _steps = [
    ('asked', 0),
    ('preparing', 12),
    ('trying', 30),
    ('trying', 42),
    ('backingUp', 56),
    ('restarting', 70),
    ('restarting', 74),
    ('checking', 88),
    ('done', 100),
  ];

  final int _start = DateTime.now().millisecondsSinceEpoch ~/ 1000;
  bool _automatic = true, _updated = false, _goingBack = false;
  int? _step;

  String get _current => _updated ? '0.2.0' : '0.1.0';
  String get _target => _goingBack ? '0.1.0' : '0.2.0';

  Json? get _change => switch (_step) {
    null => null,
    final step => {
      'kind': _goingBack ? 'back' : 'update',
      'version': _target,
      'state': _steps[step].$1,
      'percent': _steps[step].$2,
      'automatic': false,
      'at': _start,
    },
  };

  Json _shown() => {
    'current': _current,
    'latest': '0.2.0',
    'newer': !_updated,
    'notes': 'https://example.test/notes',
    'checkedAt': _start - 7200,
    'checks': true,
    'install': 'managed',
    'whatsNew': _news,
    'automatic': _automatic,
    'back': _updated
        ? {'version': '0.1.0', 'since': _start, 'keepsWriting': false}
        : null,
    'change': _change,
  };

  void _move() {
    final step = _step;
    if (step == null || step == _steps.length - 1) return;
    _step = step + 1;
    if (_step == _steps.length - 1) _updated = !_goingBack;
  }

  Json _begin({required bool back}) {
    _goingBack = back;
    _step = 0;
    return _shown();
  }

  Json? reply(String method, String path, Object? input) {
    switch ((method, path)) {
      case ('GET', 'admin/server-update'):
        final shown = _shown();
        _move();
        return shown;
      case ('POST', 'admin/server-update'):
        return _begin(back: false);
      case ('POST', 'admin/server-update/back'):
        return _begin(back: true);
      case ('PUT', 'admin/server-update/automatic'):
        if (input case {'on': final bool on}) _automatic = on;
        return _shown();
    }
    return null;
  }
}
