import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/tokens.dart';

import 'support/phone_tour.dart';

void main() {
  const screen = Size(402, 874);
  setUpAll(PhoneTour.loadFonts);

  Finder heading(String title) => find
      .descendant(
        of: find.byWidgetPredicate(
          (widget) =>
              widget is Semantics && (widget.properties.header ?? false),
        ),
        matching: find.text(title),
      )
      .hitTestable();

  int backs() => find
      .bySemanticsLabel('Back')
      .evaluate()
      .where((element) => ModalRoute.of(element)?.isCurrent ?? false)
      .length;

  ({double edge, double? size, FontWeight? weight}) look(
    WidgetTester tester,
    Finder title,
  ) {
    final style = tester.widget<Text>(title).style;
    return (
      edge: tester.getTopLeft(title).dx,
      size: style?.fontSize,
      weight: style?.fontWeight,
    );
  }

  testWidgets('sections on Home and Search share one heading and edge', (
    tester,
  ) async {
    await PhoneTour.run(tester, (t) async {
      final since = look(tester, heading('Since you last read'));
      expect((since.edge, since.size), (UiEdge.page, PhoneText.heading.size));
      await Scrollable.ensureVisible(
        tester.element(find.text('Continue Reading')),
        alignment: .5,
      );
      await t.settle();
      expect(look(tester, find.text('Continue Reading').hitTestable()), since);
      await t.tap('Search');
      expect(look(tester, heading('Suggestions')), since);
      await tester.enterText(find.byType(TextField).hitTestable(), 'orchard');
      await t.settle();
      await tester.enterText(find.byType(TextField).hitTestable(), '');
      await t.settle();
      expect(look(tester, heading('Recent searches')), since);
      await t.tap('Clear');
      expect(heading('Recent searches'), findsNothing);
      expect(find.text('orchard'), findsNothing);
    }, screen: screen);
  });

  testWidgets('each list in Library has one title and one back button', (
    tester,
  ) async {
    for (final page in ['Books', 'Series', 'Authors']) {
      await PhoneTour.run(tester, (t) async {
        if (page == 'Books') {
          await t.allBooks();
        } else {
          await t.steps(['Library', page]);
        }
        expect(heading(page), findsOneWidget, reason: page);
        expect(heading('Library'), findsNothing, reason: page);
        expect(backs(), 1, reason: page);
      }, screen: screen);
    }
  });
}
