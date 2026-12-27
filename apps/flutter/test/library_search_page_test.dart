import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/found_row.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/search/find_field.dart';
import 'package:wordperch_playground/reader/search/library_answers.dart';
import 'package:wordperch_playground/reader/search/library_find.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

FrontServer _server() => FrontServer(
  [
    FrontServer.book(1, title: 'Harbour Lights', status: 'reading'),
    FrontServer.book(2, title: 'The Harbour Wall', status: 'finished'),
    for (var i = 3; i <= 90; i++)
      FrontServer.book(i, title: i == 40 ? 'Harbour Dawn' : null),
  ],
  found: {
    'authors': [
      {'id': 'Ada Harbour', 'name': 'Ada Harbour', 'books': 1},
    ],
    'series': [
      {'id': 'The Harbour', 'name': 'The Harbour', 'books': 3},
    ],
  },
);

Future<void> _open(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': server.call},
  (tour) async {
    await tour.tap('Library');
    await body(tour);
  },
);

final _field = find.descendant(
  of: find.byType(FindField),
  matching: find.byType(TextField),
);

Future<void> _type(PhoneTour tour, String words) async {
  await tour.tester.enterText(_field.hitTestable(), words);
  await tour.tester.pump(LibraryFind.rests);
  await tour.settle();
}

ScrollPosition _place(WidgetTester tester) => tester
    .state<ScrollableState>(
      find
          .descendant(
            of: find.byType(FrontLibrary),
            matching: find.byType(Scrollable),
          )
          .first,
    )
    .position;

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Library finds books, authors and series in place', (
    tester,
  ) async {
    await _open(tester, _server(), (tour) async {
      expect(find.text('Search your library'), findsOneWidget);
      await _type(tour, 'harbour');
      expect(find.byType(FrontLibrary), findsOneWidget);
      expect(find.text('Unread'), findsNothing);
      expect(
        find.bySemanticsLabel('Ada Harbour, Author · 1 book'),
        findsOneWidget,
      );
      expect(
        find.bySemanticsLabel('The Harbour, Series · 3 books'),
        findsOneWidget,
      );
      expect(
        tester.getSize(find.byType(FoundRow).first).height,
        tester.getSize(find.byType(FoundRow).last).height,
      );
      expect(find.text('3 books'), findsWidgets);
      expect(find.text('Harbour Lights'), findsWidgets);
      expect(find.text('Harbour Dawn'), findsWidgets);
      await tour.tap('Clear search');
      expect(find.text('Unread'), findsOneWidget);
      expect(find.byType(LibraryAnswers), findsNothing);
    });
  });

  testWidgets('a screen reader hears the field, the count and nothing found', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    await _open(tester, _server(), (tour) async {
      await tour.tapStarting('Unread, ');
      final field = find.descendant(
        of: _field.hitTestable(),
        matching: find.byType(EditableText),
      );
      expect(tester.getSemantics(field), isSemantics(isTextField: true));
      await _type(tour, 'harbour');
      expect(
        tester.getSemantics(field),
        isSemantics(
          isTextField: true,
          isFocused: true,
          label: 'Search these books',
          value: 'harbour',
        ),
      );
      expect(
        tester.getSemantics(find.bySemanticsLabel('Clear search')),
        isSemantics(isButton: true),
      );
      expect(
        tester.getSemantics(find.bySemanticsLabel('1 book')),
        isSemantics(isLiveRegion: true),
      );
      await _type(tour, 'zebra');
      expect(tester.getSemantics(field), isSemantics(isFocused: true));
      expect(
        tester.getSemantics(find.bySemanticsLabel('No matches for “zebra”')),
        isSemantics(isLiveRegion: true),
      );
    });
    heard.dispose();
  });

  testWidgets('the field stays the same one after the first letter', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    await _open(tester, _server(), (tour) async {
      final field = find.descendant(
        of: _field.hitTestable(),
        matching: find.byType(EditableText),
      );
      await tester.tap(field);
      await tour.settle();
      final before = tester.getSemantics(field).id;
      await _type(tour, 'h');
      expect(tester.getSemantics(field).id, before);
    });
    heard.dispose();
  });

  testWidgets('a shelf is searched for its own books', (tester) async {
    final server = _server();
    await _open(tester, server, (tour) async {
      await tour.tapStarting('Unread, ');
      expect(find.text('Search these books'), findsOneWidget);
      await _type(tour, 'harbour');
      expect(server.searched, ['unread harbour']);
      expect(find.text('Harbour Dawn'), findsWidgets);
      expect(find.text('Harbour Lights').hitTestable(), findsNothing);
    });
  });

  testWidgets('a shelf without a match offers the whole library', (
    tester,
  ) async {
    final server = _server();
    await _open(tester, server, (tour) async {
      await tour.tapStarting('Unread, ');
      await _type(tour, 'lights');
      expect(find.text('Nothing in Unread for “lights”.'), findsOneWidget);
      await tour.tap('1 in your whole library');
      expect(server.searched, ['unread lights', 'all lights', 'all lights']);
      expect(find.text('Harbour Lights').hitTestable(), findsWidgets);
      expect(find.textContaining('in your whole library'), findsNothing);
    });
  });

  testWidgets('nothing found is one line, and Search takes the words on', (
    tester,
  ) async {
    final server = _server();
    await _open(tester, server, (tour) async {
      await tour.tapStarting('Unread, ');
      await _type(tour, 'zebra');
      expect(find.text('No matches for “zebra”'), findsOneWidget);
      await tour.tap('Look for “zebra” in books, notes and chats');
      final asked = tester.widget<TextField>(
        find.byType(TextField).hitTestable(),
      );
      expect(asked.controller!.text, 'zebra');
      expect(find.byType(FindField).hitTestable(), findsNothing);
    });
  });

  testWidgets('a server that is gone is named and read aloud', (tester) async {
    final server = _server();
    var gone = false;
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {
        '*': (http.BaseRequest request) =>
            gone ? http.Response('', 503) : server.call(request),
      },
      (tour) async {
        await tour.tap('Library');
        gone = true;
        await _type(tour, 'dawn');
        final line = find.semantics.byLabel('Can’t reach your server');
        expect(line, findsOne);
        expect(line.evaluate().single.flagsCollection.isLiveRegion, isTrue);
        gone = false;
        await tour.tap('Try again');
        expect(find.text('Harbour Dawn'), findsWidgets);
      },
    );
  });

  testWidgets('a book from the results comes back to them', (tester) async {
    await _open(tester, _server(), (tour) async {
      await _type(tour, 'dawn');
      await tester.showKeyboard(_field);
      await tester.tap(find.text('Harbour Dawn').hitTestable().first);
      await tour.settle(40);
      expect(find.byType(FindField).hitTestable(), findsNothing);
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(_field.hitTestable(), findsOneWidget);
      expect(tester.testTextInput.isVisible, isFalse);
      expect(find.text('Harbour Dawn'), findsWidgets);
    });
  });

  testWidgets('Back clears the words before it leaves', (tester) async {
    await _open(tester, _server(), (tour) async {
      await tour.tapStarting('Unread, ');
      await _type(tour, 'dawn');
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(find.text('Search these books'), findsOneWidget);
      expect(find.byType(LibraryAnswers), findsNothing);
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(find.text('Search your library'), findsOneWidget);
      await _type(tour, 'dawn');
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(find.byType(FrontLibrary).hitTestable(), findsOneWidget);
      expect(find.byType(LibraryAnswers), findsNothing);
    });
  });

  testWidgets('dragging the results puts the keyboard away', (tester) async {
    await _open(tester, _server(), (tour) async {
      await tester.showKeyboard(_field);
      await _type(tour, 'tide');
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.dragFrom(const Offset(200, 500), const Offset(0, -200));
      await tour.settle();
      expect(tester.testTextInput.isVisible, isFalse);
      expect(_place(tester).pixels, greaterThan(0));
    });
  });

  testWidgets('the field and the results fit the largest text', (tester) async {
    await _open(tester, _server(), textScale: 3.1, (tour) async {
      expect(_field, findsOneWidget);
      await _type(tour, 'harbour');
      expect(tester.takeException(), isNull);
      await _type(tour, 'zebra');
      expect(tester.takeException(), isNull);
    });
  });
}
