import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/music_shelf.dart';
import 'package:wordperch_playground/data/track_stream.dart';

import 'support/music.dart';

class Shop {
  Shop(this.sound);
  final Uint8List sound;
  final asked = <int>[];
  final failures = <ApiFailure>[];
  String tag = '"one"';
  int cut = 0;

  Future<TrackPart> call(int from, int to) async {
    asked.add(from);
    if (failures.isNotEmpty) throw failures.removeAt(0);
    final end = math.min(to + 1, sound.length);
    return (
      bytes: Uint8List.sublistView(sound, from, end - cut),
      length: sound.length,
      type: 'audio/wav',
      tag: tag,
    );
  }
}

void main() {
  final sound = tone(seconds: 4);

  TrackStream opened(Shop shop, {int kept = 24 << 20}) =>
      TrackStream(shop.call, piece: 4096, ahead: 8192, kept: kept);

  testWidgets('A track arrives whole, a piece at a time', (t) async {
    final shop = Shop(sound);
    final stream = opened(shop);
    await stream.open();
    expect((stream.length, stream.type), (sound.length, 'audio/wav'));
    expect(shop.asked, [0]);
    final heard = BytesBuilder();
    while (heard.length < sound.length) {
      heard.add(await stream.read(heard.length, 3000));
    }
    expect(heard.takeBytes(), sound);
    expect(shop.asked.toSet().length, shop.asked.length);
    expect(await stream.read(sound.length, 10), isEmpty);
    stream.close();
  });

  testWidgets('Only a little is read ahead, and old pieces are let go', (
    t,
  ) async {
    final shop = Shop(sound);
    final stream = opened(shop, kept: 4096 * 3);
    await stream.open();
    await stream.read(0, 10);
    await t.pump();
    expect(shop.asked, [0, 4096, 8192]);
    await stream.read(40960, 10);
    await t.pump();
    shop.asked.clear();
    await stream.read(0, 10);
    expect(shop.asked, contains(0));
    stream.close();
  });

  testWidgets('A lost connection waits, says so, and carries on', (t) async {
    final shop = Shop(sound);
    final stream = opened(shop);
    final waits = <bool>[];
    stream.onWaiting = waits.add;
    await stream.open();
    shop.failures.addAll([
      const ApiFailure(0, 'network'),
      const ApiFailure(503, 'music_unreachable'),
      const ApiFailure(429, 'music_busy'),
    ]);
    Uint8List? heard;
    final reading = stream.read(20480, 100).then((bytes) => heard = bytes);
    await t.pump(const Duration(milliseconds: 500));
    expect(heard, isNull);
    expect(waits, [true]);
    await t.pump(const Duration(seconds: 1));
    await t.pump(const Duration(seconds: 2));
    expect(heard, isNull);
    await t.pump(const Duration(seconds: 4));
    await reading;
    expect(heard, Uint8List.sublistView(sound, 20480, 20580));
    expect(waits, [true, false]);
    stream.close();
  });

  testWidgets('A file that is gone or refused is not asked for again', (
    t,
  ) async {
    for (final failure in const [
      ApiFailure(404, 'music_not_found'),
      ApiFailure(401, 'unauthenticated'),
      ApiFailure(502, 'invalid_response'),
      ApiFailure(502, 'music_failed'),
    ]) {
      final shop = Shop(sound)..failures.add(failure);
      await expectLater(opened(shop).open(), throwsA(failure));
      expect(shop.asked, [0]);
    }
  });

  testWidgets('A file that changes while it plays never becomes two songs', (
    t,
  ) async {
    final shop = Shop(sound);
    final stream = opened(shop);
    await stream.open();
    shop.tag = '"two"';
    await expectLater(
      stream.read(20480, 10),
      throwsA(isA<ApiFailure>().having((e) => e.code, 'code', 'music_changed')),
    );
  });

  testWidgets('Closing ends every wait', (t) async {
    final shop = Shop(sound)..failures.add(const ApiFailure(0, 'network'));
    final stream = opened(shop);
    final opening = expectLater(
      stream.open(),
      throwsA(isA<ApiFailure>().having((e) => e.code, 'code', 'cancelled')),
    );
    await t.pump();
    stream.close();
    await opening;
    expect(shop.asked, [0]);
    await t.pump(const Duration(seconds: 1));
  });
}
