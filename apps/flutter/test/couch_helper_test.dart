import 'package:flutter_test/flutter_test.dart';

import 'support/couch.dart';

void main() {
  testWidgets('the TV shows only the helpers it may, and picks again', (
    tester,
  ) async {
    await Couch.app(
      tester,
      before: (library) {
        library.helpers
          ..show(library.helpers.keep('sunday-pick'))
          ..keep('nearly-done');
      },
      (couch) async {
        expect(find.text('Sunday pick'), findsOneWidget);
        expect(find.text('Nearly done'), findsNothing);
        await couch.press(Remote.arrowDown, 2);
        expect(couch.focused, startsWith('This Sunday, Orchard'));
        await couch.press(Remote.arrowRight);
        expect(couch.focused, 'Sunday pick, Pick another');
        await couch.press(Remote.select);
        await couch.settle();
        expect(couch.focused, 'Sunday pick, Pick another');
        await couch.press(Remote.arrowLeft);
        expect(couch.focused, startsWith('This Sunday, A World of Tides'));
      },
    );
  });
}
