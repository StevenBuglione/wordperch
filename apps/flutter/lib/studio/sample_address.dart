import '../data/api.dart';

class SampleAddress {
  static const _day = 86400;
  static const _steps = [
    ('starting', 5),
    ('signIn', 15),
    ('signIn', 15),
    ('signIn', 15),
    ('certificate', 60),
    ('checking', 85),
    ('ready', 100),
  ];

  String? _reach;
  int _step = 0;

  Json _shown() {
    final (phase, percent) = _reach == null ? ('off', 0) : _steps[_step];
    final ready = phase == 'ready';
    return {
      'available': true,
      'reach': _reach,
      'phase': phase,
      'percent': percent,
      'link': phase == 'signIn' ? 'https://example.test/sign-in' : null,
      'origin': ready ? 'https://shelf-4k2m9x.sample.example.test' : null,
      'signedInUntil': ready
          ? DateTime.now().millisecondsSinceEpoch ~/ 1000 + 180 * _day
          : null,
      'endsSoon': false,
    };
  }

  Json? reply(String method, String path, Object? input) {
    if (path != 'admin/server-address') return null;
    if (method == 'PUT' && input is Json) {
      _reach = input['reach'] as String?;
      _step = 0;
      return _shown();
    }
    final shown = _shown();
    if (_reach != null && _step < _steps.length - 1) _step++;
    return shown;
  }
}
