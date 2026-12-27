import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
final _offers = find.text('Add an account');

String? _stop() {
  final at = FocusManager.instance.primaryFocus?.context;
  if (at?.findAncestorWidgetOfExactType<EditableText>() != null) return 'words';
  return at?.findAncestorWidgetOfExactType<Press>()?.name;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> explained(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) then, {
    double textScale = 1,
  }) =>
      PhoneTour.run(tester, screen: _phone, textScale: textScale, (tour) async {
        final book = await tour.session.catalog.book('test');
        await tour.show(ReadingPage(tour.session, book, null));
        await tour.settle(40);
        final page = tester.widget<PageBody>(find.byType(PageBody));
        final start = page.reader.text.indexOf('She had drawn');
        page.ask!('She had drawn', true, (start: start, end: start + 13));
        await tour.settle(160);
        await then(tour);
      });

  Future<List<String?>> tab(
    WidgetTester tester,
    PhoneTour tour,
    int times,
  ) async {
    final stops = <String?>[];
    for (var i = 0; i < times; i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tour.settle(4);
      stops.add(_stop());
    }
    return stops;
  }

  testWidgets('Tab stops only at what can be seen and used in a chat', (
    tester,
  ) async {
    await explained(tester, (tour) async {
      final stops = await tab(tester, tour, 9);
      expect(stops, isNot(contains(null)));
      expect(stops, isNot(contains('Latest')));
      expect(stops.toSet(), hasLength(9));
      expect(stops, containsAll(['Back', 'Copy', 'Ask again', 'words']));
    });
  });

  testWidgets('the keyboard opens the models, chooses and closes them', (
    tester,
  ) async {
    await explained(tester, (tour) async {
      bool model(String? name) => name?.startsWith('Choose a model') ?? false;
      for (var i = 0; i < 12 && !model(_stop()); i++) {
        await tab(tester, tour, 1);
      }
      final opener = _stop();
      expect(model(opener), isTrue);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await tour.settle();
      expect(_offers, findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle();
      expect(_offers, findsNothing);
      expect(find.byType(ChatRoute), findsOneWidget);
    });
  });
}
