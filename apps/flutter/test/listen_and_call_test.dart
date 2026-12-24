import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';

import 'support/handset.dart';
import 'support/phone_tour.dart';
import 'support/voice.dart';

const phone = Size(402, 874);
final words = Uint8List.fromList(List.filled(960, 7));

class Evening {
  Evening(this.tour, this.reader, this.handset, this.lines);
  final PhoneTour tour;
  final ReadingSession reader;
  final Handset handset;
  final List<Socket> lines;

  WidgetTester get tester => tour.tester;
  LiveTalk get live => tester.widget<LiveStage>(find.byType(LiveStage)).talk;
  bool get reads => reader.narrating?.call() ?? false;

  Future<void> photograph(String name) async {
    final folder = Platform.environment['BOOK_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  Future<void> listen() async {
    await tour.tap('Reading mode');
    await tour.tap('Listen');
    await tour.settle(20);
  }

  Future<void> read({required bool aloud}) async {
    reader.setNarration!(aloud);
    await tour.settle();
  }

  Future<void> talk() async {
    await tour.tap('More');
    await tour.tap('Talk');
    await tour.settle(4);
    lines.last.say({'type': 'connected', 'numbered': true, 'live': true});
    await tour.settle(12);
  }

  Future<void> minimise() async {
    await tester.binding.handlePopRoute();
    await tour.settle(20);
  }

  Future<bool> heard() async {
    final line = lines.last;
    final before = line.sent.length;
    if (!await handset.say(words)) return false;
    await tour.settle(1);
    return line.sent.skip(before).any((sent) => sent is Uint8List);
  }

  Future<void> end() async {
    unawaited(live.end());
    await tour.settle(20);
  }
}

Future<void> evening(
  WidgetTester tester,
  Future<void> Function(Evening evening) body,
) async {
  const speech = MethodChannel('wordperch/speech');
  final messages = tester.binding.defaultBinaryMessenger;
  messages.setMockMethodCallHandler(speech, (_) async => null);
  addTearDown(() => messages.setMockMethodCallHandler(speech, null));
  final handset = Handset(tester);
  final lines = <Socket>[];
  await PhoneTour.run(
    tester,
    screen: phone,
    around: (app, _) => VoiceScope(
      (agent, deeds, audio) => Conversation(
        () async {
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
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      final reader = tester.widget<PageBody>(find.byType(PageBody)).reader;
      await body(Evening(tour, reader, handset, lines));
    },
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('starting Listen pauses the call resting in the corner', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      expect(await evening.heard(), isTrue);
      await evening.minimise();
      expect(await evening.heard(), isTrue, reason: 'a resting call listens');

      await evening.read(aloud: true);
      expect(evening.reads, isTrue);
      expect(evening.live.held, isTrue);
      expect(evening.handset.microphone, isNull);
      expect(await evening.heard(), isFalse);
      final played = evening.handset.sounds.length;
      evening.lines.last.incoming.add(words);
      await evening.tour.settle();
      expect(evening.handset.sounds, hasLength(played));
      expect(find.byType(LiveStage), findsOneWidget, reason: 'the call waits');
      await evening.photograph('listen-over-call');

      evening.live.expand();
      await evening.tour.settle(12);
      expect(evening.reads, isFalse);
      expect(evening.live.held, isFalse);
      expect(await evening.heard(), isTrue, reason: 'the same call goes on');
      expect(evening.lines, hasLength(1));

      await evening.end();
      expect(evening.reads, isFalse);
      expect(find.text('Keep listening'), findsOneWidget);
    });
  });

  testWidgets('starting a call pauses Listen, which offers to carry on', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.read(aloud: true);
      expect(evening.reads, isTrue);

      await evening.talk();
      expect(evening.reads, isFalse);
      expect(await evening.heard(), isTrue);

      await evening.end();
      expect(find.byType(LiveStage), findsNothing);
      expect(evening.reads, isFalse, reason: 'the reader decides');
      await evening.photograph('listen-after-call');
      await evening.tour.tap('Keep listening');
      expect(evening.reads, isTrue);
    });
  });

  testWidgets('a call that found nothing playing offers nothing', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      await evening.end();
      expect(find.text('Keep listening'), findsNothing);
      expect(evening.reads, isFalse);
    });
  });

  testWidgets('ending a call that gave way leaves Listen playing', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      await evening.listen();
      await evening.talk();
      await evening.minimise();
      await evening.read(aloud: true);
      await evening.end();
      expect(evening.reads, isTrue);
      expect(find.text('Keep listening'), findsNothing);
    });
  });
}
