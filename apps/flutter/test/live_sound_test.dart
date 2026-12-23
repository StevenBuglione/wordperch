import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/speech/live_voice.dart';

import 'support/handset.dart';
import 'support/phone_tour.dart';
import 'support/voice.dart';

const phone = Size(402, 874);
final words = Uint8List.fromList(List.filled(960, 7));

class Call {
  Call(this.tour, this.handset, this.lines, this.voicesUsed);
  final PhoneTour tour;
  final Handset handset;
  final List<Socket> lines;
  final List<String?> voicesUsed;
  LiveTalk get live => tester.widget<LiveStage>(find.byType(LiveStage)).talk;

  WidgetTester get tester => tour.tester;
  Finder named(String label) =>
      find.descendant(of: find.byType(LiveStage), matching: find.text(label));

  Future<void> connect() async {
    await tour.settle(4);
    lines.last.say({'type': 'connected', 'numbered': true, 'live': true});
    await tour.settle(12);
  }

  Future<bool> heard() async {
    final line = lines.last;
    final before = line.sent.length;
    if (!await handset.say(words)) return false;
    await tour.settle(1);
    return line.sent.skip(before).any((sent) => sent is Uint8List);
  }

  Future<void> voices() async {
    if (named('Voice').hitTestable().evaluate().isEmpty) {
      await tester.tap(find.byType(LiveOrb).last);
      await tour.settle(8);
    }
    await tour.tap('Voice');
    await tour.settle(12);
  }

  Future<void> flick() async {
    await tester.timedDragFrom(
      const Offset(201, 300),
      const Offset(-190, 4),
      const Duration(milliseconds: 120),
    );
    for (var i = 0; i < 14; i++) {
      await tester.pump(const Duration(milliseconds: 16));
    }
  }

  Future<void> swipe(String from, {required double by}) async {
    await tester.timedDragFrom(
      tester.getCenter(named(from).last),
      Offset(by, 5),
      const Duration(milliseconds: 180),
    );
    await tour.settle();
  }
}

Future<void> calling(
  WidgetTester tester,
  Future<void> Function(Call call) body,
) async {
  final handset = Handset(tester);
  final lines = <Socket>[];
  final used = <String?>[];
  await PhoneTour.run(
    tester,
    screen: phone,
    around: (app, _) => VoiceScope(
      (agent, deeds, audio) => Conversation(
        () async {
          used.add(agent.voice);
          lines.add(Socket());
          return lines.last;
        },
        audio,
        agent,
        deeds: deeds,
        now: () => tester.binding.clock.now().millisecondsSinceEpoch,
      ),
      child: app,
    ),
    (tour) async {
      await tour.steps(['Chats', 'Write a question']);
      await tour.settle(10);
      await tour.tap('Talk');
      final call = Call(tour, handset, lines, used);
      await call.connect();
      expect(await call.heard(), isTrue, reason: 'the call hears at first');
      await body(call);
    },
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('hearing a voice leaves the call its microphone', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      await call.tour.tap('Marin, Warm and unhurried');
      await call.tour.settle(30);
      expect(call.handset.sounds, isNotEmpty);
      await call.tour.tap('Back');
      await call.tour.settle(20);
      expect(call.lines, hasLength(1), reason: 'the same call goes on');
      expect(await call.heard(), isTrue);
    });
  });

  testWidgets('a new voice hears the reader', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      await call.swipe('Marin', by: -190);
      await call.tour.tap('Back');
      await call.connect();
      expect(call.lines, hasLength(2), reason: 'the call opens again');
      expect(await call.heard(), isTrue);
      expect(liveVoice.value, isTrue, reason: 'music waits for the whole call');
    });
  });

  testWidgets('a voice chosen just before leaving is used', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      await call.flick();
      await call.tour.tap('Back');
      await call.connect();
      expect(call.voicesUsed, ['marin', 'cedar']);
    });
  });

  testWidgets('hanging up on the voices keeps the new voice', (tester) async {
    await calling(tester, (call) async {
      final desk = call.live.voices!;
      await call.voices();
      await call.flick();
      unawaited(call.live.end());
      await call.tour.settle();
      expect(desk.offer.current?.voice, 'cedar');
      expect(call.lines, hasLength(1), reason: 'the call stays over');
    });
  });

  testWidgets('a voice that was not saved says so', (tester) async {
    await calling(tester, (call) async {
      call.tour.chats.keepsVoices = false;
      await call.voices();
      await call.swipe('Marin', by: -190);
      expect(
        find.text('The voice didn’t change. Marin is still in use.'),
        findsOneWidget,
      );
      await call.tour.tap('Back');
      await call.tour.settle();
      expect(call.lines, hasLength(1), reason: 'the same call goes on');
      expect(await call.heard(), isTrue);
    });
  });

  testWidgets('voices flicked past are not fetched', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      final before = call.tour.chats.samples;
      await call.flick();
      await tester.pump(const Duration(milliseconds: 120));
      await call.flick();
      await call.tour.settle(20);
      expect(call.tour.chats.samples - before, 1);
    });
  });

  testWidgets('two voices never sound together', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      await call.tour.tap('Marin, Warm and unhurried');
      await call.tour.settle(10);
      await call.swipe('Marin', by: -190);
      await call.tour.settle(20);
      expect(call.handset.overlaps, 0);
    });
  });

  for (final (where, at) in [
    ('the name', const Offset(201, 520)),
    ('the orb', const Offset(201, 300)),
    ('beside the orb', const Offset(330, 240)),
  ]) {
    testWidgets('a swipe on $where chooses the next voice', (tester) async {
      await calling(tester, (call) async {
        await call.voices();
        await tester.timedDragFrom(
          at,
          const Offset(-190, 6),
          const Duration(milliseconds: 180),
        );
        await call.tour.settle();
        expect(find.text('Cedar').hitTestable(), findsOneWidget);
        expect(find.text('This is your voice'), findsOneWidget);
      });
    });
  }

  testWidgets('a pull down from the orb closes the voices', (tester) async {
    await calling(tester, (call) async {
      await call.voices();
      await tester.timedDragFrom(
        const Offset(201, 260),
        const Offset(8, 320),
        const Duration(milliseconds: 220),
      );
      await call.tour.settle();
      expect(find.text('Cedar').hitTestable(), findsNothing);
    });
  });
}
