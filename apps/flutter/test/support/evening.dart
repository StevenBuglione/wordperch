import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';

import 'handset.dart';
import 'phone_tour.dart';
import 'voice.dart';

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

  Future<void> showBars() async {
    final more = find
        .byWidgetPredicate(
          (widget) =>
              widget is Semantics && widget.properties.label == 'More' ||
              widget is Tooltip && widget.message == 'More',
        )
        .hitTestable();
    if (more.evaluate().isNotEmpty) return;
    await tester.tapAt(tester.view.physicalSize.center(Offset.zero));
    await tour.settle();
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
  Future<void> Function(Evening evening) body, {
  Size screen = phone,
  double textScale = 1,
  String appearance = 'DARK',
  FakeViewPadding? edges,
  Map<String, Object> replies = const {},
}) async {
  const speech = MethodChannel('wordperch/speech');
  final messages = tester.binding.defaultBinaryMessenger;
  messages.setMockMethodCallHandler(speech, (_) async => null);
  addTearDown(() => messages.setMockMethodCallHandler(speech, null));
  final handset = Handset(tester);
  final lines = <Socket>[];
  await PhoneTour.run(
    tester,
    screen: screen,
    textScale: textScale,
    appearance: appearance,
    edges: edges,
    replies: replies,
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
