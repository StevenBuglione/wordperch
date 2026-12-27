import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _displays = {
  'a phone': (_phone, 1.0),
  'a phone with the largest text': (_phone, 53 / 17),
  'a tablet': (Size(834, 1194), 1.0),
  'the desktop web': (Size(1440, 900), 1.0),
};

final _authors = [
  for (var i = 0; i < 40; i++) '${String.fromCharCode(65 + i % 20)}na Writer$i',
];

final _reading = {
  ...FrontServer.book(1, status: 'reading', percent: 37),
  'coverPath': '/x',
};

FrontServer _server() => FrontServer(
  [
    for (final (i, book) in FrontServer.shelf(12).indexed)
      {...book, 'number': i < 2 ? i + 1 : i + 2},
  ],
  authors: ['Mae Linden', ..._authors],
  home: {
    'featured': _reading,
    'reading': [_reading],
    'books': [_reading],
    'shelves': <Object>[],
  },
  minutes: List.filled(7, 0),
  saga: {
    'missing': [3],
    'next': '1',
    'summary': 'The keeper left his supper on the table.',
    'summaryOf': 'book',
    'summaryBook': '2',
    'nextSummary': 'Somebody opens the river gate at night.',
  },
);

Future<void> _group(PhoneTour tour, GroupType type, String id) async {
  await tour.tap('Library');
  final shelf = tour.tester.widget<FrontLibrary>(find.byType(FrontLibrary));
  showGroup(
    tour.tester.element(find.byType(FrontLibrary)),
    shelf.session,
    shelf.open,
    type,
    id,
  ).ignore();
  await tour.settle();
}

final _pages =
    <
      String,
      ({Future<void> Function(PhoneTour tour) go, String top, String first})
    >{
      'Home': (go: (_) async {}, top: 'Account', first: 'Resume'),
      'Library': (
        go: (tour) => tour.tap('Library'),
        top: 'Sort and view',
        first: 'Reading, ',
      ),
      'Search': (
        go: (tour) => tour.tap('Search'),
        top: 'Books, series, authors and notes',
        first: 'Browse your library',
      ),
      'Authors': (
        go: (tour) => tour.visit(['authors']),
        top: 'Sort by ',
        first: 'Nna Writer13, ',
      ),
      'Series': (
        go: (tour) => tour.visit(['series']),
        top: 'Sort by ',
        first: 'The Harbour, ',
      ),
      'an author': (
        go: (tour) => _group(tour, GroupType.author, 'Mae Linden'),
        top: 'Back',
        first: 'Mae Linden\n',
      ),
      'a series': (
        go: (tour) => _group(tour, GroupType.series, 'The Harbour'),
        top: 'Back',
        first: 'The Harbour',
      ),
    };

List<SemanticsData> _heard(WidgetTester tester) => [
  for (final node in tester.semantics.simulatedAccessibilityTraversal())
    node.getSemanticsData(),
];

String _words(SemanticsData said) => [
  said.label,
  said.value,
  said.hint,
  said.tooltip,
].where((part) => part.isNotEmpty).join(', ');

int _turn(List<String> heard, String start) {
  final turn = heard.indexWhere((words) => words.startsWith(start));
  expect(turn, isNonNegative, reason: '$start in $heard');
  return turn;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: display, value: (screen, scale))
      in _displays.entries) {
    for (final MapEntry(key: name, value: page) in _pages.entries) {
      testWidgets(
        '$name on $display is heard from the top, every button named',
        (tester) async {
          final semantics = tester.ensureSemantics();
          await PhoneTour.run(
            tester,
            screen: screen,
            textScale: scale,
            replies: {'*': _server().call},
            (tour) async {
              await page.go(tour);
              final all = _heard(tester);
              final heard = [for (final said in all) _words(said)];
              expect(
                _turn(heard, page.top),
                lessThan(_turn(heard, page.first)),
                reason: heard.join('\n'),
              );
              for (final said in all) {
                if (!said.hasAction(SemanticsAction.tap)) continue;
                expect(_words(said).trim(), isNotEmpty, reason: '$said');
              }
            },
          );
          semantics.dispose();
        },
      );
    }
  }

  testWidgets('a series is heard book by book, each with its own words', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await PhoneTour.run(
      tester,
      screen: const Size(402, 1700),
      replies: {'*': _server().call},
      (tour) async {
        await _group(tour, GroupType.series, 'The Harbour');
        final heard = [for (final said in _heard(tester)) _words(said)];
        final turns = [
          for (final start in [
            'Book 1, ',
            'Somebody opens the river gate at night.',
            'Book 2, ',
            'Book 3 isn’t on your shelf.',
            'Book 4, ',
          ])
            _turn(heard, start),
        ];
        expect(turns, [...turns]..sort(), reason: heard.join('\n'));
        expect(turns.toSet(), hasLength(turns.length));
      },
    );
    semantics.dispose();
  });
}
