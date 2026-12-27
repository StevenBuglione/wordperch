import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/dock.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/thinking/line.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/stage/script.dart';
import 'package:wordperch_playground/studio/chat_preview/stage/scripts.dart';
import 'package:wordperch_playground/ui/settling_text.dart';

import 'phone_tour.dart';
import 'voice.dart';

const phone = Size(402, 874);
Map<String, Object> shownPicture(int answer) {
  final event = eventOf(stageScripts['tomas']!.cues.values.first, answer, 0);
  return {
    'type': 'show',
    'answer': answer,
    'at': 0,
    'surface': event.surface,
    'plain': event.plain,
    'source': 'reading',
    'messages': event.messages,
  };
}

const question = 'Why does the old map matter so much?';

class Call {
  Call(this.tour, this.live);
  final PhoneTour tour;
  final LiveTalk live;
  late Socket wire;
  late Device device;
  int turn = 0;

  WidgetTester get tester => tour.tester;

  Future<void> pass(int milliseconds) async {
    for (var at = 0; at < milliseconds; at += 50) {
      await tester.pump(const Duration(milliseconds: 50));
    }
  }

  Future<void> say(Map<String, Object> message) async {
    wire.say(message);
    await pass(100);
  }

  Future<void> ask(String words) async {
    turn++;
    await say({'type': 'speech', 'turn': turn, 'answer': turn - 1});
    await say({'type': 'heard', 'turn': turn, 'text': words, 'final': true});
    await say({'type': 'working', 'on': true});
  }

  Future<void> askWhileItTalks(String words, {bool cut = false}) async {
    turn++;
    await say({'type': 'speech', 'turn': turn, 'answer': turn - 1});
    await say({'type': 'speaking', 'answer': turn});
    wire.incoming.add(List.filled(4800, 0));
    await pass(200);
    await say({
      'type': 'heard',
      'turn': turn,
      'text': words,
      'final': true,
      if (cut) 'cut': true,
    });
    await say({'type': 'working', 'on': true});
    await fallSilent();
  }

  Future<void> fallSilent() async {
    device.drains.last();
    await pass(1500);
  }

  Future<void> finish(String words) async {
    await answer(words);
    await say({'type': 'answer', 'answer': turn, 'text': words, 'final': true});
    await fallSilent();
  }

  void picture() => live.stage
    ..show.apply(eventOf(stageScripts['tomas']!.cues.values.first, 0, 0))
    ..opened = true;

  Finder words(String words) => find.byWidgetPredicate(
    (widget) => widget is SettlingText && widget.words == words,
  );

  double shown(Finder finder) => tester
      .widgetList<AnimatedOpacity>(
        find.ancestor(of: finder, matching: find.byType(AnimatedOpacity)),
      )
      .fold(1, (all, one) => all * one.opacity);

  Future<void> think(String words, {String source = 'raw'}) =>
      say({'type': 'thinking', 'text': words, 'source': source});

  Future<void> step(String label, String state) => say({
    'type': 'step',
    'call': {
      'type': 'tool_call',
      'callId': 'one',
      'tool': 'get_chapter',
      'label': label,
      'state': state,
    },
  });

  Future<void> answer(String words) async {
    await say({'type': 'working', 'on': false});
    await say({'type': 'speaking', 'answer': turn});
    wire.incoming.add(List.filled(4800, 0));
    await say({
      'type': 'answer',
      'answer': turn,
      'text': words,
      'final': false,
    });
  }

  Future<void> open() async {
    await tester.tap(find.byType(ThinkingLine).hitTestable());
    await pass(1200);
  }

  Finder asked(String words) => find.byWidgetPredicate(
    (widget) => widget is Semantics && widget.properties.label == words,
  );

  double get top => tester.getTopLeft(asked(question).hitTestable().first).dy;

  Finder get lineShown => live.stage.opened
      ? find.byType(ThinkingLine).last
      : find.byType(ThinkingLine).first;

  String get line => [
    for (final text in tester.widgetList<RichText>(
      find.descendant(of: lineShown, matching: find.byType(RichText)),
    ))
      text.text.toPlainText(),
  ].where((words) => words.length > 1).last;

  Rect get orb => tester.getRect(find.byType(LiveOrb).last);
}

Future<void> calling(
  WidgetTester tester,
  Future<void> Function(Call call) body, {
  bool thinks = true,
  double textScale = 1,
  String appearance = 'DARK',
  Map<String, Object> replies = const {},
}) async {
  Call? call;
  final sockets = <Socket>[];
  final device = Device();
  await PhoneTour.run(
    tester,
    (tour) async {
      await tour.tap('Chats');
      final stage = tester.widget<ChatStage>(find.byType(ChatStage));
      final live = tester.widget<ChatDock>(find.byType(ChatDock)).live!;
      final now = call = Call(tour, live);
      tour.chats.allow(yes: true);
      stage.rooms.desk
        ..clear()
        ..begin(tour.book);
      await live.findVoices();
      await tour.settle();
      live.start(tester.element(find.byType(ChatStage)));
      await now.pass(600);
      now
        ..wire = sockets.last
        ..device = device;
      await now.say({
        'type': 'connected',
        'numbered': true,
        'live': true,
        if (thinks) 'thinks': true,
      });
      await now.pass(6000);
      try {
        await body(now);
      } finally {
        live
          ..end().ignore()
          ..gone();
        await tour.settle();
      }
    },
    screen: phone,
    textScale: textScale,
    appearance: appearance,
    replies: replies,
    around: (app, _) => VoiceScope(
      (agent, deeds, _) => Conversation(
        () async {
          sockets.add(Socket());
          return sockets.last;
        },
        device,
        agent,
        deeds: deeds,
      ),
      child: app,
    ),
  );
  expect(call, isNotNull);
}
