import 'dart:ui' show Tristate;

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/dock.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/live/talk.dart';
import 'package:wordperch_playground/reader/thinking/line.dart';
import 'package:wordperch_playground/reader/thinking/trail.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/stage/script.dart';
import 'package:wordperch_playground/studio/chat_preview/stage/scripts.dart';
import 'package:wordperch_playground/ui/settling_text.dart';
import 'package:wordperch_playground/ui/stage/edge_words.dart';

import 'support/phone_tour.dart';
import 'support/voice.dart';

const phone = Size(402, 874);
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

List<String> announced(WidgetTester tester) {
  final spoken = <String>[];
  void visit(SemanticsNode node, bool live) {
    final data = node.getSemanticsData();
    final here = live || data.flagsCollection.isLiveRegion;
    if (here && data.label.isNotEmpty) spoken.add(data.label);
    node.visitChildren((child) {
      visit(child, here);
      return true;
    });
  }

  for (final view in tester.binding.renderViews) {
    if (view.owner?.semanticsOwner?.rootSemanticsNode case final root?) {
      visit(root, false);
    }
  }
  return spoken;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('one line waits under the question, clear of the orb', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      await call.pass(1200);
      expect(call.line, 'Thinking');
      await call.think('The map is the first thing Mara trusts. ');
      await call.pass(1500);
      expect(call.line, 'The map is the first thing Mara trusts.');
      final line = tester.getRect(call.lineShown);
      expect(line.top, greaterThan(call.orb.bottom));
      expect(find.byType(ThinkingTrail), findsNothing);
      expect(call.live.stage.opened, isFalse);
    });
  });

  testWidgets('opening moves the question up and closes with the answer', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      await call.think('The map is the first thing Mara trusts. ');
      await call.step('Reading chapter 2', 'running');
      await call.pass(1500);
      expect(call.line, 'Reading chapter 2');
      final centred = call.orb;
      await call.open();
      expect(call.live.stage.opened, isTrue);
      expect(call.orb.width, lessThan(centred.width / 2));
      expect(call.orb.top, greaterThan(centred.bottom));
      expect(find.byType(ThinkingTrail), findsOneWidget);
      final trail = tester.getRect(find.byType(ThinkingTrail));
      expect(trail.top, lessThan(phone.height * .5));
      expect(trail.bottom, lessThan(call.orb.top));
      await call.step('Read chapter 2', 'done');
      await call.pass(500);
      expect(find.text('Read chapter 2'), findsOneWidget);
      await call.answer('Because it is the first thing that can be wrong.');
      await call.pass(900);
      expect(find.byType(ThinkingTrail), findsNothing);
      expect(find.byType(ThinkingLine).hitTestable(), findsNothing);
    });
  });

  testWidgets('a picture steps aside when the thinking opens', (tester) async {
    await calling(tester, (call) async {
      call.live.stage.show.apply(
        eventOf(stageScripts['tomas']!.cues.values.first, 0, 0),
      );
      call.live.stage.opened = true;
      await call.ask(question);
      await call.step('Reading chapter 5', 'running');
      await call.pass(1500);
      expect(call.live.stage.show.shown, isNotNull);
      final line = tester.getRect(find.byType(ThinkingLine).last);
      expect(line.right, lessThanOrEqualTo(call.orb.left));
      expect(line.bottom, greaterThan(call.orb.top - 20));
      await call.open();
      expect(find.byType(ThinkingTrail), findsOneWidget);
      expect(
        tester.getRect(find.byType(ThinkingTrail)).top,
        lessThan(phone.height * .5),
      );
      final faded = tester.widget<AnimatedOpacity>(
        find
            .ancestor(
              of: find.byType(StageArea),
              matching: find.byType(AnimatedOpacity),
            )
            .first,
      );
      expect(faded.opacity, 0);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('a screen reader turns back to an earlier picture and on to the '
      'last one', (tester) async {
    await calling(tester, (call) async {
      final cues = stageScripts['tomas']!.cues.values.toList();
      final spoken = tester.ensureSemantics();
      Iterable<SemanticsNode> heard() =>
          tester.semantics.simulatedAccessibilityTraversal();
      await call.ask(question);
      call.live.stage.opened = true;
      for (final (at, cue) in cues.take(2).indexed) {
        call.live.stage
          ..show.apply(eventOf(cue, at, 0))
          ..look(null);
        await call.pass(1200);
      }
      await call.answer('Because it is the first thing that can be wrong.');
      expect(call.live.phase, LivePhase.speaking);
      final stop = heard().singleWhere((node) => node.label == 'Interrupt');
      stop.owner!.performAction(stop.id, SemanticsAction.tap);
      await call.pass(1500);
      expect(call.live.phase, isNot(LivePhase.speaking));
      final show = call.live.stage.show;
      expect(show.moments, hasLength(1));
      Future<void> turn(String words) async {
        expect(heard().where((node) => node.label.isEmpty), isEmpty);
        final node = heard().singleWhere(
          (node) => node.label == show.shown!.event.plain,
        );
        final offered = node.getSemanticsData().customSemanticsActionIds!;
        final id = CustomSemanticsAction.getIdentifier(
          CustomSemanticsAction(label: words),
        );
        expect(offered, [id]);
        node.owner!.performAction(node.id, SemanticsAction.customAction, id);
        await call.pass(1200);
      }

      final last = show.shown;
      await turn('Earlier picture');
      expect(show.looking, 0);
      await turn('Later picture');
      expect(show.looking, isNull);
      expect(show.shown, last);
      spoken.dispose();
    });
  });

  testWidgets('a second question over a picture is seen to be heard', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      call.picture();
      await call.finish('Because it is the first thing that can be wrong.');
      expect(call.live.phase, LivePhase.listening);
      const second = 'Who is the most important person in that chapter?';
      await call.askWhileItTalks(second);
      expect(call.live.phase, LivePhase.thinking);
      expect(call.live.stage.show.shown, isNotNull);
      expect(call.shown(call.words(second).last), 1);
      expect(call.line, 'Thinking');
      await call.step('Reading chapter 4', 'running');
      await call.pass(1500);
      expect(call.line, 'Reading chapter 4');
      expect(find.byType(ThinkingLine).hitTestable(), findsOneWidget);
      await call.pass(100000);
      expect(call.line, 'Reading chapter 4', reason: 'it looks for longer');
      expect(call.live.muted, isFalse);
      await call.finish('Mara is.');
      expect(call.live.stage.thinking, isNull);
      expect(call.live.phase, LivePhase.listening);
    });
  });

  for (final pictured in [true, false]) {
    testWidgets('a piece of a question shows only that it looks, '
        '${pictured ? 'over a picture' : 'in words'}', (tester) async {
      await calling(tester, (call) async {
        await call.ask(question);
        if (pictured) call.picture();
        await call.finish('Because it is the first thing that can be wrong.');
        await call.askWhileItTalks('Who is the', cut: true);
        await call.step('Reading chapter 4', 'running');
        await call.pass(1500);
        expect(find.textContaining('Who is the'), findsNothing);
        expect(call.live.stage.reader!.text, isEmpty);
        expect(call.live.stage.answer, isNull);
        expect(call.line, 'Reading chapter 4');
        expect(find.byType(ThinkingLine).hitTestable(), findsOneWidget);
        await call.finish('Mara is the one who matters most there.');
        expect(call.live.stage.answer!.text, startsWith('Mara is'));
        expect(call.words(question), findsNothing);
        expect(tester.takeException(), isNull);
      });
    });
  }

  testWidgets('steps alone, and nothing kept from the question before', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      await call.step('Reading chapter 1', 'running');
      await call.pass(1400);
      expect(call.line, 'Reading chapter 1');
      await call.ask('Who drew it?');
      await call.pass(1400);
      expect(call.live.stage.thinking!.empty, isTrue);
      expect(call.line, 'Thinking');
    });
  });

  testWidgets('talking over it or Stop ends it at once', (tester) async {
    await calling(tester, (call) async {
      await call.ask(question);
      await call.think('The map is the first thing Mara trusts. ');
      await call.pass(900);
      await call.open();
      call.live.interrupt();
      await call.pass(600);
      expect(call.live.stage.thinking, isNull);
      expect(find.byType(ThinkingTrail), findsNothing);
      await call.think('Too late. ');
      expect(find.textContaining('Too late'), findsNothing);
    });
  });

  testWidgets('leaving the app ends it, and coming back is calm', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      await call.think('The map is the first thing Mara trusts. ');
      await call.pass(900);
      call.live.didChangeAppLifecycleState(AppLifecycleState.paused);
      await call.pass(400);
      expect(call.live.stage.thinking, isNull);
      call.live.didChangeAppLifecycleState(AppLifecycleState.resumed);
      await call.pass(900);
      expect(call.live.muted, isTrue, reason: 'it never listens by itself');
      expect(find.text('Muted while you were away').hitTestable(), findsOne);
      expect(find.byType(ThinkingLine).hitTestable(), findsNothing);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('over a picture it says why it is muted until one tap', (
    tester,
  ) async {
    await calling(tester, (call) async {
      await call.ask(question);
      call.picture();
      await call.finish('Because it is the first thing that can be wrong.');
      call.live
        ..didChangeAppLifecycleState(AppLifecycleState.hidden)
        ..didChangeAppLifecycleState(AppLifecycleState.resumed);
      await call.pass(12000);
      final why = find.text('Muted while you were away').hitTestable();
      expect(why, findsOne, reason: 'it stays until it is answered');
      expect(call.live.muted, isTrue);
      await tester.tap(find.text('Unmute').hitTestable().first);
      await call.pass(1500);
      expect(call.live.muted, isFalse);
      expect(why, findsNothing);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('an older server shows no line at all', (tester) async {
    await calling(tester, thinks: false, (call) async {
      await call.ask(question);
      await call.think('This must not be shown. ');
      await call.pass(1500);
      expect(call.live.phase, LivePhase.thinking);
      expect(find.byType(ThinkingLine), findsNothing);
    });
  });

  testWidgets('the trail stays where the reader scrolled it', (tester) async {
    await calling(tester, (call) async {
      await call.ask(question);
      for (var i = 0; i < 24; i++) {
        await call.think('Thought number $i is long enough for a line. ');
        await call.think('\n\n');
      }
      await call.pass(900);
      await call.open();
      final trail = find.byType(ThinkingTrail);
      expect(tester.getRect(trail).bottom, lessThan(call.orb.top));
      await tester.dragFrom(const Offset(200, 600), const Offset(0, 160));
      await call.pass(900);
      final held = tester.getRect(trail).top;
      for (var i = 0; i < 4; i++) {
        await call.think('Another thought that takes up a line. ');
        await call.think('\n\n');
      }
      await call.pass(900);
      expect(tester.getRect(trail).top, closeTo(held, 1));
    });
  });

  testWidgets('a screen reader hears the state once', (tester) async {
    final handle = tester.ensureSemantics();
    await calling(tester, (call) async {
      await call.ask(question);
      await call.think('The map is the first thing Mara trusts. ');
      await call.pass(1500);
      final node = tester.getSemantics(find.byType(ThinkingLine).hitTestable());
      expect(node.label, 'Thinking. Show the thinking');
      expect(node.flagsCollection.isLiveRegion, isFalse);
      expect(node.flagsCollection.isExpanded, Tristate.isFalse);
      expect(node.getSemanticsData().hasAction(SemanticsAction.tap), isTrue);
    });
    handle.dispose();
  });

  for (final opened in [false, true]) {
    testWidgets(
      'a screen reader is told the state and no piece of the thinking, '
      '${opened ? 'open' : 'closed'}',
      (tester) async {
        final handle = tester.ensureSemantics();
        await calling(tester, (call) async {
          await call.ask(question);
          await call.think('The map is the first thing Mara trusts. ');
          await call.pass(1500);
          if (opened) await call.open();
          final before = announced(tester);
          expect(before.join(), contains('Thinking'));
          for (final piece in ['Jory drew ', 'the harbour ', 'by hand. ']) {
            await call.think(piece);
            await call.pass(1500);
            expect(announced(tester), before);
          }
          expect(before.join(), isNot(contains('Mara')));
          expect(
            find.byType(ThinkingTrail),
            opened ? findsOneWidget : findsNothing,
          );
        });
        handle.dispose();
      },
    );
  }

  testWidgets('nothing moves with Reduce Motion', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await calling(tester, (call) async {
      await call.ask(question);
      await call.think('The map is the first thing Mara trusts. ');
      await call.pass(1500);
      double lit() => tester
          .widgetList<FadeTransition>(
            find.descendant(
              of: find.descendant(
                of: call.lineShown,
                matching: find.byType(Breathing),
              ),
              matching: find.byType(FadeTransition),
            ),
          )
          .fold(1, (all, one) => all * one.opacity.value);
      final before = lit();
      await call.pass(700);
      expect(lit(), before);
      await tester.tap(find.byType(ThinkingLine).hitTestable());
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      expect(find.byType(ThinkingTrail), findsOneWidget);
    });
  });

  testWidgets('Spanish', (tester) async {
    await calling(tester, (call) async {
      StyleScope.of(
        tester.element(find.byType(ChatStage, skipOffstage: false)),
      )!.change((settings) => settings.setLanguage('es'));
      await call.ask(question);
      await call.step('Reading chapter 2', 'running');
      await call.pass(1500);
      expect(call.line, 'Leyendo el capítulo 2');
    });
  });

  for (final appearance in ['DARK', 'PAPER']) {
    testWidgets('fits at twice the text size, $appearance', (tester) async {
      await calling(tester, textScale: 2, appearance: appearance, (call) async {
        await call.ask(question);
        await call.think('The map is the first thing Mara trusts. ');
        await call.step('Reading chapter 2', 'running');
        await call.pass(1500);
        await call.open();
        expect(find.byType(ThinkingTrail), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    });
  }
}
