import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/couch/talk.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/tv/contents.dart';
import 'package:wordperch_playground/reader/tv/panel.dart';
import 'package:wordperch_playground/reader/tv/pause/view.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/chat_preview/television.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const _shapes = {
  'phone': Size(402, 874),
  'phone sideways': Size(874, 402),
  'tablet': Size(1024, 1366),
  'web': Size(1440, 900),
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<VoidCallback> aloud(Evening evening) async {
    final page = evening.tester.widget<PageBody>(find.byType(PageBody));
    final text = evening.reader.text, start = text.indexOf('She had drawn');
    final end = text.indexOf('\n', start);
    await evening.listen();
    await evening.read(aloud: true);
    expect(evening.reads, isTrue);
    return () =>
        page.ask!(text.substring(start, end), true, (start: start, end: end));
  }

  Future<void> leave(Evening evening) async {
    final close = find.bySemanticsLabel('Close').hitTestable();
    find.byType(ChatRoute).evaluate().isEmpty && close.evaluate().isNotEmpty
        ? await evening.tester.tap(close.last)
        : await evening.tester.binding.handlePopRoute();
    await evening.tour.settle(20);
  }

  Future<void> onePlay(Evening evening, (String, int) place) async {
    final reader = evening.reader;
    expect(evening.reads, isFalse);
    expect((reader.href, reader.offset), place);
    final play = find.bySemanticsLabel('Play').hitTestable();
    expect(play, findsOneWidget, reason: 'the reader sees why it is quiet');
    await evening.tester.tap(play);
    await evening.tour.settle(4);
    expect(evening.reads, isTrue);
    expect((reader.href, reader.offset), place);
    await evening.read(aloud: false);
  }

  for (final MapEntry(key: shape, value: screen) in _shapes.entries) {
    testWidgets('Explain leaves Listen paused at its word, $shape', (
      tester,
    ) async {
      await evening(tester, screen: screen, (evening) async {
        final explain = await aloud(evening);
        final place = (evening.reader.href, evening.reader.offset);
        explain();
        await evening.tour.settle(20);
        expect(evening.reads, isFalse);
        await evening.photograph('explain-$shape');
        await leave(evening);
        await evening.photograph('paused-$shape');
        await onePlay(evening, place);
      });
    });

    testWidgets('a call from Explain leaves Listen paused too, $shape', (
      tester,
    ) async {
      await evening(tester, screen: screen, (evening) async {
        final explain = await aloud(evening);
        final place = (evening.reader.href, evening.reader.offset);
        explain();
        await evening.tour.settle(20);
        await evening.tour.settle(400);
        await evening.tour.tap('Talk');
        await evening.tour.settle(4);
        evening.lines.last.say({
          'type': 'connected',
          'numbered': true,
          'live': true,
        });
        await evening.tour.settle(12);
        await evening.end();
        expect(evening.reads, isFalse);
        await leave(evening);
        await onePlay(evening, place);
      });
    });
  }

  Future<void> listening(
    WidgetTester tester,
    Future<void> Function(TvSofa sofa) body, {
    ChatPreviewState? chats,
  }) async {
    Voice(tester);
    await TvSofa.run(tester, chats: chats, (sofa) async {
      await sofa.open();
      sofa.controls.startListening();
      await sofa.tour.settle();
      expect(sofa.controls.way, ReadingWay.listen);
      expect(sofa.controls.playing, isTrue);
      await body(sofa);
      if (sofa.controls.playing) sofa.controls.pause();
      await sofa.tour.settle();
    });
  }

  Future<void> open(TvSofa sofa, String name) async {
    await sofa.press(LogicalKeyboardKey.arrowDown);
    await sofa.tester.tap(find.bySemanticsLabel(name).hitTestable().last);
    await sofa.tour.settle();
  }

  for (final name in ['Contents', 'More', 'Themes & Settings']) {
    testWidgets('$name on a TV opens beside the book that is read', (
      tester,
    ) async {
      await listening(tester, (sofa) async {
        await open(sofa, name);
        expect(find.byType(TvPanel), findsOneWidget);
        expect(sofa.controls.playing, isTrue);
        await sofa.press(LogicalKeyboardKey.escape);
        await sofa.tour.settle();
        expect(find.byType(TvPanel), findsNothing);
        expect(sofa.controls.playing, isTrue);
      });
    });

    testWidgets('$name on a TV leaves a paused book paused', (tester) async {
      await listening(tester, (sofa) async {
        await sofa.press(LogicalKeyboardKey.select);
        expect(sofa.controls.playing, isFalse);
        final place = sofa.controls.r.offset;
        await sofa.press(LogicalKeyboardKey.contextMenu);
        await sofa.tester.tap(find.bySemanticsLabel(name).hitTestable().last);
        await sofa.tour.settle(80);
        await sofa.press(LogicalKeyboardKey.escape);
        await sofa.tour.settle();
        expect(sofa.controls.playing, isFalse);
        expect(find.byType(PauseView), findsOneWidget);
        await sofa.tester.sendKeyEvent(LogicalKeyboardKey.select);
        await sofa.tester.pump();
        expect(sofa.controls.playing, isTrue);
        expect(sofa.controls.r.offset, place);
      });
    });
  }

  testWidgets('a chapter picked on a TV is read on from its start', (
    tester,
  ) async {
    await listening(tester, (sofa) async {
      await open(sofa, 'Contents');
      expect(find.byType(TvContents), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.arrowDown);
      await sofa.tester.sendKeyEvent(LogicalKeyboardKey.select);
      await sofa.tour.settle();
      expect(sofa.controls.r.section, 1);
      expect(sofa.controls.r.offset, 0);
      expect(sofa.controls.playing, isTrue);
    });
  });

  testWidgets('an answer on a TV ends at the passage it was asked from, '
      'with nothing playing', (tester) async {
    final server = ChatPreviewState();
    await listening(tester, chats: server, (sofa) async {
      final reader = sofa.controls.r;
      final place = (reader.href, reader.offset);
      await open(sofa, 'Ask');
      await sofa.tour.settle(20);
      expect(sofa.controls.playing, isFalse);
      expect(find.bySemanticsLabel('Talk'), findsNothing);
      sofa.tour.start(
        thinkOnTelevision(
          () => tester.state<CouchTalkState>(find.byType(CouchTalk).last),
          server,
          'think-thinking',
        ),
      );
      for (var i = 0; i < 200; i++) {
        await tester.pump(const Duration(milliseconds: 100));
        expect(sofa.controls.playing, isFalse);
      }
      expect(
        find.textContaining(
          'Keep an eye on that empty corner.',
          findRichText: true,
        ),
        findsWidgets,
      );
      await tester.binding.handlePopRoute();
      await sofa.tour.settle(20);
      expect(find.byType(CouchTalk), findsNothing);
      expect(find.byType(PauseView).hitTestable(), findsOneWidget);
      expect(sofa.controls.playing, isFalse);
      expect((reader.href, reader.offset), place);
    });
  });

  for (final (name, key) in [
    ('Ask', 'Back'),
    ('Ask', 'Escape'),
    ('X-Ray', 'Back'),
    ('X-Ray', 'Escape'),
  ]) {
    testWidgets('$key from $name on a TV leaves the book paused, '
        'one press from Play', (tester) async {
      await listening(tester, (sofa) async {
        final place = sofa.controls.r.offset;
        await open(sofa, name);
        expect(sofa.controls.playing, isFalse);
        await sofa.tour.settle(80);
        expect(find.byType(PauseView).hitTestable(), findsNothing);
        key == 'Back'
            ? await sofa.tester.binding.handlePopRoute()
            : await sofa.tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await sofa.tour.settle(20);
        expect(sofa.controls.playing, isFalse);
        expect(find.byType(PauseView).hitTestable(), findsOneWidget);
        await sofa.tester.sendKeyEvent(LogicalKeyboardKey.select);
        await sofa.tester.pump();
        expect(sofa.controls.playing, isTrue);
        expect(sofa.controls.r.offset, place);
      });
    });
  }
}
