import 'dart:ui' show PointerDeviceKind;

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoPageTransition;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chapter_scroll.dart';
import 'package:wordperch_playground/reader/chapter_surface.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/reader/page_turn.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;

void main() {
  for (final reduced in [false, true]) {
    testWidgets(
      'linked passage preserves the note underneath, reduced motion $reduced',
      (t) async {
        const note = Key('note');
        const page = Key('source');
        await t.pumpWidget(const MaterialApp(home: Scaffold(key: note)));
        final navigator = Navigator.of(t.element(find.byKey(note)));
        navigator.push(
          ReaderRoute<void>(
            settings: const RouteSettings(),
            listening: false,
            reduced: reduced,
            linkedPassage: true,
            builder: (_) => const Scaffold(key: page),
          ),
        );
        await t.pump();
        await t.pump(const Duration(milliseconds: 90));
        final moving = find.ancestor(
          of: find.byKey(page),
          matching: find.byType(CupertinoPageTransition),
        );
        expect(moving, reduced ? findsNothing : findsOneWidget);
        expect(
          t.getTopLeft(find.byKey(page)).dx,
          reduced ? equals(0) : greaterThan(0),
        );
        await t.pumpAndSettle();
        navigator.pop();
        await t.pump();
        await t.pump(const Duration(milliseconds: 90));
        if (!reduced) {
          expect(t.getTopLeft(find.byKey(page)).dx, greaterThan(0));
          expect(find.byKey(note), findsOneWidget);
        }
        await t.pumpAndSettle();
        expect(find.byKey(page), findsNothing);
        expect(find.byKey(note), findsOneWidget);
      },
    );
  }
  test(
    'Incremental preparation preserves deep chapter lines and page boundaries',
    () {
      final source = List.generate(
        440,
        (i) => 'Line $i of a long chapter',
      ).join('\n');
      final offset = source.indexOf('Line 390');
      PageLayout layout() => PageLayout(
        source,
        const TextStyle(fontSize: 16, height: 1.25),
        TextScaler.noScaling,
        const Size(320, 280),
      );
      final direct = layout();
      for (final continuous in [true, false]) {
        final prepared = layout();
        var steps = 0;
        while (!prepared.prepareStep(offset, continuous: continuous)) {
          expect(++steps, lessThan(440));
        }
        expect(steps, greaterThan(1));
        expect(prepared.page(offset), direct.page(offset));
        expect(
          prepared.geometry.position(offset),
          direct.geometry.position(offset),
        );
        expect(prepared.prepareStep(offset, continuous: continuous), isTrue);
      }
    },
  );
  testWidgets('passage arrival includes context without simulating a scroll', (
    t,
  ) async {
    const size = Size(320, 280);
    final source = List.generate(140, (i) => 'Line $i').join('\n');
    final layout = PageLayout(
      source,
      const TextStyle(fontSize: 16, height: 1.25),
      TextScaler.noScaling,
      size,
    );
    for (final line in [1, 7, 16, 71]) {
      final target = source.indexOf('Line $line\n');
      final movements = <int>[];
      int? first, last;
      await t.pumpWidget(
        MaterialApp(
          home: Center(
            child: SizedBox.fromSize(
              size: size,
              child: ChapterScroll(
                layout,
                target,
                (_, _) => const SizedBox.expand(),
                const SizedBox(height: 80),
                (range, moved) {
                  first = range.start;
                  last = range.end;
                  if (moved) movements.add(range.start);
                },
                key: ValueKey(line),
                showContext: true,
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(first, lessThan(target));
      expect(last, greaterThan(target));
      expect(movements, isEmpty);
    }
  });
  testWidgets(
    'a mouse drag selects text in the same spread that accepts touch swipes',
    (t) async {
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      r.adjust('layout', 'pages');
      await t.pumpAndSettle();
      final editor = find.byType(EditableText).first;
      final position = t.getTopLeft(editor) + const Offset(12, 12);
      final mouse = await t.startGesture(
        position,
        kind: PointerDeviceKind.mouse,
      );
      await mouse.moveBy(const Offset(65, 0));
      await mouse.moveBy(const Offset(100, 0));
      await mouse.up();
      await t.pump();
      expect(
        t.widget<EditableText>(editor).controller.selection.isCollapsed,
        isFalse,
      );
      expect(r.offset, 0);
      expect(find.byType(PageSwipe), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
    variant: TargetPlatformVariant.only(TargetPlatform.linux),
  );

  testWidgets('reduced motion replaces a page with no outgoing layer', (
    t,
  ) async {
    Widget frame(int index) => MediaQuery(
      data: const MediaQueryData(disableAnimations: true),
      child: Directionality(
        textDirection: TextDirection.ltr,
        child: PageFade(start: index, child: Text('Page $index')),
      ),
    );
    await t.pumpWidget(frame(1));
    await t.pumpWidget(frame(2));
    expect(find.text('Page 1'), findsNothing);
    expect(find.text('Page 2'), findsOneWidget);
    expect(find.byType(FadeTransition), findsNothing);
  });

  testWidgets(
    'A tablet page turn works with controls open and only dismisses them on commitment',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(800, 1280);
      addTearDown(t.view.reset);
      final api = fixture();
      addTearDown(api.close);
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
      reader.adjust('layout', 'pages');
      reader.seek(0);
      await t.pumpAndSettle();
      const point = Offset(480, 548);
      const distance = Offset(-230, 0);
      await t.tapAt(point);
      await t.pump(const Duration(milliseconds: 400));
      await t.pumpAndSettle();
      final mode = find.byType(ReadingDock);
      expect(mode, findsOneWidget);
      final first = reader.visiblePage!;
      final gesture = await t.startGesture(point);
      await gesture.moveBy(distance);
      await gesture.cancel();
      await t.pumpAndSettle();
      expect(mode, findsOneWidget);
      expect(reader.offset, 0);
      final reverse = await t.startGesture(point);
      await reverse.moveBy(distance);
      await reverse.moveTo(point);
      await reverse.up();
      await t.pumpAndSettle();
      expect(mode, findsOneWidget);
      expect(reader.offset, 0);
      await t.dragFrom(point, distance);
      await t.pumpAndSettle();
      expect(mode, findsNothing);
      expect(reader.offset, first.end);
      await t.dragFrom(point + distance, -distance);
      await t.pumpAndSettle();
      expect(reader.offset, 0);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('the end of a chapter can be revisited mid-turn', (t) async {
    await t.pumpWidget(ReaderApplication(fixture()));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    final r = t.widget<PageBody>(find.byType(PageBody)).reader;
    r.adjust('layout', 'pages');
    await t.pumpAndSettle();
    final last = r.text.length - 1;
    for (final offset in [last, 0, last]) {
      r.seek(offset);
      await t.pump();
      await t.pump(const Duration(milliseconds: 75));
      expect(t.takeException(), isNull);
      expect(r.visiblePage!.start, lessThanOrEqualTo(offset));
      expect(r.visiblePage!.end, greaterThan(offset));
    }
    await t.pumpAndSettle();
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'every two-page spread returns to its previous offset and preserves the text',
    (t) async {
      const line = 'The lantern lit a path across the water. 🌊 ';
      final source = line * 31;
      final page = PageLayout(
        source,
        const TextStyle(fontSize: 18),
        TextScaler.noScaling,
        const Size(280, 140),
      );
      var at = 0, prev = 0;
      while (at < source.length) {
        final spread = page.page(at, columns: 2);
        expect(spread.start, at);
        expect(spread.previous, prev);
        expect(spread.end, greaterThan(at));
        final first = page.page(at);
        if (first.end < source.length) {
          expect(page.page(first.end, columns: 2), spread);
          expect(page.page(first.end).end, spread.end);
        }
        expect(page.page(spread.end - 1, columns: 2), spread);
        prev = at;
        at = spread.end;
      }
      expect(page.page(at, columns: 2).end, source.length);
    },
  );
  for (final d in Display.values) {
    if (!d.couch) {
      testWidgets(
        '${d.name} slow page turns respect reversal, cancellation and selection',
        (t) async {
          t.view.devicePixelRatio = 1;
          t.view.physicalSize = Size(d.w, d.h);
          addTearDown(t.view.reset);
          await t.pumpWidget(ReaderApplication(fixture()));
          await t.pumpAndSettle();
          await click(t, 'Continue reading');
          final r = t.widget<PageBody>(find.byType(PageBody)).reader;
          r.adjust('layout', 'pages');
          r.seek(0);
          await t.pumpAndSettle();
          final page = find.byType(PageFade);
          final position = t.getCenter(page);
          final first = r.visiblePage!;
          final pull = Offset(t.getSize(page).width * .28, 0);
          final start = position + pull / 2;
          final reversed = await t.startGesture(start);
          await reversed.moveBy(-pull);
          await reversed.moveTo(start);
          await reversed.up();
          await t.pumpAndSettle();
          expect(r.offset, 0);
          final cancelled = await t.startGesture(start);
          await cancelled.moveBy(-pull);
          await cancelled.cancel();
          await t.pumpAndSettle();
          expect(r.offset, 0);
          final slow = await t.startGesture(start);
          await slow.moveBy(-pull);
          await t.pump(const Duration(milliseconds: 700));
          await slow.up();
          await t.pump();
          await t.pump(const Duration(milliseconds: 95));
          expect(r.offset, first.end);
          final layers = find.descendant(
            of: page,
            matching: find.byType(FadeTransition),
          );
          expect(layers, findsNWidgets(2));
          expect(
            t.widget<FadeTransition>(layers.first).opacity.value,
            inExclusiveRange(0, 1),
          );
          await t.pumpAndSettle();
          expect(layers, findsOneWidget);
          await t.flingFrom(start - pull, pull, 850);
          await t.pumpAndSettle();
          expect(r.offset, 0);
          final text = t.widget<SelectableText>(
            find.byType(SelectableText).first,
          );
          text.onSelectionChanged!(
            const TextSelection(baseOffset: 2, extentOffset: 6),
            SelectionChangedCause.longPress,
          );
          await t.pump();
          await t.dragFrom(start, -pull);
          await t.pumpAndSettle();
          expect(r.offset, 0);
          await t.pumpWidget(const SizedBox.shrink());
        },
      );
    }
    testWidgets(
      '${d.name} chapter position follows scroll and page layout without moving on resize',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
        await t.pumpAndSettle();
        await click(t, 'Continue reading');
        final r = t.widget<PageBody>(find.byType(PageBody)).reader;
        final list = find.byType(ChapterScroll);
        final surfaces = find.byType(ChapterSurface);
        if (d.couch) {
          expect(list, findsOneWidget);
          expect(surfaces, findsWidgets);
          await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
          await t.pumpAndSettle();
          expect(r.offset, greaterThan(0));
        } else {
          expect(list, findsOneWidget);
          final initial = r.offset;
          final p = t.getCenter(list);
          await t.timedDragFrom(
            p,
            const Offset(0, -120),
            const Duration(milliseconds: 500),
          );
          await t.pumpAndSettle();
          expect(r.offset, greaterThan(initial));
          expect(r.visiblePage!.start, r.offset);
          final anchor = r.offset;
          void keepsPlace() {
            expect(r.offset, anchor);
            expect(r.visiblePage!.start, lessThanOrEqualTo(anchor));
            expect(r.visiblePage!.end, greaterThan(anchor));
          }

          r.adjust('layout', 'pages');
          await t.pumpAndSettle();
          keepsPlace();
          expect(list, findsNothing);
          expect(surfaces, findsNWidgets(d.w >= 980 ? 2 : 1));
          if (d.w >= 980) {
            final first = t.widget<ChapterSurface>(surfaces.first);
            final second = t.widget<ChapterSurface>(surfaces.last);
            expect(first.end, second.start);
            double gutter() =>
                t.getTopLeft(surfaces.last).dx -
                t.getTopRight(surfaces.first).dx;
            final largeSpread = d == Display.large || d == Display.web;
            expect(gutter(), largeSpread ? 120 : 64);
            if (largeSpread) {
              final margin = d == Display.web ? 135 : 98;
              expect(t.getRect(surfaces.first).width, 525);
              expect(t.getRect(surfaces.first).left, margin);
              expect(t.getRect(surfaces.last).right, d.w - margin);
              r.adjust('margins', 'narrow');
              await t.pumpAndSettle();
              keepsPlace();
              expect(gutter(), 64);
              expect(t.getRect(surfaces.first).width, greaterThan(525));
            }
          }
          t.view.physicalSize = const Size(979, 790);
          await t.pumpAndSettle();
          keepsPlace();
          expect(surfaces, findsOneWidget);
          t.view.physicalSize = const Size(980, 790);
          await t.pumpAndSettle();
          keepsPlace();
          expect(surfaces, findsNWidgets(2));
          r.adjust('columns', '1');
          await t.pumpAndSettle();
          keepsPlace();
          expect(surfaces, findsOneWidget);
          r.adjust('layout', 'scroll');
          await t.pumpAndSettle();
          keepsPlace();
          r.adjust('textScale', '1.35');
          await t.pumpAndSettle();
          keepsPlace();
          r.seek(r.text.length ~/ 2);
          await t.pumpAndSettle();
          expect(r.visiblePage!.start, lessThanOrEqualTo(r.offset));
          expect(r.visiblePage!.end, greaterThan(r.offset));
          r.seek(0);
          await t.pumpAndSettle();
          expect(r.visiblePage!.start, 0);
        }
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}
