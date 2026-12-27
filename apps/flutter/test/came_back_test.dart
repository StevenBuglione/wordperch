import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/couch/search_field.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

http.Response? _paged(FrontServer server, http.BaseRequest asked) {
  final whole = server.call(asked);
  if (whole == null || !asked.url.path.endsWith('/books')) return whole;
  final from = int.parse(asked.url.queryParameters['cursor'] ?? '0');
  final json = jsonDecode(whole.body) as Map<String, Object?>;
  final books = json['books']! as List;
  final next = from + _onePage;
  return http.Response(
    jsonEncode({
      ...json,
      'books': books.skip(from).take(_onePage).toList(),
      if (next < books.length) 'nextCursor': '$next',
    }),
    200,
    headers: whole.headers,
  );
}

const _onePage = 30;

const _windows = {
  'phone': Size(402, 874),
  'tablet': Size(834, 1194),
  'desktop web': Size(1440, 900),
};

final _title = RegExp(r'^Tide \d+$');

Map<String, Rect> _books(WidgetTester tester) => {
  for (final name
      in find
          .byWidgetPredicate(
            (text) => text is Text && _title.hasMatch(text.data ?? ''),
          )
          .hitTestable()
          .evaluate())
    (name.widget as Text).data!: tester.getRect(find.byWidget(name.widget)),
};

Future<void> _deep(
  WidgetTester tester,
  PhoneTour tour,
  int pulls, {
  bool down = true,
}) async {
  final list = find
      .byWidgetPredicate(
        (view) => view is ScrollView && view.scrollDirection == Axis.vertical,
      )
      .hitTestable()
      .last;
  for (var i = 0; i < pulls; i++) {
    await tester.drag(list, Offset(0, down ? -600 : 600), warnIfMissed: false);
    await tour.settle(4);
  }
  await tour.settle();
}

Future<void> _visitAndReturn(
  WidgetTester tester,
  PhoneTour tour, {
  double above = 0,
}) async {
  final before = _books(tester);
  expect(before, isNotEmpty);
  final middle = tester.view.physicalSize.height / 2;
  final title = before.keys.reduce(
    (a, b) =>
        (before[a]!.center.dy - middle).abs() <=
            (before[b]!.center.dy - middle).abs()
        ? a
        : b,
  );
  await tester.tapAt(before[title]!.center - Offset(0, above));
  await tour.settle();
  expect(find.byType(BookDetails), findsOneWidget);
  expect(
    tester.widget<BookDetails>(find.byType(BookDetails)).book.title,
    title,
  );
  await tour.tap('Back');
  await tour.settle();
  expect(find.byType(BookDetails), findsNothing);
  expect(_books(tester), before);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: window) in _windows.entries) {
    testWidgets('a filtered shelf on a $name is where it was after a book', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(400));
      http.Response? paged(http.BaseRequest asked) => _paged(server, asked);
      await PhoneTour.run(tester, screen: window, replies: {'*': paged}, (
        tour,
      ) async {
        await tour.visit(['library']);
        await tour.tap('Unread');
        await tour.settle();
        final top = _books(tester);
        await _deep(tester, tour, 9);
        expect(_books(tester).keys, isNot(contains(top.keys.first)));
        await _visitAndReturn(tester, tour, above: 60);
        await _deep(tester, tour, 14, down: false);
        expect(_books(tester).keys, top.keys);
        expect(find.text('Unread').hitTestable(), findsWidgets);
      });
    });

    testWidgets('a search on a $name keeps its words and place after a book', (
      tester,
    ) async {
      final server = FrontServer(
        FrontServer.shelf(12),
        found: {
          'books': [for (var i = 3; i < 40; i++) FrontServer.book(i)],
        },
      );
      await PhoneTour.run(tester, screen: window, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.tap('Search');
        final field = find.byType(TextField).hitTestable();
        await tester.enterText(field, 'tide');
        await tour.settle();
        await _deep(tester, tour, 1);
        await _visitAndReturn(tester, tour);
        expect(tester.widget<TextField>(field).controller!.text, 'tide');
      });
    });

    testWidgets('a search on a $name that finds nothing says so', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(12));
      await PhoneTour.run(tester, screen: window, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.tap('Search');
        await tester.enterText(
          find.byType(TextField).hitTestable(),
          'nothing like it',
        );
        await tour.settle();
        expect(
          find.text('No matches for “nothing like it”').hitTestable(),
          findsOneWidget,
        );
      });
    });
  }

  http.Response? tv(FrontServer server, http.BaseRequest asked) => _paged(
    server,
    http.Request(
      asked.method,
      Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
    ),
  );

  Future<void> okAndBack(WidgetTester tester, Couch couch) async {
    final book = couch.focused, before = _books(tester);
    await couch.press(Remote.select);
    await couch.settle();
    expect(find.byType(BookDetails), findsOneWidget);
    await couch.back();
    await couch.settle();
    expect(find.byType(BookDetails), findsNothing);
    expect(couch.lit, [book]);
    expect(_books(tester), before);
  }

  testWidgets('Back on a TV returns to the book far down the shelf', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(400));
    await Couch.app(
      tester,
      replies: {'*': (http.BaseRequest r) => tv(server, r)},
      (couch) async {
        await couch.back();
        await couch.along(Remote.arrowDown, 'Library');
        await couch.press(Remote.select);
        await couch.settle();
        await couch.press(Remote.arrowRight, 2);
        await couch.press(Remote.arrowDown, 9);
        await couch.settle();
        await okAndBack(tester, couch);
      },
    );
  });

  testWidgets('Back on a TV returns to the book that was found', (
    tester,
  ) async {
    final server = FrontServer(
      FrontServer.shelf(12),
      found: {
        'books': [for (var i = 3; i < 40; i++) FrontServer.book(i)],
      },
    );
    await Couch.app(
      tester,
      replies: {'*': (http.BaseRequest r) => tv(server, r)},
      (couch) async {
        await couch.back();
        await couch.along(Remote.arrowUp, 'Search');
        await couch.press(Remote.select);
        await couch.settle();
        await couch.press(Remote.select);
        await couch.settle();
        await couch.press(Remote.arrowRight, 7);
        await couch.press(Remote.arrowDown);
        await couch.settle();
        expect(couch.focused, startsWith('Tide '));
        await okAndBack(tester, couch);
        expect(
          tester.widget<SearchField>(find.byType(SearchField)).input.text,
          'a',
        );
      },
    );
  });

  testWidgets('a search on a TV that finds nothing says so', (tester) async {
    final server = FrontServer(FrontServer.shelf(12));
    await Couch.app(
      tester,
      replies: {'*': (http.BaseRequest r) => tv(server, r)},
      (couch) async {
        await couch.back();
        await couch.along(Remote.arrowUp, 'Search');
        await couch.press(Remote.select);
        await couch.settle();
        await couch.press(Remote.select, 3);
        await couch.settle();
        expect(find.text('No matches for “aaa”'), findsOneWidget);
      },
    );
  });
}
