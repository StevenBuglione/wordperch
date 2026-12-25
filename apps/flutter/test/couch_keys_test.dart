import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

void main() {
  testWidgets('opening the app reads on with one key', (tester) async {
    await Couch.app(tester, (couch) async {
      expect(couch.focused, 'Listen');
      await couch.walk(
        'Read on after opening the app',
        [Remote.select],
        most: 1,
        sees: find.byType(ReadingPage),
      );
    });
  });

  testWidgets('Back opens the menu and Right returns to Listen', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.walk('To the menu', [Remote.goBack], most: 1, to: 'Home');
      await couch.walk('And in', [Remote.arrowRight], most: 1, to: 'Listen');
    });
  });

  testWidgets('another page is Back once and then Down', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.press(Remote.arrowDown, 3);
      expect(couch.focused, isNot('Listen'));
      await couch.walk(
        'From deep in Home to Library',
        [Remote.goBack, Remote.arrowDown],
        most: 2,
        to: 'Library',
      );
      await couch.press(Remote.select);
      await couch.settle();
      expect(find.byType(CouchLibrary), findsOneWidget);
    });
  });
}
