import '../data/api.dart';

class SampleCopies {
  static const _key = '4HKQ-9TWC-7NYD-PX3G-RM6E-VJ4A-C9FT-7QKX';
  static const _size = 1240000000;

  bool _on = false, _shown = false;
  int? _last, _sent;

  void send() => _sent = _on ? 0 : null;

  void step(int now) {
    final sent = _sent;
    if (sent == null) return;
    _sent = sent < 4 ? sent + 1 : null;
    if (sent == 4) _last = now;
  }

  Json? get state => !_on && !_shown
      ? null
      : {
          'address': 'https://s3.example.com',
          'bucket': 'home-backups',
          'region': 'us-east-1',
          'keyId': 'SAMPLEKEY',
          'on': _on,
          'unconfirmed': _shown,
          'last': _last == null
              ? null
              : {'number': 1, 'madeAt': _last, 'sentAt': _last, 'bytes': _size},
          'sending': _sent == null
              ? null
              : {'done': _sent! * _size ~/ 4, 'total': _size},
          'problem': null,
          'goneAt': null,
        };

  Json copies(int now) => {
    'copies': [
      for (final (number, days) in [(14, 0), (13, 1), (12, 2), (7, 9)])
        {
          'copy': 'sample-$number',
          'number': number,
          'madeAt': now - days * 86400,
          'bytes': _size + number * 2500000,
          'books': number == 7 ? 0 : 38,
          'complete': number != 12,
        },
    ],
  };

  Json? reply(String method, String path, Json Function() backups, int now) {
    switch ((method, path)) {
      case ('PUT', 'admin/backup-storage'):
        final first = !_on;
        _shown = _shown || first;
        return {'recoveryKey': first ? _key : null, 'backups': backups()};
      case ('DELETE', 'admin/backup-storage'):
        _on = _shown = false;
        _last = _sent = null;
        return backups();
      case ('POST', 'admin/backup-storage/recovery-key'):
        _shown = true;
        return {'recoveryKey': _key, 'backups': backups()};
      case ('POST', 'admin/backup-storage/confirm'):
        _shown = false;
        _on = true;
        send();
        return backups();
      case ('POST', 'admin/backup-storage/find'):
        return copies(now);
    }
    return null;
  }
}
