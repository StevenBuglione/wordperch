import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/authors_list.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/library_grid.dart';
import 'package:wordperch_playground/reader/watch/phone_cards.dart';
import 'package:wordperch_playground/reader/watch/wide_films.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';

import 'support/arriving_films.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

String? _focused() => primaryFocus?.context
    ?.findAncestorWidgetOfExactType<CoverPress>()
    ?.book
    .title;

Future<void> _reach(WidgetTester tester, PhoneTour tour, String title) async {
  for (var i = 0; i < 80 && _focused() != title; i++) {
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tour.settle(2);
  }
  expect(_focused(), title);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, arriving) in const [
    (Size(1194, 834), 1),
    (Size(834, 1194), 1),
    (Size(1440, 900), 1),
    (Size(1194, 834), 12),
    (Size(1440, 900), 40),
  ]) {
    testWidgets(
      '$arriving books arriving at $window leave the keyboard on its cover',
      (tester) async {
        final server = FrontServer(FrontServer.shelf(50));
        await PhoneTour.run(
          tester,
          screen: window,
          replies: {'*': server.call},
          (tour) async {
            await tour.visit(['library']);
            await tour.settle(20);
            for (var i = 0; i < 60 && _focused() != 'Tide 9'; i++) {
              await tester.sendKeyEvent(LogicalKeyboardKey.tab);
              await tour.settle(2);
            }
            expect(_focused(), 'Tide 9');

            server.books = [
              for (var i = 0; i < arriving; i++)
                FrontServer.book(900 + i, title: 'Arrived $i'),
              ...server.books,
            ];
            tester
                .state<LibraryGridState>(find.byType(LibraryGrid))
                .source
                .refresh();
            await tour.settle(30);
            final grid = tester.state<LibraryGridState>(
              find.byType(LibraryGrid),
            );
            expect(grid.books.first.title, 'Arrived 0');
            expect(_focused(), 'Tide 9');

            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await tour.settle(20);
            expect(_focused(), 'Tide 10');
          },
        );
      },
    );
  }

  testWidgets('a book arriving on Home leaves the keyboard on its cover', (
    tester,
  ) async {
    Map<String, Object?> book(int id) => {
      ...FrontServer.book(id),
      'coverPath': '/x',
    };
    Map<String, Object?> home(List<int> ids) => {
      'featured': book(1),
      'reading': <Object>[],
      'books': [for (final id in ids) book(id)],
      'shelves': <Object>[],
    };
    final server = FrontServer(
      FrontServer.shelf(12),
      home: home([3, 4, 5, 6, 7]),
    );
    await PhoneTour.run(
      tester,
      screen: const Size(1194, 834),
      replies: {'*': server.call},
      (tour) async {
        await tour.settle(20);
        for (var i = 0; i < 60 && _focused() != 'Tide 5'; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tour.settle(2);
        }
        expect(_focused(), 'Tide 5');

        server.home = home([9, 3, 4, 5, 6, 7]);
        tour.session.refresh();
        await tour.settle(30);
        expect(find.bySemanticsLabel(RegExp('^Tide 9')), findsOneWidget);
        expect(_focused(), 'Tide 5');
      },
    );
  });

  for (final (window, status, name) in const [
    (Size(1194, 834), 'unread', 'wide'),
    (Size(1440, 900), 'unread', 'wide'),
    (Size(402, 874), 'unread', 'a phone'),
  ]) {
    testWidgets("a book arriving at its author's page on $name $window", (
      tester,
    ) async {
      final server = FrontServer([
        for (var id = 1; id < 10; id++) FrontServer.book(id, status: status),
      ]);
      await PhoneTour.run(tester, screen: window, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.visit(['library']);
        await tour.settle(20);
        final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
        showGroup(
          tester.element(find.byType(FrontLibrary)),
          shelf.session,
          shelf.open,
          GroupType.author,
          'Mae Linden',
        ).ignore();
        await tour.settle(40);
        await _reach(tester, tour, 'Tide 6');

        server.books = [
          FrontServer.book(900, title: 'Anchor'),
          ...server.books,
        ];
        shelf.session.refresh();
        await tour.settle(40);
        expect(find.bySemanticsLabel(RegExp('^Anchor')), findsWidgets);
        expect(_focused(), 'Tide 6');
      });
    });
  }

  for (final (scale, look) in const [(1.0, 'three'), (1.5, 'two')]) {
    testWidgets('a book arriving in the phone\'s Library, $look across', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(50));
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        textScale: scale,
        replies: {'*': server.call},
        (tour) async {
          await tour.allBooks();
          await tour.settle(20);
          await _reach(tester, tour, 'Tide 4');

          server.books = [
            FrontServer.book(900, title: 'Arrived 0'),
            ...server.books,
          ];
          tester
              .state<LibraryGridState>(find.byType(LibraryGrid))
              .source
              .refresh();
          await tour.settle(30);
          expect(_focused(), 'Tide 4');
        },
      );
    });
  }

  testWidgets('a film arriving leaves the keyboard on its poster', (
    tester,
  ) async {
    String? focused() => primaryFocus?.context
        ?.findAncestorWidgetOfExactType<PhonePoster>()
        ?.card
        .work;
    final films = ArrivingFilms();
    await PhoneTour.run(
      tester,
      screen: const Size(1194, 834),
      replies: {'*': films.answer},
      (tour) async {
        await tour.visit(['library']);
        await tour.settle(20);
        await tour.tap('Films');
        await tour.settle(20);
        for (var i = 0; i < 60 && focused() != 'reel7'; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tour.settle(2);
        }
        expect(focused(), 'reel7');

        films.works.insert(0, 'reel99');
        await tester
            .widget<WideFilms>(find.byType(WideFilms))
            .session
            .films
            .lookAfresh();
        await tour.settle(20);
        expect(find.byType(PhonePoster), findsWidgets);
        expect(focused(), 'reel7');
      },
    );
  });

  testWidgets('an author arriving leaves the keyboard on its line', (
    tester,
  ) async {
    String? focused() =>
        primaryFocus?.context?.findAncestorWidgetOfExactType<ListLine>()?.name;
    final names = [for (var i = 11; i < 40; i++) 'Lee Writer $i'];
    final server = FrontServer(FrontServer.shelf(12), authors: names);
    await PhoneTour.run(
      tester,
      screen: const Size(1194, 834),
      replies: {'*': server.call},
      (tour) async {
        await tour.visit(['library']);
        await tour.settle(20);
        final session = tester
            .widget<FrontLibrary>(find.byType(FrontLibrary))
            .session;
        await tour.tap('Authors');
        await tour.settle(20);
        for (var i = 0; i < 60 && focused() != 'Lee Writer 14'; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tour.settle(2);
        }
        expect(focused(), 'Lee Writer 14');

        names.insert(0, 'Ann Arrival');
        session.refresh();
        await tour.settle(30);
        expect(find.text('Ann Arrival'), findsWidgets);
        expect(focused(), 'Lee Writer 14');
      },
    );
  });

  for (final screen in const [
    Size(402, 874),
    Size(956, 440),
    Size(1060, 480),
  ]) {
    for (final first in ['Ann Arrival', 'Lee Arrival']) {
      testWidgets('$first arriving leaves the keyboard on its line at '
          '${screen.width}', (tester) async {
        String? focused() => primaryFocus?.context
            ?.findAncestorWidgetOfExactType<WriterRow>()
            ?.author
            .name;
        final names = [for (var i = 11; i < 60; i++) 'Lee Writer $i'];
        final server = FrontServer(FrontServer.shelf(12), authors: names);
        await PhoneTour.run(
          tester,
          screen: screen,
          replies: {'*': server.call},
          (tour) async {
            await tour.visit(['library']);
            await tour.settle(20);
            final session = tester
                .widget<FrontLibrary>(find.byType(FrontLibrary))
                .session;
            await tour.tap('Authors');
            await tour.settle(20);
            for (var i = 0; i < 160 && focused() != 'Lee Writer 24'; i++) {
              await tester.sendKeyEvent(LogicalKeyboardKey.tab);
              await tour.settle(2);
            }
            expect(focused(), 'Lee Writer 24');

            await tour.settle(10);
            names.insert(0, first);
            session.refresh();
            await tour.settle(30);
            expect(focused(), 'Lee Writer 24');
            final place = tester.getRect(
              find.byWidget(primaryFocus!.context!.widget),
            );
            expect(place.top, greaterThan(0));
            expect(place.bottom, lessThan(screen.height));
          },
        );
      });
    }
  }
}
