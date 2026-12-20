import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

Future<void> openPhone(WidgetTester t) async {
  const d = Display.phone;
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final font in ['Inter', 'Newsreader']) {
      await (FontLoader(
        font,
      )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
    }
  });

  testWidgets(
    'Page and Focus switch through the same bar without starting playback',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final session = t.widget<PageBody>(find.byType(PageBody)).reader;
      await click(t, 'Reading mode');
      await click(t, 'Focus');
      expect(session.focus, isTrue);
      WordMetrics currentWord() =>
          t.widget<FocusWord>(find.byType(FocusWord)).metrics;
      expect(currentWord().serif, isTrue);
      expect(session.look.get('focusFont'), isNull);
      session.adjust('focusFont', 'inter');
      await t.pumpAndSettle();
      expect(currentWord().serif, isFalse);
      expect(session.playing, isFalse);
      await click(t, 'Reading mode');
      expect(find.text('Focus'), findsOneWidget);
      expect(
        find.descendant(of: find.byType(ReadingDock), matching: button('Page')),
        findsOneWidget,
      );
      final start = t.getCenter(button('Focus'));
      final target = t.getCenter(button('Page'));
      await t.dragFrom(start, target - start);
      await t.pumpAndSettle();
      expect(session.focus, isFalse);
      expect(session.playing, isFalse);
      expect(t.widget<PageBody>(find.byType(PageBody)).reader, same(session));
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('Docked phone book has one player on Details and Home', (
    t,
  ) async {
    await openPhone(t);
    final next = button('The Last Light');
    final first = t.getTopLeft(next);
    await click(t, 'Details');
    await click(t, 'Listen');
    final session = t.widget<ListenView>(find.byType(ListenView)).reader;
    await click(t, 'Minimize');
    final mini = find.byType(MiniPlayer);
    expect(t.widget<MiniPlayer>(mini).item.player.r, same(session));
    expect(button('Listen'), findsNothing);
    expect(button('Resume'), findsNothing);
    expect(button('Continue listening').hitTestable(), findsOneWidget);
    expect(button('Chapter 1').hitTestable(), findsOneWidget);
    await t.tap(button('Home'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 70));
    expect(find.byType(BookDetails), findsNothing);
    expect(mini, findsOneWidget);
    expect(t.widget<MiniPlayer>(mini).item.player.r, same(session));
    await t.pumpAndSettle();
    expect(button('Continue reading'), findsNothing);
    expect(button('Details').hitTestable(), findsOneWidget);
    expect(t.getTopLeft(next).dy, lessThan(first.dy - 44));
    expect(t.getTopLeft(mini).dy - t.getTopLeft(next).dy, greaterThan(110));
    await click(t, 'Details');
    expect(button('Listen'), findsNothing);
    await click(t, 'Back');
    await click(t, 'Continue listening');
    expect(t.widget<ListenView>(find.byType(ListenView)).reader, same(session));
    expect(button('Play').hitTestable(), findsOneWidget);
    await click(t, 'Minimize');
    await t.tapAt(t.getTopLeft(next) + const Offset(44, 28));
    await t.pumpAndSettle();
    expect(button('Resume').hitTestable(), findsOneWidget);
    expect(button('Listen').hitTestable(), findsOneWidget);
    expect(t.widget<MiniPlayer>(mini).item.player.r, same(session));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'The phone mode selector unfolds inside one anchored reading bar',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final page = find.byType(PageBody);
      final body = t.getRect(page);
      await t.tapAt(body.center);
      await t.pump(const Duration(milliseconds: 370));
      await t.pumpAndSettle();
      final bar = find.byType(ReadingDock);
      final closed = t.getRect(bar);
      final heading = find.text('The River Gate').hitTestable();
      expect(t.getCenter(heading).dx, closeTo(Display.phone.w / 2, 1));
      await t.tap(button('Reading mode'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 100));
      final halfway = t.getRect(bar);
      await t.pumpAndSettle();
      final open = t.getRect(bar);
      expect(halfway.height, greaterThan(closed.height));
      expect(halfway.height, lessThan(open.height));
      expect(halfway.bottom, closeTo(closed.bottom, 1));
      expect(open.bottom, closeTo(closed.bottom, 1));
      expect(t.getRect(page), body);
      expect(
        find.descendant(of: bar, matching: find.byType(GlassSurface)),
        findsOneWidget,
      );
      expect(find.text('Page'), findsOneWidget);
      for (final name in [
        'Page',
        'Focus',
        'Listen',
        'Contents',
        'X-Ray',
        'Reading mode',
      ]) {
        final target = t.getRect(button(name).hitTestable());
        expect(target.shortestSide, greaterThanOrEqualTo(44));
      }
      final drag = await t.startGesture(t.getCenter(button('Page')));
      await drag.moveBy(const Offset(-100, 0));
      await drag.cancel();
      await t.pumpAndSettle();
      expect(t.getRect(bar), open);
      await click(t, 'Reading mode');
      expect(t.getRect(bar), closed);
      expect(find.text('Page'), findsOneWidget);
      await click(t, 'Reading mode');
      await click(t, 'Listen');
      expect(button('Play').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
}
