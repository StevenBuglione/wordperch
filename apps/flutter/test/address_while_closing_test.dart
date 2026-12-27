import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/navigation.dart';

import 'support/sample_browser.dart';

const _library = ReaderLocation(['library']),
    _notebook = ReaderLocation(['notebook']),
    _shelf = ReaderLocation(['shelf', 'sea']);

class _Reader {
  _Reader() {
    navigation
      ..root(ReaderLocation.home)
      ..visit = (place) async {
        visited.add(place.hash);
        navigation.root(place);
      };
  }
  final browser = SampleBrowser();
  late final navigation = ReaderNavigation(browser);
  final visited = <String>[];
  final saved = Completer<void>();

  Widget get app => MaterialApp(
    navigatorObservers: [navigation],
    home: const Text('Behind the book'),
  );

  Future<void> openBook(WidgetTester tester) async {
    unawaited(
      navigation.navigator!.push(
        MaterialPageRoute<void>(
          settings: const RouteSettings(
            arguments: ReaderLocation(['book', 'lantern']),
          ),
          builder: (context) => PopScope(
            canPop: false,
            onPopInvokedWithResult: (popped, _) {
              if (popped) return;
              final route = ModalRoute.of(context)!;
              navigation.deferClose(
                saved.future.then(
                  (_) => navigation.navigator!.removeRoute(route),
                ),
              );
            },
            child: const Text('The book'),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }
}

void main() {
  testWidgets(
    'a page asked for while the book is still closing is the one that opens',
    (tester) async {
      final reader = _Reader();
      await tester.pumpWidget(reader.app);
      await reader.openBook(tester);
      expect(reader.browser.place.key, 'book');

      reader.browser.ask(_library);
      await tester.pump();
      reader.browser.ask(_notebook);
      await tester.pump();
      reader.saved.complete();
      await tester.pumpAndSettle();

      expect(reader.visited.last, _notebook.hash);
      expect(reader.browser.place.hash, _notebook.hash);
    },
  );

  testWidgets(
    'Back pressed again while the book is still closing goes back once more',
    (tester) async {
      final reader = _Reader();
      await tester.pumpWidget(reader.app);
      unawaited(
        reader.navigation.navigator!.push(
          MaterialPageRoute<void>(
            settings: const RouteSettings(arguments: _shelf),
            builder: (_) => const Text('The shelf'),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await reader.openBook(tester);
      expect(reader.browser.at, 2);

      reader.browser.go(-1);
      await tester.pump();
      reader.browser.go(-1);
      await tester.pump();
      reader.saved.complete();
      await tester.pumpAndSettle();

      expect(find.text('Behind the book'), findsOneWidget);
      expect(reader.browser.at, 0);
      expect(reader.browser.place.hash, ReaderLocation.home.hash);
    },
  );
}
