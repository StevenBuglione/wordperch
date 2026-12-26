import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _north = {
  'arriving': 'slow',
  'arrivingFrom': ['North'],
};

final _tide = {...FrontServer.book(1), 'coverPath': '/x'};
final _found = {
  'featured': _tide,
  'reading': [_tide],
  'books': [_tide],
  'shelves': <Object>[],
};

Future<void> _open(
  WidgetTester tester,
  FrontServer server,
  String tab,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': server.call},
  (tour) async {
    await tour.tap(tab);
    await body(tour);
  },
);

Future<void> _later(WidgetTester tester, PhoneTour tour, int seconds) async {
  await tester.pump(Duration(seconds: seconds));
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final tab in ['Library', 'Search']) {
    testWidgets('$tab says an only library is slow, then fills by itself', (
      tester,
    ) async {
      final server = FrontServer(const [])..late = const {'arriving': 'slow'};
      await _open(tester, server, tab, (tour) async {
        expect(
          find.text('Your library is slow to answer').hitTestable(),
          findsOneWidget,
        );
        expect(find.text('No books yet'), findsNothing);
        server
          ..late = const {}
          ..books = FrontServer.shelf(4);
        await _later(tester, tour, 11);
        expect(find.text('Your library is slow to answer'), findsNothing);
        expect(find.text('Tide 3').hitTestable(), findsWidgets);
      });
    });

    testWidgets('$tab shows the other books and names the slow library', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(3))..late = _north;
      await _open(tester, server, tab, (tour) async {
        expect(
          find.text('North is slow to answer').hitTestable(),
          findsOneWidget,
        );
        expect(find.text('Tide 3').hitTestable(), findsWidgets);
        server
          ..late = const {}
          ..books = FrontServer.shelf(5);
        await _later(tester, tour, 11);
        expect(find.text('North is slow to answer'), findsNothing);
        expect(find.text('Tide 5', skipOffstage: false), findsWidgets);
      });
    });

    testWidgets('$tab says a library that refuses to answer is slow', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(4))
        ..refusal = 'upstream_unavailable';
      await _open(tester, server, tab, (tour) async {
        expect(
          find.text('Your library is slow to answer').hitTestable(),
          findsOneWidget,
        );
        server.refusal = null;
        await _later(tester, tour, 11);
        expect(find.text('Tide 3').hitTestable(), findsWidgets);
      });
    });
  }

  testWidgets('Home says an only library is slow, then fills by itself', (
    tester,
  ) async {
    final server = FrontServer(
      const [],
      home: const {'arriving': 'slow', 'featured': null, 'shelves': <Object>[]},
    );
    await _open(tester, server, 'Home', (tour) async {
      expect(
        find.text('Your library is slow to answer').hitTestable(),
        findsOneWidget,
      );
      expect(find.text('No books yet'), findsNothing);
      server.home = _found;
      await _later(tester, tour, 11);
      expect(find.text('Your library is slow to answer'), findsNothing);
      expect(find.text('Tide 1').hitTestable(), findsWidgets);
    });
  });

  testWidgets('Home names the slow library above the other books', (
    tester,
  ) async {
    final server = FrontServer(const [], home: {..._found, ..._north});
    await _open(tester, server, 'Home', (tour) async {
      expect(
        find.text('North is slow to answer').hitTestable(),
        findsOneWidget,
      );
      expect(find.text('Tide 1').hitTestable(), findsWidgets);
      server.home = _found;
      await _later(tester, tour, 11);
      expect(find.text('North is slow to answer'), findsNothing);
    });
  });

  testWidgets('a library silent for a while is said not to answer', (
    tester,
  ) async {
    final server = FrontServer(
      const [],
      home: {..._found, ..._north, 'silentForAWhile': true},
    );
    await _open(tester, server, 'Home', (tour) async {
      expect(find.text('North isn’t answering').hitTestable(), findsOneWidget);
      expect(find.text('North is slow to answer'), findsNothing);
      expect(find.text('Tide 1').hitTestable(), findsWidgets);
    });
  });

  testWidgets('Library and Search say they are loading after two seconds', (
    tester,
  ) async {
    for (final tab in ['Library', 'Search']) {
      final waiting = Completer<http.Response>();
      final server = FrontServer(FrontServer.shelf(4));
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        replies: {'books': () => waiting.future, '*': server.call},
        (tour) async {
          await tour.tap(tab);
          await _later(tester, tour, 2);
          expect(
            find.text('Loading your books').hitTestable(),
            findsOneWidget,
            reason: tab,
          );
          waiting.complete(
            server.call(http.Request('GET', Uri.parse('/api/v2/books')))!,
          );
          await tour.settle();
          expect(find.text('Loading your books'), findsNothing, reason: tab);
          expect(find.text('Tide 3').hitTestable(), findsWidgets, reason: tab);
        },
      );
    }
  });

  testWidgets('books already shown stay when their library goes silent', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(5))
      ..late = const {
        'arriving': 'loading',
        'arrivingFrom': ['North'],
      };
    await _open(tester, server, 'Library', (tour) async {
      expect(find.text('Loading books from North'), findsOneWidget);
      server
        ..late = _north
        ..books = FrontServer.shelf(3);
      await _later(tester, tour, 11);
      expect(find.text('North is slow to answer'), findsOneWidget);
      expect(find.text('Tide 5', skipOffstage: false), findsWidgets);
    });
  });

  testWidgets('a look while a library is silent asks for one page', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(12))..late = _north;
    await _open(tester, server, 'Library', (tour) async {
      expect(find.bySemanticsLabel('Reading, 1 book'), findsOneWidget);
      server.asked.clear();
      await _later(tester, tour, 2);
      expect(server.asked.where((path) => path == 'books'), hasLength(1));
      expect(server.asked, isNot(contains('series')));
    });
  });

  testWidgets('the slow message fits the largest text', (tester) async {
    for (final books in [0, 4]) {
      final server = FrontServer(FrontServer.shelf(books).take(books).toList())
        ..late = _north;
      await _open(tester, server, 'Library', textScale: 53 / 17, (tour) async {
        expect(find.text('North is slow to answer'), findsOneWidget);
        expect(tester.takeException(), isNull);
      });
    }
  });
}
