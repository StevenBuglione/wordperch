import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/front/authors_list.dart';
import 'package:wordperch_playground/reader/front/group_parts.dart';
import 'package:wordperch_playground/reader/front/groups_page.dart';
import 'package:wordperch_playground/reader/front/letter_rail.dart';
import 'package:wordperch_playground/reader/front/series_rows.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _family = [
  'Alcott',
  'Baum',
  'Conrad',
  'Dickens',
  'Forster',
  'Gaskell',
  'Hardy',
  'Montgomery',
  'Stowe',
  'Zola',
];

List<String> _names(int count) => [
  for (var i = 0; i < count; i++)
    [
      if (i.isEven) 'Mary' else 'Harriet Elizabeth Beecher',
      '$i',
      _family[i % _family.length],
    ].join(' '),
];

CollectionRef _author(String name, {int books = 1, String? letter}) =>
    CollectionRef.author(
      wire.Author.fromJson({
        'id': name,
        'name': name,
        'books': books,
        'series': 0,
        'letter': ?letter,
      }),
    );

CollectionRef _series(
  String name, {
  int books = 3,
  int read = 0,
  List<int>? missing,
  String status = 'unread',
}) => CollectionRef.series(
  wire.SeriesGroup.fromJson({
    'id': name,
    'name': name,
    'books': books,
    'read': read,
    'status': status,
    'missing': ?missing,
  }),
);

Future<void> _open(
  WidgetTester tester,
  String list,
  List<String> authors,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': FrontServer(FrontServer.shelf(12), authors: authors).call},
  (tour) async {
    await tour.steps(['Library', list]);
    await body(tour);
  },
);

List<String> _letters(List<CollectionRef> groups, GroupSort sort) => [
  for (final row in fileGroups(groups, sort))
    '${row.letter ?? '-'} ${row.item.name}',
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('authors are filed by last name, first name or number of books', () {
    final all = [
      _author('Émile Zola'),
      _author('Mae Linden', books: 9),
      _author('Ada Wren', books: 2),
    ];
    expect(_letters(all, GroupSort.filed), [
      'L Mae Linden',
      'W Ada Wren',
      'Z Émile Zola',
    ]);
    expect(_letters(all, GroupSort.second), [
      'A Ada Wren',
      'E Émile Zola',
      'M Mae Linden',
    ]);
    expect(_letters(all, GroupSort.most), [
      '- Mae Linden',
      '- Ada Wren',
      '- Émile Zola',
    ]);
  });

  test('the order of a server that files names is kept', () {
    final all = [
      _author('Ursula K. Le Guin', letter: 'L'),
      _author('Aaron Zane', letter: 'Z'),
      _author('3 Friends', letter: '#'),
    ];
    expect(_letters(all, GroupSort.filed), [
      'L Ursula K. Le Guin',
      'Z Aaron Zane',
      '# 3 Friends',
    ]);
  });

  test('a series keeps a gap where a book is missing', () {
    final states = volumesOf(
      _series('Harbour', read: 1, status: 'reading', missing: [2, 5]),
    ).map((volume) => volume.$1);
    expect(states, [
      VolumeState.finished,
      VolumeState.missing,
      VolumeState.reading,
      VolumeState.unread,
      VolumeState.missing,
    ]);
  });

  for (final scale in [1.0, 1.6, 53 / 17]) {
    testWidgets('every row has the height it was given at $scale', (
      tester,
    ) async {
      for (final (list, kind) in [
        ('Authors', WriterRow),
        ('Series', SeriesRow),
      ]) {
        await _open(tester, list, _names(60), textScale: scale, (tour) async {
          final view = find.byType(CustomScrollView).hitTestable().first;
          for (var i = 0; i < 4; i++) {
            await tester.drag(view, const Offset(0, -700));
            await tour.settle(6);
            expect(tester.takeException(), isNull);
          }
          final rows = tester.renderObjectList<RenderBox>(find.byType(kind));
          expect(rows, isNotEmpty);
          for (final row in rows) {
            final needed = row.getMinIntrinsicHeight(row.size.width);
            expect(row.size.height, greaterThanOrEqualTo(needed - .01));
          }
        });
      }
    });
  }

  testWidgets('a letter brings its first name to the top of 2,300', (
    tester,
  ) async {
    await _open(tester, 'Authors', _names(2300), (tour) async {
      expect(find.text('2,300 on your shelf'), findsOneWidget);
      final view = find.byType(CustomScrollView).hitTestable().first;
      await tester.drag(view, const Offset(0, -900));
      await tour.settle(6);
      final rail = tester.getRect(find.byType(LetterRail));
      final step = rail.height / railLetters.length;
      Future<void> go(String letter) async {
        await tester.tapAt(
          Offset(
            rail.right - 10,
            rail.top + step * (railLetters.indexOf(letter) + .5),
          ),
        );
        await tour.settle(6);
      }

      Finder header(String letter) => find.descendant(
        of: find.byType(CustomScrollView),
        matching: find.text(letter),
      );
      await go('M');
      expect(tester.getTopLeft(header('M')).dy, inInclusiveRange(100, 140));
      await go('I');
      expect(tester.getTopLeft(header('M')).dy, inInclusiveRange(100, 140));
      await go('Z');
      expect(header('Z'), findsOneWidget);
      final list = tester.renderObject<RenderSliverMultiBoxAdaptor>(
        find.byType(SliverVariedExtentList).last,
      );
      expect(list.childCount, lessThan(40));
    });
  });

  for (final list in ['Authors', 'Series']) {
    testWidgets('$list never asks for covers nobody stops at', (tester) async {
      var covers = 0;
      final server = FrontServer(
        [for (final book in FrontServer.shelf(12)) book..remove('coverState')],
        authors: _names(2300),
        series: _names(1500),
        own: true,
      );
      http.Response? answer(http.BaseRequest request) {
        if (request.url.path.endsWith('/cover')) covers++;
        return server.call(request);
      }

      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: {'*': answer},
        (tour) async {
          await tour.steps(['Library', list]);
          final view = find.byType(CustomScrollView).hitTestable().first;
          covers = 0;
          await tester.fling(view, const Offset(0, -400), 8000);
          for (var i = 0; i < 40; i++) {
            await tester.pump(const Duration(milliseconds: 16));
          }
          expect(covers, lessThan(12));
          await tour.settle();
          expect(covers, greaterThan(0));
          final rail = tester.getRect(find.byType(LetterRail));
          final finger = await tester.startGesture(
            Offset(rail.right - 10, rail.top + 4),
          );
          covers = 0;
          for (var i = 0; i < 40; i++) {
            await finger.moveBy(Offset(0, (rail.height - 10) / 40));
            await tester.pump(const Duration(milliseconds: 16));
          }
          await finger.up();
          expect(covers, lessThan(160));
          await tour.settle();
        },
      );
    });
  }

  testWidgets('a short list has no letters', (tester) async {
    await _open(tester, 'Authors', _names(6), (tour) async {
      expect(find.byType(LetterRail), findsNothing);
      expect(find.byType(WriterRow), findsWidgets);
    });
  });

  testWidgets('an empty list says so', (tester) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {
        'authors': {'authors': <Object>[]},
      },
      (tour) async {
        await tour.visit(['authors']);
        expect(
          find.text('Writers named in your books appear here.'),
          findsOneWidget,
        );
      },
    );
  });
}
