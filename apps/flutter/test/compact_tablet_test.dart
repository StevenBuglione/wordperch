import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/phone_collection.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'reader_search_test.dart' show enter;
import 'review_test.dart' show button;

Future<void> openTablet(
  WidgetTester t, {
  List<String> path = const [],
  Display d = Display.mini,
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(
    presetWindow(d, ReaderApplication(api, browser: true, startPath: path)),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets(
    'Author and series stay over the book and dismiss independently',
    (t) async {
      await openTablet(t);
      await click(t, 'Details');
      final chapters = button('Chapter 2');
      expect(chapters.hitTestable(), findsOneWidget);
      final original = t.getRect(chapters);
      await click(t, 'By Mae Linden');
      final panel = find.byType(CollectionPage);
      expect(t.getRect(panel).width, lessThan(Display.mini.w));
      expect(t.getRect(panel).center.dx, closeTo(Display.mini.w / 2, 1));
      expect(button('The Last Light').hitTestable(), findsOneWidget);
      await click(t, 'The Harbour novels, See all');
      const book = 'The River Gate, Reading now · 24% read';
      expect(button(book).hitTestable(), findsOneWidget);
      expect(
        button('Details for The River Gate').hitTestable(),
        findsOneWidget,
      );
      await t.fling(find.text('Series').last, const Offset(0, 290), 1100);
      await t.pumpAndSettle();
      expect(find.byType(AuthorShelves), findsOneWidget);
      await t.tapAt(const Offset(40, 270));
      await t.pumpAndSettle();
      expect(panel, findsNothing);
      expect(t.getRect(chapters), original);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('An author link opens the same sheet and survives a turn', (
    t,
  ) async {
    await openTablet(t, path: ['shelf', 'author', '003']);
    expect(find.byType(AuthorShelves), findsOneWidget);
    expect(find.byType(BottomSheet), findsOneWidget);
    t.view.physicalSize = const Size(600, 1024);
    await t.pumpAndSettle();
    expect(button('The Last Light').hitTestable(), findsOneWidget);
    await click(t, 'Back');
    expect(find.byType(AuthorShelves), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('Filtering an author keeps the original Search intact', (
    t,
  ) async {
    const d = Display.mini;
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(d.w, d.h);
    addTearDown(t.view.reset);
    final api = fixture();
    addTearDown(api.close);
    await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
    await t.pumpAndSettle();
    await click(t, 'Search');
    await enter(t, 'Arden Vale');
    await click(t, 'Arden Vale');
    final filter = find.descendant(
      of: find.byType(CollectionPage),
      matching: find.byType(TextField),
    );
    await t.enterText(filter, 'Volume 65');
    await t.pumpAndSettle();
    expect(button('Volume 65').hitTestable(), findsOneWidget);
    await click(t, 'Back');
    expect(
      t.widget<TextField>(find.byType(TextField)).controller!.text,
      'Arden Vale',
    );
    await t.pumpWidget(const SizedBox());
  });
}
