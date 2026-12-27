import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/picture_words.dart';
import 'package:wordperch_playground/reader/answers/answer.dart';
import 'package:wordperch_playground/reader/answers/card.dart';
import 'package:wordperch_playground/reader/answers/keep.dart';
import 'package:wordperch_playground/reader/answers/marks.dart';
import 'package:wordperch_playground/reader/answers/passage.dart';
import 'package:wordperch_playground/reader/answers/prose.dart';
import 'package:wordperch_playground/reader/chats/stage.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/desk.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/phone_tour.dart';

typedef Body = Future<void> Function(PhoneTour tour, ChatDesk desk);

Future<void> answered(
  WidgetTester tester,
  String chat,
  Body body, {
  bool coming = false,
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.tap('Chats');
    final desk = tester.widget<ChatStage>(find.byType(ChatStage)).rooms.desk;
    await tour.settle();
    unawaited(desk.open(chat));
    await tour.settle(20);
    await body(tour, desk);
  },
  screen: const Size(402, 874),
  textScale: textScale,
  novel: SampleNovel(),
  chats: ChatPreviewState()
    ..answered = true
    ..coming = coming,
);

String shown(WidgetTester tester) => tester
    .widgetList<RichText>(
      find.descendant(
        of: find.byType(ClearAnswer),
        matching: find.byType(RichText),
      ),
    )
    .map((w) => w.text.toPlainText(includePlaceholders: false))
    .join('\n');

double top(WidgetTester tester, Finder at) => tester.getTopLeft(at).dy;

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('the installed server needs no chapter names or context', (
    tester,
  ) async {
    await answered(tester, 'short', (tour, desk) async {
      expect(find.text('Ch 1'), findsWidgets);
      await tester.tap(find.byType(SourceMark).first);
      await tour.settle();
      final card = find.byType(PassageCard);
      expect(
        find.descendant(of: card, matching: find.text('Chapter 1')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: card,
          matching: find.textContaining('He pushed the brass catch'),
        ),
        findsOneWidget,
      );
    });
  });

  testWidgets('a richer server adds the name and the sentences around', (
    tester,
  ) async {
    await answered(tester, 'short', coming: true, (tour, desk) async {
      await tester.tap(find.byType(SourceMark).first);
      await tour.settle();
      expect(find.text('Chapter 1, The Crossing'), findsOneWidget);
      expect(find.textContaining('“Which am I?”'), findsOneWidget);
    });
  });

  testWidgets('Open page shows the words and comes back to the same spot', (
    tester,
  ) async {
    await answered(tester, 'recap', (tour, desk) async {
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      final card = find.byType(PassageCard);
      final spot = top(tester, card);
      await tester.tap(find.text('Open page'));
      await tour.settle(24);
      expect(find.byType(ReadingPage), findsOneWidget);
      final reader = tester.widget<PageBody>(find.byType(PageBody)).reader;
      expect(
        reader.text.substring(reader.offset),
        startsWith('It was fixed to a door'),
      );
      expect(reader.changed, isFalse);
      await tester.binding.handlePopRoute();
      await tour.settle(24);
      expect(find.byType(ReadingPage), findsNothing);
      expect(card, findsOneWidget);
      expect(top(tester, card), closeTo(spot, 1));
    });
  });

  testWidgets('Open page finds words the server cut short', (tester) async {
    await answered(tester, 'short', (tour, desk) async {
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      await tour.tapStarting('Next passage');
      await tour.tapStarting('Next passage');
      expect(find.textContaining('ad been si…'), findsOneWidget);
      await tester.tap(find.text('Open page'));
      await tour.settle(10);
      final reader = tester.widget<PageBody>(find.byType(PageBody)).reader;
      expect(
        reader.text.substring(reader.offset),
        startsWith('There were two sheets in the box.'),
      );
      expect(
        find.text(
          'This passage has changed since it was saved, so it isn’t highlighted.',
        ),
        findsNothing,
      );
    });
  });

  testWidgets('Keep in notebook keeps the answer once, and can undo', (
    tester,
  ) async {
    await answered(tester, 'short', (tour, desk) async {
      Future<List<String>> bodies() async => [
        for (final note in await desk.session.notes.all('test')) note.body,
      ];
      expect(find.byType(KeepAnswer), findsOneWidget);
      await tour.tap('Keep in notebook');
      await tour.settle();
      expect(find.text('In your notebook'), findsWidgets);
      final kept = await bodies();
      expect(
        kept.where((b) => b.startsWith('So they can see the far bank.')),
        hasLength(1),
      );
      expect(kept.join(), isNot(contains('[1]')));
      await tour.tap('Undo');
      await tour.settle();
      expect(find.byTooltip('In your notebook'), findsNothing);
      expect((await bodies()).join(), isNot(contains('So they can see')));
    });
  });

  testWidgets('old numbers without a source leave no trace and no button', (
    tester,
  ) async {
    await answered(tester, 'digits', (tour, desk) async {
      expect(shown(tester), isNot(matches(RegExp(r'\[|\d'))));
      expect(find.byType(SourceMark), findsNothing);
      expect(find.byType(KeepAnswer), findsNothing);
      expect(find.textContaining('passage'), findsNothing);
    });
  });

  testWidgets('an old list reads as a list with its passages below', (
    tester,
  ) async {
    await answered(tester, 'old', (tour, desk) async {
      expect(shown(tester), isNot(contains('•')));
      expect(find.text('2 passages'), findsOneWidget);
      await tour.tapStarting('Sources');
      expect(find.text('Chapter 1'), findsOneWidget);
      expect(find.textContaining('Each time a wave broke'), findsOneWidget);
    });
  });

  testWidgets('a picture sits between the words, and the marks stay in order', (
    tester,
  ) async {
    await answered(tester, 'card', (tour, desk) async {
      final words = find.byType(AnswerProse);
      expect(words, findsNWidgets(2));
      final picture = find.byType(PictureCard);
      expect(top(tester, picture), greaterThan(top(tester, words.first)));
      expect(top(tester, words.last), greaterThan(top(tester, picture)));
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      expect(
        find.textContaining('The tide had turned', findRichText: true),
        findsWidgets,
      );
    });
  });

  testWidgets('a drawn picture is kept on a page by hand and taken back', (
    tester,
  ) async {
    await answered(tester, 'card', (tour, desk) async {
      final pages = desk.session.pages.remote;
      Future<List<PageBlock>> pictures(String title) async {
        final found = await pages.find(words: title);
        final id = found.pages.firstWhere((page) => page.title == title).id;
        final page = await pages.read(id);
        return [
          for (final block in page.blocks)
            if (block.kind == LineKind.picture) block,
        ];
      }

      final before = await pictures('The ferryman');
      final drawn = tester.widget<PictureCard>(find.byType(PictureCard)).moment;
      await tester.tap(find.byType(PictureCard));
      await tour.settle();
      await tour.tap('Keep in notebook');
      await tour.settle(20);
      await tour.tap('The ferryman');
      await tour.settle(40);
      expect(find.text('In your notebook'), findsOneWidget);
      final kept = await pictures('The ferryman');
      expect(kept, hasLength(before.length + 1));
      expect(kept.last.text, drawn['plain']);
      expect(kept.last.byAgent, isFalse);
      expect(kept.last.sources.single['book'], desk.chat.thread!['book']);
      expect(pictureOf(kept.last)!['messages'], drawn['messages']);
      await tour.tap('Undo');
      await tour.settle(40);
      expect(await pictures('The ferryman'), hasLength(before.length));

      await tour.tap('Keep in notebook');
      await tour.settle(20);
      await tester.enterText(find.byType(EditableText).last, 'Lamps');
      await tour.settle(20);
      await tour.tapStarting('New page');
      await tour.settle(40);
      expect(await pictures('Lamps'), hasLength(1));
    });
  });

  for (final whatIf in [false, true]) {
    testWidgets('a new picture takes the old one’s place or stands beside it, '
        '${whatIf ? 'what if' : 'as told'}', (tester) async {
      await answered(tester, 'card', (tour, desk) async {
        final remote = desk.session.pages.remote;
        Future<List<PageBlock>> lines() async =>
            (await remote.read('trust')).blocks;
        final before = await lines();
        final old = before.firstWhere((b) => b.kind == LineKind.picture);
        desk.chat.messages.first['context'] = [
          {
            'kind': 'note',
            'label': 'Picture on “Why Mara trusts the map”',
            'quote': old.text,
            'locator': 'trust/${old.id}',
          },
        ];
        final drawn = tester
            .widget<PictureCard>(find.byType(PictureCard))
            .moment;
        if (whatIf) drawn['source'] = 'whatif';
        await tester.tap(find.byType(PictureCard));
        await tour.settle();
        await tour.tap('Keep in notebook');
        await tour.settle(30);
        final replace = find.text(
          'Replace the picture on “Why Mara trusts the map”',
        );
        final both = find.text('Keep both on “Why Mara trusts the map”');
        expect(
          tester.getTopLeft(both).dy < tester.getTopLeft(replace).dy,
          whatIf,
          reason: 'the likelier choice comes first',
        );
        await tester.tap(whatIf ? both : replace);
        await tour.settle(40);
        final after = await lines();
        final at = after.indexWhere((b) => b.id == old.id);
        expect(after, hasLength(before.length + (whatIf ? 1 : 0)));
        expect(after[at].text, whatIf ? old.text : drawn['plain']);
        final kept = after[whatIf ? at + 1 : at];
        expect(pictureOf(kept)!['messages'], drawn['messages']);
        expect(kept.sources.single['book'], desk.chat.thread!['book']);
        await tour.tap('Undo');
        await tour.settle(40);
        final undone = await lines();
        expect(undone.map((b) => b.id), before.map((b) => b.id));
        expect(undone[at].text, old.text);
        expect(undone[at].fields, old.fields);
        expect(undone[at].sources, old.sources);
        if (whatIf) drawn['source'] = 'reading';
      });
    });
  }

  for (final (scale, told) in [(1.0, findsNothing), (2.0, findsOneWidget)]) {
    testWidgets('a picture says its words in large text, $scale', (
      tester,
    ) async {
      await answered(tester, 'card', textScale: scale, (tour, desk) async {
        final picture = tester.widget<PictureCard>(find.byType(PictureCard));
        expect(find.text('${picture.moment['plain']}'), told);
        expect(tester.takeException(), isNull);
      });
    });
  }

  testWidgets('another chat goes by its name and a cut quote opens whole', (
    tester,
  ) async {
    await answered(tester, 'earlier', (tour, desk) async {
      expect(find.text('Who keeps the lamp at…'), findsOneWidget);
      expect(find.text('Another chat'), findsNothing);
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      expect(
        find.textContaining(
          'the lamp and turned the wick down',
          findRichText: true,
        ),
        findsWidgets,
      );
    }, coming: true);
  });

  testWidgets('an answer from a note says so and opens it at that line', (
    tester,
  ) async {
    await answered(tester, 'noted', (tour, desk) async {
      final said = find.text('From your note “Tides as a clock”');
      expect(said, findsOneWidget);
      expect(find.textContaining('passage'), findsNothing);
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      expect(
        find.text('So being late here means being underwater.'),
        findsOneWidget,
      );
      expect(find.text('Open your note'), findsOneWidget);
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle(20);
      await tester.tap(said);
      await tour.settle(20);
      final page = tester.widget<NotePageView>(find.byType(NotePageView));
      expect((page.writer.id, page.line), ('hours', 'hours-2'));
      final line = find.textContaining(
        'being late here means',
        findRichText: true,
      );
      expect(tester.getRect(line.last).bottom, lessThan(874));
      await tour.tap('Back');
      await tour.settle(20);
      expect(said, findsOneWidget);
    }, coming: true);
  });

  testWidgets('a reference opens at once with Reduce Motion', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await answered(tester, 'recap', (tour, desk) async {
      await tester.tap(find.byType(SourceMark).last);
      await tour.settle();
      expect(find.text('Open page'), findsOneWidget);
      await tour.tapStarting('Next passage');
      expect(find.textContaining('Far off, in the direction'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('a table keeps its shape while longer rows arrive', (
    tester,
  ) async {
    const start = '| | Pilot |\n|---|---|\n| Shows | The channel |\n';
    final lefts = <double>[];
    for (final more in ['', '| Bridge | ${'Unwiederbringlich' * 4} |\n']) {
      await tester.pumpWidget(
        MaterialApp(
          home: Material(
            child: SizedBox(width: 320, child: AnswerProse('$start$more')),
          ),
        ),
      );
      lefts.add(tester.getTopLeft(find.text('The channel')).dx);
    }
    expect(lefts.first, greaterThan(20));
    expect(lefts.last, lefts.first);
  });

  testWidgets('a failed answer offers the question again, and no notebook', (
    tester,
  ) async {
    await answered(tester, 'failed', (tour, desk) async {
      expect(find.text('Try again'), findsOneWidget);
      expect(find.byType(KeepAnswer), findsNothing);
    });
  });

  for (final scale in [1.0, 1.3]) {
    testWidgets('what follows an opened passage stays clear, $scale', (
      tester,
    ) async {
      await answered(tester, 'recap', textScale: scale, (tour, desk) async {
        await tester.tap(find.byType(SourceMark).last);
        await tour.settle();
        final glass = top(tester, find.byType(Composer));
        final next = tester.getRect(find.text('Which map does Mara have?'));
        expect(next.bottom, lessThan(glass));
      });
    });
  }

  testWidgets('More room uses the height above the keyboard', (tester) async {
    await answered(tester, 'short', (tour, desk) async {
      desk.draft.text = 'She counts the steps twice and gets it wrong. ' * 9;
      desk.focus.requestFocus();
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle();
      final before = tester.getRect(find.byType(Composer));
      await tour.tap('More room to write');
      await tour.settle();
      final after = tester.getRect(find.byType(Composer));
      expect(after.bottom, before.bottom);
      expect(after.top, closeTo(59 + 8, 12));
      await tour.tap('Less room');
      await tour.settle();
      expect(tester.getRect(find.byType(Composer)), before);
    });
  });

  group('the keyboard under a finger', () {
    List<(String, Object?)> told(WidgetTester tester) => [
      for (final call in tester.testTextInput.log)
        if (call.method.endsWith('InteractiveKeyboard'))
          (call.method, (call.arguments as Map)['pointerY']),
    ];

    Future<void> dragging(
      WidgetTester tester,
      Future<void> Function(PhoneTour tour, ChatDesk desk, TestGesture finger)
      body,
    ) async {
      debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
      try {
        await answered(tester, 'recap', (tour, desk) async {
          desk.focus.requestFocus();
          tester.view.viewInsets = const FakeViewPadding(bottom: 336);
          await tour.settle();
          tester.testTextInput.log.clear();
          final finger = await tester.startGesture(const Offset(200, 300));
          await finger.moveTo(const Offset(200, 420));
          await tester.pump();
          expect(told(tester), isEmpty);
          expect(desk.focus.hasFocus, isTrue);
          await body(tour, desk, finger);
        });
      } finally {
        debugDefaultTargetPlatformOverride = null;
      }
    }

    testWidgets('follows down and closes', (tester) async {
      await dragging(tester, (tour, desk, finger) async {
        final rest = tester.getRect(find.byType(Composer)).bottom;
        await finger.moveTo(const Offset(200, 660));
        tester.view.viewInsets = FakeViewPadding.zero;
        await tester.pump();
        expect(told(tester).last, (
          'TextInput.onPointerMoveForInteractiveKeyboard',
          660.0,
        ));
        expect(
          tester.getRect(find.byType(Composer)).bottom - rest,
          closeTo(660 - (874 - 336), 1),
        );
        await finger.up();
        await tour.settle();
        expect(told(tester).last.$1, contains('onPointerUp'));
        expect(desk.focus.hasFocus, isFalse);
        expect(
          tester.getRect(find.byType(Composer)).bottom,
          greaterThan(rest + 250),
        );
      });
    });

    testWidgets('comes back when the finger turns up again', (tester) async {
      await dragging(tester, (tour, desk, finger) async {
        final rest = tester.getRect(find.byType(Composer));
        await finger.moveTo(const Offset(200, 660));
        await finger.moveTo(const Offset(200, 600));
        tester.view.viewInsets = FakeViewPadding.zero;
        await tester.pump();
        await finger.up();
        await tester.pump(const Duration(milliseconds: 100));
        tester.view.viewInsets = const FakeViewPadding(bottom: 336);
        await tour.settle();
        expect(desk.focus.hasFocus, isTrue);
        expect(tester.getRect(find.byType(Composer)), rest);
      });
    });
  });

  for (final keyboard in [0.0, 336.0]) {
    testWidgets('Keeping an answer says so just above the message box, '
        'keyboard at $keyboard', (tester) async {
      await answered(tester, 'recap', (tour, desk) async {
        if (keyboard > 0) {
          await tester.tap(find.byType(EditableText).last);
          tester.view.viewInsets = FakeViewPadding(bottom: keyboard);
          addTearDown(tester.view.resetViewInsets);
          await tour.settle(30);
        }
        final keep = find.byType(KeepAnswer).hitTestable();
        expect(keep, findsWidgets);
        await tester.tap(keep.last);
        await tour.settle(20);
        final notice = tester.getRect(
          find
              .ancestor(
                of: find.text('In your notebook'),
                matching: find.byType(GlassSurface),
              )
              .first,
        );
        final box = tester.getRect(
          find
              .ancestor(
                of: find.byType(EditableText).last,
                matching: find.byType(GlassSurface),
              )
              .first,
        );
        expect(box.top - notice.bottom, inInclusiveRange(4, 24));
      });
    });
  }
}
