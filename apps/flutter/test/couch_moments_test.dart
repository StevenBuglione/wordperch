import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/couch/activity.dart';
import 'package:wordperch_playground/reader/couch/book_notes.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/here_time.dart';
import 'package:wordperch_playground/reader/front/couch/moments.dart';
import 'package:wordperch_playground/reader/front/couch/reading_lane.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/test_me/couch/page.dart';
import 'package:wordperch_playground/studio/library.dart' show jsonReply;
import 'package:wordperch_playground/ui/couch/button.dart';

import 'support/couch.dart';
import 'support/test_rounds.dart';

Map<String, Object> _book(int id, String title, {int percent = 0}) => {
  'id': '$id',
  'title': title,
  'author': 'Arden Vale',
  'library': 'Stories',
  'progressPercent': percent,
  'percent': percent,
  'status': percent > 0 ? 'reading' : 'unread',
  'coverPath': '',
};

const _lines = 'The harbour bell rang twice. Nobody came down to the quay.';
const _quote = 'A light left burning is a kind of letter.';
const _today = 20812;

Map<String, Object> _replies({
  int daysAway = 0,
  int offset = 1200,
  bool notes = false,
  int percent = 41,
  String? lines = _lines,
  int chapter = 4,
  bool marked = true,
  String? title,
  List<int> minutes = const [0, 38, 22, 0, 41, 16, 27],
}) {
  final book = {..._book(1, 'Salt Roads', percent: percent)};
  return {
    'display/home': {
      'readerName': 'Reader',
      'notes': <Object>[],
      'canRead': true,
      'reading': [if (percent > 0) book],
      'books': [
        book,
        for (final (i, title) in const [
          'The Lamp',
          'Over the Marsh',
          'A Winter Atlas',
          'Nine Doors',
          'The Kiln',
          'Low Tide',
          'Paper Birds',
          'North',
        ].indexed)
          _book(i + 2, title),
      ],
      'featured': book,
      if (marked)
        'highlight': {
          'id': 'h1',
          'quote': _quote,
          'bookId': '2',
          'bookTitle': 'The Lamp',
          'createdAt': 1795000000,
        },
    },
    'display/books/1/catch-up': {
      'lastReadAt':
          DateTime.now()
              .subtract(Duration(days: daysAway))
              .millisecondsSinceEpoch ~/
          1000,
      'minutesRead': 90,
      'again': false,
      'place': {'href': 'c4', 'offset': offset, 'chapter': 4},
      'lastLinesTitle': ?title,
      'state': 'none',
      'plain': {
        if (lines != null)
          'lastLines': {
            'quote': lines,
            'chapter': chapter,
            'href': 'c4',
            'start': 1100,
            'end': 1200,
          },
        'highlights': <Object>[],
        'notes': <Object>[],
        'chapters': <Object>[],
      },
    },
    'display/me/notebook': {
      'recent': <Object>[],
      'books': [
        if (notes)
          {
            'book': '1',
            'title': 'Salt Roads',
            'pages': 1,
            'notes': 2,
            'updatedAt': 1795000000,
          },
      ],
    },
    'display/me/stats': {
      'today': _today,
      'zone': '+00:00',
      'days': [
        for (final (i, minute) in minutes.indexed)
          if (minute > 0) {'day': _today - 6 + i, 'minutes': minute},
      ],
      'books': <Object>[],
      'week': <String, Object>{},
      'month': <String, Object>{},
      'year': <String, Object>{},
    },
  };
}

double _top(WidgetTester tester, Type part) =>
    tester.getTopLeft(find.byType(part, skipOffstage: false)).dy;

Future<void> _down(Couch couch, String start) async {
  for (var i = 0; i < 9 && !couch.focused.startsWith(start); i++) {
    await couch.press(Remote.arrowDown);
  }
  expect(couch.focused, startsWith(start));
}

Future<void> _set(
  WidgetTester tester,
  void Function(ReadingSettings settings) change,
) async {
  StyleScope.of(tester.element(find.byType(CouchWays)))!.change(change);
  await tester.pump();
}

LibrarySession _session(WidgetTester tester) =>
    tester.widget<CouchWays>(find.byType(CouchWays)).session;

Future<void> _testable(
  WidgetTester tester,
  Couch couch, {
  required bool tests,
}) async {
  final session = _session(tester)
    ..testRounds = SampleRounds(found: tests ? sampleRound() : null)
    ..readingSpot.value = null;
  session.refresh();
  await couch.settle(30);
}

List<String> _choices(WidgetTester tester) => [
  for (final button in tester.widgetList<CouchButton>(
    find.descendant(
      of: find.byType(CouchWays),
      matching: find.byType(CouchButton),
    ),
  ))
    button.name,
];

void main() {
  testWidgets('Home shows the last lines, one quote and the week', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _down(couch, 'Where You Stopped');
      expect(find.text(_lines), findsOneWidget);
      expect(find.text('Salt Roads · Chapter 4'), findsOneWidget);
      expect(couch.lit, hasLength(1));

      await _down(couch, '“$_quote”');
      expect(couch.lit, hasLength(1));

      await _down(couch, '2 h 24 min');
      expect(couch.lit, hasLength(1));
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchActivity), findsOneWidget);
      await couch.back();
      expect(couch.focused, startsWith('2 h 24 min'));
      expect(tester.takeException(), isNull);
    }, replies: _replies());
  });

  testWidgets('Where You Stopped says the name of the chapter', (tester) async {
    await Couch.app(tester, (couch) async {
      await _down(couch, 'Where You Stopped');
      expect(
        find.text('Salt Roads · Chapter 4, The Oiled Gate'),
        findsOneWidget,
      );
    }, replies: _replies(title: 'The Oiled Gate'));
  });

  testWidgets('a chapter without a number is told by its name alone', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _down(couch, 'Where You Stopped');
      expect(find.text('Salt Roads · Interlude'), findsOneWidget);
    }, replies: _replies(chapter: 0, title: 'Interlude'));
  });

  testWidgets('the last words of a chapter are told with that chapter', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _down(couch, 'Where You Stopped');
      expect(find.text(_lines), findsOneWidget);
      expect(find.text('Salt Roads · End of Chapter 3'), findsOneWidget);
      expect(find.textContaining('Chapter 4'), findsNothing);
    }, replies: _replies(chapter: 3, offset: 0));
  });

  testWidgets('words before the first chapter name none', (tester) async {
    await Couch.app(tester, (couch) async {
      await _down(couch, 'Where You Stopped');
      expect(find.text('Salt Roads'), findsWidgets);
      expect(find.textContaining('Salt Roads ·'), findsNothing);
    }, replies: _replies(chapter: 0));
  });

  testWidgets('Home leaves out what there is nothing to say about', (
    tester,
  ) async {
    await Couch.app(
      tester,
      (couch) async {
        expect(find.text('Where You Stopped'), findsNothing);
        expect(find.byType(MarkedQuote, skipOffstage: false), findsNothing);
        expect(find.text('Your Week', skipOffstage: false), findsNothing);
      },
      replies: _replies(
        lines: null,
        marked: false,
        minutes: const [0, 0, 0, 0, 0, 0, 0],
      ),
    );
  });

  testWidgets('a book not started has no place to show', (tester) async {
    await Couch.app(tester, (couch) async {
      expect(find.byType(StoppedHere, skipOffstage: false), findsNothing);
    }, replies: _replies(percent: 0));
  });

  testWidgets('the last lines are read again after reading on', (tester) async {
    final replies = _replies();
    var asked = 0;
    await Couch.app(
      tester,
      (couch) async {
        expect(find.text(_lines, skipOffstage: false), findsOneWidget);
        final home = tester.widget<StoppedHere>(
          find.byType(StoppedHere, skipOffstage: false),
        );
        home.session.readingSpot.value = ReadingSpot(
          home.book,
          ReadingWay.page,
          4,
          43,
          left: (href: 'c4', offset: 1300),
        );
        await couch.settle(30);
        expect(find.text(_lines, skipOffstage: false), findsNothing);
        expect(find.text('She let go.', skipOffstage: false), findsOneWidget);
      },
      replies: {
        ...replies,
        'display/books/1/catch-up': (http.BaseRequest _) => jsonReply(
          (asked++ == 0
                  ? replies
                  : _replies(lines: 'She let go.'))['display/books/1/catch-up']!
              as Json,
        ),
      },
    );
  });

  for (final (evening, replies, tests, names) in [
    ('an ordinary evening', _replies(), true, <String>[]),
    ('some days away', _replies(daysAway: 5), true, ['Catch me up']),
    ('a finished chapter', _replies(offset: 0), true, ['Test me']),
    ('a chapter without questions', _replies(offset: 0), false, <String>[]),
    (
      'days away with notes',
      _replies(daysAway: 5, notes: true),
      true,
      ['Catch me up', 'Notes'],
    ),
  ]) {
    testWidgets('Home offers the right choices after $evening', (tester) async {
      await Couch.app(tester, (couch) async {
        await _testable(tester, couch, tests: tests);
        expect(_choices(tester), [
          'Listen',
          'Focus',
          ...names,
          'About this book',
          'More',
        ]);
        expect(couch.focused, startsWith('Listen'));
        for (final name in names) {
          await couch.along(Remote.arrowRight, name, most: 5);
        }
        expect(tester.takeException(), isNull);
      }, replies: replies);
    });
  }

  testWidgets('Test me stays lit when the server is gone after a round', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _testable(tester, couch, tests: true);
      final rounds = _session(tester).testRounds! as SampleRounds;
      await couch.along(Remote.arrowRight, 'Test me', most: 3);
      await couch.press(Remote.select);
      await couch.settle();
      rounds.reached = false;
      final asked = rounds.asked;
      await couch.back();
      expect(rounds.asked, asked + 1);
      expect(couch.focused, 'Test me');
      rounds.reached = true;
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchTestPage), findsOneWidget);
    }, replies: _replies(offset: 0));
  });

  testWidgets('Test me and Notes open and Back returns to them', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _testable(tester, couch, tests: true);
      await couch.along(Remote.arrowRight, 'Test me', most: 3);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchTestPage), findsOneWidget);
      await couch.back();
      expect(couch.focused, 'Test me');
      await couch.press(Remote.arrowRight);
      expect(couch.focused, 'Notes');
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchBookNotes), findsOneWidget);
      await couch.back();
      expect(couch.focused, 'Notes');
    }, replies: _replies(offset: 0, notes: true));
  });

  testWidgets('the notebook still shows every highlight after Home asked', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.settle();
      await couch.menu('Notebook');
      await couch.press(Remote.arrowDown);
      expect(couch.focused, startsWith('Everything'));
    });
  });

  testWidgets('Home follows a voice that reads on behind it', (tester) async {
    var asked = 0;
    await Couch.app(
      tester,
      (couch) async {
        final waiting = _session(tester).waiting!;
        Future<void> saved(int times) async {
          waiting.arrived.value = (book: '1', times: times);
          await couch.settle(10);
        }

        await couch.settle();
        final before = asked;
        await saved(1);
        expect(asked, before + 1);
        await couch.along(Remote.arrowRight, 'About this book', most: 4);
        await couch.press(Remote.select);
        await couch.settle();
        final covered = asked;
        await saved(2);
        expect(asked, covered);
      },
      replies: {
        ..._replies(),
        'display/books/1/catch-up': (http.BaseRequest _) {
          asked++;
          return jsonReply(_replies()['display/books/1/catch-up']! as Json);
        },
      },
    );
  });

  testWidgets('a started book without a known time says Continue', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.settle();
      final line = tester.widget<HereLine>(
        find
            .descendant(
              of: find.byType(ReadingLane),
              matching: find.byType(HereLine),
            )
            .first,
      );
      expect(line.here?.time, isNull);
      expect(find.text('Continue'), findsWidgets);
    }, replies: _replies());
  });

  testWidgets('focus moves beside a choice that is gone', (tester) async {
    var away = 5;
    await Couch.app(
      tester,
      (couch) async {
        await couch.along(Remote.arrowRight, 'Catch me up', most: 3);
        away = 0;
        await _testable(tester, couch, tests: false);
        expect(_choices(tester), isNot(contains('Catch me up')));
        expect(couch.lit, ['Focus']);
      },
      replies: {
        ..._replies(),
        'display/books/1/catch-up': (http.BaseRequest _) => jsonReply(
          _replies(daysAway: away)['display/books/1/catch-up']! as Json,
        ),
      },
    );
  });

  testWidgets('the cards hold larger text and Spanish', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        await _set(tester, (settings) => settings.setLanguage('es'));
        await couch.settle();
        final more = find.widgetWithIcon(CouchButton, Icons.more_horiz);
        expect(tester.getTopRight(more).dx, lessThan(1250 / 2));
        await _down(couch, 'Donde te quedaste');
        await _down(couch, '“$_quote”');
        await couch.press(Remote.arrowDown, 6);
        expect(find.text('Tu semana'), findsOneWidget);
        expect(tester.takeException(), isNull);
      },
      replies: _replies(
        daysAway: 5,
        notes: true,
        lines: List.filled(6, _lines).join(' '),
      ),
      textScale: 1.5,
    );
  });

  testWidgets('the quote and the week follow the rows of the phone', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final recent = find.text('Recently Added', skipOffstage: false);
      expect(_top(tester, StoppedHere), lessThan(_top(tester, MarkedQuote)));
      expect(_top(tester, MarkedQuote), lessThan(tester.getTopLeft(recent).dy));
      expect(tester.getTopLeft(recent).dy, lessThan(_top(tester, YourWeek)));

      await _set(
        tester,
        (settings) => settings.setHomeRows(settings.homeRows.first('recent')),
      );
      await couch.settle();
      expect(tester.getTopLeft(recent).dy, lessThan(_top(tester, MarkedQuote)));
    }, replies: _replies());
  });
}
