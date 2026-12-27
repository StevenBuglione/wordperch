import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/library_find.dart';
import 'package:wordperch_playground/reader/front/couch/search_field.dart';
import 'package:wordperch_playground/reader/front/found_row.dart';
import 'package:wordperch_playground/reader/search/library_find.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

http.Response? Function(http.BaseRequest) _server() {
  final server = _library();
  return (asked) {
    final uri = Uri.parse('${asked.url}'.replaceFirst('/display/', '/'));
    final words = uri.queryParameters['query'] ?? '';
    if (uri.path.endsWith('/search') && !words.startsWith('a')) {
      return http.Response(
        jsonEncode({
          'query': words,
          'series': <Object>[],
          'authors': <Object>[],
        }),
        200,
      );
    }
    return server.call(http.Request(asked.method, uri));
  };
}

Future<void> _speak(WidgetTester tester, String language) async {
  final inside = tester.element(find.byType(Navigator).first);
  StyleScope.of(inside)!.change((style) => style.setLanguage(language));
}

FrontServer _library() => FrontServer(
  [
    for (var i = 1; i <= 40; i++)
      FrontServer.book(
        i,
        title: i == 7
            ? 'Fjord 7'
            : i.isEven
            ? 'Anchor $i'
            : 'Bell $i',
        status: i > 30 ? 'finished' : 'unread',
      ),
  ],
  found: {
    'authors': [
      {'id': 'Anna Beck', 'name': 'Anna Beck', 'books': 2},
    ],
    'series': [
      {'id': 'Anchorage', 'name': 'Anchorage', 'books': 3},
    ],
  },
);

typedef _Words = ({
  String language,
  String library,
  String search,
  String author,
  String books,
  String few,
  String nothing,
  String everywhere,
  String finished,
  String nothingFinished,
  String whole,
  String entry,
  String shelfEntry,
  String back,
  String clear,
});

const _spanish = (
  language: 'es',
  library: 'Biblioteca',
  search: 'Busca en tu biblioteca',
  author: 'Autor',
  books: '20 libros',
  few: '5 libros',
  nothing: 'No hay resultados para “zebra”',
  everywhere: 'Buscar “zebra” en libros, notas y chats',
  finished: 'Terminados',
  nothingFinished: 'Nada en Terminados para “f”.',
  whole: '1 en toda tu biblioteca',
  entry: 'Buscar',
  shelfEntry: 'Busca en estos libros',
  back: 'Atrás',
  clear: 'Borrar la búsqueda',
);

const _english = (
  language: 'en',
  library: 'Library',
  search: 'Search your library',
  author: 'Author',
  books: '20 books',
  few: '5 books',
  nothing: 'No matches for “zebra”',
  everywhere: 'Look for “zebra” in books, notes and chats',
  finished: 'Finished',
  nothingFinished: 'Nothing in Finished for “f”.',
  whole: '1 in your whole library',
  entry: 'Search',
  shelfEntry: 'Search these books',
  back: 'Back',
  clear: 'Clear search',
);

String _inUse() =>
    FocusManager.instance.primaryFocus?.context
        ?.findAncestorWidgetOfExactType<Press>()
        ?.name ??
    '';

String _written() => switch (FocusManager.instance.primaryFocus?.context
    ?.findAncestorWidgetOfExactType<EditableText>()) {
  final field? => field.controller.text,
  null => '<no field>',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (screen, scale) in const [
    (Size(402, 874), 3.1),
    (Size(834, 1194), 2.0),
    (Size(1440, 900), 2.0),
  ]) {
    for (final words in [_english, _spanish]) {
      testWidgets(
        'by keyboard alone at ${screen.width}, large text, ${words.language}',
        (tester) async {
          final heard = tester.ensureSemantics();
          await PhoneTour.run(
            tester,
            screen: screen,
            textScale: scale,
            replies: {'*': _server()},
            (tour) async {
              await _speak(tester, words.language);
              await tour.settle();
              await _byKeyboard(tour, words);
            },
          );
          heard.dispose();
        },
      );
    }
  }

  for (final screen in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1440, 900),
  ]) {
    for (final words in [_english, _spanish]) {
      testWidgets('a screen reader goes down the results at ${screen.width}, '
          '${words.language}', (tester) async {
        final heard = tester.ensureSemantics();
        await PhoneTour.run(tester, screen: screen, replies: {'*': _server()}, (
          tour,
        ) async {
          await _speak(tester, words.language);
          await tour.settle();
          await tour.tap(words.library);
          final field = find.byType(TextField).hitTestable();
          await tester.tap(field);
          await tester.enterText(field, 'anchor 1');
          await tester.pump(LibraryFind.rests);
          await tour.settle();
          final spoken = [
            for (final node
                in tester.semantics.simulatedAccessibilityTraversal())
              [node.label, node.value].join(' ').trim(),
          ];
          int at(String words) {
            final place = spoken.indexWhere((one) => one.contains(words));
            expect(place, isNonNegative, reason: '$words in $spoken');
            return place;
          }

          final order = [
            at(words.search),
            at('Anna Beck, ${words.author}'),
            at('Anchorage'),
            at(words.few),
            at('Anchor 10'),
            at('Anchor 18'),
            at(words.everywhere.replaceFirst('zebra', 'anchor 1')),
          ];
          expect(order, [...order]..sort(), reason: '$spoken');
        });
        heard.dispose();
      });
    }
  }

  for (final words in [_english, _spanish]) {
    testWidgets('with the remote alone, large text, ${words.language}', (
      tester,
    ) async {
      await Couch.app(tester, textScale: 1.5, replies: {'*': _server()}, (
        couch,
      ) async {
        await _speak(tester, words.language);
        await couch.settle();
        await _byRemote(couch, words);
      });
    });
  }
}

Future<void> _byKeyboard(PhoneTour tour, _Words words) async {
  final tester = tour.tester;
  Future<void> key(LogicalKeyboardKey key) async {
    await tester.sendKeyEvent(key);
    await tour.settle(3);
  }

  Future<void> walk(bool Function() there, String reason) async {
    final seen = <String>[];
    for (var n = 0; n < 60 && !there(); n++) {
      await key(LogicalKeyboardKey.tab);
      seen.add(_inUse());
    }
    expect(there(), isTrue, reason: '$reason among ${seen.join(' | ')}');
  }

  Future<void> leave(String button) async {
    if (tester.view.physicalSize.width >= 700) {
      await key(LogicalKeyboardKey.escape);
    } else {
      await walk(() => _inUse() == button, button);
      await key(LogicalKeyboardKey.enter);
    }
    await tour.settle();
  }

  Future<void> type(String letters) async {
    tester.testTextInput.enterText(letters);
    await tester.pump(LibraryFind.rests);
    await tour.settle();
  }

  await walk(() => _inUse() == words.library, words.library);
  await key(LogicalKeyboardKey.enter);
  await tour.settle();
  await walk(() => _written() == '', words.search);
  expect(find.bySemanticsLabel(words.search), findsWidgets);

  await type('an');
  expect(tester.takeException(), isNull);
  expect(find.bySemanticsLabel(words.books), findsOneWidget);
  expect(
    find.bySemanticsLabel(RegExp('^Anna Beck, ${words.author}')),
    findsWidgets,
  );
  await walk(() => _inUse().startsWith('Anna Beck'), 'Anna Beck');
  final next = <String>[];
  for (var n = 0; n < 5; n++) {
    await key(LogicalKeyboardKey.tab);
    next.add(_inUse().split(RegExp('[ ,]')).first);
  }
  expect(next, ['Anchorage', ...List.filled(4, 'Anchor')]);
  for (var n = 0; n < 5; n++) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await key(LogicalKeyboardKey.tab);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  expect(_inUse(), startsWith('Anna Beck'));
  await key(LogicalKeyboardKey.enter);
  await tour.settle();
  expect(find.byType(FoundRow), findsNothing);
  await leave(words.back);
  expect(find.byType(FoundRow), findsWidgets);

  await walk(() => _written() == 'an', words.search);
  await type('zebra');
  expect(find.text(words.nothing), findsOneWidget);
  expect(tester.takeException(), isNull);
  await walk(() => _inUse() == words.everywhere, words.everywhere);
  await walk(() => _written() == 'zebra', words.search);
  await leave(words.clear);
  expect(find.text(words.nothing), findsNothing);
  expect(find.text('Anchor 2'), findsWidgets);
}

Future<void> _byRemote(Couch couch, _Words words) async {
  final tester = couch.tester;
  String typed() =>
      tester.widget<SearchField>(find.byType(SearchField)).input.text;

  Future<void> press(Remote key, [int times = 1]) async {
    for (var n = 0; n < times; n++) {
      key == Remote.goBack ? await couch.back() : await couch.press(key);
      expect(couch.lit, hasLength(1), reason: '${key.keyLabel}: ${couch.lit}');
      expect(tester.takeException(), isNull);
    }
  }

  Future<void> to(Remote key, String name) async {
    final seen = <String>[couch.focused];
    for (var n = 0; n < 30 && couch.focused != name; n++) {
      await press(key);
      seen.add(couch.focused);
    }
    expect(couch.focused, name, reason: seen.join(' → '));
  }

  await press(Remote.goBack);
  await to(Remote.arrowDown, words.library);
  await press(Remote.select);
  await couch.settle();
  await press(Remote.arrowUp);
  expect(couch.focused, words.entry);
  await press(Remote.select);
  await couch.settle();
  expect(find.text(words.search), findsOneWidget);
  await press(Remote.select);
  await couch.settle();
  expect(typed(), 'a');
  expect(find.textContaining(words.author), findsWidgets);
  await press(Remote.arrowRight, 6);
  final first = couch.focused;
  await press(Remote.arrowDown, 3);
  expect(couch.focused, isNot(first));
  await press(Remote.arrowUp, 3);
  await press(Remote.select);
  await couch.settle();
  expect(find.byType(CouchLibraryFind), findsNothing);
  await press(Remote.goBack);
  expect(find.byType(CouchLibraryFind), findsOneWidget);
  expect(couch.focused, first);
  await press(Remote.goBack);
  await press(Remote.goBack);
  expect(typed(), isEmpty);
  await press(Remote.goBack);
  expect(couch.focused, words.entry);

  await to(Remote.arrowDown, words.finished);
  await couch.settle(30);
  await press(Remote.arrowRight);
  await press(Remote.arrowUp);
  expect(couch.focused, words.shelfEntry);
  await press(Remote.select);
  await couch.settle();
  await to(Remote.arrowRight, 'f');
  await press(Remote.select);
  await couch.settle();
  expect(typed(), 'f');
  expect(find.text(words.nothingFinished), findsOneWidget);
  await to(Remote.arrowRight, words.whole);
  await press(Remote.select);
  await couch.settle();
  expect(find.text('Fjord 7'), findsWidgets);
}
