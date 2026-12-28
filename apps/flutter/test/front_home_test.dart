import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/activity_page.dart';
import 'package:wordperch_playground/reader/front/empty_shelf.dart';
import 'package:wordperch_playground/reader/front/home_moments.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';
import 'package:wordperch_playground/reader/front/home_sections.dart';
import 'package:wordperch_playground/reader/front/reading_button.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';
import 'support/whole_labels.dart';

Map<String, Object?> _book(
  int id, {
  int percent = 0,
  int? words,
  Map<String, Object?> more = const {},
}) => {
  'id': '$id',
  'title': 'Tide $id',
  'author': 'Mae Linden',
  'library': 'Books',
  'progressPercent': percent,
  'coverPath': '/x',
  'coverState': 'none',
  'words': ?words,
  ...more,
};

Map<String, Object?> _shelf(
  String id,
  String title,
  List<Map<String, Object?>> books, {
  bool lead = false,
}) => {
  'id': id,
  'title': title,
  'why': 'Why $id',
  'lead': lead,
  'books': books,
};

final _reading = _book(
  1,
  percent: 41,
  words: 91400,
  more: {
    'chapter': 9,
    'chapterTitle': 'Chapter 9',
    'chapters': 22,
    'chapterWordsLeft': 4500,
    'wordsLeft': 53900,
  },
);

Map<String, Object?> _full({Map<String, Object?> more = const {}}) => {
  'featured': _reading,
  'reading': [_reading, _book(2, percent: 60, words: 50000)],
  'books': [for (var i = 1; i <= 20; i++) _book(i)],
  'shelves': [
    _shelf('series', 'Next in your series', [_book(3, words: 92500)]),
    _shelf('short', 'Short reads', [_book(4, words: 6000), _book(5)]),
    _shelf('season', 'For the quiet days', [
      for (var i = 6; i < 10; i++) _book(i),
    ], lead: true),
  ],
  ...more,
};

FrontServer _server(
  Map<String, Object?> home, {
  List<int>? minutes,
  Map<String, Map<String, Object?>> facts = const {},
}) => FrontServer(
  FrontServer.shelf(12),
  home: home,
  minutes: minutes ?? const [0, 0, 0, 0, 0, 0, 0],
  facts: facts,
);

Future<void> _home(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  body,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': server.call},
);

Future<void> _to(WidgetTester tester, PhoneTour tour, Finder what) async {
  await tester.scrollUntilVisible(
    what,
    240,
    scrollable: find
        .descendant(
          of: find.byType(FrontHome),
          matching: find.byType(Scrollable),
        )
        .first,
  );
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('the book you are in opens Home, with what is left', (
    tester,
  ) async {
    await _home(tester, _server(_full()), (tour) async {
      expect(find.text('Chapter 9  ·  18 minutes to go'), findsOneWidget);
      expect(find.text('Resume').hitTestable(), findsOneWidget);
      expect(find.text('Since you last read'), findsNothing);
    });
  });

  testWidgets('a chapter that was never measured says how far you are', (
    tester,
  ) async {
    final plain = {..._reading}..remove('chapterWordsLeft');
    await _home(tester, _server(_full(more: {'featured': plain})), (_) async {
      expect(find.text('Chapter 9  ·  41% read'), findsOneWidget);
    });
  });

  testWidgets('the next volume says which one you finished', (tester) async {
    final ended = DateTime.now().subtract(const Duration(days: 300));
    await _home(
      tester,
      _server(
        _full(),
        facts: {
          '3': {
            'series': {
              'id': 's',
              'name': 'The Harbour',
              'number': 2,
              'books': [
                {
                  ...FrontServer.book(2, status: 'finished'),
                  'number': 1,
                  'finishedAt': ended.millisecondsSinceEpoch ~/ 1000,
                },
                {...FrontServer.book(3), 'number': 2},
                {...FrontServer.book(4), 'number': 3},
              ],
            },
          },
        },
      ),
      (tour) async {
        await _to(tester, tour, find.byType(NextInSeries));
        expect(find.text('You finished Tide 2.'), findsOneWidget);
        expect(find.textContaining('Book 2 of 3  ·  '), findsOneWidget);
      },
    );
  });

  testWidgets('a next volume without facts still shows its author', (
    tester,
  ) async {
    await _home(tester, _server(_full()), (tour) async {
      await _to(tester, tour, find.byType(NextInSeries));
      final card = find.byType(NextInSeries);
      expect(
        find.descendant(of: card, matching: find.text('Mae Linden')),
        findsNWidgets(2),
      );
      expect(
        find.descendant(of: card, matching: find.textContaining('Book ')),
        findsNothing,
      );
    });
  });

  testWidgets('several series stop at one card after a swipe', (tester) async {
    final home = _full(
      more: {
        'shelves': [
          _shelf('series', 'Next', [_book(3), _book(4), _book(5)]),
        ],
      },
    );
    await _home(tester, _server(home), (tour) async {
      await _to(tester, tour, find.byType(NextInSeries));
      double left(int id) => tester
          .getTopLeft(
            find
                .descendant(
                  of: find.byType(NextInSeries),
                  matching: find.text('Tide $id'),
                )
                .first,
          )
          .dx;
      final first = left(3);
      await tester.drag(find.byType(NextInSeries), const Offset(-240, 0));
      await tour.settle();
      expect(left(4), closeTo(first, 1));
    });
  });

  testWidgets('a line you marked and the week close the page', (tester) async {
    final home = _full(
      more: {
        'highlight': {
          'id': 'n',
          'quote': 'The tide keeps its own accounts.',
          'bookId': '7',
          'bookTitle': 'The Salt Road',
          'createdAt': DateTime(2024, 3, 9).millisecondsSinceEpoch ~/ 1000,
        },
      },
    );
    final server = _server(home, minutes: [90, 22, 48, 74, 0, 18, 31, 12]);
    await _home(tester, server, (tour) async {
      await _to(tester, tour, find.byType(MarkedLine));
      expect(find.text('“The tide keeps its own accounts.”'), findsOneWidget);
      expect(find.text('You marked this in March 2024'), findsOneWidget);
      await _to(tester, tour, find.text('read this week'));
      expect(find.text('3 h 25 min'), findsOneWidget);
      await tour.tapStarting('3 h 25 min read this week');
      expect(find.byType(ActivityPage), findsOneWidget);
    });
  });

  testWidgets('nothing marked and nothing read leave no empty places', (
    tester,
  ) async {
    await _home(tester, _server(_full()), (tour) async {
      await _to(tester, tour, find.text('Recently Added'));
      expect(find.byType(MarkedLine), findsNothing);
      expect(find.byType(WeekOfReading), findsNothing);
    });
  });

  testWidgets('a few books are listed once, not guessed about', (tester) async {
    final home = {
      'featured': _book(1, words: 100500),
      'books': [for (var i = 1; i <= 3; i++) _book(i, words: 32000)],
      'shelves': [
        _shelf('short', 'Short reads', [_book(2), _book(3)]),
      ],
    };
    await _home(tester, _server(home), (tour) async {
      expect(find.text('Start reading'), findsOneWidget);
      expect(find.text('Mae Linden  ·  6 h 42 min'), findsOneWidget);
      await _to(tester, tour, find.text('Also on your shelf'));
      expect(find.text('Finish one tonight'), findsNothing);
      expect(find.text('Recently Added'), findsNothing);
      expect(find.text('Tide 3'), findsOneWidget);
    });
  });

  testWidgets('no books at all shows the empty shelf', (tester) async {
    await _home(tester, _server(const {}), (_) async {
      expect(find.byType(EmptyShelf), findsOneWidget);
      expect(find.byType(HomeOpening), findsNothing);
      expect(find.text('No books yet'), findsOneWidget);
    });
  });

  testWidgets('Home says when its Resume button is on screen', (tester) async {
    await _home(tester, _server(_full()), (tour) async {
      final shown = tester
          .widget<FrontHome>(find.byType(FrontHome))
          .session
          .resumeShown;
      expect(shown.value, '1');
      final button = find.byType(ReadingButton).first;
      final down = tester.getCenter(button).dy;
      await tester.drag(find.byType(FrontHome), Offset(0, 80 - down));
      await tour.settle();
      expect(tester.getCenter(button).dy, inInclusiveRange(1, 103));
      expect(shown.value, isNull);
      await tester.drag(find.byType(FrontHome), const Offset(0, 4000));
      await tour.settle();
      expect(shown.value, '1');
      await _to(tester, tour, find.text('Also open'));
      expect(shown.value, isNull);
      await tester.drag(find.byType(FrontHome), const Offset(0, 4000));
      await tour.settle();
      expect(shown.value, '1');
      await tour.tap('Library');
      expect(shown.value, isNull);
      await tour.tap('Home');
      expect(shown.value, '1');
    });
  });

  for (final scale in [1.0, 1.3, 2.0, 3.1]) {
    testWidgets(
      'the time left is never split from its chapter line at $scale',
      (tester) async {
        await _home(tester, _server(_full()), textScale: scale, (tour) async {
          final said = tester
              .widget<Text>(find.textContaining('minutes to go').first)
              .data!;
          expect(
            said,
            scale < 2
                ? 'Chapter 9  ·  18 minutes to go'
                : 'Chapter 9\n18 minutes to go',
          );
        });
      },
    );
  }

  for (final scale in everyTextSize) {
    testWidgets('Resume stays one word at $scale', (tester) async {
      await _home(
        tester,
        _server(_full()),
        textScale: scale,
        (tour) async => expectWholeLabels(tester),
      );
    });
  }

  testWidgets('everything fits at the largest text size', (tester) async {
    final server = _server(_full(), minutes: [22, 48, 74, 0, 18, 31, 12]);
    await _home(tester, server, textScale: 53 / 17, (tour) async {
      await _to(tester, tour, find.byType(WeekOfReading));
      expect(tester.takeException(), isNull);
    });
  });
}
