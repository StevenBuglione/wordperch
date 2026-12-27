import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/front/couch/covers.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'support/phone_tour.dart';

const _sizes = [
  ('a phone', Size(402, 874)),
  ('an iPad', Size(834, 1194)),
  ('a wide window', Size(1440, 900)),
];

Json _saved({bool off = false, String? pinned}) => {
  'ai': false,
  'aiAvailable': false,
  'pinned': pinned,
  'holidays': true,
  'themes': [
    {'id': 'winter', 'title': 'Winter', 'window': '', 'off': off},
  ],
  'dates': [
    {
      'id': 'date-0000abcd',
      'title': 'Mystery club',
      'starts': '2026-10-24',
      'ends': '2026-10-26',
      'words': ['mystery'],
      'yearly': false,
      'off': false,
    },
  ],
};

class _Server {
  _Server(this.home);
  Json home;
  final sent = <(String, String, Object?)>[];

  http.Response reply(http.BaseRequest request) {
    final path = request.url.path.split('/v2/').last;
    if (request.method != 'GET') {
      final body = (request as http.Request).body;
      sent.add((request.method, path, body.isEmpty ? null : jsonDecode(body)));
    }
    return http.Response(
      jsonEncode(home),
      200,
      headers: {'content-type': 'application/json; charset=utf-8'},
    );
  }

  Map<String, Object> get replies => {
    for (final path in const [
      'admin/home',
      'admin/home/dates',
      'admin/home/dates/date-0000abcd',
    ])
      path: reply,
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen) in _sizes) {
    testWidgets('a day is added, changed and removed on $name', (tester) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        await tour.visit(['admin', 'special-days']);
        expect(find.text('Ada’s birthday'), findsOneWidget);
        expect(find.text('May 4'), findsOneWidget);
        await tour.tap('Add a day');
        await tester.enterText(find.byType(TextField).last, 'Reading week');
        await tour.settle(2);
        await tour.tap('Every year');
        await tour.tap('Add');
        expect(find.text('New day'), findsNothing);
        expect(find.text('Reading week'), findsOneWidget);
        await tour.tap('Reading week');
        expect(find.text('Change this day'), findsOneWidget);
        await tester.enterText(find.byType(TextField).last, 'Quiet week');
        await tour.settle(2);
        await tour.tap('Save');
        expect(find.text('Reading week'), findsNothing);
        await tour.tap('Quiet week');
        await tour.tap('Remove');
        expect(find.text('Remove Quiet week?'), findsOneWidget);
        await tour.tap('Remove');
        await tour.settle();
        expect(find.text('Quiet week'), findsNothing);
        expect(find.text('Book club'), findsOneWidget);
      });
    });
  }

  testWidgets('a changed day keeps its length and says nothing about words', (
    tester,
  ) async {
    final server = _Server(_saved());
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: server.replies,
      (tour) async {
        await tour.visit(['admin', 'home']);
        await tour.tap('Mystery club');
        await tour.tap('Every year');
        await tour.tap('Save');
        final (method, path, body) = server.sent.single;
        expect('$method $path', 'PUT admin/home/dates/date-0000abcd');
        expect(body, {
          'title': 'Mystery club',
          'starts': '2026-10-24',
          'ends': '2026-10-26',
          'yearly': true,
        });
      },
    );
  });

  testWidgets('holidays are one switch', (tester) async {
    final server = _Server(_saved());
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: server.replies,
      (tour) async {
        await tour.visit(['admin', 'special-days']);
        expect(find.byType(PhoneSwitch), findsOneWidget);
        await tour.tap('Show holidays');
        expect(server.sent.single.$3, {'holidays': false});
      },
    );
  });

  testWidgets('a server from before says it needs an update', (tester) async {
    final server = _Server(_saved()..remove('holidays'));
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: server.replies,
      (tour) async {
        await tour.visit(['admin', 'special-days']);
        expect(
          find.text('Update your server to add days of your own.'),
          findsOneWidget,
        );
        expect(find.text('Add a day'), findsNothing);
        expect(find.text('Every year'), findsNothing);
        expect(server.sent, isEmpty);
      },
    );
  });

  testWidgets('the usual Home also turns on what was turned off', (
    tester,
  ) async {
    final server = _Server(_saved(off: true));
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: server.replies,
      (tour) async {
        await tour.visit(['admin', 'advanced']);
        await tour.tap('Go back to the usual Home');
        expect(server.sent.map((s) => s.$3), [
          {'frozen': false, 'pin': ''},
          {'turnOn': 'winter'},
        ]);
      },
    );
  });

  for (final (name, screen) in [..._sizes, ('a TV', const Size(1920, 1080))]) {
    testWidgets('Home shows a saved day on $name', (tester) async {
      final books = StudioLibrary('catalogue').books.take(8).toList();
      final home = {
        'readerName': 'Lee',
        'canRead': true,
        'notes': <Json>[],
        'books': books,
        'upNext': <Json>[],
        'reading': <Json>[],
        'featured': books.first,
        'shelves': [
          {
            'id': 'season',
            'title': 'Mystery club',
            'why': 'Until October 26',
            'lead': true,
            'accent': 'ink',
            'theme': 'date-0000abcd',
            'books': books.skip(1).toList(),
          },
        ],
      };
      await PhoneTour.run(
        tester,
        screen: screen,
        tv: screen.width == 1920,
        replies: {'home': home, 'display/home': home},
        (tour) async {
          final row = find.text('Mystery club', skipOffstage: false);
          await tester.scrollUntilVisible(
            row.first,
            300,
            scrollable: find.byType(Scrollable).first,
            maxScrolls: 20,
          );
          expect(row, findsWidgets);
          if (screen.width == 1920) {
            expect(
              find.widgetWithText(
                BookLane,
                'Mystery club',
                skipOffstage: false,
              ),
              findsOneWidget,
            );
          }
        },
      );
    });
  }
}
