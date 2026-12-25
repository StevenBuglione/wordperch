import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/couch/author.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/long_text.dart';
import 'package:wordperch_playground/reader/front/couch/series.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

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
    await couch.back();
    await couch.along(Remote.arrowRight, 'Library');
    final shelf = tester.widget<CouchLibrary>(find.byType(CouchLibrary));
    showGroup(
      tester.element(find.byType(CouchLibrary)),
      shelf.session,
      shelf.open,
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
  testWidgets('a series reads on with one key and lists every volume', (
    tester,
  ) async {
    await _open(tester, _harbour(), GroupType.series, 'The Harbour', (
      couch,
    ) async {
      expect(find.byType(CouchSeries), findsOneWidget);
      expect(couch.lit, ['Resume Book 2']);
      await couch.press(Remote.arrowDown);
      expect(couch.lit.single, startsWith('Book '));
      await couch.press(Remote.arrowLeft, 4);
      expect(couch.lit.single, startsWith('Book 1, '));
      await couch.press(Remote.arrowRight, 2);
      expect(couch.focused, contains('Book 3'));
      await couch.press(Remote.arrowRight);
      expect(couch.lit.single, startsWith('Book 4, '));
      await couch.press(Remote.arrowUp);
      await couch.along(Remote.arrowLeft, 'Resume Book 2');
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(ReadingPage), findsOneWidget);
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

  testWidgets('a description opens whole and Back returns to its button', (
    tester,
  ) async {
    await _open(
      tester,
      _harbour(summary: 'A small harbour in winter. ' * 60, told: '1'),
      GroupType.series,
      'The Harbour',
      (couch) async {
        while (couch.focused != 'Read more') {
          await couch.press(Remote.arrowDown);
          expect(couch.focused, isNot(startsWith('Book ')));
        }
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.byType(LongText), findsOneWidget);
        await couch.back();
        expect(find.byType(LongText), findsNothing);
        expect(couch.lit, ['Read more']);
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
          expect(find.byType(CouchAuthor), findsOneWidget);
          expect(couch.lit, ['Resume']);
          await couch.press(Remote.arrowDown);
          expect(couch.lit, hasLength(1));
          expect(couch.focused, isNot('Resume'));
          await couch.press(Remote.arrowUp);
          expect(couch.lit, ['Resume']);
        },
      );
    });
  }
}
