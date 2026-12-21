import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/print_layout.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/print_image.dart';
import 'package:wordperch_playground/reader/print_scroll.dart';
import 'package:wordperch_playground/reader/printed_reader.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  final layout = PrintLayout(
    pages: const [
      PrintedPage('a', 0, 600, 800),
      PrintedPage('b', 0, 600, 800),
      PrintedPage('b', 395, 600, 800),
    ],
    widths: [720, 480, 1080],
    hasText: true,
  );
  test('PDF page, excerpt and UTF-16 positions survive text view', () {
    expect(layout.pageOf('b', 394), 1);
    expect(layout.pageOf('b', 395), 2);
    expect(layout.widthFor(721), 1080);
    expect(layout.widthFor(1400), 1080);
    const words = [
      PrintedWord(395, 398, .1, .2, .1, .04, 'The'),
      PrintedWord(399, 403, .24, .2, .1, .04, 'Tide'),
      PrintedWord(404, 409, .1, .5, .2, .04, 'turns'),
    ];
    expect(PrintedWord.closest(words, .31, .21), 1);
    expect(PrintedWord.passage(words, 2, 1), (start: 399, end: 409));
    expect(markOn(layout, 2, 0, words), (
      href: 'b',
      offset: 395,
      excerpt: 'The Tide turns',
    ));
    expect(markOn(layout, 2, .4, words), (
      href: 'b',
      offset: 404,
      excerpt: 'turns',
    ));
    expect(markDepth(layout, 1, words, 'b', 404), isNull);
    expect(markDepth(layout, 2, words, 'b', 404), .5);
  });
  test('standalone covers and spreads, scan bookmark units', () {
    const single = PrintedPage('p', 0, 480, 720);
    final comic = PrintLayout(
      pages: const [
        single,
        single,
        single,
        single,
        PrintedPage('wide', 0, 960, 720),
        single,
      ],
      widths: [480],
      hasText: false,
      comic: true,
      series: '  Sky Harbor ',
    );
    expect(comic.views(true), [
      [0],
      [1, 2],
      [3],
      [4],
      [5],
    ]);
    expect(comic.comicKey('id'), 'series:sky harbor');
    expect(markOn(comic, 4, .525, []), (
      href: 'wide',
      offset: 5250,
      excerpt: 'Page 5',
    ));
    expect(markDepth(comic, 4, [], 'wide', 5250), .525);
  });
  testWidgets(
    'A slow page turn never borrows another page and keeps its preview on return',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(834, 1194);
      addTearDown(t.view.reset);
      final pending = Completer<void>();
      final api = fixture(
        layout: 'comic',
        intercept: (request) async {
          if (request.url.path.endsWith('/editions/e/pages/2')) {
            await pending.future;
          }
          return null;
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await t.tap(button('Next page'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 80));
      expect(find.text('Page 2 of 4'), findsOneWidget);
      expect(find.byType(CircularProgressIndicator), findsNothing);
      expect(t.widget<PrintImage>(find.byType(PrintImage)).initial, isNull);
      pending.complete();
      await t.pumpAndSettle();
      await click(t, 'Previous page');
      final current = t.widget<PrintImage>(find.byType(PrintImage));
      expect(current.index, 0);
      expect(current.initial, isNotNull);
    },
  );
  for (final (d, layout) in [
    (Display.compact, 'comic'),
    (Display.compact, 'pdf-scan'),
    (Display.phone, 'comic'),
  ]) {
    testWidgets(
      '${d.name} $layout prepares one turn without moving the reader',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final requests = <int>[];
        final api = fixture(
          layout: layout,
          intercept: (request) async {
            if (request.url.path.contains('/editions/e/pages/')) {
              requests.add(int.parse(request.url.pathSegments.last));
            }
            return null;
          },
        );
        await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
        await t.pumpAndSettle();
        await click(t, 'Continue reading');
        expect(requests, [1, 2]);
        expect(find.text('1 / 4'), findsOneWidget);
        Finder second({bool offstage = false}) => find.byWidgetPredicate(
          (w) => w is PrintImage && w.index == 1,
          skipOffstage: !offstage,
        );
        final prepared = t.state(second(offstage: true));
        if (layout == 'comic') expect(second(), findsNothing);
        await click(t, 'Next page');
        expect(t.state(second()), same(prepared));
        expect(find.text('2 / 4'), findsOneWidget);
        expect(requests, [1, 2, 3]);
        await t.pumpWidget(const SizedBox());
        await t.pumpAndSettle();
      },
    );
  }
  for (final d in Display.values) {
    for (final layout in ['pdf-scan', 'comic', 'pdf']) {
      testWidgets('$layout on ${d.name}', (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        if (d == Display.phone) {
          t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
        }
        addTearDown(t.view.reset);
        await t.pumpWidget(
          presetWindow(
            d,
            ReaderApplication(fixture(layout: layout, tv: d.couch)),
          ),
        );
        await t.pumpAndSettle();
        await click(t, 'Continue reading');
        if (layout == 'pdf') {
          if (d.couch) {
            await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
            await t.pumpAndSettle();
          }
          await click(t, 'Display');
          if (d.couch) await click(t, 'More display settings');
          await t.tap(find.text('Original pages'));
          await t.pumpAndSettle();
        }
        expect(find.byType(PrintedReader), findsOneWidget);
        expect(button('Play'), findsNothing);
        expect(find.text('1 / 4'), findsOneWidget);
        if (d == Display.phone && layout != 'comic') {
          final pages = find.byType(PrintScroll);
          expect(t.getRect(pages), Rect.fromLTWH(0, 0, d.w, d.h));
          final firstPage = find.byWidgetPredicate(
            (w) => w is PrintImage && w.index == 0,
          );
          expect(t.getTopLeft(firstPage).dy, d.top + 104);
          expect(
            t.getBottomRight(button('Next page')).dy,
            lessThanOrEqualTo(d.h - d.bottom),
          );
          await t.dragFrom(const Offset(151, 452), const Offset(0, -220));
          await t.pumpAndSettle();
          expect(t.getRect(firstPage).top, lessThan(0));
          expect(t.getRect(pages).bottom, d.h);
        }
        if (d.sidePanels && layout != 'comic') {
          final original = find.byWidgetPredicate(
            (w) => w is PrintImage && w.index == 0,
          );
          final page = t.getRect(original);
          expect(page.top, greaterThan(44));
          expect(page.bottom, lessThan(d.h - 44));
          await click(t, 'Fit width');
          expect(t.getSize(original).height, greaterThan(page.height));
          await click(t, 'Fit page');
          expect(t.getRect(original), page);
        }
        if (d.couch) {
          await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
          await t.pumpAndSettle();
        } else {
          await click(t, 'Next page');
        }
        expect(find.text('2 / 4'), findsOneWidget);
        expect(
          find.byWidgetPredicate((w) => w is PrintImage && w.index == 1),
          findsOneWidget,
        );
        await click(t, 'Zoom in');
        expect(find.text('2 / 4'), findsOneWidget);
        if (layout == 'comic') {
          await click(t, 'Display');
          await t.tap(find.text('Right to left'));
          await t.pumpAndSettle();
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
          expect(find.text('2 / 4'), findsOneWidget);
        } else if (layout == 'pdf') {
          await click(t, 'Text view');
          expect(find.byType(PrintedReader), findsNothing);
          if (d.couch) {
            await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
            await t.pumpAndSettle();
          }
          await click(t, 'Display');
          if (d.couch) await click(t, 'More display settings');
          await t.tap(find.text('Original pages'));
          await t.pumpAndSettle();
          expect(find.text('2 / 4'), findsOneWidget);
        }
        await t.pumpWidget(const SizedBox());
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
      });
    }
  }
}
