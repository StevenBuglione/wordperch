import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native/tv_vault.dart';
import 'package:wordperch_playground/native_main.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'support/couch.dart';

class _Store implements CookieVault {
  final values = <String, String>{};
  final damaged = <String>{};
  bool keyBroken = false;
  int failing = 0, reads = 0;
  void _check([String? key]) {
    if (failing > 0) {
      failing--;
      throw PlatformException(code: 'Exception encountered');
    }
    if (keyBroken || damaged.contains(key)) {
      throw PlatformException(
        code: 'Exception encountered',
        message: 'bad base-64',
      );
    }
  }

  @override
  Future<String?> read(String origin) async {
    reads++;
    _check(origin);
    return values[origin];
  }

  @override
  Future<void> write(String origin, String? value) async {
    _check();
    damaged.remove(origin);
    if (value == null) {
      values.remove(origin);
    } else {
      values[origin] = value;
    }
  }
}

const _server = 'https://test.example';
const _session =
    '[{"name":"wordperch-display","value":"abc","path":"/",'
    '"secure":true,"expires":null,"domain":"test.example"}]';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel('wordperch/tv-vault');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  late _Store store;
  String? kept;
  late int renewed;
  setUp(() {
    store = _Store()..values.addAll({lastServer: _server, _server: _session});
    kept = null;
    renewed = 0;
    messenger.setMockMethodCallHandler(channel, (call) async {
      switch (call.method) {
        case 'keepServer':
          kept = call.arguments as String?;
        case 'renewSecrets':
          renewed++;
          store
            ..values.clear()
            ..damaged.clear()
            ..keyBroken = false;
        case 'installation':
          return {'tv': true, 'kept': kept};
      }
      return null;
    });
  });
  tearDown(() => messenger.setMockMethodCallHandler(channel, null));
  TvVault vault() => TvVault(
    store,
    channel,
    kept: kept,
    pauses: const [Duration.zero, Duration.zero],
  );

  test('a moment of trouble keeps the pairing', () async {
    store.failing = 2;
    final tv = vault();
    expect(await tv.read(_server), _session);
    expect(tv.lost(_server), isFalse);
  });

  test('a damaged sign-in is never erased by reading it', () async {
    final first = vault();
    expect(await first.read(lastServer), _server);
    expect(kept, _server);
    store.damaged.addAll([lastServer, _server]);
    final tv = vault();
    expect(await tv.read(lastServer), _server);
    expect(await tv.read(_server), isNull);
    expect(tv.lost(_server), isTrue);
    expect(renewed, 0);
    store.damaged.clear();
    expect(await vault().read(_server), _session);
  });

  test('trouble is waited for once, not for every value', () async {
    store.keyBroken = true;
    final tv = vault();
    await tv.read(AppLockKeeper.storageKey);
    expect(store.reads, 3);
    await tv.read(lastServer);
    await tv.read(_server);
    expect(store.reads, 5);
  });

  test('connecting again repairs a broken key', () async {
    kept = _server;
    store.keyBroken = true;
    final tv = vault();
    expect(await tv.read(_server), isNull);
    await tv.write(_server, _session);
    expect(renewed, 1);
    expect(tv.lost(_server), isFalse);
    final next = vault();
    expect(await next.read(lastServer), _server);
    expect(await next.read(_server), _session);
  });

  test('a working store is never renewed', () async {
    final tv = vault();
    await tv.read(_server);
    store.failing = 9;
    await expectLater(
      tv.write(_server, _session),
      throwsA(isA<PlatformException>()),
    );
    expect(renewed, 0);
  });

  test('an emptied store still knows its server until it is left', () async {
    kept = _server;
    store.values.clear();
    final tv = vault();
    expect(await tv.read(lastServer), _server);
    expect(tv.lost(_server), isTrue);
    await tv.write(_server, null);
    await tv.write(lastServer, '');
    expect(kept, isNull);
    expect(tv.lost(_server), isFalse);
  });

  Future<void> start(WidgetTester tester) async {
    Couch.screen(tester);
    final storage = DeviceStorage({
      'ui.language': 'en',
      'welcomed': '1',
      'mode': 'DARK',
    });
    await storage.isolate(() async {
      await tester.pumpWidget(
        NativeReader(
          style: DeviceStyle(await ReadingSettings.open(null)),
          installations: Installations(vault(), channel: channel),
          transport: () => MockClient(
            (request) async => request.url.path.contains('pair')
                ? http.Response(
                    '{"code":"ABCD1234","id":"p","proof":"q"}',
                    request.url.path.contains('/p') ? 200 : 201,
                  )
                : http.Response('{"code":"signed_out"}', 401),
          ),
        ),
      );
      for (var i = 0; i < 8; i++) {
        await tester.pump(const Duration(milliseconds: 200));
      }
    });
  }

  Future<void> end(WidgetTester tester) async {
    await tester.pumpWidget(const SizedBox());
    await tester.pump(const Duration(seconds: 31));
  }

  testWidgets('the pairing screen explains a damaged sign-in', (tester) async {
    kept = _server;
    store.keyBroken = true;
    await start(tester);
    expect(find.textContaining('saved sign-in can’t be read'), findsOneWidget);
    expect(find.text('Connect this TV'), findsNothing);
    await end(tester);
  });

  testWidgets('without a known server the address step explains it', (
    tester,
  ) async {
    store.keyBroken = true;
    await start(tester);
    expect(find.textContaining('Enter your server’s address'), findsOneWidget);
    await end(tester);
  });
}
