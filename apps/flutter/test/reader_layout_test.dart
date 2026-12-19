import 'package:flutter/services.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chapter_scroll.dart';
import 'package:wordperch_playground/reader/chapter_surface.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_layout.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;

void main() {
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
            expect(
              t.getTopLeft(surfaces.last).dx - t.getTopRight(surfaces.first).dx,
              64,
            );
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
