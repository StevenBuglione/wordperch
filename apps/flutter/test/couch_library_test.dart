import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/book_actions.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/missed_shelf.dart';
import 'package:wordperch_playground/reader/front/couch/search.dart';
import 'package:wordperch_playground/reader/front/couch/shelf_page.dart';
import 'package:wordperch_playground/reader/front/couch/shelved_grid.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/workspace_control.dart';
import 'package:wordperch_playground/ui/couch/side_list.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

http.Response? _display(FrontServer server, http.BaseRequest asked) =>
    server.call(
      http.Request(
        asked.method,
        Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
      ),
    );

Future<void> _library(
  WidgetTester tester,
  Future<void> Function(Couch couch) body, {
  FrontServer? server,
  http.Response? Function(http.BaseRequest asked)? replies,
  Map<String, String> settings = const {},
  double textScale = 1,
}) => Couch.app(
  tester,
  textScale: textScale,
  replies: {
    '*': ?replies,
    if (server != null)
      '*': (http.BaseRequest asked) => _display(server, asked),
  },
  settings: settings,
  (couch) async {
    await couch.back();
    await couch.along(Remote.arrowDown, 'Library');
    await couch.press(Remote.select);
    await couch.settle();
    expect(find.byType(CouchLibrary), findsOneWidget);
    expect(couch.lit, ['Recently Added']);
    await body(couch);
  },
);

Future<void> _toBooks(Couch couch) async {
  await couch.press(Remote.arrowRight);
  expect(couch.focused, startsWith('Tide '));
}

FrontServer _wide() => FrontServer(
  FrontServer.shelf(60),
  series: ['The Harbour', 'Winter Roads'],
  authors: [
    for (final letter in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.characters)
      '${letter}arden',
  ],
);

void main() {
  testWidgets('every part of Library fits at the largest text', (tester) async {
    await _library(tester, textScale: 1.5, (couch) async {
      for (final part in ['Recently Added', 'Series', 'Authors']) {
        await couch.along(Remote.arrowDown, part);
        await couch.press(Remote.arrowRight);
        expect(couch.lit, hasLength(1));
        await couch.press(Remote.arrowDown, 2);
        expect(couch.lit, hasLength(1));
        await couch.back();
        await couch.press(Remote.arrowRight);
        for (var i = 0; i < 6 && couch.focused != part; i++) {
          await couch.press(Remote.arrowLeft);
        }
        expect(couch.lit, [part]);
      }
    });
  });

  testWidgets('the list changes the books after a short rest', (tester) async {
    final server = _wide();
    await _library(tester, server: server, (couch) async {
      expect(find.byType(FeedShelf), findsOneWidget);
      for (var i = 0; i < 8 && couch.focused != 'Series'; i++) {
        await tester.sendKeyEvent(Remote.arrowDown, platform: 'android');
        await tester.pump(const Duration(milliseconds: 40));
      }
      expect(couch.lit, ['Series']);
      expect(find.byType(FeedShelf), findsOneWidget);
      await tester.pump(CouchSideList.rests);
      await couch.settle(2);
      expect(find.byType(GroupShelf), findsOneWidget);
      expect(couch.lit, ['Series']);
      await couch.press(Remote.arrowRight);
      expect(couch.focused, startsWith('The Harbour'));
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['Series']);
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['Library']);
      await couch.press(Remote.arrowRight);
      expect(couch.lit, ['Series']);
    });
  });

  testWidgets('OK and Right show the list’s choice at once', (tester) async {
    await _library(tester, server: _wide(), (couch) async {
      await couch.along(Remote.arrowDown, 'Series');
      await tester.sendKeyEvent(Remote.select, platform: 'android');
      await tester.pump();
      expect(find.byType(GroupShelf), findsOneWidget);
      expect(couch.lit, ['Series']);
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.arrowRight);
      expect(couch.focused, startsWith('Tide '));
    });
  });

  testWidgets('Left comes back only from the first column', (tester) async {
    await _library(tester, server: _wide(), (couch) async {
      await _toBooks(couch);
      final first = couch.focused;
      await couch.press(Remote.arrowRight, 8);
      final last = couch.focused;
      expect(last, isNot(first));
      await couch.press(Remote.arrowDown);
      await couch.press(Remote.arrowLeft, 5);
      expect(couch.focused, startsWith('Tide '));
      final second = couch.focused;
      await couch.press(Remote.arrowLeft);
      expect(couch.lit, ['Recently Added']);
      await couch.press(Remote.arrowRight);
      expect(couch.lit, [second]);
    });
  });

  testWidgets('a held book opens its menu, and Back returns to the book', (
    tester,
  ) async {
    await _library(tester, server: FrontServer(FrontServer.shelf(60)), (
      couch,
    ) async {
      await _toBooks(couch);
      await couch.press(Remote.arrowRight, 2);
      final book = couch.focused;
      await couch.holdOk();
      expect(find.byType(BookActions), findsOneWidget);
      expect(couch.lit, hasLength(1));
      expect(couch.focused, isNot(book));
      await couch.press(Remote.arrowDown);
      expect(couch.lit, hasLength(1));
      await couch.back();
      expect(find.byType(BookActions), findsNothing);
      expect(couch.lit, [book]);
    });
  });

  testWidgets('holding is mentioned until it has been used', (tester) async {
    await _library(tester, server: FrontServer(FrontServer.shelf(60)), (
      couch,
    ) async {
      final line = find.text('Hold OK for more');
      await _toBooks(couch);
      await couch.settle();
      expect(line, findsOneWidget);
      await couch.holdOk();
      await couch.back();
      await couch.press(Remote.arrowRight);
      await couch.settle();
      expect(line, findsNothing);
    });
  });

  http.Response? broken(
    FrontServer server,
    http.BaseRequest asked,
    Set<String> parts,
    int status,
  ) {
    final path = asked.url.path.split('/display/').last;
    final finished = asked.url.queryParameters['status'] == 'finished';
    final part = path == 'books' && finished ? 'finished' : path;
    return parts.contains(part)
        ? http.Response(jsonEncode({'code': 'unavailable'}), status)
        : _display(server, asked);
  }

  testWidgets('what could not be loaded says so and loads on asking', (
    tester,
  ) async {
    final server = _wide();
    var parts = {'finished', 'me/shelves', 'authors'};
    await _library(
      tester,
      replies: (asked) => broken(server, asked, parts, 503),
      (couch) async {
        for (final part in ['Authors', 'Collections', 'Finished']) {
          await couch.along(Remote.arrowDown, part);
          await couch.settle();
          expect(couch.lit, [part]);
          expect(find.byType(MissedShelf), findsOneWidget);
          await couch.press(Remote.arrowRight);
          expect(couch.lit, ['Try again']);
          await couch.press(Remote.arrowLeft);
          expect(couch.lit, [part]);
        }
        parts = {'me/shelves'};
        await couch.press(Remote.arrowRight);
        await couch.press(Remote.select);
        await couch.settle();
        expect(couch.lit, ['Finished']);
        expect(find.byType(MissedShelf), findsNothing);
        await couch.press(Remote.arrowRight);
        expect(couch.focused, startsWith('Tide '));
      },
    );
  });

  testWidgets('what is not there is left out of the list', (tester) async {
    final server = FrontServer([
      for (var i = 1; i < 10; i++) FrontServer.book(i),
    ]);
    await _library(
      tester,
      replies: (asked) => broken(server, asked, {'me/lists'}, 404),
      (couch) async {
        expect(find.text('Finished'), findsNothing);
        expect(find.text('Collections'), findsNothing);
        expect(find.text('Authors'), findsOneWidget);
      },
    );
  });

  testWidgets('a refresh that fails keeps what was there', (tester) async {
    final server = _wide();
    var parts = <String>{};
    await _library(
      tester,
      replies: (asked) => broken(server, asked, parts, 503),
      (couch) async {
        parts = {'authors', 'finished'};
        final state = tester.state(find.byType(CouchLibrary));
        (state.widget as CouchLibrary).session.refresh();
        await couch.settle();
        await couch.along(Remote.arrowDown, 'Authors');
        await couch.settle();
        expect(find.byType(MissedShelf), findsNothing);
        await couch.press(Remote.arrowRight);
        expect(couch.focused, startsWith('Aarden'));
      },
    );
  });

  testWidgets('6,000 books are walked without losing focus', (tester) async {
    await _library(tester, server: FrontServer(FrontServer.shelf(6000)), (
      couch,
    ) async {
      await _toBooks(couch);
      for (var i = 0; i < 60; i++) {
        await couch.press(Remote.pageDown);
        expect(couch.lit, hasLength(1));
        expect(couch.place.top, greaterThanOrEqualTo(0));
        expect(couch.place.bottom, lessThanOrEqualTo(1080));
      }
      await couch.hold(Remote.arrowDown, 200);
      await couch.settle();
      expect(couch.lit, hasLength(1));
      final far = couch.focused;
      await couch.press(Remote.select);
      await couch.settle();
      await couch.back();
      expect(couch.lit, [far]);
      await couch.back();
      expect(couch.lit, ['Library']);
    });
  });

  testWidgets('Play goes on with the current book from Library', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      await couch.press(Remote.arrowDown, 2);
      await couch.press(Remote.mediaPlayPause);
      await couch.settle();
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  testWidgets('a collection opens its books and Back returns to it', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(9));
    http.Response? answer(http.BaseRequest asked) {
      final path = asked.url.path.split('/display/').last;
      final shelf = {
        'id': 'winter',
        'name': 'Winter reading',
        'kind': 'collection',
        'mine': true,
        'books': 9,
      };
      final reply = switch (path) {
        'me/shelves' => {
          'mine': [shelf],
          'shared': <Object>[],
        },
        'me/shelves/winter' => shelf,
        'me/shelves/winter/books' => {
          'books': server.books,
          'total': 9,
          'counts': <String, int>{},
        },
        _ => null,
      };
      return reply == null
          ? _display(server, asked)
          : http.Response(
              jsonEncode(reply),
              200,
              headers: {'content-type': 'application/json'},
            );
    }

    await _library(tester, replies: answer, (couch) async {
      await couch.along(Remote.arrowDown, 'Collections');
      await couch.press(Remote.arrowRight);
      final shelf = couch.focused;
      expect(shelf, startsWith('Winter reading'));
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchShelfPage), findsOneWidget);
      expect(couch.focused, startsWith('Tide 1'));
      await couch.press(Remote.arrowDown);
      expect(couch.focused, startsWith('Tide '));
      await couch.back();
      expect(couch.lit, [shelf]);
    });
  });

  testWidgets('the account menu is one row per press', (tester) async {
    await _library(tester, (couch) async {
      await couch.back();
      await couch.press(Remote.arrowUp, 8);
      await couch.press(Remote.select);
      await couch.settle();
      expect(couch.focused, 'Reading activity');
      await couch.press(Remote.arrowDown);
      expect(couch.focused, 'What’s new');
      await couch.press(Remote.arrowDown);
      expect(couch.focused, 'Settings');
      await couch.press(Remote.arrowRight);
      expect(couch.lit, ['Settings']);
      await couch.press(Remote.arrowDown);
      expect(couch.focused, 'Disconnect TV');
    });
  });

  testWidgets('Back from each account page returns to its row', (tester) async {
    await _library(tester, (couch) async {
      await couch.menu('Account');
      for (final row in [
        'Reading activity',
        'What’s new',
        'Settings',
        'Disconnect TV',
      ]) {
        await couch.along(Remote.arrowDown, row, most: 4);
        await couch.press(Remote.select);
        await couch.settle();
        expect(couch.lit, isNot([row]));
        await couch.back();
        await couch.settle();
        expect(couch.lit, [row]);
      }
      await couch.back();
      expect(find.text('Disconnect TV'), findsNothing);
      expect(couch.lit, hasLength(1));
    });
  });

  testWidgets('Search takes words from outside and shows what it found', (
    tester,
  ) async {
    await _library(tester, (couch) async {
      final home = tester
          .elementList(find.byWidgetPredicate((widget) => true))
          .whereType<StatefulElement>()
          .map((element) => element.state)
          .whereType<WorkspaceControl>()
          .single;
      home.searchFor('river');
      await couch.settle(20);
      expect(find.byType(CouchSearch), findsOneWidget);
      expect(couch.lit, hasLength(1));
      await couch.press(Remote.arrowRight, 6);
      expect(couch.lit, hasLength(1));
      await couch.back();
      expect(couch.lit, hasLength(1));
    });
  });
}
