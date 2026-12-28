import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/admin_door.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/left_places.dart';
import 'package:wordperch_playground/data/offline/signed_out.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/this_device.dart';
import 'package:wordperch_playground/domain/alert_policy.dart';
import 'package:wordperch_playground/domain/device_groups.dart';
import 'package:wordperch_playground/domain/news.dart';
import 'package:wordperch_playground/domain/settings_map.dart';
import 'package:wordperch_playground/reader/devices/words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

import 'queue_fixture.dart';

final server = Uri.parse('https://reader.invalid');

class _Files implements BookFiles {
  final data = <String, String>{};
  @override
  dynamic noSuchMethod(Invocation call) {
    final name = call.positionalArguments.first as String;
    if (call.memberName == #remove) {
      data.remove(name);
      return Future<void>.value();
    }
    return Future<String?>.value(data[name]);
  }
}

class _Phone implements Biometrics {
  _Phone([this.kind = BiometricKind.face]);
  final BiometricKind kind;
  final secrets = <String, String>{};
  bool cancels = false, full = false;
  @override
  Future<BiometricKind> available() async => kind;
  @override
  Future<bool> confirm(String reason) async =>
      fail('Opening the server never trusts a bare confirmation');
  @override
  Future<void> keep(String name, String secret) async {
    if (full) throw const BiometricFailure();
    secrets[name] = secret;
  }

  @override
  Future<String?> release(String name, String reason) async =>
      cancels ? null : secrets[name];
  @override
  Future<void> forget(String name) async => secrets.remove(name);
}

class _Jar implements SessionCookies {
  bool cleared = false;
  @override
  Future<String?> load(Uri address) async =>
      cleared ? null : 'wordperch-reader=held';
  @override
  Future<void> accept(Uri address, List<String> cookies) async {}
  @override
  Future<void> clear() async => cleared = true;
}

typedef FakeServer = Object? Function(String method, String path, Json body);

Api serve(FakeServer reply, {SessionCookies? jar}) {
  final api = Api(
    server,
    cookies: jar,
    client: MockClient((r) async {
      final result = reply(
        r.method,
        r.url.path.substring('/api/v2/'.length),
        r.body.isEmpty ? {} : jsonDecode(r.body) as Json,
      );
      return switch (result) {
        (final int status, final String code) => http.Response(
          jsonEncode({'code': code}),
          status,
        ),
        null => http.Response('', 204),
        _ => http.Response(jsonEncode(result), 200),
      };
    }),
  );
  addTearDown(api.close);
  return api;
}

const _trusted = AdminAccess(
  linked: true,
  trusted: true,
  open: false,
  canLink: false,
  canAsk: false,
  password: true,
  passkey: false,
  deviceSecret: true,
);

SignedInDevice device(
  String id,
  SignedInDeviceKind kind, {
  bool here = false,
  DateTime? active,
  DateTime? signedIn,
}) => SignedInDevice(
  id: id,
  kind: kind,
  current: here,
  lastActiveAt: _seconds(active),
  signedInAt: _seconds(signedIn),
);

int? _seconds(DateTime? at) =>
    at == null ? null : at.millisecondsSinceEpoch ~/ 1000;

void main() {
  test('devices are grouped once each, with this one apart', () {
    final now = DateTime(2026, 12, 22);
    final groups = DeviceGroups([
      device('here', SignedInDeviceKind.phone, here: true),
      device('tablet', SignedInDeviceKind.tablet, active: now),
      device('phone', SignedInDeviceKind.phone, active: now),
      device('tv', SignedInDeviceKind.tv, active: now),
      device('web', SignedInDeviceKind.browser, active: now),
      device('old', SignedInDeviceKind.unknown, active: now),
    ], now);
    expect(groups.here!.id, 'here');
    expect(groups.handhelds.map((d) => d.id), ['tablet', 'phone']);
    expect(groups.tvs.single.id, 'tv');
    expect(groups.browsers.single.id, 'web');
    expect(groups.unknown.single.id, 'old');
    expect(groups.unused, isEmpty);
    expect(groups.alone, isFalse);
    expect(
      DeviceGroups([
        device('here', SignedInDeviceKind.phone, here: true),
      ], now).alone,
      isTrue,
    );
  });

  test('a device unused for 90 days is set apart and still listed once', () {
    final now = DateTime(2026, 12, 22);
    DateTime ago(int days) => now.subtract(Duration(days: days));
    final groups = DeviceGroups([
      device('here', SignedInDeviceKind.phone, here: true),
      device('used', SignedInDeviceKind.tv, active: ago(89)),
      device('stale', SignedInDeviceKind.tv, active: ago(91)),
      device('fresh', SignedInDeviceKind.browser, signedIn: ago(2)),
      device('never', SignedInDeviceKind.unknown),
    ], now);
    expect(groups.here!.id, 'here');
    expect(groups.tvs.single.id, 'used');
    expect(groups.browsers.single.id, 'fresh');
    expect(groups.unknown, isEmpty);
    expect(groups.unused.map((d) => d.id), ['stale', 'never']);
    expect(groups.alone, isFalse);
  });

  test('an emulator is not shown by its build name', () {
    for (final name in ['sdk_google_atv64_x86_64', 'sdk_gphone64_arm64']) {
      expect(isEmulatorName(name), isTrue);
    }
    for (final name in ['BRAVIA 4K VH2', 'SM-S921B', 'Alex’s iPhone', 'TV']) {
      expect(isEmulatorName(name), isFalse);
    }
  });

  test('a browser is named in the language of the app', () {
    const spanish = ReaderStrings('es');
    String title(String name, SignedInDeviceKind kind) =>
        deviceTitle(spanish, name, kind);
    expect(
      title('Chrome on Linux', SignedInDeviceKind.browser),
      'Chrome en Linux',
    );
    expect(title('Ada on tour', SignedInDeviceKind.browser), 'Ada on tour');
    expect(title('Ada on iPad', SignedInDeviceKind.tablet), 'Ada on iPad');
  });

  test('a name alone tells which sign a device gets', () {
    for (final (name, kind) in [
      ('Alex’s iPad', SignedInDeviceKind.tablet),
      ('Galaxy Tab S11', SignedInDeviceKind.tablet),
      ('Pixel Tablet', SignedInDeviceKind.tablet),
      ('Alex’s iPhone', SignedInDeviceKind.phone),
      ('Pixel 11', SignedInDeviceKind.phone),
      ('Safari on iPhone', SignedInDeviceKind.browser),
      ('Chrome on Windows', SignedInDeviceKind.browser),
      ('Living Room TV', SignedInDeviceKind.tv),
      ('Bedside', SignedInDeviceKind.unknown),
      ('SM-S921B', SignedInDeviceKind.unknown),
      (null, SignedInDeviceKind.unknown),
    ]) {
      expect(kindSaidBy(name), kind, reason: name);
    }
  });

  test('a browser is named in the language of the app', () {
    const english = ReaderStrings('en'), spanish = ReaderStrings('es');
    expect(deviceSaid(english, 'Chrome on Linux'), 'Chrome on Linux');
    expect(deviceSaid(spanish, 'Chrome on Linux'), 'Chrome en Linux');
    expect(deviceSaid(spanish, 'Safari on iPhone'), 'Safari en iPhone');
    expect(deviceSaid(spanish, 'Books on the shelf'), 'Books on the shelf');
    expect(deviceSaid(spanish, null), isNull);
  });

  test('last activity reads as people say it', () {
    final now = DateTime(2026, 12, 22, 12);
    LastSeen unit(Duration ago) =>
        lastSeen(now.subtract(ago).millisecondsSinceEpoch ~/ 1000, now).unit;
    expect(lastSeen(null, now).unit, LastSeen.never);
    expect(unit(const Duration(minutes: 5)), LastSeen.now);
    expect(unit(const Duration(minutes: 30)), LastSeen.minutes);
    expect(unit(const Duration(hours: 3)), LastSeen.hours);
    expect(unit(const Duration(hours: 13)), LastSeen.yesterday);
    expect(unit(const Duration(days: 3)), LastSeen.days);
    expect(unit(const Duration(days: 40)), LastSeen.date);
  });

  test('a device name travels as plain header text', () {
    final headers = deviceHeaders('phone', ' Zoë’s\nphone ');
    expect(headers['X-WordPerch-Device-Kind'], 'phone');
    final sent = headers['X-WordPerch-Device-Name']!;
    expect(sent, matches(RegExp(r'^[\x21-\x7e]+$')));
    expect(Uri.decodeComponent(sent), 'Zoë’s\nphone');
    expect(deviceHeaders('tv', ' ').length, 1);
  });

  test('every request says which device it comes from', () async {
    final seen = <String?>[];
    final api = Api(
      server,
      device: Future.value(deviceHeaders('tablet', 'iPad')),
      client: MockClient((r) async {
        seen.add(r.headers['X-WordPerch-Device-Name']);
        return http.Response('{}', 200);
      }),
    );
    addTearDown(api.close);
    await api.get(Operation.capabilities);
    expect(seen, ['iPad']);
  });

  group('after a sign-out', () {
    late MemoryStore store;
    late _Files files;
    late _Jar jar;
    final owner = ownerKey(server, 'ada', display: false);
    setUp(() {
      store = MemoryStore();
      files = _Files();
      jar = _Jar();
      store.data.addAll({
        'notes.lastReader': owner,
        'saved.placesListed': '1',
        'saved.books': jsonEncode([
          for (final id in ['read', 'waiting'])
            {
              'bookId': id,
              'title': id,
              'author': 'A',
              'editionId': 'e',
              'savedAt': 1,
              'bytes': 1,
              'pages': 1,
              if (id == 'waiting') 'placeUnsent': true,
            },
        ]),
      });
      for (final id in ['read', 'waiting']) {
        files.data['book-$id'] = '{}';
        files.data['page-$id-1'] = 'page';
      }
      files.data['book-waiting'] = jsonEncode({
        'bookId': 'waiting',
        'title': 'waiting',
        'editionId': 'e',
        'manifest': {
          'editionId': 'e',
          'title': 'waiting',
          'chapters': <Json>[],
        },
        'savedAt': 1,
        'texts': <String, String>{},
        'placeUnsent': true,
        'place': {'href': 'b', 'offset': 7, 'revision': 2},
      });
    });

    var chosen = 0;
    setUp(() => chosen = 2);
    Future<bool> leave(Object? state, _Phone phone) {
      final api = serve((_, _, _) => state, jar: jar);
      return leaveIfSignedOutRemotely(
        api,
        store: () => store,
        files: () => files,
        door: AdminDoor(api, biometrics: phone),
        adding: () async => chosen = 0,
      );
    }

    test('from another device, saved books and trust go and an unsent place '
        'waits', () async {
      final phone = _Phone();
      final name = AdminDoor(serve((_, _, _) => null)).secretName;
      phone.secrets[name] = 'secret';
      expect(await leave({'state': 'signed_out_remotely'}, phone), isTrue);
      expect(files.data, isEmpty);
      expect(chosen, 0);
      expect(store.data['saved.books'], isNull);
      expect(store.data[LeftPlaces.keyFor(owner)], contains('waiting'));
      expect(store.data['notes.lastReader'], isNull);
      expect(phone.secrets, isEmpty);
      expect(jar.cleared, isTrue);
    });

    test('an expired sign-in or no answer deletes nothing', () async {
      for (final state in [
        {'state': 'signed_out'},
        {'state': 'signed_in'},
        (503, 'busy'),
      ]) {
        expect(await leave(state, _Phone()), isFalse);
        expect(chosen, 2);
      }
      expect(files.data.length, 4);
      expect(jar.cleared, isFalse);
    });

    test('books that could not be deleted are tried again later', () async {
      store.denied = true;
      expect(await leave({'state': 'signed_out_remotely'}, _Phone()), isFalse);
      expect(jar.cleared, isFalse);
    });
  });

  group('opening Your server', () {
    test('sends only the secret the phone released', () async {
      final phone = _Phone();
      final sent = <Json>[];
      final door = AdminDoor(
        serve((_, _, body) {
          sent.add(body);
          return <String, dynamic>{};
        }),
        biometrics: phone,
      );
      phone.secrets[door.secretName] = 'secret';
      expect(await door.openHere(_trusted, 'Open'), DoorResult.opened);
      expect(sent.single['deviceSecret'], 'secret');
      expect(sent.single['password'], isNull);
      phone.cancels = true;
      expect(await door.openHere(_trusted, 'Open'), DoorResult.needsPassword);
      expect(sent.length, 1);
    });

    test('a refused secret is forgotten and the password asked', () async {
      final phone = _Phone();
      final door = AdminDoor(
        serve((_, _, _) => (403, 'admin_proof_rejected')),
        biometrics: phone,
      );
      phone.secrets[door.secretName] = 'stale';
      expect(await door.openHere(_trusted, 'Open'), DoorResult.needsPassword);
      expect(phone.secrets, isEmpty);
      expect(await door.openWithPassword('no'), DoorResult.wrongPassword);
    });

    test('the password renews the secret only on a phone that can', () async {
      final asked = <Object?>[];
      Api api() => serve((_, _, body) {
        asked.add(body['newDeviceSecret']);
        return {if (body['newDeviceSecret'] == true) 'deviceSecret': 'new'};
      });
      final phone = _Phone();
      final door = AdminDoor(api(), biometrics: phone);
      expect(await door.openWithPassword('yes'), DoorResult.opened);
      expect(phone.secrets[door.secretName], 'new');
      final plain = AdminDoor(api(), biometrics: _Phone(BiometricKind.none));
      expect(await plain.openWithPassword('yes'), DoorResult.opened);
      expect(asked, [true, null]);
    });

    test('locked and untrusted answers are told apart', () async {
      for (final (code, status, result) in [
        ('admin_locked', 429, DoorResult.locked),
        ('admin_device_not_trusted', 403, DoorResult.notTrusted),
      ]) {
        final door = AdminDoor(
          serve((_, _, _) => (status, code)),
          biometrics: _Phone(),
        );
        expect(await door.openWithPassword('yes'), result);
      }
    });

    test('linking says when the phone could not keep the secret', () async {
      final phone = _Phone()..full = true;
      final door = AdminDoor(
        serve((_, _, _) => {'deviceSecret': 'new'}),
        biometrics: phone,
      );
      expect(await door.link('yes'), isFalse);
      phone.full = false;
      expect(await door.link('yes'), isTrue);
    });

    test('linking sends the password that was just entered', () async {
      final sent = <Json>[];
      final door = AdminDoor(
        serve((_, _, body) {
          sent.add(body);
          return {'deviceSecret': 'new'};
        }),
        biometrics: _Phone(),
      );
      await door.link(' with spaces ');
      expect(sent.single, {'password': ' with spaces ', 'deviceSecret': true});
    });

    test('a code just entered links without a password', () async {
      final sent = <Json>[];
      final phone = _Phone();
      final door = AdminDoor(
        serve((_, _, body) {
          sent.add(body);
          return {'deviceSecret': 'new'};
        }),
        biometrics: phone,
      );
      expect(await door.linkAfterCode(password: false), NewAdminResult.ready);
      expect(sent.single, {'afterCode': true, 'deviceSecret': true});
      expect(phone.secrets[door.secretName], 'new');
    });

    test('a new account sends one request and keeps its secret', () async {
      final sent = <(String, Json)>[];
      final phone = _Phone();
      AdminDoor door(Biometrics phone) => AdminDoor(
        serve((method, path, body) {
          sent.add(('$method $path', body));
          return {
            'recoveryCode': 'saved',
            if (body['deviceSecret'] == true) 'deviceSecret': 'new',
          };
        }),
        biometrics: phone,
      );
      final here = door(phone);
      expect(
        await here.createAccount('ada', 'words', afterCode: false),
        'saved',
      );
      expect(phone.secrets[here.secretName], 'new');
      expect(sent.single.$1, endsWith('me/admin/account'));
      expect(sent.single.$2, {
        'username': 'ada',
        'password': 'words',
        'deviceSecret': true,
      });
      final full = door(_Phone()..full = true);
      expect(
        await full.createAccount('ada', 'words', afterCode: true),
        'saved',
      );
      expect(sent.last.$2['afterCode'], isTrue);
      final plain = door(_Phone(BiometricKind.none));
      await plain.createAccount('ada', 'words', afterCode: false);
      expect(sent.last.$2['deviceSecret'], isFalse);
    });

    group('a new password', () {
      final sent = <Json>[];
      Object answer = {'recoveryCode': 'fresh'};
      late _Phone phone;
      late AdminDoor door;
      setUp(() {
        sent.clear();
        answer = {'recoveryCode': 'fresh'};
        phone = _Phone();
        door = AdminDoor(
          serve((method, path, body) {
            expect('$method $path', 'POST me/password');
            sent.add(body);
            return answer;
          }),
          biometrics: phone,
        );
        phone.secrets[door.secretName] = 'held';
      });

      test('needs only the phone’s own secret', () async {
        expect(await door.choosePasswordHere('new words', 'why'), (
          outcome: DoorResult.opened,
          code: 'fresh',
        ));
        expect(sent.single, {
          'newPassword': 'new words',
          'deviceSecret': 'held',
        });
        expect(phone.secrets[door.secretName], 'held');
      });

      test('sends nothing when the phone’s prompt is dismissed', () async {
        phone.cancels = true;
        final result = await door.choosePasswordHere('new words', 'why');
        expect(result.outcome, DoorResult.needsPassword);
        expect(sent, isEmpty);
      });

      test('forgets a secret the server refuses', () async {
        answer = (403, 'admin_proof_rejected');
        final result = await door.choosePasswordHere('new words', 'why');
        expect(result, (outcome: DoorResult.wrongPassword, code: null));
        expect(phone.secrets, isEmpty);
      });

      test('takes the current password from anyone else', () async {
        final result = await door.changePassword('old words', 'new words');
        expect(result.code, 'fresh');
        expect(sent.single, {
          'newPassword': 'new words',
          'password': 'old words',
        });
        answer = (429, 'admin_locked');
        expect(
          (await door.changePassword('old words', 'new words')).outcome,
          DoorResult.locked,
        );
        expect(phone.secrets[door.secretName], 'held');
      });
    });

    test('a phone that can’t keep a secret never strands the owner', () async {
      final asked = <String>[];
      AdminDoor door(Biometrics phone) => AdminDoor(
        serve((method, path, body) {
          asked.add('$method $path');
          return {if (body['deviceSecret'] == true) 'deviceSecret': 'new'};
        }),
        biometrics: phone,
      );
      final plain = door(_Phone(BiometricKind.none));
      expect(
        await plain.linkAfterCode(password: false),
        NewAdminResult.needsBiometrics,
      );
      expect(asked, isEmpty);
      expect(
        await plain.linkAfterCode(password: true),
        NewAdminResult.withPassword,
      );
      expect(asked, hasLength(1));
      final full = door(_Phone()..full = true);
      expect(
        await full.linkAfterCode(password: true),
        NewAdminResult.withPassword,
      );
      expect(asked, hasLength(2));
      expect(
        await full.linkAfterCode(password: false),
        NewAdminResult.needsBiometrics,
      );
      expect(asked, hasLength(4));
      expect(asked.last, startsWith('DELETE'));
    });

    test('the server says who runs it, even after its session ends', () async {
      Future<ServerStanding> standing(Object? overview, Object? admin) =>
          Access(
            serve((_, path, _) => path.endsWith('me/admin') ? admin : overview),
            browser: false,
          ).standing();
      final held = _trusted.toJson();
      final lapsed = await standing((403, 'owner_required'), held);
      expect((lapsed.manages, lapsed.open), (true, false));
      final fresh = await standing(
        (403, 'owner_required'),
        {...held, 'linked': false, 'trusted': false, 'unclaimed': true},
      );
      expect((fresh.manages, fresh.invited), (false, true));
      final chosen = await standing(
        (403, 'owner_required'),
        {
          ...held,
          'linked': false,
          'trusted': false,
          'unclaimed': true,
          'appointedUntil': 1,
        },
      );
      expect((chosen.finishes, chosen.invited), (true, false));
      final open = await standing(<String, dynamic>{}, (503, 'busy'));
      expect((open.manages, open.linked), (true, false));
      final unknown = await standing((503, 'busy'), (503, 'busy'));
      expect((unknown.manages, unknown.asksInHelp), (false, true));
    });

    test('only a trusted phone asks whether another one is waiting', () async {
      final asked = <String>[];
      var trusted = false;
      final door = AdminDoor(
        serve((_, path, _) {
          asked.add(path);
          return path.endsWith('requests')
              ? {'requests': <Json>[]}
              : {..._trusted.toJson(), 'trusted': trusted};
        }),
        biometrics: _Phone(),
      );
      expect(await door.requests(), isNull);
      expect(asked.length, 1);
      trusted = true;
      expect(await door.requests(), isEmpty);
      expect(await door.requests(), isEmpty);
      expect(asked.length, 4);
    });

    test('someone who is not signed in has no access to ask about', () async {
      var signedOut = false;
      final api = serve((_, _, _) => (401, 'sign_in_required'))
        ..onUnauthorized = () => signedOut = true;
      final door = AdminDoor(api, biometrics: _Phone());
      expect(await door.access(), isNull);
      expect(await door.requests(), isNull);
      expect(signedOut, isFalse);
    });
  });

  test('a new sign-in is shown at night and with every topic off', () {
    News news(String kind, int at) => News(
      InboxItem.fromJson({
        'id': '$at',
        'kind': kind,
        'title': 'New',
        'body': '',
        'at': at,
        'unread': true,
        if (kind == 'security') 'deviceId': 'new-phone',
      }),
    );
    final items = [news('security', 11), news('book', 12)];
    final policy = AlertPolicy('phone', {
      'alerts.seen': '9',
      'alerts.device': 'on',
      'alerts.pref.notify.newBooks': 'phone',
    });
    final night = policy.fresh(items, reading: true, hour: 23)!;
    expect(night.show.map((n) => n.device), ['new-phone']);
    expect(night.seen, 12);
    final quiet = AlertPolicy('phone', {
      'alerts.seen': '9',
      'alerts.device': 'on',
    });
    expect(quiet.fresh(items, reading: false, hour: 12)!.show.single.at, 11);
    final off = AlertPolicy('phone', {'alerts.seen': '9'});
    expect(off.fresh(items, reading: false, hour: 12), isNull);
  });
}
