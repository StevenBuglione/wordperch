import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/focus/appearance.dart';
import 'package:wordperch_playground/reader/focus/pace_scale.dart';
import 'package:wordperch_playground/reader/focus/speed.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/phone_book_actions.dart';
import 'package:wordperch_playground/reader/phone_xray_panel.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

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

Future<void> loadPhoneFonts() async {
  for (final font in ['Inter', 'Newsreader']) {
    await (FontLoader(
      font,
    )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  testWidgets(
    'Landscape keeps Resume and Details above the tabs at double text size',
    (t) async {
      await openPhone(t);
      const d = Display.landscape;
      t.view.physicalSize = Size(d.w, d.h);
      t.view.padding = FakeViewPadding(
        left: d.side,
        right: d.side,
        bottom: d.bottom,
      );
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await t.pumpAndSettle();
      final top = t.getTopLeft(button('Home').last).dy;
      for (final name in ['Continue reading', 'Details']) {
        final target = button(name).first;
        expect(target.hitTestable(), findsOneWidget);
        expect(t.getBottomRight(target).dy, lessThan(top));
      }
      await t.tap(button('Details').first);
      await t.pumpAndSettle();
      expect(button('Resume').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'The first shelf frame uses the returning book mode while preferences reload',
    (t) async {
      await openPhone(t);
      final actions = t.widget<PhoneBookActions>(find.byType(PhoneBookActions));
      final session = actions.session;
      expect(button('Listen'), findsOneWidget);
      session.returningToShelf(actions.book.id, ReadingWay.listen);
      expect(session.returningWay('another'), isNull);
      session.refresh();
      await t.pump();
      expect(button('Continue listening'), findsOneWidget);
      expect(button('Listen'), findsNothing);
      await t.pumpAndSettle();
      expect(session.returningWay(actions.book.id), isNull);
      expect(button('Listen'), findsOneWidget);
    },
  );

  testWidgets(
    'Leaving Focus keeps the paused line in view without moving the saved offset',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      await click(t, 'Reading mode');
      await click(t, 'Focus');
      final at = r.text.indexOf('traced');
      expect(at, greaterThan(0));
      r.seek(at);
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await click(t, 'Page');
      expect(r.offset, at);
      expect(r.visiblePage!.start, 0);
      expect(r.visiblePage!.end, greaterThan(at));
      expect(r.playing, isFalse);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  testWidgets('The page menu opens at More and dismisses on a downward pull', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Continue reading');
    await t.tapAt(t.getCenter(find.byType(PageBody)));
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    final origin = t.getRect(button('More').hitTestable());
    await click(t, 'More');
    final menu = find.byType(GlassMenuReveal);
    final frame = t.getRect(menu);
    expect(frame.right, closeTo(origin.right, 3));
    expect(frame.top, closeTo(origin.bottom + 8, 1));
    expect(button('Find in book').hitTestable(), findsOneWidget);
    expect(find.text('Add bookmark'), findsNothing);
    await t.drag(menu, const Offset(0, 120));
    await t.pumpAndSettle();
    expect(menu, findsNothing);
    expect(button('Reading mode').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('X-Ray, pace and Display stay accessible in paused Focus', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Continue reading');
    final session = t.widget<PageBody>(find.byType(PageBody)).reader;
    await t.tapAt(t.getCenter(find.byType(PageBody)));
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    final bar = find.byType(ReadingDock);
    final before = t.getRect(bar);
    await click(t, 'Reading mode');
    await click(t, 'Focus');
    final offset = session.offset;
    final speed = session.wpm;
    expect(t.getRect(bar).width, closeTo(before.width, 1));
    expect(t.getRect(bar).bottom, closeTo(before.bottom, 2));
    final labelButton = find.byType(FocusSpeed).hitTestable();
    expect(t.getRect(labelButton).shortestSide, greaterThanOrEqualTo(44));
    expect(button('Faster'), findsNothing);
    for (final label in ['Display', 'X-Ray', 'Play']) {
      expect(
        t.getRect(button(label).hitTestable()).shortestSide,
        greaterThanOrEqualTo(44),
      );
    }
    await t.tap(labelButton);
    await t.pumpAndSettle();
    for (final item in ['Faster', 'Slower']) {
      expect(t.getRect(button(item)).shortestSide, greaterThanOrEqualTo(44));
    }
    await click(t, 'Faster');
    expect(session.wpm, speed + 10);
    await click(t, 'Slower');
    expect(session.wpm, speed);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    await click(t, 'Display');
    final appearance = find.byType(FocusAppearance);
    expect(appearance, findsOneWidget);
    expect(button('Customize').hitTestable(), findsOneWidget);
    await click(t, 'Words at once, 1');
    expect(button('Three').hitTestable(), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(button('Words at once, 1').hitTestable(), findsOneWidget);
    await t.drag(find.text('Themes & Settings'), const Offset(0, 360));
    await t.pumpAndSettle();
    expect(appearance, findsNothing);
    final menu = find.byType(GlassMenuReveal);
    await t.tap(find.text('$speed wpm'));
    await t.pumpAndSettle();
    expect(menu, findsOneWidget);
    final scale = t.getRect(find.byType(PaceScale));
    await t.tapAt(scale.centerLeft + Offset(24 + (scale.width - 48) / 3, 0));
    await t.pumpAndSettle();
    await t.tapAt(const Offset(50, 300));
    await t.pumpAndSettle();
    expect(session.wpm, 400);
    expect(menu, findsNothing);
    await click(t, 'X-Ray');
    final panel = find.byType(PhoneXrayPanel);
    expect(panel, findsOneWidget);
    await click(t, 'Book');
    await t.tap(find.text('Mara'));
    await t.pumpAndSettle();
    expect(button('Back to X-Ray'), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.text('Jory'), findsOneWidget);
    final surface = find
        .descendant(of: panel, matching: find.byType(Material))
        .first;
    final box = t.getRect(surface);
    await t.dragFrom(
      Offset(box.center.dx, box.top + 9),
      Offset(0, box.height * .8),
    );
    await t.pumpAndSettle();
    expect(panel, findsNothing);
    expect(session.offset, offset);
    expect(session.playing, isFalse);
    await t.pumpWidget(const SizedBox.shrink());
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
