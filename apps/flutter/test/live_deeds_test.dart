import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/voice_wire.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/notes/writing.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/voice/deeds.dart';
import 'package:wordperch_playground/reader/voice/scope.dart';
import 'package:wordperch_playground/studio/chat_preview/live.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder shown(String words) =>
      find.descendant(of: find.byType(LiveStage), matching: find.text(words));

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['CALL_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  Future<void> calling(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, VoiceDeeds deeds) body, {
    bool fromTheChat = false,
  }) async {
    VoiceDeeds? during;
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      around: (app, library) {
        final talks = PreviewTalks(() => library.books)
          ..hold = PreviewHold.listening;
        return VoiceScope(
          (agent, deeds, audio) {
            during = deeds;
            return talks.create(agent, deeds, audio);
          },
          audio: () => PreviewSound(mouth: talks.mouth),
          child: app,
        );
      },
      (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        await tour.tap('More');
        if (fromTheChat) {
          await tour.tap('Ask');
          await tour.settle(20);
        }
        await tour.tap('Talk');
        await tour.settle(40);
        expect(find.byType(LiveStage), findsOneWidget);
        await body(tour, during!);
      },
    );
  }

  testWidgets('a move by voice offers the way back until it is used', (
    tester,
  ) async {
    await calling(tester, (tour, deeds) async {
      final from = deeds.hands.place;
      final to = VoicePlace(href: from.href, offset: from.offset + 400);
      await tester.runAsync(
        () => deeds.perform(
          VoiceAction(action: 'forward', id: 'm1', place: to),
          wanted: true,
        ),
      );
      expect(deeds.hands.place, isNot(from));
      expect(shown('Go back'), findsNothing, reason: 'not confirmed yet');
      deeds.became(
        VoiceOutcome(
          id: 'm1',
          action: 'forward',
          state: 'done',
          undo: true,
          place: to,
        ),
      );
      await tour.settle(20);
      expect(shown('Go back').hitTestable(), findsOneWidget);
      expect(
        shown('Moved in the book.'),
        findsOneWidget,
        reason: 'its chapters have only names',
      );
      await photograph(tour, 'live-go-back');
      await tester.pump(const Duration(seconds: 9));
      await tour.settle(20);
      expect(shown('Back to where you were').hitTestable(), findsOneWidget);
      await tester.tap(shown('Back to where you were'));
      await tour.settle(30);
      expect(deeds.hands.place, from);
      expect(shown('You’re back where you were.'), findsOneWidget);
      expect(shown('Go back'), findsNothing);
    });
  });

  testWidgets(
    'a chapter asked by number offers the list where only names are',
    (tester) async {
      await calling(tester, (tour, deeds) async {
        final from = deeds.hands.place;
        deeds.unclear(const VoiceUnclear(reason: 'only_named'));
        await tour.settle(20);
        expect(
          shown('This book’s chapters have names, not numbers.').hitTestable(),
          findsOneWidget,
        );
        for (final said in [
          'This book’s chapters have names, not numbers.',
          'Contents',
        ]) {
          final line = tester.renderObject<RenderParagraph>(shown(said));
          expect(line.didExceedMaxLines, isFalse, reason: said);
        }
        await photograph(tour, 'live-only-named');
        deeds.unclear(const VoiceUnclear(reason: 'action'));
        await tour.settle(20);
        final asks = tester.renderObject<RenderParagraph>(
          find.descendant(
            of: find.byType(LiveStage),
            matching: find.textContaining('I’m not sure what to do'),
          ),
        );
        expect(asks.didExceedMaxLines, isFalse);
        await photograph(tour, 'live-unclear');
        deeds.unclear(const VoiceUnclear(reason: 'only_named'));
        await tour.settle(20);
        await tester.tap(shown('Contents'));
        await tour.settle(40);
        expect(find.byType(ContentsSheet).hitTestable(), findsOneWidget);
        expect(deeds.hands.place, from, reason: 'nothing moved by itself');
        await photograph(tour, 'live-only-named-list');
      });
    },
  );

  testWidgets('a note shows its passage before it is saved', (tester) async {
    await calling(tester, (tour, deeds) async {
      deeds.asked(
        VoiceQuestion(
          id: 'n1',
          action: 'note',
          place: VoicePlace(
            href: deeds.hands.place.href,
            offset: deeds.hands.place.offset,
          ),
          words: 'Mara knew about the second map all along',
          quote: 'The river had moved, and the map had not.',
        ),
      );
      await tour.settle(20);
      expect(shown('Save this note?'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(WritingQuote),
          matching: find.text('“The river had moved, and the map had not.”'),
        ),
        findsOneWidget,
      );
      expect(shown('Save').hitTestable(), findsOneWidget);
      expect(shown('Cancel').hitTestable(), findsOneWidget);
      await photograph(tour, 'live-note-passage');
    });
  });

  testWidgets('a page can close during its call with the chat underneath', (
    tester,
  ) async {
    await calling(tester, fromTheChat: true, (tour, deeds) async {
      deeds.asked(
        VoiceQuestion(
          id: 'n1',
          action: 'note',
          place: VoicePlace(
            href: deeds.hands.place.href,
            offset: deeds.hands.place.offset,
          ),
          words: 'Mara knew about the second map all along',
        ),
      );
      await tour.settle(20);
      expect(find.byType(Composer, skipOffstage: false), findsOneWidget);
      await tester.pumpWidget(const SizedBox());
      expect(tester.takeException(), isNull);
      expect(find.byType(LiveStage), findsNothing);
      expect(deeds.latest?.state, isNot(DeedState.asks));
    });
  });
}
