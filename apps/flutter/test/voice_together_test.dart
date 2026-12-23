import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/bookmarks.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/data/voice_receipts.dart';
import 'package:wordperch_playground/reader/place_store.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/deeds.dart';
import 'package:wordperch_playground/reader/voice/reader_hands.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'support/voice.dart';
import 'voice_deeds_test.dart' show Hands;

const second = 48000;

class Watched extends Hands {
  Watched(this.device);
  final Device device;
  int stopsBeforePlaying = -1;
  @override
  Future<bool> play() {
    stopsBeforePlaying = device.stops;
    return super.play();
  }
}

void main() {
  late Device audio;
  late Socket wire;

  Conversation holding(VoiceDeeds deeds) => Conversation(
    () async => wire = Socket(),
    audio,
    const VoiceAgentInfo(
      id: 'server',
      name_: 'Home voice',
      destination: 'voice.home',
      paidBy: PluginPayer.owner,
      languages: [],
      voices: [],
      typed: true,
      interrupts: true,
      actions: VoiceDeeds.can,
    ),
    deeds: deeds,
    now: () => 0,
  );

  VoiceDeeds deedsOf(ReaderHands hands) => VoiceDeeds(
    hands,
    VoiceReceipts(StudioLibrary('standard').open(tv: false)),
  );

  Future<void> began(
    WidgetTester t,
    Conversation talk, {
    ReaderPlace at = (href: 'c2', offset: 14),
  }) async {
    await talk.start((bookId: 'test', href: at.href, offset: at.offset));
    wire.say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'actions': VoiceDeeds.can,
    });
    await t.pump();
    await talk.speak();
  }

  Future<void> says(WidgetTester t, int turn, String words) async {
    wire
      ..say({'type': 'speech', 'turn': turn, 'answer': turn - 1})
      ..say({'type': 'heard', 'turn': turn, 'text': words, 'final': true});
    await t.pump();
  }

  Future<void> answers(WidgetTester t, int answer) async {
    wire
      ..say({'type': 'speaking', 'answer': answer})
      ..incoming.add(Uint8List(second));
    wire.say({
      'type': 'answer',
      'answer': answer,
      'text': 'One moment.',
      'final': true,
    });
    await t.pump();
  }

  List<Object?> sent(String type) => [
    for (final frame in wire.sent)
      if (frame case {'type': final String kind} when kind == type) frame,
  ];

  setUp(() => audio = Device());

  testWidgets('the microphone is closed before the book is read aloud', (
    t,
  ) async {
    final hands = Watched(audio);
    final deeds = deedsOf(hands);
    final talk = holding(deeds);
    var ended = 0;
    deeds.onPlaying = () => ended++;
    await began(t, talk);
    await says(t, 1, 'Read on.');
    await answers(t, 1);
    expect(talk.microphoneOpen, isTrue);
    wire.say({'type': 'action', 'action': 'continue', 'id': 'm1', 'turn': 1});
    await t.pump();
    expect((hands.playing, hands.stopsBeforePlaying), (true, 1));
    expect((talk.microphoneOpen, talk.playing), (false, false));
    final types = [
      for (final frame in wire.sent)
        if (frame case {'type': final String kind}) kind,
    ];
    expect(types.skip(types.length - 3), ['mute', 'cancel', 'performed']);
    audio.capture!(Uint8List(4));
    expect(wire.sent.whereType<Uint8List>(), isEmpty);
    expect(ended, 0, reason: 'the server has not confirmed it');
    wire.say({
      'type': 'outcome',
      'id': 'm1',
      'action': 'continue',
      'state': 'done',
      'playing': true,
    });
    await t.pump();
    expect(ended, 1);

    await talk.speak();
    expect(hands.playing, isFalse, reason: 'listening pauses the book');
    talk.dispose();
  });

  testWidgets('a move talked over happens once and keeps the talk open', (
    t,
  ) async {
    final hands = Hands();
    final deeds = deedsOf(hands);
    final talk = holding(deeds);
    await began(t, talk);
    await says(t, 1, 'Go to chapter one.');
    await answers(t, 1);
    wire.say({
      'type': 'action',
      'action': 'chapter',
      'id': 'm1',
      'turn': 1,
      'place': {'href': 'c1', 'offset': 0},
    });
    await says(t, 2, 'Who is Mara?');
    wire.say({
      'type': 'outcome',
      'id': 'm1',
      'action': 'chapter',
      'state': 'done',
      'undo': true,
      'place': {'href': 'c1', 'offset': 0},
    });
    await t.pump();
    expect(sent('performed'), hasLength(1));
    expect(hands.place, (href: 'c1', offset: 0));
    expect(deeds.wayBack, (href: 'c2', offset: 14));
    expect((talk.microphoneOpen, hands.playing), (true, false));
    talk.dispose();
  });

  testWidgets('a talk without a command keeps the reading position', (t) async {
    final api = StudioLibrary('standard').open(tv: false);
    final reader = await ReadingSession.open(api, 'u', 'test', null);
    final places = Places(Bookmarks(api, 'test'));
    final before = (reader.href, reader.offset, reader.changed);
    final at = (href: reader.href, offset: 7);
    final deeds = deedsOf(SessionHands(reader, places, at));
    final talk = holding(deeds);
    await began(t, talk, at: at);
    await says(t, 1, 'Who is Mara?');
    await answers(t, 1);
    await says(t, 2, 'And the map?');
    await t.pump(const Duration(seconds: 3));
    talk.end();
    await deeds.settled;
    await t.pump(const Duration(seconds: 3));
    expect((reader.href, reader.offset, reader.changed), before);
    expect(sent('place'), isEmpty);
    expect((deeds.latest, deeds.wayBack, deeds.readsOn), (null, null, false));
    talk.dispose();
    reader.dispose();
    await t.pump(const Duration(minutes: 6));
  });
}
