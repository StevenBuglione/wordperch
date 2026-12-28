import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/poster.dart';

import 'support/arriving_films.dart';
import 'support/couch.dart';
import 'support/front_library.dart';

http.Response? _display(FrontServer server, http.BaseRequest asked) =>
    server.call(
      http.Request(
        asked.method,
        Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
      ),
    );

void main() {
  for (final arriving in [1, 7, 40]) {
    testWidgets('$arriving books arriving leave the light on its book', (
      tester,
    ) async {
      final server = FrontServer(FrontServer.shelf(80));
      await Couch.app(
        tester,
        replies: {'*': (http.BaseRequest asked) => _display(server, asked)},
        (couch) async {
          await couch.back();
          await couch.along(LogicalKeyboardKey.arrowDown, 'Library');
          await couch.press(LogicalKeyboardKey.select);
          await couch.settle();
          await couch.press(LogicalKeyboardKey.arrowRight, 2);
          await couch.press(LogicalKeyboardKey.arrowDown, 2);
          final book = couch.focused;
          expect(book, startsWith('Tide '));

          server.books = [
            for (var i = 0; i < arriving; i++)
              FrontServer.book(900 + i, title: 'Arrived $i'),
            ...server.books,
          ];
          tester
              .widget<CouchLibrary>(find.byType(CouchLibrary))
              .session
              .refresh();
          await couch.settle(30);
          expect(couch.focused, book);

          await couch.press(LogicalKeyboardKey.arrowDown);
          await couch.press(LogicalKeyboardKey.arrowUp);
          expect(couch.focused, book);
        },
      );
    });
  }

  testWidgets('a book arriving while a page is open leaves no cover empty', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(80));
    await Couch.app(
      tester,
      replies: {'*': (http.BaseRequest asked) => _display(server, asked)},
      (couch) async {
        await couch.back();
        await couch.along(LogicalKeyboardKey.arrowDown, 'Library');
        await couch.press(LogicalKeyboardKey.select);
        await couch.settle();
        await couch.press(LogicalKeyboardKey.arrowRight, 2);
        await couch.press(LogicalKeyboardKey.arrowDown);
        final book = couch.focused;
        final session = tester
            .widget<CouchLibrary>(find.byType(CouchLibrary))
            .session;
        await couch.press(LogicalKeyboardKey.select);
        await couch.settle(20);
        expect(find.byType(CouchLibrary), findsNothing);

        server.books = [
          FrontServer.book(900, title: 'Arrived'),
          ...server.books,
        ];
        session.refresh();
        await couch.settle(20);
        await couch.back();
        await couch.settle(20);
        expect(couch.focused, book);
        final covers = find.byType(Poster);
        final drawn = find.descendant(
          of: covers,
          matching: find.byType(PlainCover),
        );
        expect(covers.evaluate().length, greaterThan(12));
        expect(drawn.evaluate().length, covers.evaluate().length);
      },
    );
  });

  testWidgets('a film arriving leaves the light on its poster', (tester) async {
    final films = ArrivingFilms();
    await Couch.app(tester, replies: {'*': films.answer}, (couch) async {
      await couch.back();
      await couch.along(LogicalKeyboardKey.arrowDown, 'Library');
      await couch.press(LogicalKeyboardKey.select);
      await couch.settle();
      await couch.along(LogicalKeyboardKey.arrowDown, 'Films');
      await couch.settle();
      await couch.press(LogicalKeyboardKey.arrowRight, 2);
      await couch.press(LogicalKeyboardKey.arrowDown);
      final film = couch.focused;
      expect(film, startsWith('Reel '));

      films.works.insert(0, 'reel99');
      await tester
          .widget<CouchLibrary>(find.byType(CouchLibrary))
          .session
          .films
          .lookAfresh();
      await couch.settle(20);
      expect(find.bySemanticsLabel(RegExp('^Reel 99')), findsOneWidget);
      expect(couch.focused, film);
    });
  });
}
