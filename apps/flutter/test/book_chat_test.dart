import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/ask.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/composer/quote_block.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'support/phone_tour.dart';

const upright = Size(402, 874), sideways = Size(874, 402);

Widget _voices(Widget app, StudioLibrary library) {
  final talks = PreviewTalks(() => library.books)..hold = PreviewHold.listening;
  return VoiceScope(
    talks.create,
    audio: () => PreviewSound(mouth: talks.mouth),
    child: app,
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['BOOK_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  Future<void> reading(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ReadingSession reader) body, {
    Size screen = upright,
    String appearance = 'DARK',
    double textScale = 1,
  }) => PhoneTour.run(
    tester,
    screen: screen,
    appearance: appearance,
    textScale: textScale,
    settings: {if (appearance == 'PAPER') 'reader.theme': 'paper'},
    around: _voices,
    (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
      expect(find.byType(AskPage), findsNothing);
    },
  );

  for (final (screen, shape) in [
    (upright, 'upright'),
    (sideways, 'sideways'),
  ]) {
    testWidgets('Ask opens the chat over the page and back, $shape', (
      tester,
    ) async {
      await reading(tester, screen: screen, (tour, reader) async {
        await photograph(tour, 'reader-$shape');
        final place = (reader.href, reader.offset);
        await tour.tap('More');
        await photograph(tour, 'menu-$shape');
        await tester.binding.handlePopRoute();
        await tour.settle();
        await tour.tap('More');
        await tour.tap('Ask');
        expect(find.byType(ChatRoute), findsOneWidget);
        await photograph(tour, 'ask-$shape');
        await tour.tap('Back');
        await tour.settle();
        expect(find.byType(ChatRoute), findsNothing);
        expect((reader.href, reader.offset), place);
      });
    });

    testWidgets('Talk rests in the corner while reading goes on, $shape', (
      tester,
    ) async {
      await reading(tester, screen: screen, (tour, reader) async {
        final place = (reader.href, reader.offset);
        await tour.tap('More');
        await tour.tap('Talk');
        await tour.settle(20);
        expect(find.byType(LiveStage), findsOneWidget);
        await photograph(tour, 'talk-$shape');
        await tester.binding.handlePopRoute();
        await tour.settle(20);
        expect(find.byType(ReadingPage), findsOneWidget);
        expect(find.byType(LiveStage), findsOneWidget);
        await photograph(tour, 'talk-resting-$shape');
        expect((reader.href, reader.offset), place);
      });
    });
  }

  String draftOf(WidgetTester tester) =>
      tester.widget<ChatRoute>(find.byType(ChatRoute)).hub!.desk.draft.text;

  testWidgets('Unsent words wait for the reader', (tester) async {
    await reading(tester, (tour, reader) async {
      await tour.tap('More');
      await tour.tap('Ask');
      await tester.enterText(
        find.descendant(
          of: find.byType(ChatRoute),
          matching: find.byType(EditableText),
        ),
        'Who drew the first map?',
      );
      await tour.settle();
      await tour.tap('Back');
      await tour.tap('More');
      await tour.tap('Ask');
      expect(draftOf(tester), 'Who drew the first map?');
      await photograph(tour, 'draft-kept');
    });
  });

  for (final (appearance, scale, name) in [
    ('DARK', 1.0, 'dark'),
    ('PAPER', 1.0, 'light'),
    ('DARK', 2.0, 'large'),
  ]) {
    testWidgets('A picked passage goes with the question, $name', (
      tester,
    ) async {
      await reading(tester, appearance: appearance, textScale: scale, (
        tour,
        reader,
      ) async {
        await photograph(tour, 'panel-$name');
        await tour.tap('More');
        await photograph(tour, 'menu-$name');
        await tester.binding.handlePopRoute();
        await tour.settle();
        final place = (reader.href, reader.offset);
        final page = tester.widget<PageBody>(find.byType(PageBody));
        final start = reader.text.indexOf('She had drawn');
        final end = reader.text.indexOf('\n', start);
        page.ask!(reader.text.substring(start, end), false, (
          start: start,
          end: end,
        ));
        await tour.settle(20);
        expect(find.byType(ChatRoute), findsOneWidget);
        await photograph(tour, 'passage-$name');
        await tour.tap('Back');
        await tour.settle();
        expect((reader.href, reader.offset), place);
      });
    });
  }

  testWidgets('words held on the page become a chip in the chat', (
    tester,
  ) async {
    await reading(tester, (tour, reader) async {
      final page = tester.getRect(find.byType(PageBody));
      await tester.longPressAt(page.centerLeft + const Offset(60, -40));
      await tour.settle(20);
      await tester.tap(find.text('Ask').last);
      await tour.settle(30);
      final desk = tester.widget<Composer>(find.byType(Composer)).desk;
      final picked = desk.attachments.single.body!.trim();
      expect(picked, matches(RegExp(r'^\w{3,}')));
      expect(reader.text, contains(picked));
      final chip = find.descendant(
        of: find.byType(Composer),
        matching: find.byType(QuoteBlock),
      );
      expect(chip.hitTestable(), findsOneWidget);
      expect(
        find.descendant(of: chip, matching: find.textContaining(picked)),
        findsWidgets,
      );
      await photograph(tour, 'picked');
      await tester.tap(
        find.descendant(of: chip, matching: find.byIcon(Icons.close_rounded)),
      );
      await tour.settle();
      expect(desk.attachments, isEmpty);
      expect(chip, findsNothing);
    });
  });

  testWidgets('X-Ray and Focus ask in the same place', (tester) async {
    await reading(tester, (tour, reader) async {
      await tour.tap('More');
      await tour.tap('X-Ray');
      await photograph(tour, 'xray');
      await tester.binding.handlePopRoute();
      await tour.settle();
      await tour.tap('More');
      await tour.tap('Contents');
      await photograph(tour, 'contents');
      await tour.tap('Close');
      await tour.tap('Reading mode');
      await tour.tap('Focus');
      await tour.settle();
      final (word, speed) = (reader.word, reader.wpm);
      await photograph(tour, 'focus');
      await tour.tap('More');
      await photograph(tour, 'focus-menu');
      await tour.tap('Ask');
      expect(find.byType(ChatRoute), findsOneWidget);
      await tour.tap('Back');
      await tour.settle();
      expect(reader.focus, isTrue);
      expect(reader.playing, isFalse);
      expect((reader.word, reader.wpm), (word, speed));
    });
  });

  for (final (name, screen) in [('upright', upright), ('sideways', sideways)]) {
    testWidgets('X-Ray leads to a passage and to the chat, $name', (
      tester,
    ) async {
      await reading(tester, screen: screen, (tour, reader) async {
        Future<void> openMara() async {
          await tour.tap('More');
          await tour.tap('X-Ray');
          await tour.tap('Mara');
        }

        await openMara();
        await tour.tap('Ask');
        await tour.settle();
        expect(find.byType(ChatRoute), findsOneWidget);
        await tour.tap('Back');
        await tour.settle();
        expect(reader.citedRange, isNull);
        await openMara();
        await tour.tap('The crossing');
        await tour.settle();
        expect(reader.citedRange, isNotNull);
      });
    });
  }

  testWidgets('Listening opens the chat and comes back', (tester) async {
    await reading(tester, (tour, reader) async {
      await tour.tap('Reading mode');
      await tour.tap('Listen');
      await tour.settle(20);
      await photograph(tour, 'listen');
      await tour.tap('Reading mode');
      await photograph(tour, 'listen-modes');
      await tester.binding.handlePopRoute();
      await tour.settle();
      await tour.tap('More');
      await photograph(tour, 'listen-menu');
      final place = (reader.section, reader.offset, reader.wpm);
      await tour.tap('Ask');
      expect(find.byType(ChatRoute), findsOneWidget);
      await tour.tap('Back');
      await tour.settle();
      expect(reader.listening, isTrue);
      expect(reader.playing, isFalse);
      expect((reader.section, reader.offset, reader.wpm), place);
    });
  });
}
