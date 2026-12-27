import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/study/surface.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final start in const [Size(402, 874), Size(1440, 900)]) {
    testWidgets('An open explanation survives a resize from ${start.width}', (
      tester,
    ) async {
      await PhoneTour.run(tester, (tour) async {
        await tour.visit(['notebook']);
        final all = find.text('All highlights and notes');
        if (all.evaluate().isEmpty) {
          await tester.scrollUntilVisible(
            all,
            80,
            scrollable: find
                .descendant(
                  of: find.byKey(const PageStorageKey('wide notebook')),
                  matching: find.byType(Scrollable),
                )
                .first,
          );
        }
        await tour.tap('All highlights and notes');
        await tour.tap('The missing bridge');
        await tour.tap('Explain');
        final workspace = tester.state(find.byType(Workspace));
        final answer = tester.state(find.byType(StudySurface));
        for (final size in const [
          Size(402, 874),
          Size(1194, 834),
          Size(1440, 900),
          Size(402, 874),
        ]) {
          tester.view.physicalSize = size;
          await tour.settle();
          expect(tester.state(find.byType(Workspace)), same(workspace));
          expect(tester.state(find.byType(StudySurface)), same(answer));
        }
      }, screen: start);
    });
  }
}
