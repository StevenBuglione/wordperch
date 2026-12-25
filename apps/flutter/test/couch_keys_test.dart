import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/library.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

void main() {
  testWidgets('opening the app reads on with one key', (tester) async {
    await Couch.app(tester, (couch) async {
      expect(couch.focused, 'Resume');
      await couch.walk(
        'Read on after opening the app',
        [Remote.select],
        most: 1,
        sees: find.byType(ReadingPage),
      );
    });
  });

  testWidgets('Up goes to the open tab and Down returns to Resume', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.walk('To the tab bar', [Remote.arrowUp], most: 1, to: 'Home');
      await couch.walk('And in', [Remote.arrowDown], most: 1, to: 'Resume');
    });
  });

  testWidgets('another tab is Back once and then sideways', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.press(Remote.arrowDown, 3);
      expect(couch.focused, isNot('Resume'));
      await couch.walk(
        'From deep in Home to Library',
        [Remote.goBack, Remote.arrowRight],
        most: 2,
        to: 'Library',
      );
      expect(find.byType(CouchLibrary), findsOneWidget);
    });
  });
}
