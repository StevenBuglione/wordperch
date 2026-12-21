import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/workspace_frame.dart';
import 'package:wordperch_playground/ui/glass_tabs.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

void main() {
  for (final reduced in [true, false]) {
    testWidgets(
      'Only the visible shelf can receive a returning jacket (reduced motion $reduced)',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(402, 874);
        addTearDown(t.view.reset);
        t.platformDispatcher.accessibilityFeaturesTestValue =
            FakeAccessibilityFeatures(disableAnimations: reduced);
        addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
        await t.pumpWidget(ReaderApplication(fixture()));
        await t.pumpAndSettle();
        await click(t, 'Library');
        final jackets = find.byWidgetPredicate(
          (w) => w is Hero && w.tag == ('featured', 'test'),
          skipOffstage: false,
        );
        final sources = t
            .elementList(jackets)
            .where(
              (e) =>
                  e.findAncestorWidgetOfExactType<HeroMode>()?.enabled == true,
            );
        if (reduced) {
          expect(jackets, findsNothing);
        } else {
          expect(jackets, findsNWidgets(2));
          expect(
            sources.single.findAncestorWidgetOfExactType<CoverGrid>(),
            isNotNull,
          );
        }
        final before = t.getRect(button('The Lantern'));
        await click(t, 'The Lantern');
        if (reduced) expect(jackets, findsNothing);
        await t.binding.handlePopRoute();
        await t.pump();
        await t.pump(const Duration(milliseconds: 100));
        expect(t.takeException(), isNull);
        await t.pumpAndSettle();
        expect(t.getRect(button('The Lantern')), before);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('${d.name} shelves continue behind the protected tab bar', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      void checkShelf() {
        final page = t.widget<WorkspaceFrame>(find.byType(WorkspaceFrame));
        expect(t.getBottomLeft(find.byWidget(page.body)).dy, d.h);
        expect(
          t.getBottomLeft(find.byType(PhoneBar)).dy,
          lessThanOrEqualTo(d.h - d.bottom),
        );
      }

      checkShelf();
      await click(t, 'Library');
      checkShelf();
      await click(t, 'The Lantern');
      final details = find.byType(BookDetails);
      final page = find
          .descendant(of: details, matching: find.byType(SingleChildScrollView))
          .first;
      final tabs = find.descendant(
        of: details,
        matching: find.byType(GlassTabs),
      );
      expect(t.getBottomLeft(page).dy, d.h);
      expect(t.getBottomLeft(tabs).dy, lessThanOrEqualTo(d.h - d.bottom));
      await t.fling(page, const Offset(0, -580), 1900);
      await t.pumpAndSettle();
      final last = find
          .descendant(of: details, matching: find.text('Chapter 1'))
          .last;
      final nav = find.descendant(of: details, matching: button('Navigation'));
      if (d.short) {
        expect(nav.hitTestable(), findsOneWidget);
        expect(t.getBottomLeft(last).dy, lessThan(t.getTopLeft(nav).dy));
        await click(t, 'Navigation');
        expect(button('Library').hitTestable(), findsOneWidget);
      }
      expect(t.getBottomLeft(last).dy, lessThan(t.getTopLeft(tabs).dy));
      await t.pumpWidget(const SizedBox.shrink());
    });
  }

  testWidgets(
    'scroll reuses visible tiles while resize recomputes their size',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(1440, 900);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            intercept: (request) async {
              if (!request.url.path.endsWith('/books')) return null;
              return http.Response(
                jsonEncode({
                  'libraries': ['Stories'],
                  'books': [
                    for (int i = 0; i < 60; i++)
                      {
                        'id': 'book$i',
                        'title': 'Volume $i',
                        'library': 'Stories',
                        'status': 'unread',
                      },
                  ],
                  'counts': {
                    'all': 60,
                    'reading': 0,
                    'unread': 60,
                    'finished': 0,
                  },
                }),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      final tile = find.descendant(
        of: find.byType(CoverGrid),
        matching: find.byWidgetPredicate(
          (w) => w is BookCover && w.book.id == 'book1',
        ),
      );
      final initial = t.widget<BookCover>(tile);
      int columns() {
        final grid = t.widget<SliverGrid>(
          find.descendant(
            of: find.byType(CoverGrid),
            matching: find.byType(SliverGrid),
          ),
        );
        return (grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount)
            .crossAxisCount;
      }

      expect(columns(), 7);
      final y = t.getTopLeft(tile).dy;
      await t.drag(tile, const Offset(0, -86));
      await t.pumpAndSettle();
      expect(t.getTopLeft(tile).dy, lessThan(y));
      expect(t.widget<BookCover>(tile), same(initial));
      t.view.physicalSize = const Size(1000, 820);
      await t.pumpAndSettle();
      expect(t.widget<BookCover>(tile).height, isNot(initial.height));
      expect(columns(), 6);
      for (final width in [1024.0, 1194.0, 1280.0, 1366.0, 1440.0]) {
        t.view.physicalSize = Size(width, 834);
        await t.pumpAndSettle();
        expect(columns(), width == 1440 ? 7 : 6);
      }
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  for (final d in Display.values) {
    testWidgets('Home search returns to the same hero on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
      await t.pumpAndSettle();
      await click(t, 'Search');
      expect(button('Continue reading'), findsNothing);
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        if (d.mobile) {
          expect(button('Back'), findsNothing);
          final prompt =
              t.widget<TextField>(find.byType(TextField)).decoration!.hint!
                  as Text;
          expect(prompt.semanticsLabel, 'Books, series, authors and notes');
          expect(prompt.style?.fontSize, d == Display.phone ? 19 : 18);
          expect(prompt.style?.color, const Color(0xffa3a3ab));
          if (d == Display.small) expect(prompt.data, 'Search your library');
          await t.tap(find.byType(TextField));
          await t.pumpAndSettle();
          expect(button('Back').hitTestable(), findsOneWidget);
          await t.enterText(find.byType(TextField), 'lantern');
          await t.pump();
          await click(t, 'Clear search');
          expect(
            t.widget<TextField>(find.byType(TextField)).controller!.text,
            isEmpty,
          );
          expect(button('Clear search'), findsNothing);
          expect(t.testTextInput.isVisible, isTrue);
        }
        await click(t, 'Back');
      }
      expect(button('Continue reading'), findsOneWidget);
    });
    testWidgets('${d.name} catalogue status, sorting and search return', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final pages = <Uri>[];
      const book = {
        'id': 'test',
        'title': 'A winter lantern',
        'author': 'Arden Vale',
        'library': 'Stories',
        'progressPercent': 23,
        'status': 'reading',
      };
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              if (r.url.path.endsWith('/me/lists')) {
                return http.Response('', 503);
              }
              if (r.url.path.endsWith('/search')) {
                pages.add(r.url);
                return http.Response(
                  jsonEncode({
                    'query': r.url.queryParameters['query'],
                    'books': [book],
                  }),
                  200,
                );
              }
              if (!r.url.path.endsWith('/books')) return null;
              pages.add(r.url);
              return http.Response(
                jsonEncode({
                  'libraries': ['Stories'],
                  'books': [book, book],
                  'counts': {
                    'all': 123,
                    'reading': 9,
                    'unread': 83,
                    'finished': 31,
                  },
                  'syncing': {'done': 8, 'total': 17},
                }),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      expect(pages.last.path.contains('/display/'), d.couch);
      expect(find.byType(TextField), findsNothing);
      expect(button('Lists'), findsNothing);
      expect(find.text('123'), findsNothing);
      expect(find.textContaining('8 of 17 series'), findsOneWidget);
      expect(button('A winter lantern'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(CoverGrid),
          matching: find.text('Arden Vale'),
        ),
        findsOneWidget,
      );
      await t.tap(materialTooltip('More filters'));
      await t.pumpAndSettle();
      expect(find.text('123'), findsOneWidget);
      await t.tap(find.text('Reading'));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters['status'], 'reading');
      await t.tap(materialTooltip('Sort by Recently added'));
      await t.pumpAndSettle();
      if (d.couch) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
        await t.sendKeyEvent(LogicalKeyboardKey.select);
      } else {
        await t.tap(find.text('Title').hitTestable().last);
      }
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('sort', 'title'));
      expect(pages.last.queryParameters, containsPair('status', 'reading'));
      await t.tap(materialTooltip('More filters'));
      await t.pumpAndSettle();
      await t.tap(find.text('Not started'));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('status', 'unread'));
      await click(t, 'Search');
      await t.enterText(find.byType(TextField), 'winter');
      await t.pump(const Duration(milliseconds: 370));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('query', 'winter'));
      await click(t, 'Library');
      expect(find.byType(TextField), findsNothing);
      expect(button('A winter lantern'), findsOneWidget);
      expect(materialTooltip('Sort by Title'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
