import 'package:flutter_test/flutter_test.dart';

import 'support/couch.dart';

void main() {
  testWidgets('the menu names the person reading, not the TV', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.back();
      await couch.press(Remote.arrowUp, 9);
      expect(couch.focused, 'Lee, Account');
      expect(find.text('Lee'), findsOneWidget);
    });
  });
}
