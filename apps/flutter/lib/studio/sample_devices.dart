import '../data/api.dart';
import '../data/biometrics.dart';

class SampleFace implements Biometrics, KeptSecrets {
  SampleFace({this.known});
  final String? known;
  final _kept = <String, String>{};
  @override
  Future<BiometricKind> available() async => BiometricKind.face;
  @override
  Future<bool> confirm(String reason) async => true;
  @override
  Future<void> keep(String name, String secret) async => _kept[name] = secret;
  @override
  Future<String?> release(String name, String reason) async =>
      _kept[name] ?? known;
  @override
  Future<void> forget(String name) async => _kept.remove(name);
  @override
  Future<bool> kept(String name) async => _kept.containsKey(name);
}

class SampleDevices {
  SampleDevices(this.state);
  final String state;
  late bool linked = {
    'trustedPhone',
    'facePhone',
    'newPhone',
    'approval',
  }.contains(state);
  late bool trusted = linked && state != 'newPhone';
  late bool asking = state == 'approval';
  late bool open = state == 'owner';
  late final bool newOwner = state == 'newOwner';
  late final bool appointed = state == 'appointed';
  late String? username = linked || state == 'account' ? 'alex' : null;
  bool asked = false, redeemed = false;
  late bool _keepsSecret = state == 'facePhone';
  static final int _now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
  static final notice = <String, dynamic>{
    'id': 'sign-in:tablet',
    'kind': 'security',
    'at': _now,
    'title': 'New sign-in to your account',
    'body': 'Kitchen iPad signed in to your account.',
    'deviceId': 'tablet',
    'unread': true,
  };
  Json get _approval => {
    'id': 'approval',
    'state': 'waiting',
    'requestedAt': _now,
    'expiresAt': _now + 300,
  };
  final _devices = <Json>[
    {
      'id': 'here',
      'name': 'Alex’s iPhone',
      'kind': 'phone',
      'signedInAt': _now - 900000,
      'lastActiveAt': _now,
      'current': true,
    },
    {
      'id': 'tablet',
      'name': 'Kitchen iPad',
      'kind': 'tablet',
      'signedInAt': _now - 800000,
      'lastActiveAt': _now - 5400,
      'current': false,
    },
    {
      'id': 'laptop',
      'name': 'Safari on Mac',
      'kind': 'browser',
      'signedInAt': _now - 700000,
      'lastActiveAt': _now - 200000,
      'current': false,
    },
    {'id': 'old', 'kind': 'unknown', 'current': false},
    {
      'id': 'old-tv',
      'name': 'sdk_google_atv64_x86_64',
      'kind': 'tv',
      'current': false,
    },
    {
      'id': 'old-laptop',
      'name': 'Firefox on Windows',
      'kind': 'browser',
      'signedInAt': _now - 20000000,
      'lastActiveAt': _now - 12000000,
      'current': false,
    },
  ];

  List<Json> list({required bool paired, String? reading}) => [
    ..._devices,
    if (paired)
      {
        'id': 'sample-tv',
        'name': 'Studio TV',
        'kind': 'tv',
        'lastActiveAt': _now,
        'current': false,
        'reading': ?reading,
      },
  ];

  Object? reply(String method, String path, Json body) {
    final parts = path.split('/');
    switch ((method, path)) {
      case ('POST', 'me/devices/sign-out-others'):
        if (!trusted && body['password'] == null) return null;
        _devices.removeWhere((d) => d['current'] != true);
        return true;
      case ('GET', 'me/admin'):
        return {
          'linked': linked,
          'trusted': trusted,
          'open': open,
          'canLink': open && !linked,
          'canAsk': linked && !trusted,
          'password': username != null || !newOwner && !appointed,
          'passkey': false,
          'deviceSecret': _keepsSecret,
          'afterCode': redeemed && !linked,
          'unclaimed': !linked && (newOwner || appointed || state == 'owner'),
          if (appointed && !linked) 'appointedUntil': _now + 3600,
          if (asked) 'approval': _approval,
        };
      case ('POST', 'me/admin/open') when trusted:
        if (body['password'] == 'wrong') return null;
        open = true;
        return <String, dynamic>{};
      case ('POST', 'me/admin/account') when !linked:
        if (!appointed && !redeemed) return null;
        username = body['username'] as String?;
        linked = trusted = true;
        redeemed = false;
        _keepsSecret = body['deviceSecret'] == true;
        return <String, dynamic>{
          'recoveryCode': 'Studio-only-recovery-code-do-not-use-000000',
          if (_keepsSecret) 'deviceSecret': 'k' * 43,
        };
      case ('POST', 'me/password'):
        if (body['password'] == 'wrong') return null;
        _devices.removeWhere((d) => d['current'] != true);
        return <String, dynamic>{
          'recoveryCode': 'Studio-only-recovery-code-do-not-use-111111',
        };
      case ('POST', 'me/admin/request') when linked && !trusted:
        asked = true;
        return _approval;
      case ('GET', 'me/admin/requests') when trusted:
        return {
          'requests': [
            if (asking)
              {
                'id': 'approval',
                'device': 'Alex’s new iPhone',
                'kind': 'phone',
                'account': 'Alex',
                'requestedAt': _now,
                'expiresAt': _now + 300,
              },
          ],
        };
      case ('POST', 'me/admin/requests/approval') when asking:
        if (body['password'] == 'wrong') return null;
        asking = false;
        return true;
      case ('POST', 'admin/link'):
        if (body['password'] == 'wrong') return null;
        linked = trusted = true;
        redeemed = false;
        _keepsSecret = newOwner && body['deviceSecret'] == true;
        return <String, dynamic>{if (_keepsSecret) 'deviceSecret': 'k' * 43};
      case ('DELETE', 'admin/link') || ('DELETE', 'admin/trusted-devices/here'):
        linked = trusted = false;
        return true;
      case ('GET', 'admin/trusted-devices'):
        return {
          if (linked) 'account': 'Alex',
          'devices': [
            if (trusted) {..._devices.first, 'trustedAt': _now - 60},
          ],
        };
      case ('GET', final reader) when reader.startsWith('admin/readers/'):
        return {
          'devices': [
            for (final device in _devices)
              {
                for (final key in ['id', 'name', 'kind', 'lastActiveAt'])
                  key: ?device[key],
              },
          ],
        };
    }
    if (parts.length < 3 || !path.startsWith('me/devices/')) return null;
    final device = _devices.where((d) => d['id'] == parts[2]).firstOrNull;
    if (device == null) return null;
    if (method == 'PUT') {
      device['name'] = body['name'];
      return true;
    }
    if (method == 'DELETE') {
      _devices.remove(device);
      return true;
    }
    return parts.last == 'test' ? {'sent': true} : null;
  }
}
