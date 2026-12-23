import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_writer.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/reader/notebook/page/tools.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/notebook/stage.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> open(
    WidgetTester tester,
    String id,
    Future<void> Function(PhoneTour tour, PageDesk desk) then,
  ) => PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
    await tour.visit(['notebook']);
    final doors = tester
        .widget<NotebookStage>(find.byType(NotebookStage))
        .doors;
    tour.start(openNotePage(tour.context, doors, id: id));
    await tour.settle(20);
    await then(tour, doors.session.pages);
  });

  PageWriter writer() => find
      .byType(NotePageView)
      .evaluate()
      .map((element) => (element.widget as NotePageView).writer)
      .last;
  List<PageBlock> blocks() => writer().page!.blocks;

  testWidgets('a long page builds only the lines near the screen', (
    tester,
  ) async {
    await open(tester, 'long', (tour, desk) async {
      expect(find.textContaining('Line 2.'), findsOneWidget);
      expect(find.textContaining('Line 400.'), findsNothing);
    });
  });

  testWidgets('a tapped line takes typing and the rest stay', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      final line = find.textContaining('Low tide comes', findRichText: true);
      await tester.tapAt(tester.getTopLeft(line.first) + const Offset(20, 10));
      await tour.settle();
      expect(find.byType(EditableText), findsOneWidget);
      expect(
        find.textContaining('What the map gets wrong', findRichText: true),
        findsOneWidget,
      );
      final field = tester.widget<EditableText>(find.byType(EditableText));
      expect(field.controller.text, contains('Low tide comes'));
      tester.testTextInput.updateEditingValue(
        TextEditingValue(
          text: '${field.controller.text}!',
          selection: TextSelection.collapsed(
            offset: field.controller.text.length + 1,
          ),
        ),
      );
      await tour.settle();
      expect(blocks()[5].text, 'Low tide comes an hour later than it says!');
      await tour.tap('Undo');
      await tour.settle();
      expect(blocks()[5].text, 'Low tide comes an hour later than it says');
    });
  });

  testWidgets('a held line moves where it is dropped', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      final before = [for (final block in blocks()) block.id];
      final from = tester.getCenter(
        find.textContaining('The bridge isn’t', findRichText: true).first,
      );
      final to = tester.getCenter(
        find.textContaining('Low tide comes', findRichText: true).first,
      );
      final finger = await tester.startGesture(from);
      await tester.pump(kLongPressTimeout + const Duration(milliseconds: 80));
      for (var i = 1; i <= 10; i++) {
        await finger.moveTo(Offset.lerp(from, to, i / 10)!);
        await tester.pump(const Duration(milliseconds: 16));
      }
      await tour.settle(4);
      await finger.up();
      await tour.settle();
      final after = [for (final block in blocks()) block.id];
      expect(after, isNot(before));
      expect(after.indexOf(before[3]), 5);
    });
  });

  testWidgets('choosing a line never changes how it wraps', (tester) async {
    await open(tester, 'trust', (tour, desk) async {
      double tall() => tester
          .getSize(
            find
                .textContaining('The map is the only', findRichText: true)
                .first,
          )
          .height;
      final still = tall();
      await tester.tapAt(
        tester.getTopLeft(
              find
                  .textContaining('The map is the only', findRichText: true)
                  .first,
            ) +
            const Offset(30, 10),
      );
      await tour.settle();
      expect(tester.getSize(find.byType(EditableText)).height, still);
    });
  });

  testWidgets('the line being typed stays above the keyboard', (tester) async {
    await open(tester, 'long', (tour, desk) async {
      final lines = find.textContaining('Line 7.', findRichText: true);
      final place = tester.getCenter(lines.first);
      await tester.tapAt(place);
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle(20);
      final field = tester.getRect(find.byType(EditableText));
      final tools = tester.getRect(find.byType(PageTools));
      expect(tools.bottom, lessThanOrEqualTo(884 - 336));
      expect(field.bottom, lessThan(tools.top));
      expect(field.top, greaterThan(59 + 44));
    });
  });

  testWidgets('a new page left empty is never kept', (tester) async {
    await PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
      await tour.visit(['notebook']);
      final desk = tester
          .widget<NotebookStage>(find.byType(NotebookStage))
          .doors
          .session
          .pages;
      final before = (await desk.home()).recent.length;
      await tour.tap('New page');
      await tour.settle(20);
      expect(find.byType(NotePageView), findsOneWidget);
      tester.state<NavigatorState>(find.byType(Navigator).first).pop();
      await tour.settle(20);
      expect((await desk.home()).recent.length, before);
    });
  });
}
