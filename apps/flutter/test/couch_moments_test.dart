import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/couch/activity.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/moments.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/studio/library.dart' show jsonReply;
import 'package:wordperch_playground/ui/couch/button.dart';

import 'support/couch.dart';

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
  int percent = 41,
  String? lines = _lines,
  bool marked = true,
  List<int> minutes = const [0, 38, 22, 0, 41, 16, 27],
}) {
  final book = _book(1, 'Salt Roads', percent: percent);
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
      'minutesRead': 90,
      'again': false,
      'place': {'href': 'c4', 'offset': 1200, 'chapter': 4},
      'state': 'none',
      'plain': {
        if (lines != null)
          'lastLines': {
            'quote': lines,
            'chapter': 4,
            'href': 'c4',
            'start': 1100,
            'end': 1200,
          },
        'highlights': <Object>[],
        'notes': <Object>[],
        'chapters': <Object>[],
      },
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

  testWidgets('the row of choices stays whole without an evening choice', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final names = tester
          .widgetList<CouchButton>(
            find.descendant(
              of: find.byType(CouchWays),
              matching: find.byType(CouchButton),
            ),
          )
          .map((button) => button.name);
      expect(names, ['Listen', 'Focus', 'About this book', 'More']);
    }, replies: _replies());
  });

  testWidgets('the cards hold larger text and Spanish', (tester) async {
    await Couch.app(
      tester,
      (couch) async {
        await _set(tester, (settings) => settings.setLanguage('es'));
        await couch.settle();
        await _down(couch, 'Donde te quedaste');
        await _down(couch, '“$_quote”');
        await couch.press(Remote.arrowDown, 6);
        expect(find.text('Tu semana'), findsOneWidget);
        expect(tester.takeException(), isNull);
      },
      replies: _replies(lines: List.filled(6, _lines).join(' ')),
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
