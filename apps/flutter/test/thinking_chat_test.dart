import 'dart:async';
import 'dart:ui' show Tristate;

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart' show Press;
import 'package:wordperch_playground/reader/answers/answer.dart';
import 'package:wordperch_playground/reader/answers/card.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/thinking/line.dart';
import 'package:wordperch_playground/reader/thinking/trail.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/chat_preview/thinking/scripts.dart';

import 'support/phone_tour.dart';

const phone = Size(402, 874);
const question = 'Who drew the second map?';

typedef Chat = ({PhoneTour tour, ChatPreviewState server, ChatDesk desk});

Future<void> chatting(
  WidgetTester tester,
  Future<void> Function(Chat chat) body, {
  double textScale = 1,
  String appearance = 'DARK',
  Size screen = phone,
}) async {
  final server = ChatPreviewState();
  await PhoneTour.run(
    tester,
    (tour) async {
      await tour.tap('Chats');
      final desk = tester.widget<ChatStage>(find.byType(ChatStage)).rooms.desk;
      await tour.settle();
      desk
        ..clear()
        ..begin(tour.book);
      try {
        await body((tour: tour, server: server, desk: desk));
      } finally {
        server.replay = null;
        await tour.settle();
      }
    },
    screen: screen,
    textScale: textScale,
    appearance: appearance,
    chats: server,
  );
}

extension Asking on Chat {
  WidgetTester get tester => tour.tester;

  Future<void> ask(
    String? script, {
    int? until,
    String words = question,
  }) async {
    server.replay = script == null
        ? null
        : ThinkingReplay(thinkingScripts[script]!, until: until);
    unawaited(desk.send(words: words));
    await pass(1400);
  }

  Future<void> pass(int milliseconds) async {
    for (var at = 0; at < milliseconds; at += 50) {
      await tester.pump(const Duration(milliseconds: 50));
    }
  }

  String get line => [
    for (final text in tester.widgetList<RichText>(
      find.descendant(
        of: find.byType(ThinkingLine).last,
        matching: find.byType(RichText),
      ),
    ))
      text.text.toPlainText(),
  ].where((words) => words.length > 1).last;

  Future<void> open() async {
    await tester.tap(find.byType(ThinkingLine).last);
    await pass(700);
  }

  double topOf(Finder found) => tester.getTopLeft(found.first).dy;

  Finder words(String part) => find.textContaining(part, findRichText: true);

  Future<void> drag(double by) async {
    await tester.drag(find.byType(ListView).last, Offset(0, by));
    await pass(900);
  }
}

SemanticsData spoken(WidgetTester tester) =>
    tester.getSemantics(find.byType(ThinkingLine).last).getSemanticsData();

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('one quiet line waits, and opens in place', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 7600);
      expect(chat.line, 'Reading chapter 3');
      expect(find.byType(ThinkingTrail), findsNothing);
      final above = chat.topOf(chat.words(question));
      await chat.open();
      expect(chat.line, 'Thinking');
      expect(chat.words('Jory says there were two sheets'), findsOneWidget);
      expect(find.text('Read chapter 1'), findsOneWidget);
      expect(chat.topOf(chat.words(question)), above);
      await chat.open();
      expect(find.byType(ThinkingTrail), findsNothing);
    });
  });

  testWidgets('steps, words and a picture stand in one answer', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('card', words: 'How is everyone connected?');
      for (var i = 0; i < 80 && chat.line != 'Reading chapter 5'; i++) {
        await chat.pass(100);
      }
      expect(chat.line, 'Reading chapter 5');
      expect(find.byType(PictureCard), findsNothing);
      await chat.pass(20000);
      final line = find.byType(ThinkingLine);
      await tester.dragUntilVisible(
        line,
        find.byType(ListView).last,
        const Offset(0, 120),
      );
      await chat.drag(160);
      final words = chat.topOf(chat.words('Everything runs through Mara'));
      expect(chat.topOf(line), lessThan(words));
      expect(words, lessThan(chat.topOf(find.byType(PictureCard))));
      await chat.open();
      expect(find.byType(ThinkingTrail), findsOneWidget);
      expect(find.text('Read chapter 5'), findsOneWidget);
      expect(find.text('Drew a picture'), findsOneWidget);
    });
  });

  testWidgets('a new question starts at the top of the page', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 1400);
      final first = chat.topOf(chat.words(question));
      expect(first, lessThan(230));
      chat.server.replay = null;
      await chat.pass(9000);
      await chat.ask('thinking', until: 1400, words: 'And who kept it?');
      expect(chat.topOf(find.text('And who kept it?')), closeTo(first, 30));
    });
  });

  testWidgets('the line stays with the answer and after reopening', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      await chat.pass(20000);
      expect(chat.line, 'Thought for 10 s · Read 3 chapters');
      final id = chat.desk.chat.thread!['id'] as String;
      await chat.open();
      expect(chat.words('Jory says there were two sheets'), findsOneWidget);
      chat.desk.clear();
      chat.desk.fresh();
      await chat.pass(600);
      expect(find.byType(ThinkingLine), findsNothing);
      unawaited(chat.desk.open(id));
      await chat.pass(900);
      expect(chat.line, 'Thought for 10 s · Read 3 chapters');
      await chat.open();
      expect(chat.words('Jory says there were two sheets'), findsOneWidget);
    });
  });

  testWidgets('an open trail stays open when the answer comes', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      await chat.pass(1500);
      await chat.open();
      expect(find.byType(ThinkingTrail), findsOneWidget);
      await chat.pass(8000);
      final above = chat.topOf(chat.words(question));
      await chat.pass(9000);
      expect(find.byType(ThinkingTrail), findsOneWidget);
      expect(chat.line, 'Thought for 10 s · Read 3 chapters');
      expect(chat.topOf(chat.words(question)), closeTo(above, 1));
    });
  });

  testWidgets('a closed chapter says why', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('refused', until: 8100);
      await chat.open();
      expect(find.text('Left chapter 3 closed'), findsOneWidget);
      expect(chat.words('stays closed until you get there'), findsOneWidget);
    });
  });

  testWidgets('a summary is called a summary', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('summary', until: 7000);
      await chat.open();
      expect(find.text('Summary of the model’s thinking'), findsOneWidget);
    });
  });

  testWidgets('steps alone, when no words are shared', (tester) async {
    await chatting(tester, (chat) async {
      await chat.ask('steps', until: 2100);
      expect(chat.line, 'Searching the book for “second map”');
      await chat.open();
      expect(find.text('Summary of the model’s thinking'), findsNothing);
      await chat.pass(300);
      chat.server.replay = null;
      await chat.pass(600);
      expect(chat.line, startsWith('Stopped after 2 s'));
    });
  });

  testWidgets('a step says what was looked for and what came back', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('steps', until: 2250);
      await chat.pass(600);
      await chat.open();
      final rows = find.byType(StepRow);
      expect(rows, findsOneWidget);
      for (final told in ['Searched the book for “second map”', '2 matches']) {
        expect(
          find.descendant(of: rows, matching: find.text(told)),
          findsOneWidget,
        );
      }
      expect(
        find.descendant(of: rows, matching: find.byType(Press)),
        findsNothing,
      );
    });
  });

  testWidgets('thinking and steps stand in the order they happened', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 7600);
      await chat.open();
      final places = [
        chat.words('Jory says there were two sheets'),
        find.text('Read chapter 1'),
        find.text('Read chapter 2'),
        chat.words('The corner where her mother'),
      ].map(chat.topOf).toList();
      expect(places, [...places]..sort());
      expect(places.toSet(), hasLength(4));
    });
  });

  testWidgets('an older server shows one calm line and then the answer', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask(null);
      expect(find.byType(ThinkingLine), findsOneWidget);
      expect(
        tester.widget<ThinkingLine>(find.byType(ThinkingLine)).thinking.empty,
        isTrue,
      );
      final node = spoken(tester);
      expect(node.hasAction(SemanticsAction.tap), isFalse);
      await tester.tap(find.byType(ThinkingLine), warnIfMissed: false);
      await chat.pass(500);
      expect(find.byType(ThinkingTrail), findsNothing);
      await chat.pass(15000);
      expect(find.byType(ThinkingLine), findsNothing);
      expect(find.byType(ClearAnswer), findsOneWidget);
    });
  });

  testWidgets('Stop keeps what was shown and offers the question again', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 7600);
      unawaited(chat.desk.chat.stop());
      await chat.pass(900);
      expect(chat.line, 'Stopped after 8 s · Read 2 chapters');
      expect(find.text('Stopped. Nothing more will be sent.'), findsNothing);
      await chat.open();
      expect(find.text('Reading chapter 3'), findsOneWidget);
      expect(find.text('Not finished'), findsOneWidget);
      chat.server.replay = null;
      await tester.tap(find.text('Ask again'));
      await chat.pass(900);
      expect(chat.desk.chat.messages.last['role'], 'reader');
      await chat.pass(15000);
    });
  });

  testWidgets('a failure keeps the work and offers the question again', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('failed');
      await chat.pass(6000);
      expect(chat.line, 'Thought for 5 s · Read chapter 1');
      expect(chat.words('The model didn’t answer'), findsOneWidget);
      expect(find.text('Try again'), findsOneWidget);
      await chat.open();
      expect(find.text('Read chapter 1'), findsOneWidget);
    });
  });

  testWidgets('a lost connection says so and never shows torn text', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      await chat.pass(3000);
      chat.tour.chats.hangUp();
      chat.server.change(offline: true);
      await chat.pass(6000);
      expect(chat.line, 'Reconnecting');
      chat.server.change(offline: false);
      await chat.pass(14000);
      expect(chat.line, 'Thought for 10 s · Read 3 chapters');
      expect(chat.words('Keep an eye on that empty corner'), findsOneWidget);
    });
  });

  testWidgets('leaving the app and coming back finds the answer', (
    tester,
  ) async {
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      await chat.pass(3000);
      for (final state in const [
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.paused,
      ]) {
        tester.binding.handleAppLifecycleStateChanged(state);
      }
      chat.tour.chats.hangUp();
      await chat.pass(6000);
      for (final state in const [
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.resumed,
      ]) {
        tester.binding.handleAppLifecycleStateChanged(state);
      }
      await chat.pass(14000);
      expect(chat.line, 'Thought for 10 s · Read 3 chapters');
      expect(chat.words('Keep an eye on that empty corner'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('the page stays where the reader scrolled it', (tester) async {
    await chatting(tester, (chat) async {
      unawaited(chat.desk.open('crossing'));
      await chat.pass(900);
      await chat.ask('thinking');
      await chat.pass(9400);
      final asked = chat.topOf(find.text(question));
      await chat.drag(260);
      final held = chat.topOf(find.text(question));
      expect(held, greaterThan(asked + 100));
      await chat.pass(9000);
      expect(chat.topOf(find.text(question)), closeTo(held, 1));
    });
  });

  testWidgets('a screen reader hears the state, not each word', (tester) async {
    final handle = tester.ensureSemantics();
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 3000);
      var node = spoken(tester);
      expect(node.label, 'Thinking. Show the thinking');
      expect(node.flagsCollection.isLiveRegion, isTrue);
      expect(node.flagsCollection.isExpanded, Tristate.isFalse);
      await chat.open();
      node = spoken(tester);
      expect(node.label, 'Thinking. Hide the thinking');
      expect(node.flagsCollection.isExpanded, Tristate.isTrue);
      final trail = tester.getSemantics(
        chat.words('Jory says there were two sheets'),
      );
      expect(trail.flagsCollection.isLiveRegion, isFalse);
    });
    handle.dispose();
  });

  testWidgets('a screen reader is told once that the answer has begun', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      for (var i = 0; i < 200 && !chat.line.startsWith('Thought'); i++) {
        await chat.pass(100);
      }
      expect(spoken(tester).label, startsWith('Thought for '));
      expect(spoken(tester).flagsCollection.isLiveRegion, isTrue);
      await chat.open();
      expect(spoken(tester).flagsCollection.isLiveRegion, isFalse);
      await chat.pass(20000);
      expect(spoken(tester).flagsCollection.isLiveRegion, isFalse);
    });
    handle.dispose();
  });

  testWidgets('time is read out in words', (tester) async {
    final handle = tester.ensureSemantics();
    await chatting(tester, (chat) async {
      await chat.ask('thinking');
      await chat.pass(20000);
      expect(
        spoken(tester).label,
        'Thought for 10 seconds. Read 3 chapters. Show the thinking',
      );
      expect(spoken(tester).flagsCollection.isLiveRegion, isFalse);
    });
    handle.dispose();
  });

  testWidgets('Spanish', (tester) async {
    await chatting(tester, (chat) async {
      StyleScope.of(
        tester.element(find.byType(ChatStage)),
      )!.change((settings) => settings.setLanguage('es'));
      await chat.pass(300);
      await chat.ask('refused', until: 7600);
      expect(chat.line, 'Leyendo el capítulo 3');
      await chat.open();
      expect(find.text('Read chapter 1'), findsNothing);
      for (final label in chat.tour.labels) {
        expect(label, isNot(contains('chapter')));
      }
    });
  });

  for (final appearance in ['DARK', 'PAPER']) {
    testWidgets('fits at twice the text size, $appearance', (tester) async {
      await chatting(tester, textScale: 2, appearance: appearance, (
        chat,
      ) async {
        await chat.ask('refused');
        await chat.pass(1500);
        await chat.open();
        await chat.pass(22000);
        expect(tester.takeException(), isNull);
        expect(chat.line, 'Thought for 10 s\nRead 2 chapters');
      });
    });
  }

  testWidgets('nothing moves with Reduce Motion', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await chatting(tester, (chat) async {
      await chat.ask('thinking', until: 3000);
      double lit() => tester
          .widgetList<FadeTransition>(
            find.descendant(
              of: find.byType(Breathing),
              matching: find.byType(FadeTransition),
            ),
          )
          .fold(1, (all, one) => all * one.opacity.value);
      final before = lit();
      await chat.pass(700);
      expect(lit(), before);
      await tester.tap(find.byType(ThinkingLine));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      expect(find.byType(ThinkingTrail), findsOneWidget);
    });
  });
}
