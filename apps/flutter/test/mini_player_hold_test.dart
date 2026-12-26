import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_book.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listening_dock.dart';
import 'package:wordperch_playground/reader/listening_stage.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/evening.dart';
import 'support/kept_book.dart';
import 'support/phone_tour.dart';
import 'support/unnamed_part.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final bar = find.byType(HeldBar).hitTestable();
  final card = find.byType(HeldCard);

  Future<TestGesture> hold(PhoneTour tour) async {
    final finger = await tour.tester.startGesture(
      tour.tester.getCenter(bar.first).translate(-20, 0),
    );
    await tour.tester.pump(const Duration(milliseconds: 520));
    await tour.settle(6);
    expect(card, findsOneWidget);
    return finger;
  }

  Future<void> parked(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    double textScale = 1,
    Map<String, Object> replies = const {},
  }) =>
      evening(tester, textScale: textScale, replies: replies, (evening) async {
        await tester.binding.handlePopRoute();
        await evening.tour.settle(20);
        await evening.tour.tap('Library');
        await evening.tour.settle(24);
        await body(evening.tour);
      });

  testWidgets(
    'the bar counts down only a part with a name',
    (tester) => evening(tester, (evening) async {
      await keepListening(evening.tour);
      final bar = tester.widget<MiniPlayer>(find.byType(MiniPlayer));
      String told() => HeldBook.listening(
        bar.session,
        bar.item,
      ).told(const ReaderStrings('en')).single;
      expect(told(), matches(r'^The crossing · .+$'));
      unnamePart(bar.item.voice!.r);
      expect(told(), isEmpty);
    }),
  );

  testWidgets(
    'with a TV on, the bar of the book being heard offers it',
    (tester) => parked(
      tester,
      replies: {
        'GET devices/now': () => http.Response(
          jsonEncode({
            'version': 'v-1',
            'devices': [
              {
                'deviceId': 'den',
                'device': 'Den TV',
                'live': true,
                'mode': 'focus',
                'bookId': '1',
                'title': 'Salt Roads',
                'playing': true,
                'can': ['open', 'show', 'key'],
              },
            ],
          }),
          200,
          headers: {'content-type': 'application/json'},
        ),
      },
      (tour) async {
        await (await hold(tour)).up();
        await tour.settle(4);
        for (final name in ['With your TV', 'Page', 'Bookmark this place']) {
          expect(
            find.descendant(of: card, matching: find.text(name)),
            findsOneWidget,
            reason: name,
          );
        }
      },
    ),
  );

  testWidgets(
    'a hold opens the card and letting go leaves it open',
    (tester) => parked(tester, (tour) async {
      final felt = <Object?>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method.startsWith('Haptic')) felt.add(call.arguments);
          return null;
        },
      );
      final finger = await hold(tour);
      await finger.up();
      await tour.settle(4);
      expect(card, findsOneWidget);
      expect(felt, ['HapticFeedbackType.mediumImpact']);
      for (final name in [
        'Focus',
        'Listen',
        'Page',
        'Bookmark this place',
        'Contents',
        'About the book',
      ]) {
        expect(
          find.descendant(of: card, matching: find.text(name)),
          findsOneWidget,
          reason: name,
        );
      }
      await tester.tapAt(const Offset(200, 120));
      await tour.settle(6);
      expect(card, findsNothing);
      expect(find.byType(ReadingPage), findsNothing);
    }),
  );

  testWidgets(
    'one touch slides to a row and picks it',
    (tester) => parked(tester, (tour) async {
      final finger = await hold(tour);
      await finger.moveTo(tester.getCenter(find.text('About the book')));
      await tester.pump();
      await finger.moveBy(const Offset(0, 1));
      await finger.up();
      await tour.settle(10);
      expect(card, findsNothing);
      expect(find.byType(BookDetails), findsOneWidget);
    }),
  );

  testWidgets(
    'carrying on upward opens the book from there',
    (tester) => parked(tester, (tour) async {
      final finger = await hold(tour);
      final edge = tester.getRect(find.text('Listen')).top - 24;
      for (var i = 0; i <= 20; i++) {
        await finger.moveTo(Offset(200, edge - i * 8));
        await tester.pump(const Duration(milliseconds: 16));
      }
      await finger.up();
      await tour.settle(20);
      expect(card, findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    }),
  );

  testWidgets(
    'letting go outside leaves the card open until a tap',
    (tester) => parked(tester, (tour) async {
      final finger = await hold(tour);
      await finger.moveTo(tester.getCenter(find.text('Contents')));
      await tester.pump();
      await finger.moveTo(const Offset(200, 860));
      await finger.up();
      await tour.settle(6);
      expect(card, findsOneWidget);
      await tester.tapAt(const Offset(200, 120));
      await tour.settle(6);
      expect(card, findsNothing);
      expect(find.byType(ContentsSheet), findsNothing);
      expect(find.byType(ReadingPage), findsNothing);
    }),
  );

  testWidgets(
    'back closes the card first',
    (tester) => parked(tester, (tour) async {
      await (await hold(tour)).up();
      await tester.binding.handlePopRoute();
      await tour.settle(6);
      expect(card, findsNothing);
    }),
  );

  for (final (name, way) in [
    ('Focus', ReadingWay.focus),
    ('Listen', ReadingWay.listen),
  ]) {
    testWidgets(
      'the card opens the book in $name',
      (tester) => parked(tester, (tour) async {
        await (await hold(tour)).up();
        await tester.tap(find.descendant(of: card, matching: find.text(name)));
        await tour.settle(30);
        expect(card, findsNothing);
        final page = tester.widget<ReadingPage>(find.byType(ReadingPage));
        expect(page.move?.way, way);
      }),
    );
  }

  testWidgets(
    'the card opens the contents over the book',
    (tester) => parked(tester, (tour) async {
      await (await hold(tour)).up();
      await tester.tap(find.text('Contents'));
      await tour.settle(40);
      expect(find.byType(ReadingPage), findsOneWidget);
      expect(find.byType(ContentsSheet), findsOneWidget);
    }),
  );

  testWidgets(
    'the card keeps the place',
    (tester) => parked(tester, (tour) async {
      await (await hold(tour)).up();
      await tester.tap(find.text('Bookmark this place'));
      await tour.settle(6);
      expect(card, findsNothing);
      expect(find.textContaining('Bookmarked.'), findsOneWidget);
      await tour.settle(40);
    }),
  );

  testWidgets(
    'a tap still opens the book',
    (tester) => parked(tester, (tour) async {
      await tester.tapAt(tester.getCenter(bar.first).translate(-20, 0));
      await tour.settle(20);
      expect(card, findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    }),
  );

  testWidgets(
    'the card holds the largest text',
    (tester) => parked(tester, textScale: 3.1, (tour) async {
      await (await hold(tour)).up();
      final glass = tester.getRect(card);
      expect(glass.left, greaterThanOrEqualTo(14));
      expect(glass.right, lessThanOrEqualTo(388));
      expect(find.text('Focus').evaluate(), isNotEmpty);
      expect(tester.takeException(), isNull);
    }),
  );

  testWidgets('the book being read aloud opens the same card', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await keepListening(tour);
      final finger = await hold(tour);
      await finger.moveTo(tester.getCenter(find.text('About the book')));
      await tester.pump();
      await finger.moveBy(const Offset(0, 1));
      await finger.up();
      await tour.settle(10);
      expect(card, findsNothing);
      expect(find.byType(BookDetails), findsOneWidget);
    });
  });

  for (final way in ['tap', 'hold']) {
    testWidgets('a $way takes the listening bar back to the player', (
      tester,
    ) async {
      await evening(tester, (evening) async {
        final tour = evening.tour;
        await keepListening(tour);
        if (way == 'tap') {
          await tester.tapAt(tester.getCenter(bar.first).translate(-20, 0));
        } else {
          final finger = await hold(tour);
          final edge = tester.getRect(find.text('Listen')).top - 24;
          for (var i = 0; i <= 20; i++) {
            await finger.moveTo(Offset(200, edge - i * 8));
            await tester.pump(const Duration(milliseconds: 16));
          }
          await finger.up();
        }
        await tour.settle(20);
        expect(find.byType(ListeningStage), findsOneWidget);
        await tester.binding.handlePopRoute();
        await tour.settle(20);
      });
    });
  }

  testWidgets('less motion fades the card in where it stands', (tester) async {
    await parked(tester, (tour) async {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
      await tour.settle(2);
      final finger = await tester.startGesture(
        tester.getCenter(bar.first).translate(-20, 0),
      );
      await tester.pump(const Duration(milliseconds: 520));
      await tester.pump(const Duration(milliseconds: 30));
      final early = tester.getRect(find.text('Contents'));
      await tour.settle(6);
      expect(tester.getRect(find.text('Contents')), early);
      await finger.up();
      await tour.settle(2);
      expect(card, findsOneWidget);
    });
  });
}
