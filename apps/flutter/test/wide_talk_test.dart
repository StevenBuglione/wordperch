import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/find_sheet.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';

import 'support/phone_tour.dart';

const _question = 'Why does she wait?';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> asking(
    WidgetTester tester,
    Size screen,
    Future<void> Function(PhoneTour tour, ReadingSession reader) body, {
    String appearance = 'DARK',
  }) => PhoneTour.run(
    tester,
    appearance: appearance,
    settings: {if (appearance == 'PAPER') 'reader.theme': 'paper'},
    screen: screen,
    around: (app, library) {
      final talks = PreviewTalks(() => library.books);
      return VoiceScope(
        talks.create,
        audio: () => PreviewSound(mouth: talks.mouth),
        child: app,
      );
    },
    (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      await tour.tap('More');
      await tour.tap('Ask');
      await tour.settle(20);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
  );

  for (final (screen, beside) in const [
    (Size(1440, 900), true),
    (Size(1194, 834), true),
    (Size(834, 1194), false),
  ]) {
    testWidgets('the page stays in sight while asking at $screen', (
      tester,
    ) async {
      await asking(tester, screen, (tour, reader) async {
        final page = tester.getRect(find.byType(PageBody));
        final talk = tester.getRect(find.byType(ChatRoute));
        expect(page.overlaps(talk), isFalse);
        expect(talk.left >= page.right, beside);
        expect(talk.top >= page.bottom, !beside);
        expect(tester.takeException(), isNull);
      });
    });
  }

  testWidgets(
    'the search in a book is centred with its page',
    variant: const TargetPlatformVariant({TargetPlatform.linux}),
    (tester) async {
      await asking(tester, const Size(1920, 1080), (tour, reader) async {
        final page = tester.getRect(find.byType(PageBody));
        await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
        await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
        await tour.settle(30);
        final sheet = tester.getRect(find.byType(FindSheet));
        expect(sheet.width, 540);
        expect(sheet.center.dx, moreOrLessEquals(page.center.dx, epsilon: 1));
        await tester.tapAt(Offset(sheet.right + 60, sheet.center.dy));
        await tour.settle(30);
        expect(find.byType(FindSheet), findsNothing);
        expect(tester.takeException(), isNull);
      });
    },
  );

  for (final (appearance, tone) in [
    ('DARK', Tones.phoneDark),
    ('PAPER', Tones.paper),
    ('CONTRAST', Tones.contrast),
  ]) {
    testWidgets(
      'the conversation is as light or dark as the page, $appearance',
      (tester) async {
        await asking(tester, const Size(1194, 834), appearance: appearance, (
          tour,
          reader,
        ) async {
          expect(Tones.of(tester.element(find.byType(ChatRoute))), same(tone));
          expect(tester.takeException(), isNull);
        });
      },
    );
  }

  testWidgets(
    'the keyboard asks, and Escape leaves only the conversation',
    variant: const TargetPlatformVariant({TargetPlatform.linux}),
    (tester) async {
      await asking(tester, const Size(1440, 900), (tour, reader) async {
        final place = (reader.href, reader.offset);
        final field = tester.widget<TextField>(find.byType(TextField));
        expect(field.focusNode!.hasFocus, isTrue);
        await tester.enterText(find.byType(TextField), _question);
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await tour.settle(20);
        expect(field.controller!.text, isEmpty);
        expect(find.text(_question), findsWidgets);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(20);
        expect(find.byType(ChatRoute), findsNothing);
        expect(find.byType(ReadingPage), findsOneWidget);
        expect((reader.href, reader.offset), place);
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        await tour.settle(20);
        expect((reader.href, reader.offset), isNot(place));
      });
    },
  );

  testWidgets('the words asked about stay in sight, then the place returns', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      final page = tester.widget<PageBody>(find.byType(PageBody));
      final reader = page.reader;
      final shown = reader.visiblePage!;
      final late = shown.start + (shown.end - shown.start) * 3 ~/ 4;
      reader.seek(reader.text.indexOf(' ', late) + 1);
      await tour.settle(20);
      final place = reader.offset;
      final start = shown.start, end = reader.text.indexOf('.', start) + 1;
      page.ask!(reader.text.substring(start, end), false, (
        start: start,
        end: end,
      ));
      await tour.settle(20);
      expect(find.byType(ChatRoute), findsOneWidget);
      expect(reader.visiblePage!.start, lessThanOrEqualTo(start));
      expect(reader.visiblePage!.end, greaterThanOrEqualTo(end));
      await tour.tap('Close');
      await tour.settle(20);
      expect(find.byType(ChatRoute), findsNothing);
      expect(reader.offset, place);
    });
  });
}
