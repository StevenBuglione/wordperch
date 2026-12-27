import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/ui/cover_lift.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const phone = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A book just marked as finished can be rated and closed', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      await tour.visit(['book', 'test']);
      await tour.steps(['Book actions', 'Mark as finished']);
      expect(find.byType(FinishedBook), findsOneWidget);
      await tour.tap('Loved it');
      final loved = tester.widget<ChoiceChip>(
        find.widgetWithText(ChoiceChip, 'Loved it'),
      );
      expect(loved.selected, isTrue);
      await tour.tap('Close');
      expect(find.byType(FinishedBook), findsNothing);
      await tour.tap('Book actions');
      expect(find.text('Report a book issue'), findsOneWidget);
    }, screen: phone);
  });

  testWidgets('The library still answers after a loan is given back', (
    tester,
  ) async {
    var given = false, late = 0;
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['book', 'test']);
        await tour.steps([
          'Book actions',
          'Borrowed from Robin',
          'Give it back to Robin',
        ]);
        expect(find.byType(BookDetails), findsNothing);
        expect(given, isTrue);
        expect(late, 0, reason: 'The book is no longer theirs to ask about');
        await tour.tap('Library');
        expect(find.text('Authors').hitTestable(), findsOneWidget);
      },
      screen: phone,
      replies: {
        'GET books/test/loans': {
          'enabled': true,
          'borrowed': {
            'id': 'loan',
            'lender': 'Robin',
            'dueAt': 1798675200,
            'canRenew': true,
          },
          'lent': <Object>[],
          'candidates': <Object>[],
        },
        'GET books/test/detail': (http.BaseRequest _) {
          if (given) late++;
          return null;
        },
        'DELETE loans/loan': (http.BaseRequest _) {
          given = true;
          return http.Response('{}', 200);
        },
      },
    );
  });

  testWidgets('The remote and the book still answer after sending to a TV', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['book', 'test']);
        await tour.steps(['Book actions', 'Read on Studio TV']);
        expect(find.byType(RemoteScreen), findsOneWidget);
        await tour.tap('Close');
        expect(find.byType(RemoteScreen), findsNothing);
        await tour.tap('Book actions');
        expect(find.text('Report a book issue'), findsOneWidget);
      },
      screen: phone,
      replies: {
        'GET devices': [
          {'id': 'sample-tv', 'name': 'Studio TV'},
        ],
        'GET devices/sample-tv/now': {
          'deviceId': 'sample-tv',
          'device': 'Studio TV',
          'live': true,
          'mode': 'home',
        },
        'POST devices/sample-tv/commands': <String, Object>{},
      },
    );
  });

  testWidgets('A book opened from its cover menu still answers', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      final cover = find.byType(CoverPress);
      await tester.ensureVisible(cover.first);
      await tour.settle(2);
      final finger = await tester.startGesture(tester.getCenter(cover.first));
      await tester.pump(LiftLook.wait + const Duration(milliseconds: 40));
      await finger.up();
      await tour.settle();
      await tour.tap('About the book');
      expect(find.byType(BookDetails), findsOneWidget);
      await tour.tap('Book actions');
      expect(find.text('Report a book issue'), findsOneWidget);
    }, screen: phone);
  });

  testWidgets('A replaced cover can be shown as it is and drawn again', (
    tester,
  ) async {
    final chosen = <Object?>[];
    http.Response detail(http.BaseRequest _) => http.Response(
      jsonEncode({
        'book': {
          ...FrontServer.book(3),
          'id': 'test',
          'coverPath': '/api/v2/books/test/cover',
          'coverState': chosen.lastOrNull == true ? 'original' : 'replaced',
        },
        'canRead': true,
        'sections': <Object>[],
        'contents': <Object>[],
        'enrichments': <Object>[],
        'notes': <Object>[],
        'shared': false,
      }),
      200,
      headers: {'content-type': 'application/json'},
    );

    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['book', 'test']);
        await tour.steps(['Book actions', 'Use the original cover']);
        expect(chosen, [true]);
        await tour.steps(['Book actions', 'Use the drawn cover']);
        expect(chosen, [true, false]);
        await tour.tap('Book actions');
        expect(find.text('Use the original cover'), findsOneWidget);
      },
      screen: phone,
      replies: {
        'GET books/test/detail': detail,
        'PUT me/books/test/cover': (http.BaseRequest request) {
          final body = jsonDecode((request as http.Request).body) as Map;
          chosen.add(body['original']);
          return http.Response('', 204);
        },
      },
    );
  });
}
