import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/front/couch/library_find.dart';
import 'package:wordperch_playground/reader/front/couch/search_field.dart';
import 'package:wordperch_playground/reader/tv_typing.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

Future<void> _library(
  WidgetTester tester,
  Future<void> Function(Couch couch, FrontServer server) body, {
  double textScale = 1,
}) {
  final server = FrontServer(
    [
      for (var i = 1; i <= 40; i++)
        FrontServer.book(
          i,
          title: i.isEven ? 'Anchor $i' : 'Bell $i',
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
  return Couch.app(
    tester,
    textScale: textScale,
    replies: {
      '*': (http.BaseRequest asked) => server.call(
        http.Request(
          asked.method,
          Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
        ),
      ),
    },
    (couch) async {
      await couch.back();
      await couch.along(Remote.arrowDown, 'Library');
      await couch.press(Remote.select);
      await couch.settle();
      expect(couch.lit, ['Recently Added']);
      await body(couch, server);
    },
  );
}

String _typed(WidgetTester tester) =>
    tester.widget<SearchField>(find.byType(SearchField)).input.text;

void main() {
  testWidgets('Search is the first entry and opens on OK only', (tester) async {
    await _library(tester, (couch, server) async {
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['Search']);
      await couch.settle(40);
      expect(find.byType(CouchLibraryFind), findsNothing);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text('Search your library'), findsOneWidget);
      expect(couch.lit, ['a']);
      await couch.press(Remote.select);
      await couch.settle();
      expect(server.searched, ['all a']);
      expect(couch.lit, ['a']);
      expect(find.text('Anna Beck'), findsWidgets);
      expect(find.text('Anchorage'), findsWidgets);
      expect(find.text('Anchor 2'), findsWidgets);
    });
  });

  testWidgets('Back goes one step at a time and keeps the entry', (
    tester,
  ) async {
    await _library(tester, (couch, server) async {
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.arrowRight, 6);
      expect(couch.lit, hasLength(1));
      expect(couch.focused, isNot('f'));
      await couch.back();
      expect(couch.lit, ['f']);
      expect(_typed(tester), 'a');
      await couch.back();
      expect(find.byType(CouchLibraryFind), findsOneWidget);
      expect(_typed(tester), isEmpty);
      await couch.back();
      expect(find.byType(CouchLibraryFind), findsNothing);
      expect(find.byType(CouchLibrary), findsOneWidget);
      expect(couch.lit, ['Search']);
    });
  });

  testWidgets('a shelf shows its books first and finds only those', (
    tester,
  ) async {
    await _library(tester, (couch, server) async {
      await couch.along(Remote.arrowDown, 'Finished');
      await couch.settle(30);
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['Search these books']);
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text('Bell 31'), findsWidgets);
      expect(find.text('Anchor 2'), findsNothing);
      await couch.press(Remote.select);
      await couch.settle();
      expect(server.searched, ['finished a']);
      expect(find.text('Anna Beck'), findsNothing);
      expect(find.text('Anchor 32'), findsWidgets);
    });
  });

  testWidgets('a shelf without a match offers the whole library', (
    tester,
  ) async {
    await _library(tester, (couch, server) async {
      await couch.along(Remote.arrowDown, 'Finished');
      await couch.settle(30);
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      final typing = TvTyping()..start();
      addTearDown(typing.dispose);
      typing.write(typing.value!.id, 'bell 11');
      await couch.settle();
      expect(find.text('Nothing in Finished for “bell 11”.'), findsOneWidget);
      await couch.along(Remote.arrowRight, '1 in your whole library');
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.text('Bell 11'), findsWidgets);
    });
  });

  testWidgets('the phone types into it', (tester) async {
    await _library(tester, (couch, server) async {
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      final typing = TvTyping()..start();
      addTearDown(typing.dispose);
      expect(typing.value?.label, 'Search your library');
      typing.write(typing.value!.id, 'bell');
      await couch.settle();
      expect(_typed(tester), 'bell');
      expect(server.searched, ['all bell']);
    });
  });

  testWidgets('a screen reader hears the field, the hits and nothing found', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    await _library(tester, (couch, server) async {
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      expect(
        tester.getSemantics(find.bySemanticsLabel('Search your library')),
        isSemantics(isTextField: true, isLiveRegion: true, value: ''),
      );
      await couch.press(Remote.select);
      await couch.settle();
      expect(
        tester.getSemantics(find.bySemanticsLabel('Search your library')),
        isSemantics(isTextField: true, isLiveRegion: true, value: 'a'),
      );
      expect(
        tester.getSemantics(find.bySemanticsLabel('a')),
        isSemantics(isButton: true, isFocused: true),
      );
      expect(
        find.bySemanticsLabel(RegExp('^Anna Beck, Author')),
        findsOneWidget,
      );
      expect(
        find.bySemanticsLabel(RegExp('^Anchor 2, Book · Mae Linden')),
        findsOneWidget,
      );
    });
    heard.dispose();
  });

  testWidgets('a screen reader hears how many are found, and that none is', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    await _library(tester, (couch, server) async {
      await couch.along(Remote.arrowDown, 'Finished');
      await couch.settle(30);
      await couch.press(Remote.arrowRight);
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle();
      expect(
        tester.getSemantics(find.bySemanticsLabel('10 books')),
        isSemantics(isLiveRegion: true),
      );
      await couch.press(Remote.select, 2);
      await couch.settle();
      expect(couch.lit, ['a']);
      expect(
        tester.getSemantics(find.bySemanticsLabel(RegExp('“aaa”'))),
        isSemantics(isLiveRegion: true),
      );
    });
    heard.dispose();
  });

  testWidgets('it fits the largest text', (tester) async {
    await _library(tester, textScale: 1.5, (couch, server) async {
      await couch.press(Remote.arrowUp);
      await couch.press(Remote.select);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle();
      expect(tester.takeException(), isNull);
      expect(couch.lit, hasLength(1));
    });
  });
}
