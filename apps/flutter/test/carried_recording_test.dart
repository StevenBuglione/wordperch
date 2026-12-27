import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/kept_recordings.dart';
import 'package:wordperch_playground/data/offline/sound_carrier_host.dart';
import 'package:wordperch_playground/data/offline/sound_keeper.dart';

import 'support/audiobook.dart';
import 'support/carrying_phone.dart';
import 'support/kept_sound.dart';

const _id = 'night-ferry';

typedef _Check =
    Future<void> Function(
      WidgetTester t,
      AudiobookServer server,
      ListeningPhone p,
      CarryingPhone phone,
    );

void main() {
  void phone(String what, _Check check) => testWidgets(what, (t) async {
    final server = AudiobookServer(), sounds = CarriedSounds();
    final carrier = CarryingPhone(server, sounds);
    final p = ListeningPhone(server, sounds: sounds, carrier: carrier);
    await check(t, server, p, carrier);
    if (!p.gone) p.downloads.dispose();
    await t.pump(const Duration(seconds: 10));
  });

  phone('Whole files are handed to the phone, and nothing is asked for here', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    expect(phone.owner, 'alice');
    expect(
      [for (final one in phone.open) (one.part, one.bytes, one.metered)],
      [(0, 1000, false), (1, 2000, false)],
    );
    expect(phone.open.first.address.path, endsWith('/$_id/parts/0'));
    phone.bring(0);
    await t.pumpAndSettle();
    expect(p.keeper.progress(_id), closeTo(1 / 3, .001));
    expect(await p.downloads.items(), isEmpty);
    phone.bring(1);
    await t.pumpAndSettle();
    expect(p.keeper.progress(_id), isNull);
    expect((await p.downloads.items()).single.bytes, 3000);
    expect(server.asked, isEmpty);
    expect(phone.ordered, hasLength(2), reason: 'each file is ordered once');
  });

  phone('A half-saved file is ordered with its mark', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keeper.kept.begin(
      heardBook,
      await p.downloads.recordings.details(_id),
      metered: false,
    );
    await p.sounds.add(
      _id,
      '0',
      0,
      Uint8List.sublistView(server.sound(0), 0, 400),
    );
    await p.keeper.kept.tagged(_id, 0, server.tag);
    p.keeper.carryOn();
    await t.pumpAndSettle();
    expect(
      [for (final one in phone.open) (one.part, one.tag)],
      [(0, server.tag), (1, null)],
    );
    expect(await p.sounds.length(_id, '0'), 400);
  });

  phone('What came while the app was closed is finished without a connection', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    p
      ..gone = true
      ..downloads.dispose();
    phone
      ..bring(0, quietly: true)
      ..bring(1, quietly: true);
    server.away = true;
    final next = ListeningPhone(
      server,
      store: p.store,
      sounds: p.sounds,
      carrier: phone,
    )..network.free = false;
    next.keeper.carryOn();
    await t.pumpAndSettle();
    final kept = await next.keeper.kept.whole(_id);
    expect(kept?.outdated, isFalse);
    expect((await next.keeper.kept.details(_id))?.version, 'v1');
    server
      ..away = false
      ..version = 'v2';
    await next.keeper.kept.learn(await next.downloads.recordings.details(_id));
    expect((await next.keeper.kept.whole(_id))?.outdated, isTrue);
    next.downloads.dispose();
  });

  phone('One missing byte is not a whole recording', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    phone.bring(0, quietly: true);
    (p.sounds as CarriedSounds).kept['$_id/1'] = Uint8List(1999);
    await p.keeper.kept.settle();
    expect(await p.keeper.kept.whole(_id), isNull);
  });

  phone('Mobile data goes with the order only after a yes', (
    t,
    server,
    p,
    phone,
  ) async {
    p.network.free = false;
    await p.keep();
    await t.pumpAndSettle();
    expect(phone.open.map((one) => one.metered), everyElement(isFalse));
    expect(p.keeper.waitsFor(_id), SoundWait.wifi);
    await p.keeper.allowMetered(_id);
    await t.pumpAndSettle();
    expect(phone.open.map((one) => one.metered), everyElement(isTrue));
    expect(phone.open, hasLength(2));
    expect(p.keeper.waitsFor(_id), isNull);
  });

  for (final (status, code) in const [
    (401, 'signed_out'),
    (429, 'audiobooks_busy'),
    (409, 'audiobook_changed'),
    (0, null),
  ]) {
    phone('An answer of $status is waited for and loses nothing', (
      t,
      server,
      p,
      phone,
    ) async {
      await p.keep();
      await t.pumpAndSettle();
      phone.bring(0);
      await t.pumpAndSettle();
      phone.refuse(status, code);
      await t.pump();
      await t.pump();
      expect(p.keeper.waitsFor(_id), SoundWait.server);
      expect(p.keeper.troubleOf(_id), isNull);
      expect(await p.keeper.kept.whole(_id), isNull);
      expect(await p.sounds.length(_id, '0'), 1000);
      for (var i = 0; i < 5; i++) {
        phone.tell();
        await t.pump(const Duration(milliseconds: 100));
      }
      expect(phone.ordered, hasLength(2), reason: 'news does not end the wait');
      await t.pump(const Duration(seconds: 1));
      await t.pumpAndSettle();
      expect([for (final one in phone.open) one.part], [1]);
      phone.bring(1);
      await t.pumpAndSettle();
      expect(await p.keeper.kept.whole(_id), isNotNull);
    });
  }

  phone('A recording that is gone is given up, and a full phone says so', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    phone.refuse(404, 'no_audiobook');
    await t.pumpAndSettle();
    expect(p.keeper.troubleOf(_id), SoundTrouble.failed);
    expect(await p.keeper.kept.of(_id), isNull);
    await p.keep();
    await t.pumpAndSettle();
    phone.refuse(0, 'room');
    await t.pumpAndSettle();
    expect(p.keeper.troubleOf(_id), SoundTrouble.room);
    expect((p.sounds as CarriedSounds).kept, isEmpty);
  });

  phone('A changed file starts the recording over, but not for ever', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    phone.bring(0);
    await t.pumpAndSettle();
    for (var i = 0; i < 3; i++) {
      phone.refuse(200, 'changed');
      await t.pumpAndSettle();
      expect(await p.sounds.length(_id, '0'), 0);
      expect(phone.open, hasLength(2));
    }
    phone.refuse(200, 'changed');
    await t.pumpAndSettle();
    expect(p.keeper.troubleOf(_id), SoundTrouble.failed);
  });

  phone('A new version at the end is fetched instead', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    server.version = 'v2';
    phone
      ..bring(0, quietly: true)
      ..bring(1);
    await t.pumpAndSettle();
    expect(await p.keeper.kept.whole(_id), isNull);
    expect(phone.open, hasLength(2));
    phone
      ..bring(0, quietly: true)
      ..bring(1);
    await t.pumpAndSettle();
    expect((await p.keeper.kept.details(_id))?.version, 'v2');
    expect(await p.keeper.kept.whole(_id), isNotNull);
  });

  phone('Stopping ends the order, and it can be asked for again', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    await p.keeper.stop(_id);
    expect(phone.open, isEmpty);
    await p.keep();
    await t.pumpAndSettle();
    expect(phone.open, hasLength(2));
  });

  phone('Signing out and another reader end the orders', (
    t,
    server,
    p,
    phone,
  ) async {
    await p.keep();
    await t.pumpAndSettle();
    p
      ..gone = true
      ..downloads.dispose();
    await KeptRecordings(p.store, p.sounds, 'bob').connect();
    expect(phone.open, isEmpty);
    expect((p.sounds as CarriedSounds).kept, isEmpty);
    final again = ListeningPhone(
      server,
      store: p.store,
      sounds: p.sounds,
      carrier: phone,
    );
    await again.keep();
    await t.pumpAndSettle();
    expect(phone.open, hasLength(2));
    again.downloads.dispose();
    await again.keeper.kept.erase();
    expect(phone.open, isEmpty);
  });

  phone('A wait of the phone itself is shown', (t, server, p, phone) async {
    await p.keep();
    await t.pumpAndSettle();
    phone
      ..waits.add(_id)
      ..tell();
    await t.pumpAndSettle();
    expect(p.keeper.waitsFor(_id), SoundWait.server);
    phone
      ..waits.clear()
      ..tell();
    await t.pumpAndSettle();
    expect(p.keeper.waitsFor(_id), isNull);
  });

  testWidgets('The iPhone gets and gives plain values', (t) async {
    final calls = <MethodCall>[];
    final messenger = t.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(ChannelCarrier.channel, (call) async {
      calls.add(call);
      return call.method != 'look'
          ? null
          : {
              'answers': [
                {
                  'recording': _id,
                  'part': 1,
                  'status': 206,
                  'code': null,
                  'tag': '"one"',
                  'stored': true,
                },
              ],
              'have': {_id: 1400},
              'waits': <String>[],
            };
    });
    final first = ChannelCarrier(), second = ChannelCarrier();
    var heard = '';
    first.listen(() => heard += '1')();
    final leave = second.listen(() => heard += '2');
    await second.order('alice', 'session=x', [
      (
        recording: _id,
        part: 1,
        address: Uri.parse('https://library.example/parts/1'),
        bytes: 2000,
        tag: null,
        metered: true,
      ),
    ]);
    expect(calls.single.arguments, {
      'owner': 'alice',
      'cookie': 'session=x',
      'files': [
        {
          'recording': _id,
          'part': 1,
          'address': 'https://library.example/parts/1',
          'bytes': 2000,
          'tag': null,
          'metered': true,
        },
      ],
    });
    final seen = await second.look('alice');
    expect((seen.answers.single.part, seen.have[_id]), (1, 1400));
    await messenger.handlePlatformMessage(
      ChannelCarrier.channel.name,
      ChannelCarrier.channel.codec.encodeMethodCall(
        const MethodCall('changed'),
      ),
      (_) {},
    );
    expect(heard, '2', reason: 'one that left takes nothing from the next');
    leave();
    messenger.setMockMethodCallHandler(ChannelCarrier.channel, null);
  });
}
