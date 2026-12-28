import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reach_native.dart';
import 'package:wordperch_playground/domain/barrier.dart';

const _tailnet = [100, 101, 7, 9];
const _tailnetSix = [
  0xfd,
  0x7a,
  0x11,
  0x5c,
  0xa1,
  0xe0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  1,
];
const _public = [203, 0, 113, 5];
const _home = [192, 168, 1, 20];

Standing standing({
  bool connected = true,
  bool online = true,
  bool tailscale = true,
  bool store = true,
  List<List<int>> tunnels = const [],
}) => (
  connected: connected,
  online: online,
  tailscale: tailscale,
  store: store,
  tunnels: tunnels,
);

void main() {
  test('Tailscale addresses are told from every other address', () {
    expect(insideTailscale(_tailnet), isTrue);
    expect(insideTailscale(const [100, 127, 255, 255]), isTrue);
    expect(insideTailscale(_tailnetSix), isTrue);
    for (final other in [
      _public,
      _home,
      const [100, 63, 0, 1],
      const [100, 128, 0, 1],
      List.filled(16, 0),
    ]) {
      expect(insideTailscale(other), isFalse);
    }
  });

  group('what stands between the TV and its server', () {
    const name = 'books.tail1234.ts.net';
    test('no network at all', () {
      final off = standing(connected: false, online: false);
      expect(barrierTo(name, const [], off), Barrier.offline);
      expect(barrierTo('books.example', const [], off), Barrier.offline);
    });
    test('a name only Tailscale knows', () {
      expect(barrierTo(name, const [], standing()), Barrier.tailscaleOff);
      expect(
        barrierTo(name, const [], standing(tailscale: false)),
        Barrier.tailscaleMissing,
      );
      expect(
        barrierTo(name, const [], standing(tailscale: false, store: false)),
        Barrier.tailscaleNoStore,
      );
    });
    test('any name that leads into Tailscale', () {
      expect(
        barrierTo('books.example', const [_tailnet], standing(online: false)),
        Barrier.tailscaleOff,
      );
    });
    test('nothing is claimed that the TV cannot tell', () {
      final connected = standing(tunnels: const [_tailnet]);
      expect(barrierTo(name, const [_tailnet], connected), isNull);
      expect(barrierTo(name, const [_public], standing()), isNull);
      expect(barrierTo(name, const [], standing(online: false)), isNull);
      expect(barrierTo('books.example', const [], standing()), isNull);
      expect(barrierTo('192.168.1.20', const [_home], standing()), isNull);
      expect(
        barrierTo('127.0.0.1', const [], standing(connected: false)),
        isNull,
      );
    });
    test('another tunnel is not Tailscale', () {
      final other = standing(tunnels: const [_home]);
      expect(barrierTo(name, const [], other), Barrier.tailscaleOff);
    });
  });

  group('the TV is asked', () {
    TestWidgetsFlutterBinding.ensureInitialized();
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    void state(Map<String, Object?>? now) => messenger.setMockMethodCallHandler(
      DeviceReach.channel,
      (call) async => now,
    );
    tearDown(
      () => messenger.setMockMethodCallHandler(DeviceReach.channel, null),
    );
    final server = Uri.parse('https://books.tail1234.ts.net');
    const working = {
      'connected': true,
      'online': true,
      'tailscale': true,
      'tunnels': <Object>[],
    };

    test('an unknown name counts, a slow answer does not', () async {
      state(working);
      final unknown = DeviceReach(
        resolve: (_) async => throw const SocketException('no such name'),
      );
      expect(await unknown.barrier(server), Barrier.tailscaleOff);
      final slow = DeviceReach(
        resolve: (_) async => throw TimeoutException('slow'),
      );
      expect(await slow.barrier(server), isNull);
    });
    test('a device that cannot say leaves the usual words', () async {
      final reach = DeviceReach(resolve: (_) async => []);
      expect(await reach.barrier(server), isNull);
      state(null);
      expect(await reach.barrier(server), isNull);
    });
    testWidgets('a device that never answers is not waited for', (
      tester,
    ) async {
      messenger.setMockMethodCallHandler(
        DeviceReach.channel,
        (call) => Completer<Object?>().future,
      );
      var ended = false;
      final asked = const DeviceReach().barrier(server);
      unawaited(asked.whenComplete(() => ended = true));
      await tester.pump(DeviceReach.patience);
      expect(ended, isTrue);
      expect(await asked, isNull);
    });
    test('a tunnel address from the TV counts as connected', () async {
      state({
        ...working,
        'tunnels': <Object>[Uint8List.fromList(_tailnet)],
      });
      final reach = DeviceReach(
        resolve: (_) async => [InternetAddress('100.101.7.9')],
      );
      expect(await reach.barrier(server), isNull);
    });
  });
}
