import 'package:flutter/foundation.dart' show ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/couch/author.dart';
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/long_text.dart';
import 'package:wordperch_playground/reader/front/couch/series.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/ui/couch/menu.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

Map<String, Object?> _book(
  int id, {
  num? number,
  String status = 'unread',
  int percent = 0,
}) => {
  ...FrontServer.book(id, status: status, percent: percent),
  'number': ?number,
};

http.Response? _display(FrontServer server, http.BaseRequest asked) =>
    server.call(
      http.Request(
        asked.method,
        Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
      ),
    );

Future<void> _open(
  WidgetTester tester,
  FrontServer server,
  GroupType type,
  String id,
  Future<void> Function(Couch couch) body, {
  double textScale = 1,
}) => Couch.app(
  tester,
  replies: {'*': (http.BaseRequest asked) => _display(server, asked)},
  textScale: textScale,
  (couch) async {
    final home = tester.widget<CouchHome>(find.byType(CouchHome));
    showGroup(
      tester.element(find.byType(CouchHome)),
      home.session,
      home.details,
      type,
      id,
    ).ignore();
    await couch.settle();
    await body(couch);
  },
);

FrontServer _harbour({String? summary, String? told}) => FrontServer(
  [
    _book(1, number: 1, status: 'finished', percent: 100),
    _book(2, number: 2, status: 'reading', percent: 41),
    _book(4, number: 4),
  ],
  saga: {
    'missing': [3],
    'next': '2',
    'summary': ?summary,
    if (told != null) 'summaryOf': 'book',
    'summaryBook': ?told,
  },
);

void main() {
  for (final (type, id, page) in [
    (GroupType.author, 'Mae Linden', CouchAuthor),
    (GroupType.series, 'The Harbour', CouchSeries),
  ]) {
    testWidgets(
      'the menu stays shut after Library and Back from ${type.name}',
      (tester) async {
        final server = _harbour();
        await Couch.app(
          tester,
          replies: {'*': (http.BaseRequest asked) => _display(server, asked)},
          (couch) async {
            bool open() => tester
                .widget<MenuDoor>(find.byType(MenuDoor, skipOffstage: false))
                .open;

            expect(open(), isFalse);
            await couch.menu('Library');
            expect(open(), isFalse);
            final library = tester.widget<CouchLibrary>(
              find.byType(CouchLibrary),
            );
            final before = couch.focused;
            showGroup(
              tester.element(find.byType(CouchLibrary)),
              library.session,
              library.open,
              type,
              id,
            ).ignore();
            await couch.settle();
            expect(find.byType(page), findsOneWidget);
            await tester.binding.handlePopRoute();
            for (var i = 0; i < 30; i++) {
              await tester.pump(const Duration(milliseconds: 16));
              expect(open(), isFalse, reason: 'frame $i');
            }
            await couch.settle();
            expect(open(), isFalse);
            expect(find.byType(CouchLibrary), findsOneWidget);
            expect(couch.focused, before);
          },
        );
      },
    );
  }

  testWidgets('a series begins on the book you read and lists every volume', (
    tester,
  ) async {
    await _open(tester, _harbour(), GroupType.series, 'The Harbour', (
      couch,
    ) async {
      expect(find.byType(CouchSeries), findsOneWidget);
      expect(couch.lit.single, startsWith('Book 2, '));
      await couch.press(Remote.arrowLeft, 4);
      expect(couch.lit.single, startsWith('Book 1, '));
      await couch.press(Remote.arrowRight, 2);
      expect(couch.focused, contains('Book 3'));
      await couch.press(Remote.arrowRight);
      expect(couch.lit.single, startsWith('Book 4, '));
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchBook), findsOneWidget);
      await couch.back();
      expect(find.byType(CouchBook), findsNothing);
      expect(couch.lit.single, startsWith('Book 4, '));
      await couch.back();
      expect(find.byType(CouchSeries), findsNothing);
      expect(find.byType(CouchHome), findsOneWidget);
    });
  });

  testWidgets('a later volume’s description stays hidden', (tester) async {
    await _open(
      tester,
      _harbour(summary: 'The keeper is gone.', told: '4'),
      GroupType.series,
      'The Harbour',
      (couch) async {
        expect(find.byType(CouchSeries), findsOneWidget);
        expect(find.textContaining('The keeper is gone'), findsNothing);
      },
    );
  });

  testWidgets('a long description opens whole and Back returns to it', (
    tester,
  ) async {
    await _open(
      tester,
      _harbour(summary: 'A small harbour in winter. ' * 60, told: '1'),
      GroupType.series,
      'The Harbour',
      (couch) async {
        await couch.press(Remote.arrowUp);
        expect(couch.focused, startsWith('A small harbour'));
        expect(
          tester.getRect(find.byKey(const ValueKey('focus-fill'))).top,
          greaterThanOrEqualTo(
            tester.getRect(find.textContaining('in your library')).bottom,
          ),
        );
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.byType(LongText), findsOneWidget);
        await couch.back();
        expect(find.byType(LongText), findsNothing);
        expect(couch.focused, startsWith('A small harbour'));
        await couch.press(Remote.arrowDown);
        expect(couch.lit.single, startsWith('Book '));
      },
    );
  });

  testWidgets('a short description is read in place and never focused', (
    tester,
  ) async {
    await _open(
      tester,
      _harbour(summary: 'A small harbour in winter.', told: '1'),
      GroupType.series,
      'The Harbour',
      (couch) async {
        expect(find.textContaining('A small harbour'), findsOneWidget);
        await couch.press(Remote.arrowUp);
        expect(couch.lit.single, startsWith('Book '));
      },
    );
  });

  for (final scale in [1.0, 1.5]) {
    testWidgets('an author page can be walked at text size $scale', (
      tester,
    ) async {
      await _open(
        tester,
        FrontServer([
          _book(1, status: 'finished', percent: 100),
          _book(2, status: 'reading', percent: 41),
          _book(3),
        ]),
        GroupType.author,
        'Mae Linden',
        textScale: scale,
        (couch) async {
          expect(tester.takeException(), isNull);
          expect(find.byType(CouchAuthor), findsOneWidget);
          final first = couch.focused;
          await couch.press(Remote.arrowRight);
          expect(couch.lit, hasLength(1));
          expect(couch.focused, isNot(first));
          await couch.press(Remote.arrowLeft);
          expect(couch.focused, first);
        },
      );
    });
  }

  test('a series row reads well whatever the series is called', () {
    const w = ReaderStrings('en');
    expect(seriesRow(w, 'Dune'), 'The Dune Series');
    expect(seriesRow(w, 'The Harbour'), 'The Harbour');
    expect(seriesRow(w, 'Mars Trilogy'), 'Mars Trilogy');
    expect(seriesRow(const ReaderStrings('es'), 'Dune'), 'Serie Dune');
  });
}
