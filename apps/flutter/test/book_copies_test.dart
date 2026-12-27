import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/copies.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/phone_book_panel.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _screens = [
  _phone,
  Size(874, 402),
  Size(834, 1194),
  Size(1194, 834),
  Size(1440, 900),
];
const _iphone = TargetPlatformVariant({TargetPlatform.iOS});

const _copies = [
  {
    'id': 'native-copy',
    'library': 'Family shelf',
    'format': 'epub',
    'bytes': 2140000,
  },
  {'id': 'other-copy', 'library': 'Attic', 'format': 'pdf', 'bytes': 38600000},
];

const _around = <String, Object>{
  'GET devices': [
    {'id': 'sample-tv', 'name': 'Studio TV'},
  ],
  'GET devices/sample-tv/now': {
    'deviceId': 'sample-tv',
    'device': 'Studio TV',
    'live': true,
    'mode': 'home',
  },
};
const _loans = {
  'enabled': true,
  'lent': <Object>[],
  'candidates': [
    {'id': 'kim', 'name': 'Kim'},
  ],
};

Future<void> _visit(
  WidgetTester tester,
  Json Function(Json whole) change,
  Future<void> Function(PhoneTour tour, List<Uri> prepared) body, {
  Size screen = _phone,
  Map<String, Object>? more,
}) async {
  final replies = more ?? <String, Object>{};
  replies.addAll(_around);
  final prepared = <Uri>[];
  await PhoneTour.run(
    tester,
    (tour) async {
      final cover = find.byType(SeatedCover).hitTestable().first;
      final book = tester.widget<SeatedCover>(cover).book.id;
      final whole = await tester.runAsync(
        () => tour.api.get(Operation.readerBookDetail, path: {'id': book}),
      );
      replies['books/$book/detail'] = change(
        jsonDecode(jsonEncode(whole)) as Json,
      );
      replies['GET books/$book/loans'] = _loans;
      http.Response? prepare(http.BaseRequest request) {
        prepared.add(request.url);
        return null;
      }

      replies['books/$book/prepare'] = prepare;
      await tester.tap(cover);
      await tour.settle();
      expect(find.byType(BookDetails), findsOneWidget);
      await body(tour, prepared);
    },
    screen: screen,
    replies: replies,
  );
}

Future<void> _show(WidgetTester tester, PhoneTour tour, Finder what) async {
  await tester.scrollUntilVisible(
    what,
    300,
    scrollable: find
        .descendant(
          of: find.byType(BookDetails),
          matching: find.byWidgetPredicate(
            (widget) => widget is Scrollable && widget.axis == Axis.vertical,
          ),
        )
        .first,
  );
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in _screens) {
    testWidgets('a book tells its copies and reads from the one tapped, on '
        '${screen.width.round()} by ${screen.height.round()}', (tester) async {
      await _visit(tester, (whole) => {...whole, 'copies': _copies}, (
        tour,
        prepared,
      ) async {
        await _show(tester, tour, find.text('Attic'));
        expect(
          tour.labels,
          containsAll([
            'Read from',
            'Family shelf',
            'EPUB · 2.1 MB',
            'PDF · 39 MB',
            'Read opens this one',
          ]),
        );
        await tour.tap('Attic');
        await tour.settle();
        expect(prepared.first.queryParameters, {'copy': 'other-copy'});
        expect(prepared.length, greaterThan(1));
        expect(prepared.last.queryParameters, isEmpty);
      }, screen: screen);
    }, variant: _iphone);
  }

  testWidgets('a book with one copy says nothing about copies', (tester) async {
    await _visit(tester, (whole) => whole, (tour, _) async {
      expect(find.byType(BookCopies), findsNothing);
      expect(tour.labels, isNot(contains('Read from')));
      await tour.tap('Book actions');
      expect(_reads(tour), hasLength(2));
    });
  }, variant: _iphone);

  for (final noted in [true, false]) {
    testWidgets(
      'a book no library has says so and offers ${noted ? 'its notes' : 'nothing'}',
      (tester) async {
        await _visit(tester, (whole) => _gone(whole, noted: noted), (
          tour,
          prepared,
        ) async {
          expect(
            tour.labels.where((label) => label.startsWith('None of your')),
            hasLength(1),
          );
          for (final word in ['Unavailable', 'Chapters', 'Read', 'Resume']) {
            expect(tour.labels, isNot(contains(word)));
          }
          expect(
            find.text('Your Notes'),
            noted ? findsOneWidget : findsNothing,
          );
          await tour.tap('Book actions');
          expect(_reads(tour), isEmpty);
          await tester.tapAt(const Offset(200, 860));
          await tour.settle();
          if (noted) {
            await tester.tap(find.text('Your Notes'));
            await tour.settle();
            expect(find.byType(PhoneBookPanel), findsOneWidget);
          }
          expect(prepared, isEmpty);
        });
      },
      variant: _iphone,
    );
  }

  testWidgets('the address of a book no library has opens its page', (
    tester,
  ) async {
    final missing = <String, Object>{
      'GET books/test': () => http.Response('{"code":"book_not_found"}', 404),
    };
    await _visit(tester, (whole) => whole, (tour, _) async {
      final whole = await tester.runAsync(
        () => tour.api.get(Operation.readerBookDetail, path: {'id': 'test'}),
      );
      missing['books/test/detail'] = _gone(whole!, noted: true);
      await tour.visit(['book', 'test']);
      await tour.settle();
      final page = tester.widgetList<BookDetails>(find.byType(BookDetails));
      expect(page.last.book.id, 'test');
      expect(find.text('Your Notes').hitTestable(), findsOneWidget);
    }, more: missing);
  }, variant: _iphone);

  testWidgets('a wide page of a book no library has shows no empty Details', (
    tester,
  ) async {
    await _visit(tester, (whole) => _gone(whole, noted: true), (tour, _) async {
      expect(find.text('Your Notes'), findsOneWidget);
      expect(find.text('Details'), findsNothing);
    }, screen: const Size(1440, 900));
  }, variant: _iphone);

  testWidgets('the bar at the bottom leaves a book that can’t be opened', (
    tester,
  ) async {
    await _visit(tester, (whole) => _gone(whole, noted: true), (tour, _) async {
      final session = tester
          .widget<BookDetails>(find.byType(BookDetails))
          .session;
      final gone = tester.widget<BookDetails>(find.byType(BookDetails)).book.id;
      expect(session.readingSpot.value?.book.id, isNot(gone));
      for (final strip in tester.widgetList<ResumeStrip>(
        find.byType(ResumeStrip, skipOffstage: false),
      )) {
        expect(strip.spot.book.id, isNot(gone));
      }
      final home = (await tester.runAsync(() => session.home))!;
      for (final book in [?home.askBook, ...home.reading]) {
        session.tellGone(book.id, gone: true);
        await tour.settle();
      }
      expect(session.readingSpot.value, isNull);
      expect(find.byType(ResumeStrip, skipOffstage: false), findsNothing);
      Navigator.of(tester.element(find.byType(BookDetails))).pop();
      await tour.settle();
      session.tellGone(home.askBook!.id, gone: false);
      session.refresh();
      await tour.settle();
      expect(session.readingSpot.value?.book.id, home.askBook!.id);
    });
  }, variant: _iphone);
}

Iterable<String> _reads(PhoneTour tour) => tour.labels.where(
  (label) => label.startsWith('Read on') || label == 'Lend',
);

Json _gone(Json whole, {required bool noted}) => {
  'book': {...whole['book'] as Json, 'coverState': 'none', 'library': ''},
  'canRead': false,
  'unavailable': true,
  'sections': <Json>[],
  'enrichments': <Json>[],
  'notes': noted ? whole['notes'] : <Json>[],
};
