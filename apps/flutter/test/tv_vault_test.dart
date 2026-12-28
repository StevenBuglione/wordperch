import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native/tv_vault.dart';
import 'package:wordperch_playground/native_main.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'support/couch.dart';

class _Store implements Compartment {
  _Store([this.step]);
  final Future<void> Function()? step;
  Map<String, String> values = {}, onDisk = {};
  final damaged = <String>{};
  bool keyBroken = false;
  int failing = 0, reads = 0;
  Future<void> _check([String? key]) async {
    await step?.call();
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
    await _check(origin);
    return values[origin];
  }

  @override
  Future<void> write(String origin, String? value) async {
    await _check();
    damaged.remove(origin);
    if (value == null) {
      values.remove(origin);
    } else {
      values[origin] = value;
    }
  }

  @override
  Future<Map<String, String>> all() async {
    await _check();
    if (damaged.isNotEmpty) {
      throw PlatformException(code: 'Exception encountered');
    }
    return {...values};
  }

  @override
  Future<void> add(String except, Map<String, String> others) async {
    for (final MapEntry(:key, :value) in others.entries) {
      if (key != except && !values.containsKey(key)) await write(key, value);
    }
  }

  @override
  Future<void> clear() async {
    await _check();
    values.clear();
  }
}

class _Television {
  _Television({this.dieAt, this.writesReachDisk = true}) {
    stores[null] = _Store(_step);
  }
  final int? dieAt;
  final bool writesReachDisk;
  void Function()? onBegin;
  final _death = Completer<bool>();
  final stores = <String?, _Store>{};
  int steps = 0, last = 0;
  String? current, begun, except;
  bool alive = true;

  Future<void> _step() {
    if (steps++ == dieAt && alive) _death.complete(true);
    return alive && _death.isCompleted
        ? Completer<void>().future
        : Future.value();
  }

  Future<bool> killedDuring(Future<void> work) =>
      Future.any([work.then((_) => false), _death.future]);

  _Store open(String? name) => stores.putIfAbsent(name, () => _Store(_step));

  Future<Object?> secrets(MethodCall call) async {
    await _step();
    switch (call.method) {
      case 'state':
        return {'current': current, 'begun': begun, 'except': except};
      case 'begin':
        begun = 'store${++last}';
        except = call.arguments as String?;
        final name = begun;
        onBegin?.call();
        await _step();
        return name;
      case 'settle':
        final next = stores[begun]!..onDisk = {...stores[begun]!.values};
        await _step();
        current = begun;
        begun = except = null;
        await _step();
        assert(identical(next, stores[current]));
        stores.removeWhere((name, _) => name != current);
      case 'drop':
        stores.remove(begun);
        begun = except = null;
    }
    return null;
  }

  void startAgain({required bool healed}) {
    alive = false;
    for (final MapEntry(key: name, value: store) in stores.entries) {
      if (!writesReachDisk && name != null) store.values = {...store.onDisk};
    }
    if (healed) stores[null]?.keyBroken = false;
  }
}

const _server = 'https://test.example';
const _session =
    '[{"name":"wordperch-display","value":"abc","path":"/",'
    '"secure":true,"expires":null,"domain":"test.example"}]';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel('wordperch/tv-vault');
  const secrets = MethodChannel('wordperch/vault');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  late _Store store;
  String? kept;
  late _Television tele;
  setUp(() {
    tele = _Television();
    store = tele.open(null)
      ..values.addAll({lastServer: _server, _server: _session});
    kept = null;
    messenger.setMockMethodCallHandler(secrets, (call) => tele.secrets(call));
    messenger.setMockMethodCallHandler(channel, (call) async {
      switch (call.method) {
        case 'keepServer':
          kept = call.arguments as String?;
        case 'installation':
          return {'tv': true, 'kept': kept};
      }
      return null;
    });
  });
  tearDown(() {
    messenger.setMockMethodCallHandler(channel, null);
    messenger.setMockMethodCallHandler(secrets, null);
  });
  Future<TvVault> vault() => TvVault.open(
    tele.open,
    channel,
    kept: kept,
    pauses: const [Duration.zero, Duration.zero],
  );

  test('a moment of trouble keeps the pairing', () async {
    store.failing = 2;
    final tv = await vault();
    expect(await tv.read(_server), _session);
    expect(tv.lost(_server), isFalse);
  });

  test('a damaged sign-in is never erased by reading it', () async {
    final first = await vault();
    expect(await first.read(lastServer), _server);
    expect(kept, _server);
    store.damaged.addAll([lastServer, _server]);
    final tv = await vault();
    expect(await tv.read(lastServer), _server);
    expect(await tv.read(_server), isNull);
    expect(tv.lost(_server), isTrue);
    expect(tele.last, 0);
    store.damaged.clear();
    expect(await (await vault()).read(_server), _session);
  });

  test('trouble is waited for once, not for every value', () async {
    store.keyBroken = true;
    final tv = await vault();
    await tv.read(AppLockKeeper.storageKey);
    expect(store.reads, 3);
    await tv.read(lastServer);
    await tv.read(_server);
    expect(store.reads, 5);
  });

  test('connecting again repairs a broken key', () async {
    kept = _server;
    store.keyBroken = true;
    final tv = await vault();
    expect(await tv.read(_server), isNull);
    await tv.write(_server, _session);
    expect(tele.last, 1);
    expect(tele.stores.keys, [tele.current]);
    expect(tv.lost(_server), isFalse);
    final next = await vault();
    expect(await next.read(lastServer), _server);
    expect(await next.read(_server), _session);
  });

  test('a working store is never renewed', () async {
    final tv = await vault();
    await tv.read(_server);
    store.failing = 9;
    await expectLater(
      tv.write(_server, _session),
      throwsA(isA<PlatformException>()),
    );
    expect(tele.last, 0);
  });

  test('an emptied store still knows its server until it is left', () async {
    kept = _server;
    store.values.clear();
    final tv = await vault();
    expect(await tv.read(lastServer), _server);
    expect(tv.lost(_server), isTrue);
    await tv.write(_server, null);
    await tv.write(lastServer, '');
    expect(kept, isNull);
    expect(tv.lost(_server), isFalse);
  });

  const fresh =
      '[{"name":"wordperch-display","value":"new","path":"/",'
      '"secure":true,"expires":null,"domain":"test.example"}]';
  const other = '$_server#2';

  for (final healed in [true, false]) {
    for (final reach in [true, false]) {
      final trouble = healed ? 'a passing trouble' : 'a broken key';
      final disk = reach ? 'everything written' : 'only what was settled';
      test('a kill anywhere in the renewal keeps a pairing after $trouble '
          'with $disk on disk', () async {
        var kills = 0, before = 0, after = 0;
        for (var at = 0; ; at++) {
          tele = _Television(dieAt: at, writesReachDisk: reach);
          tele.open(null)
            ..values.addAll({_server: _session, other: 'someone else'})
            ..keyBroken = true;
          kept = _server;
          var done = false;
          final killed = await tele.killedDuring(() async {
            final tv = await vault();
            await tv.read(_server);
            await tv.write(_server, fresh);
            done = true;
          }());
          if (killed) kills++;
          final switched = tele.current != null;
          tele.startAgain(healed: healed);
          final next = await vault();
          final found = await next.read(_server);
          if (done) {
            expect(found, fresh, reason: 'finished at $at');
          } else if (healed) {
            expect(found, anyOf(_session, fresh), reason: 'killed at $at');
            if (!switched) {
              expect(await next.read(other), 'someone else', reason: '$at');
            }
          } else {
            expect(found, anyOf(isNull, fresh), reason: 'killed at $at');
          }
          found == fresh ? after++ : before++;
          expect(await next.read(lastServer), _server);
          await next.write(_server, 'again');
          expect(await (await vault()).read(_server), 'again');
          if (!killed) break;
        }
        expect(kills, greaterThan(8));
        expect(before, greaterThan(0));
        expect(after, greaterThan(reach ? 1 : 0));
      });
    }
  }

  test('two values written at once are both kept by one renewal', () async {
    store.keyBroken = true;
    final tv = await vault();
    await Future.wait([tv.write(_server, fresh), tv.write(other, 'both')]);
    expect(tele.last, 1);
    final next = await vault();
    expect(await next.read(_server), fresh);
    expect(await next.read(other), 'both');
  });

  test('a sign-out that was cut short never brings the sign-in back', () async {
    for (var at = 0; ; at++) {
      tele = _Television(dieAt: at);
      final old = tele.open(null)
        ..values.addAll({_server: _session, other: 'one', 'third': 'two'})
        ..keyBroken = true;
      final killed = await tele.killedDuring(() async {
        final tv = await vault();
        tele.onBegin = () => old.keyBroken = false;
        await tv.write(_server, null);
      }());
      final switched = tele.current != null;
      final cut = tele.begun != null && tele.open(tele.begun).values.isNotEmpty;
      tele.startAgain(healed: true);
      final next = await vault();
      if (!killed || cut || switched) {
        expect(await next.read(_server), isNull, reason: 'at $at');
      }
      expect(await next.read(other), 'one', reason: 'at $at');
      expect(await next.read('third'), 'two', reason: 'at $at');
      if (!killed) break;
    }
  });

  test('choosing the server again never costs a pairing', () async {
    const elsewhere = 'https://elsewhere.example';
    for (final server in [_server, elsewhere]) {
      tele = _Television();
      final old = tele.open(null)
        ..values.addAll({lastServer: _server, _server: _session})
        ..keyBroken = true;
      kept = _server;
      final tv = await vault();
      expect(await tv.read(_server), isNull);
      await tv.write(lastServer, server);
      expect(await tv.read(lastServer), server);
      expect(tele.last, 0);
      expect(kept, server);
      old.keyBroken = false;
      expect(await (await vault()).read(_server), _session);
    }
  });

  test('a server chosen in trouble is saved with its pairing', () async {
    const elsewhere = 'https://elsewhere.example';
    for (final healed in [true, false]) {
      tele = _Television();
      final old = tele.open(null)
        ..values.addAll({lastServer: _server, _server: _session})
        ..keyBroken = true;
      kept = _server;
      final tv = await vault();
      await tv.write(lastServer, elsewhere);
      if (healed) old.keyBroken = false;
      await tv.write(elsewhere, fresh);
      final next = await vault();
      expect(await next.read(lastServer), elsewhere);
      expect(await next.read(elsewhere), fresh);
      expect(next.lost(elsewhere), isFalse);
      expect(await next.read(_server), healed ? _session : isNull);
    }
  });

  test('starting over leaves nothing in a renewed store', () async {
    store.keyBroken = true;
    final tv = await vault();
    await tv.write(_server, fresh);
    await tv.clear();
    expect(await (await vault()).read(_server), isNull);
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
          installations: Installations(await vault(), channel: channel),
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
