import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/collection_page.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  test('numeric and opaque IDs remain distinct', () {
    expect(providerId(3), '3');
    expect(providerId('003'), '003');
    expect(() => providerId(null), throwsA(anything));
  });
  for (final d in Display.values) {
    testWidgets('Search, author, series and book actions on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
      await t.pumpAndSettle();
      await click(t, 'Library');
      await click(t, 'Search');
      await t.enterText(find.byType(TextField).first, 'Arden');
      await t.pump(const Duration(milliseconds: 380));
      await t.pumpAndSettle();
      expect(find.text('Mara'), findsOneWidget);
      if (d.short) {
        await t.scrollUntilVisible(
          button('Arden Vale'),
          160,
          scrollable: find
              .ancestor(
                of: find.text('Mara'),
                matching: find.byType(Scrollable),
              )
              .first,
        );
        await t.pumpAndSettle();
      }
      await click(t, 'Arden Vale');
      final sheet = d.mobile || d.sidePanels;
      expect(
        find.descendant(
          of: find.byType(CollectionPage),
          matching: find.text(sheet ? '65 books' : '0 of 65 read'),
        ),
        findsOneWidget,
      );
      final filter = find.byType(TextField).last;
      if (filter.evaluate().isEmpty) {
        await t.scrollUntilVisible(
          find.byType(TextField),
          210,
          scrollable: find.byType(Scrollable).first,
        );
      }
      await t.ensureVisible(filter);
      await t.enterText(filter, 'Volume 65');
      await t.pumpAndSettle();
      expect(button('Volume 65'), findsOneWidget);
      await click(
        t,
        sheet ? 'The Lantern Cycle, See all' : 'The Lantern Cycle',
      );
      expect(
        find.text(sheet ? '2 of 3 owned · 1 read' : '1 of 3 read'),
        findsOneWidget,
      );
      expect(find.textContaining('Missing from your library'), findsOneWidget);
      await click(
        t,
        sheet ? 'The Lantern, Reading now · 25% read' : 'Continue reading',
      );
      await click(t, 'Book actions');
      await t.tap(find.text('Read next'));
      await t.pumpAndSettle();
      await click(t, 'Book actions');
      expect(find.text('Remove from Read next'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      for (var i = 0; i < 3; i++) {
        if (d.couch && i == 0) {
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
        } else {
          await click(t, 'Back');
        }
      }
      if (d.short) {
        expect(button('Arden Vale').hitTestable(), findsOneWidget);
        await t.drag(button('Arden Vale'), const Offset(0, 900));
        await t.pumpAndSettle();
      }
      expect(find.text('Arden'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
}
