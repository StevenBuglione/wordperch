import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/native/installation.dart';

class Memory implements CookieVault {
  final values = <String, String>{};
  bool loseWrite = false;
  @override
  Future<String?> read(String key) async => values[key];
  @override
  Future<void> write(String key, String? value) async {
    if (loseWrite) return;
    if (value == null) {
      values.remove(key);
    } else {
      values[key] = value;
    }
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel('wordperch/installation-test');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  const server = 'https://test.example/team';
  const session = {
    'domain': 'test.example',
    'value': 'abc-123',
    'name': 'wordperch-reader',
    'secure': true,
    'path': '/team',
    'expires': null,
  };
  late Memory memory;
  late Installations installations;
  Json? legacy;
  setUp(() {
    memory = Memory();
    installations = Installations(memory, channel: channel);
    legacy = {
      'server': server,
      'tv': false,
      'cookies': jsonEncode([session]),
    };
    messenger.setMockMethodCallHandler(channel, (call) async {
      if (call.method == 'installation') return legacy;
      if (call.method != 'finishImport') {
        throw StateError('Unexpected operation');
      }
      expect(call.arguments, {
        'server': legacy!['server'],
        'cookies': legacy!['cookies'],
      });
      expect(memory.values[Uri.parse(server).origin], legacy!['cookies']);
      legacy = null;
      return true;
    });
  });
  tearDown(() => messenger.setMockMethodCallHandler(channel, null));
  test('only HTTPS or explicit debug loopback is allowed', () {
    expect(normalizeServer('$server/reader/').toString(), server);
    for (final address in [
      'http://test.example',
      'test.example',
      'https://pw@test.example',
      '$server?code=private',
      '$server#id',
      'http://localhost:4000',
    ]) {
      expect(() => normalizeServer(address), throwsFormatException);
    }
    expect(
      normalizeServer('http://127.0.0.1:8080', allowLoopback: true).port,
      8080,
    );
  });
  test('only the household TV can restore the legacy local forward', () async {
    const forwarded = 'http://127.0.0.1:8080';
    final household = Installations(
      memory,
      channel: channel,
      householdTv: true,
    );
    legacy = {'server': forwarded, 'tv': true};
    expect((await installations.restore()).server, isNull);
    expect((await household.restore()).server, Uri.parse(forwarded));
    for (final host in ['localhost', '127.0.0.1']) {
      final address = 'http://$host:8080';
      expect(household.entered(address, tv: true).host, host);
      expect(
        () => household.entered(address, tv: false),
        throwsFormatException,
      );
      expect(
        () => installations.entered(address, tv: true),
        throwsFormatException,
      );
    }
    for (final host in [
      '[::1]',
      'localhost.example',
      '127.0.0.2',
      'other.example',
    ]) {
      expect(
        () => household.entered('http://$host', tv: true),
        throwsFormatException,
      );
    }
    legacy = {'tv': true};
    await household.remember(Uri.parse(forwarded));
    expect((await household.restore()).server, Uri.parse(forwarded));
    legacy!['tv'] = false;
    expect((await household.restore()).server, isNull);
    await expectLater(household.savedServer(), throwsFormatException);
  });
  test('the local TV transfers only an eligible session', () async {
    const local = 'http://localhost:8080';
    final household = Installations(
      memory,
      channel: channel,
      householdTv: true,
    );
    final display = {
      ...session,
      'name': 'wordperch-display',
      'domain': 'localhost',
      'path': '/',
      'secure': false,
    };
    legacy = {
      'server': local,
      'tv': true,
      'cookies': jsonEncode([display]),
    };
    messenger.setMockMethodCallHandler(channel, (call) async {
      if (call.method == 'installation') return legacy;
      expect(call.method, 'finishImport');
      expect(memory.values[local], legacy!['cookies']);
      expect(call.arguments, {'server': local, 'cookies': legacy!['cookies']});
      legacy = null;
      return true;
    });
    final state = await household.restore();
    expect(state.tv, isTrue);
    expect(state.server, Uri.parse(local));
    expect(legacy, isNull);
    expect(
      validatedCookies(
        jsonEncode([
          {...display, 'secure': true},
        ]),
        state.server!,
      ),
      isNull,
    );
  });
  test('restore, verify, migrate once and sign out', () async {
    final state = await installations.restore();
    expect(state.server.toString(), server);
    expect(state.tv, false);
    expect(legacy, isNull);
    final uri = Uri.parse(server);
    final jar = NativeSession(uri.origin, memory);
    expect(
      await jar.load(Uri.parse('$server/api/v2/me')),
      'wordperch-reader=abc-123',
    );
    await jar.clear();
    expect((await installations.restore()).server, uri);
    expect(await NativeSession(uri.origin, memory).load(uri), isNull);
  });
  test('interrupted vault write preserves source', () async {
    memory.loseWrite = true;
    await expectLater(installations.restore(), throwsStateError);
    expect(legacy, isNotNull);
    memory.loseWrite = false;
    await installations.restore();
    expect(legacy, isNull);
  });
  test('unrelated cookie or host stays untouched', () async {
    for (final changed in [
      {'domain': 'other.example'},
      {'path': '/elsewhere'},
      {'name': 'owner'},
      {'value': 'bad;cookie'},
    ]) {
      legacy!['cookies'] = jsonEncode([
        {...session, ...changed},
      ]);
      await installations.restore();
      expect(memory.values, isEmpty);
      expect(legacy, isNotNull);
    }
  });
  test('a fresh rollback login replaces the older encrypted session', () async {
    final uri = Uri.parse(server);
    await installations.restore();
    final newJar = jsonEncode([
      {...session, 'value': 'second-reader'},
    ]);
    legacy = {'cookies': newJar, 'server': server, 'transferred': true};
    expect((await installations.restore()).server, uri);
    expect(memory.values[uri.origin], newJar);
    legacy = {'cookies': '[]', 'server': server, 'transferred': true};
    await installations.restore();
    expect(memory.values[uri.origin], newJar);
  });
  test('rollback sign-out cannot silently restore the former reader', () async {
    final uri = Uri.parse(server);
    await installations.restore();
    legacy = {'cookies': null, 'server': server, 'transferred': true};
    expect((await installations.restore()).server, uri);
    expect(memory.values[uri.origin], isNull);
    legacy = {'cookies': null, 'server': null, 'transferred': true};
    expect((await installations.restore()).server, isNull);
  });
  test('a paired screen stays a screen', () async {
    legacy!['tv'] = true;
    legacy!['cookies'] = jsonEncode([
      {...session, 'name': 'wordperch-display'},
    ]);
    final state = await installations.restore();
    expect(state.tv, true);
    expect(legacy, isNull);
  });

  test('a pasted setup link gives the server and its code', () {
    final code = 'c' * 43;
    final link = '$server/reader/#/setup?code=$code';
    final entered = enteredDestination(
      ' $link ',
      tv: false,
      installations: installations,
    );
    expect(entered.server.toString(), server);
    expect(entered.setupCode, code);
    expect(entered.invitation, isNull);
    expect(
      enteredDestination(
        server,
        tv: false,
        installations: installations,
      ).setupCode,
      isNull,
    );
    for (final (address, tv) in [
      (link, true),
      ('http://test.example/reader/#/setup?code=$code', false),
      ('$server/reader/#/setup?code=short', false),
    ]) {
      expect(
        () => enteredDestination(address, tv: tv, installations: installations),
        throwsFormatException,
        reason: address,
      );
    }
  });
}
