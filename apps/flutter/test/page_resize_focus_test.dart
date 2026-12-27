import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final letters in const [1.0, 1.5]) {
    testWidgets(
      'A note being written keeps the keyboard in every window, text x$letters',
      (tester) async {
        final heard = tester.ensureSemantics();
        await PhoneTour.run(tester, textScale: letters, (tour) async {
          await tour.visit(['notebook']);
          await tour.tap('All highlights and notes');
          await tour.tap('The missing bridge');
          await tour.tap('Edit note');
          final field = find.byWidgetPredicate(
            (it) => it is EditableText && it.controller.text.isNotEmpty,
          );
          await tester.enterText(field, 'A draft that stays');
          await tour.settle();
          final writing = FocusManager.instance.primaryFocus;
          expect(tester.testTextInput.hasAnyClients, isTrue);
          for (final window in const [
            Size(1194, 834),
            Size(834, 1194),
            Size(590, 834),
            Size(1194, 834),
            Size(402, 874),
            Size(1440, 900),
            Size(874, 402),
          ]) {
            tester.view.physicalSize = window;
            await tour.settle();
            expect(
              FocusManager.instance.primaryFocus,
              same(writing),
              reason: '$window',
            );
            expect(
              tester.testTextInput.hasAnyClients,
              isTrue,
              reason: '$window',
            );
            expect(
              tester.widget<EditableText>(field).controller.text,
              'A draft that stays',
            );
          }
        }, screen: const Size(834, 1194));
        heard.dispose();
      },
    );
  }
}
