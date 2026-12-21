import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/app/navigation.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/playground.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'review_test.dart' show button, start;

Future<void> click(WidgetTester tester, String name) async {
  if (button(name).hitTestable().evaluate().isEmpty) {
    await tester.ensureVisible(button(name).first);
    await tester.pumpAndSettle();
  }
  final target = button(name).hitTestable().first;
  await tester.tap(target);
  await tester.pumpAndSettle();
}

Future<void> visit(
  WidgetTester t,
  Display d,
  Destination target, {
  int id = 0,
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    Playground(
      d,
      Scene.home,
      target: target,
      item: id,
      still: true,
      key: UniqueKey(),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  for (final (preset, columns) in [
    (Display.phone, 3),
    (Display.small, 3),
    (Display.landscape, 5),
    (Display.pad, 5),
    (Display.tablet, 7),
    (Display.android, 5),
    (Display.slate, 7),
    (Display.mini, 7),
    (Display.large, 7),
    (Display.web, 7),
    (Display.compact, 4),
    (Display.tv, 5),
  ]) {
    testWidgets('${preset.name} search follows the poster layout', (t) async {
      await visit(t, preset, Destination.find);
      final grid = t.widget<GridView>(find.byType(GridView).last);
      final delegate =
          grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount;
      expect(delegate.crossAxisCount, columns);
      expect(
        delegate.crossAxisSpacing,
        preset.couch
            ? 26
            : preset.w < 600
            ? 11
            : 16,
      );
      expect(delegate.mainAxisSpacing, delegate.crossAxisSpacing);
    });
  }

  for (final d in [Display.tablet, Display.web, Display.tv]) {
    testWidgets(
      '${d.name} discovery preserves recording credits and controls',
      (t) async {
        await visit(t, d, Destination.mix);
        expect(find.text('Salt & Stars'), findsOneWidget);
        expect(
          find.text(d.couch ? 'Etta Bell' : 'Read by Etta Bell'),
          findsOneWidget,
        );
        const right = 'Scroll Your books right';
        const left = 'Scroll Your books left';
        expect(button(left), findsNothing);
        if (d == Display.web) {
          await click(t, right);
          await click(t, left);
          expect(button(left), findsNothing);
        } else {
          expect(button(right), findsNothing);
        }
        await click(t, 'Salt & Stars');
        expect(find.text('Salt & Stars'), findsWidgets);
      },
    );
  }

  testWidgets('Edit Home opens the same preferences as the tour', (t) async {
    await visit(t, Display.phone, Destination.mix);
    await click(t, 'Edit Home');
    expect(find.text('Your shelves'), findsOneWidget);
    await click(t, 'Next selection');
    expect(find.text('Worlds after dark'), findsOneWidget);
    await click(t, 'Show audio');
    expect(find.text('Audio rows'), findsOneWidget);
    await click(t, 'See Home');
    expect(button('Resume'), findsOneWidget);
  });

  test('branch continuation, detail identity and root back behavior', () {
    final data = Session();
    final nav = AppNavigation(data, report: (_) {});
    nav.reset(Scene.home);
    nav.select(Branch.library);
    nav.go(Destination.find);
    nav.go(Destination.detail, id: 15);
    nav.go(Destination.series, id: 15);
    nav.go(Destination.detail, id: 16);
    nav.select(Branch.ask);
    nav.go(Destination.sceneChat);
    nav.select(Branch.library);
    expect(data.book, 16);
    nav.back();
    nav.back();
    expect(data.book, 15);
    nav.select(Branch.library);
    expect(nav.current.target, Destination.libraryPage);
    nav.back();
    expect(nav.current.target, Destination.home);
    nav.select(Branch.ask);
    expect(nav.current.target, Destination.sceneChat);
    nav.reset(Scene.home);
    expect(nav.stack(Branch.ask), isEmpty);
    nav.dispose();
    data.dispose();
  });
  for (final d in Display.values) {
    for (final target in [
      Destination.libraryPage,
      Destination.genre,
      Destination.collection,
      Destination.scan,
      Destination.page,
      Destination.listen,
      Destination.player,
      Destination.timer,
      Destination.sound,
      Destination.sceneBio,
      Destination.scenePassage,
      Destination.sceneBond,
      Destination.sceneExplore,
      Destination.fresh,
      Destination.find,
      Destination.author,
      Destination.series,
      Destination.audio,
      Destination.podcast,
      Destination.mix,
    ]) {
      testWidgets('${d.name} ${target.name} can open directly', (t) async {
        await visit(t, d, target, id: target == Destination.series ? 15 : 0);
        expect(t.takeException(), isNull);
        expect(find.byType(Scaffold), findsOneWidget);
      });
    }
    testWidgets('${d.name} shelf to credit, series and undo', (t) async {
      await start(t, d, Scene.home, still: true);
      await click(t, 'Library');
      await click(t, 'The River Gate');
      await click(t, 'View The Harbour novels');
      await click(t, 'Mark as read');
      expect(button('Undo'), findsOneWidget);
      await click(t, 'Undo');
      expect(button('Undo'), findsNothing);
      await click(t, 'About Mae Linden');
      await click(t, 'Search by title or series');
      await t.enterText(find.byType(TextField), 'Signal Fire');
      await t.pumpAndSettle();
      await click(t, 'Signal Fire');
      expect(find.text('Signal Fire'), findsWidgets);
      await click(t, 'Back');
      expect(find.text('Signal Fire'), findsWidgets);
    });
  }
  testWidgets(
    'platform back dismisses the sheet before popping its route or tab',
    (t) async {
      await start(t, Display.phone, Scene.home, still: true);
      await click(t, 'Library');
      await click(t, 'Search library');
      await click(t, 'Search options');
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Search options'), findsOneWidget);
      expect(button('Table view'), findsNothing);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Library options'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Resume'), findsOneWidget);
    },
  );
  testWidgets('web search retains results on return', (t) async {
    await start(t, Display.web, Scene.home, still: true);
    await click(t, 'Search library');
    await t.enterText(find.byType(TextField), 'nroth line');
    await t.pumpAndSettle();
    await click(t, 'Did you mean “north line”?');
    await click(t, 'The North Line');
    expect(button('Up next · Cold Iron'), findsOneWidget);
    await click(t, 'Back');
    expect(find.text('north line'), findsOneWidget);
  });
  testWidgets('TV search keeps typing and editing keys together', (t) async {
    await visit(t, Display.tv, Destination.find);
    String query() =>
        t.widget<TextField>(find.byType(TextField)).controller!.text;
    final first = t.getRect(button('a'));
    expect(first.size, const Size(61, 62));
    expect(t.getRect(button('Space')).top - t.getRect(button('z')).bottom, 12);
    expect(t.getRect(button('Space')).left, first.left);
    expect(t.getSize(button('ABC')), const Size(200, 54));
    await click(t, 'Space');
    expect(query(), isEmpty);
    await click(t, 'b');
    await click(t, 'Space');
    await click(t, 'Space');
    expect(query(), 'b ');
    await click(t, '123');
    expect(button('a'), findsNothing);
    expect(button('&'), findsNothing);
    expect(t.getRect(button('Space')).top - t.getRect(button('0')).bottom, 12);
    await click(t, '1');
    expect(query(), 'b 1');
    await click(t, 'Delete');
    expect(query(), 'b ');
    await click(t, 'Clear all');
    expect(query(), isEmpty);
    await click(t, 'ABC');
    expect(button('a'), findsOneWidget);
  });
  testWidgets(
    'TV search highlights the focused letter and follows the remote',
    (t) async {
      await visit(t, Display.tv, Destination.find);
      FontWeight? weight(String key) => t
          .widget<Text>(
            find.descendant(of: button(key), matching: find.byType(Text)),
          )
          .style
          ?.fontWeight;
      expect(weight('a'), FontWeight.w600);
      expect(weight('b'), FontWeight.w400);
      for (final key in [
        LogicalKeyboardKey.arrowRight,
        LogicalKeyboardKey.select,
        LogicalKeyboardKey.arrowDown,
        LogicalKeyboardKey.select,
      ]) {
        await t.sendKeyEvent(key);
        await t.pumpAndSettle();
      }
      expect(weight('a'), FontWeight.w400);
      expect(weight('h'), FontWeight.w600);
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'bh',
      );
    },
  );
  testWidgets('TV keyboard accepts Select, hides private search', (t) async {
    await visit(t, Display.tv, Destination.find);
    await t.sendKeyEvent(LogicalKeyboardKey.select);
    await t.pumpAndSettle();
    expect(t.widget<TextField>(find.byType(TextField)).controller!.text, 'a');
    await click(t, 'Search options');
    expect(button('Include my notes'), findsNothing);
  });
}
