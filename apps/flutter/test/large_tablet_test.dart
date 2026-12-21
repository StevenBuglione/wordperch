import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/reading_index.dart';
import 'package:wordperch_playground/studio/tablet_review.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'compact_tablet_test.dart' show openTablet;
import 'library_test.dart' show click;
import 'review_test.dart' show button;

void main() {
  const d = Display.large;
  final size = Size(d.w, d.h);
  test('Large touch surfaces stay in tablet tours across a turn', () {
    expect(tabletLayouts[d.name], 'landscape');
    for (final bounds in [size, size.flipped]) {
      final screen = browserDisplay(
        bounds,
        phoneScreen: false,
        tabletScreen: true,
      );
      expect(screen.tabletTools, isTrue);
      expect(screen.portraitTablet, bounds.height > bounds.width);
      expect(browserDisplay(bounds, phoneScreen: false).tabletTools, isFalse);
    }
  });
  testWidgets(
    'Large tablet keeps nested volumes over the original chapter list',
    (t) async {
      await openTablet(t, d: d);
      await click(t, 'Details');
      final chapters = button('Chapter 2');
      final original = t.getRect(chapters);
      expect(chapters.hitTestable(), findsOneWidget);
      await click(t, 'By Mae Linden');
      await click(t, 'The Harbour novels, See all');
      final sheet = find.byType(CollectionPage).last;
      const current = 'The River Gate, Reading now · 24% read';
      for (final bounds in [size, size.flipped, size]) {
        t.view.physicalSize = bounds;
        await t.pumpAndSettle();
        expect(t.getRect(sheet).center.dx, closeTo(bounds.width / 2, 1));
        expect(t.getRect(sheet).width, lessThan(bounds.width));
        expect(button(current).hitTestable(), findsOneWidget);
      }
      await click(t, 'Back');
      await click(t, 'Back');
      expect(t.getRect(chapters), original);
      await t.pumpWidget(const SizedBox());
    },
  );
  testWidgets('Recent Notes aligns with the first cover', (t) async {
    await openTablet(t, d: d);
    await click(t, 'Notebook');
    final title = t.getTopLeft(find.text('Recent Notes'));
    final cover = t.getTopLeft(find.byType(NoteCover).first);
    expect(title.dx, closeTo(cover.dx, 6));
    expect(title.dy, lessThan(cover.dy));
    await t.pumpWidget(const SizedBox());
  });
  testWidgets('Typing a question does not move the large tablet composer', (
    t,
  ) async {
    await openTablet(t, d: d);
    await click(t, 'Ask');
    final field = find.byType(EditableText).last;
    final start = t.getRect(field);
    await t.enterText(field, 'How are the two towns connected?');
    await t.pumpAndSettle();
    expect(t.getRect(field).center.dy, closeTo(start.center.dy, 1));
    expect(find.text('Catch me up').hitTestable(), findsNothing);
    await t.pumpWidget(const SizedBox());
  });
  testWidgets(
    'Chapter list keeps the same player and follows the selected text',
    (t) async {
      await openTablet(t, d: d);
      await click(t, 'Details');
      await click(t, 'Listen');
      final controls = find.byType(ListeningControls);
      final player = t.widget<ListeningControls>(controls).player;
      final first = player.track.text;
      final chapter = find.byType(ReadingIndex);
      final play = button('Play');
      await click(t, 'Contents');
      expect(t.getRect(controls).right, lessThan(t.getRect(chapter).left));
      expect(
        find.descendant(
          of: chapter,
          matching: find.textContaining(RegExp(r'\d+ min')),
        ),
        findsNothing,
      );
      expect(play.hitTestable(), findsOneWidget);
      await click(t, 'Bookmarks');
      t.view.physicalSize = size.flipped;
      await t.pumpAndSettle();
      expect(play.hitTestable(), findsNothing);
      expect(button('Bookmarks').hitTestable(), findsOneWidget);
      t.view.physicalSize = size;
      await t.pumpAndSettle();
      await click(t, 'Chapters');
      await t.tap(find.text('The map room').hitTestable());
      await t.pumpAndSettle();
      expect(chapter, findsNothing);
      expect(t.widget<ListeningControls>(controls).player, same(player));
      expect(t.getCenter(play).dx, closeTo(d.w / 2, 1));
      expect(player.r.section, 1);
      expect(player.track.text, player.r.text);
      expect(player.track.text, isNot(first));
      expect(player.playing, isFalse);
      await click(t, 'Contents');
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(chapter, findsNothing);
      expect(play.hitTestable(), findsOneWidget);
      expect(player.r.section, 1);
      await t.pumpWidget(const SizedBox());
    },
  );
}
