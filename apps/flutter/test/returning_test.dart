import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/corners/place_pill.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/returning/stop_mark.dart';

import 'package:wordperch_playground/ui/catch_up/leaf.dart';

import 'support/phone_tour.dart';
import 'support/return_page.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);
  final leaf = find.byType(CatchUpLeaf), mark = find.byType(StopMark);

  const people = {
    'books/test/chapter-people': {
      'state': 'known',
      'people': [
        {
          'name': 'Jory',
          'quote': 'Jory was already gone.',
          'href': 'f',
          'start': 0,
          'end': 22,
          'here': false,
        },
      ],
    },
  };

  Future<void> hold(WidgetTester tester, PhoneTour tour) async {
    await tester.longPress(find.byType(PlacePill));
    await tour.settle(20);
    expect(find.byType(HeldCard), findsOneWidget);
  }

  testWidgets('after one night nothing is added and nothing is asked', (
    tester,
  ) async {
    final returns = SampleReturns(away: const Duration(hours: 14));
    await returning(tester, returns, (tour, r) async {
      expect(r.stopped.lookingBack, isFalse);
      expect(leaf, findsNothing);
      expect(mark, findsNothing);
      await hold(tester, tour);
      expect(find.text('Catch me up'), findsOneWidget);
      expect(returns.asked, isEmpty);
    });
  });

  testWidgets('after a few days the old place is marked, and holding the pill '
      'asks once', (tester) async {
    final returns = SampleReturns(away: const Duration(days: 5));
    await returning(tester, returns, (tour, r) async {
      expect(r.stopped.lookingBack, isTrue);
      expect(leaf, findsNothing);
      expect(mark, findsOneWidget);
      expect(returns.asked, isEmpty);
      await hold(tester, tour);
      expect(returns.asked, hasLength(1));
      expect(
        find.text('Mara has the second map. Jory doesn’t know.'),
        findsOneWidget,
      );
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      await hold(tester, tour);
      expect(returns.asked, hasLength(1));
      await tester.tap(find.text('Catch me up'));
      await tour.settle(60);
      expect(leaf, findsOneWidget);
      expect(returns.asked, hasLength(1));
    });
  });

  testWidgets('after weeks what WordPerch knows is there at once, and nothing '
      'is asked until Catch me up', (tester) async {
    final returns = SampleReturns(away: const Duration(days: 43))
      ..writing = Completer();
    await returning(tester, returns, replies: people, (tour, r) async {
      expect(leaf, findsOneWidget);
      expect(find.text('Chapter 8 · Six weeks ago'), findsOneWidget);
      expect(find.text('The last lines you read'), findsOneWidget);
      expect(find.text('People so far'), findsOneWidget);
      expect(find.text('Jory'), findsOneWidget);
      expect(find.text('Jory was already gone.'), findsOneWidget);
      expect(find.textContaining('Nobody spoke'), findsOneWidget);
      expect(find.text('The two maps did not match.'), findsOneWidget);
      await tour.settle(600);
      expect(returns.asked, isEmpty);
      final page = tester.getRect(leaf);
      final talk = tester.getRect(find.text('Talk me back in'));
      await tour.tap('Catch me up');
      await tour.settle(20);
      expect(returns.asked, hasLength(1));
      expect(find.text('Catching you up…'), findsOneWidget);
      expect(find.text('The last lines you read'), findsOneWidget);
      expect(tester.getRect(leaf), page);
      await tester.tap(find.text('Catching you up…'));
      await tour.settle(5);
      expect(returns.asked, hasLength(1));
      returns.writing.complete();
      for (var frame = 0; frame < 40; frame++) {
        await tour.settle(1);
        expect(tester.getRect(leaf).height, moreOrLessEquals(page.height));
        expect(
          tester.getRect(find.text('Talk me back in')).top,
          moreOrLessEquals(talk.top),
        );
      }
      expect(find.text('Still open'), findsOneWidget);
      expect(find.text('Catching you up…'), findsNothing);
      expect(find.text('Catch me up'), findsNothing);
      await tour.tap('Read on');
      await tour.settle(60);
      expect(leaf, findsNothing);
      expect(mark, findsOneWidget);
      expect(r.stopped.lookingBack, isTrue);
    });
  });

  testWidgets('a kept page that still fits is there at once, without asking', (
    tester,
  ) async {
    final returns = SampleReturns(
      away: const Duration(days: 43),
      answer: CatchUpAnswer.ready,
    );
    await returning(tester, returns, (tour, r) async {
      expect(find.text('Still open'), findsOneWidget);
      expect(find.text('Catch me up'), findsNothing);
      expect(find.text('The last lines you read'), findsNothing);
      expect(returns.asked, isEmpty);
    });
  });

  testWidgets('without an account there is no Catch me up and no talk', (
    tester,
  ) async {
    final returns = SampleReturns(away: const Duration(days: 43));
    const none = {
      'me/intelligence': {
        'settings': {'default': 'auto'},
        'revision': 1,
        'models': <Object>[],
      },
    };
    const silent = {
      'me/voice': {'account': '', 'available': false},
    };
    await returning(tester, returns, replies: {...people, ...none, ...silent}, (
      tour,
      r,
    ) async {
      expect(find.text('People so far'), findsOneWidget);
      expect(find.text('Catch me up'), findsNothing);
      expect(find.text('Talk me back in'), findsNothing);
      expect(find.text('Read on'), findsOneWidget);
      expect(returns.asked, isEmpty);
    });
  });

  testWidgets('a screen reader hears the loose page alone, and the book again '
      'after Read on', (tester) async {
    final heard = tester.ensureSemantics();
    final returns = SampleReturns(away: const Duration(days: 43));
    final page = find.semantics.byLabel(RegExp('kettle was still warm'));
    await returning(tester, returns, (tour, r) async {
      expect(leaf, findsOneWidget);
      expect(find.semantics.byLabel('Before you read on'), findsOne);
      expect(page, findsNothing);
      await tour.tap('Read on');
      await tour.settle(60);
      expect(leaf, findsNothing);
      expect(page, findsAtLeast(1));
    });
    heard.dispose();
  });

  testWidgets('a line opens to its passage, and the passage opens the book '
      'there without moving the saved place', (tester) async {
    final returns = SampleReturns(away: const Duration(days: 43));
    await returning(tester, returns, (tour, r) async {
      final kept = r.stopped.place;
      await tour.tap('Catch me up');
      await tour.settle(40);
      await tester.tap(find.text('Who took the first map?'));
      await tour.settle(20);
      await tester.tap(
        find.textContaining('Nobody spoke on the way back.').first,
      );
      await tour.settle(60);
      expect(leaf, findsNothing);
      expect(r.href, 'g');
      expect(r.stopped.place, kept);
    });
  });

  testWidgets('talking starts from the loose page, which then leaves', (
    tester,
  ) async {
    final returns = SampleReturns(away: const Duration(days: 43));
    await returning(tester, returns, (tour, r) async {
      await tester.longPress(find.text('Talk me back in'));
      await tour.settle(20);
      expect(find.text('Let me try first'), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      await tour.tap('Talk me back in');
      await tour.settle(90);
      expect(find.byType(LiveStage), findsOneWidget);
      expect(leaf, findsNothing);
      expect(returns.asked, isEmpty);
    });
  });

  testWidgets('without a voice that can recap the loose page has no talk', (
    tester,
  ) async {
    final returns = SampleReturns(away: const Duration(days: 43));
    const silent = {
      'me/voice': {'account': 'Simulated', 'available': true},
    };
    await returning(tester, returns, replies: silent, (tour, r) async {
      expect(leaf, findsOneWidget);
      expect(find.text('Read on'), findsOneWidget);
      expect(find.text('Talk me back in'), findsNothing);
      expect(find.text('Let me try first'), findsNothing);
    });
  });

  testWidgets('a failed answer says so and can be asked for again', (
    tester,
  ) async {
    final returns = SampleReturns(
      away: const Duration(days: 43),
      ends: CatchUpAnswer.failed,
    );
    await returning(tester, returns, (tour, r) async {
      expect(leaf, findsOneWidget);
      await tour.tap('Catch me up');
      await tour.settle(40);
      expect(find.text('The last lines you read'), findsOneWidget);
      expect(find.text('Couldn’t catch you up this time.'), findsOneWidget);
      expect(find.text('Read on'), findsOneWidget);
      await tour.tap('Catch me up');
      await tour.settle(40);
      expect(returns.asked, hasLength(2));
    });
  });

  testWidgets('without AI nothing is asked', (tester) async {
    final returns = SampleReturns(
      away: const Duration(days: 43),
      answer: CatchUpAnswer.none,
    );
    await returning(tester, returns, (tour, r) async {
      expect(leaf, findsOneWidget);
      expect(find.text('Catch me up'), findsNothing);
      expect(returns.asked, isEmpty);
    });
  });

  testWidgets('a book read before has no mark and no way to catch up', (
    tester,
  ) async {
    final returns = SampleReturns(away: const Duration(days: 43), again: true);
    await returning(tester, returns, (tour, r) async {
      expect(leaf, findsNothing);
      expect(mark, findsNothing);
      await hold(tester, tour);
      expect(find.text('Catch me up'), findsNothing);
      expect(returns.asked, isEmpty);
    });
  });
}
