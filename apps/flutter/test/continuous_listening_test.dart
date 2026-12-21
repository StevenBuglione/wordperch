import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/television.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/ui/adaptive.dart';
import 'package:wordperch_playground/ui/phone_transport.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

void main() {
  for (final ratio in [1.0, 2.0]) {
    testWidgets('TV safe area is applied once at density $ratio', (t) async {
      t.view.devicePixelRatio = ratio;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      const surface = Key('content');
      await t.pumpWidget(
        const MaterialApp(
          home: Television(
            child: SafeArea(child: SizedBox.expand(key: surface)),
          ),
        ),
      );
      await t.pumpAndSettle();
      final content = t.getRect(find.byKey(surface));
      expect(content.topLeft * ratio, const Offset(96, 62));
      expect(content.bottomRight * ratio, const Offset(1824, 1018));
    });
  }

  testWidgets('TV focus can travel without opening the next destination', (
    t,
  ) async {
    final calls = <String>[];
    Widget bar(int index) => MaterialApp(
      home: Scaffold(
        body: DisplayScope(
          true,
          child: Center(
            child: GlassTabs(
              phone: false,
              tv: true,
              index: index,
              labels: true,
              tabs: [
                for (final name in ['Home', 'Library', 'Ask'])
                  (
                    title: name,
                    icon: Icons.book,
                    focus: null,
                    open: () => calls.add(name),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.pumpWidget(bar(0));
    await t.pumpAndSettle();
    bool focused(String title) =>
        Focus.of(t.element(find.text(title))).hasFocus;
    expect(focused('Home'), isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pumpAndSettle();
    expect(focused('Library'), isTrue);
    expect(calls, isEmpty);
    await t.sendKeyEvent(LogicalKeyboardKey.enter);
    await t.pumpAndSettle();
    expect(calls, ['Library']);
    await t.pumpWidget(bar(2));
    await t.pumpAndSettle();
    expect(focused('Ask'), isTrue);
  });

  testWidgets(
    'Sliding across the connected bar chooses exactly one destination',
    (t) async {
      final calls = <String>[];
      final labels = ['Home', 'Library', 'Ask', 'Notebook', 'Search'];
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: SizedBox(
                width: 358,
                child: GlassTabs(
                  phone: true,
                  tv: false,
                  index: 0,
                  labels: true,
                  tabs: [
                    for (final name in labels)
                      (
                        title: name,
                        icon: Icons.book,
                        focus: null,
                        open: () => calls.add(name),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
      final start = t.getCenter(button('Home'));
      await t.dragFrom(start, t.getCenter(button('Notebook')) - start);
      await t.pumpAndSettle();
      expect(calls, ['Notebook']);
      final gesture = await t.startGesture(start);
      await gesture.moveBy(const Offset(130, 0));
      await gesture.cancel();
      await t.pumpAndSettle();
      expect(calls, ['Notebook']);
    },
  );
  testWidgets(
    'Portrait iPad navigation overlays a stationary shelf and dismisses back to the book',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(834, 1194);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      final tabs = t.getRect(find.byType(GlassTabs));
      final hero = t.getRect(button('Details'));
      await click(t, 'Navigation');
      expect(button('Authors').hitTestable(), findsOneWidget);
      expect(button('Series').hitTestable(), findsOneWidget);
      expect(t.getRect(find.byType(GlassTabs)), tabs);
      expect(t.getRect(button('Details')), hero);
      await t.tapAt(const Offset(730, 160));
      await t.pumpAndSettle();
      expect(button('Details').hitTestable(), findsOneWidget);
      await click(t, 'Details');
      await click(t, 'Navigation');
      await t.flingFrom(const Offset(285, 500), const Offset(-240, 0), 900);
      await t.pumpAndSettle();
      expect(button('Chapters').hitTestable(), findsOneWidget);
      await click(t, 'Navigation');
      await click(t, 'Library');
      expect(button('Navigation').hitTestable(), findsOneWidget);
      expect(button('Chapters'), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    },
  );
  for (final portrait in const [
    Size(402, 874),
    Size(834, 1194),
    Size(600, 1024),
    Size(1024, 1366),
  ]) {
    final phone = portrait.width < 600;
    testWidgets(
      'Minimizing keeps chapters and the same player through rotation from $portrait',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = portrait;
        addTearDown(t.view.reset);
        await t.pumpWidget(ReaderApplication(fixture()));
        await t.pumpAndSettle();
        await click(t, 'Details');
        await click(t, 'Listen');
        await click(t, 'Minimize');
        expect(button('Chapters'), findsOneWidget);
        final held = t.widget<MiniPlayer>(find.byType(MiniPlayer)).item;
        t.view.physicalSize = portrait.flipped;
        await t.pumpAndSettle();
        final tabs = t.getRect(find.byType(GlassTabs).last);
        final dock = t.getRect(find.byType(MiniPlayer));
        if (phone) {
          expect(tabs.right, lessThan(dock.left));
          expect(tabs.center.dy, closeTo(dock.center.dy, 1));
        } else {
          expect(tabs.bottom, lessThan(100));
          expect(tabs.center.dx, closeTo(portrait.height / 2, 1));
          expect(dock.top, greaterThan(portrait.width * .7));
        }
        expect(button('Chapters'), findsOneWidget);
        await t.tap(button('Continue listening'));
        await t.pump();
        await t.pump(const Duration(milliseconds: 125));
        expect(
          find.descendant(
            of: find.byType(ListenView),
            matching: find.byType(BookCover),
          ),
          findsNothing,
          reason: 'During expansion the cover should travel in the overlay',
        );
        await t.pumpAndSettle();
        expect(
          t.widget<ListenView>(find.byType(ListenView)).resume,
          same(held.player),
        );
        if (!phone) {
          expect(find.byType(PhoneTransport).hitTestable(), findsNWidgets(3));
          expect(
            t.getCenter(button('Play')).dx,
            closeTo(portrait.height / 2, 1),
          );
          expect(button('Contents').hitTestable(), findsOneWidget);
        }
        await click(t, 'More');
        await click(t, 'X-Ray');
        expect(button('Previous sentence').hitTestable(), findsOneWidget);
        expect(button('Play').hitTestable(), findsOneWidget);
        await click(t, 'Close X-Ray');
        await click(t, 'Minimize');
        await click(t, 'Home');
        expect(
          t.widget<MiniPlayer>(find.byType(MiniPlayer)).item.player,
          same(held.player),
        );
        expect(button('Chapters'), findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
        await t.pumpAndSettle();
      },
    );
  }
  for (final tv in [false, true]) {
    testWidgets('One speaker from reader through dock and back, TV $tv', (
      t,
    ) async {
      const speech = MethodChannel('wordperch/speech');
      final events = <String>[];
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      messenger.setMockMethodCallHandler(speech, (call) async {
        events.add(call.method);
        return null;
      });
      addTearDown(() => messenger.setMockMethodCallHandler(speech, null));
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = tv ? const Size(1920, 1080) : const Size(402, 874);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: tv)));
      await t.pumpAndSettle();
      expect(find.byType(MiniPlayer), findsNothing);
      await click(t, 'Continue reading');
      if (tv) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
      }
      await click(t, 'Reading mode');
      await t.ensureVisible(find.text('Listen'));
      await t.tap(find.text('Listen'));
      await t.pumpAndSettle();
      final source = t.widget<ListenView>(find.byType(ListenView)).reader;
      expect(events, isEmpty);
      await click(t, 'Play');
      if (tv) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowUp);
        await t.pumpAndSettle();
        expect(
          FocusManager.instance.primaryFocus?.debugLabel,
          'Minimize player',
        );
        await t.sendKeyEvent(LogicalKeyboardKey.select);
        await t.pumpAndSettle();
      } else {
        await t.drag(find.byType(PlayerPull), const Offset(0, 64));
        await t.pumpAndSettle();
        expect(find.byType(ListenView), findsOneWidget);
        await t.drag(find.byType(PlayerPull), const Offset(0, 285));
        await t.pumpAndSettle();
      }
      expect(find.byType(MiniPlayer), findsOneWidget);
      final player = t.widget<MiniPlayer>(find.byType(MiniPlayer)).item.player;
      expect(player.r, same(source));
      expect(player.playing, isTrue);
      if (tv) {
        final shelf = find.byKey(const PageStorageKey('discovery'));
        expect(
          t.getBottomLeft(shelf).dy,
          lessThanOrEqualTo(t.getTopLeft(find.byType(MiniPlayer)).dy),
        );
      }
      if (!tv) {
        t.view.physicalSize = const Size(360, 570);
        await t.pumpAndSettle();
        await t.timedDragFrom(
          const Offset(190, 302),
          const Offset(0, -166),
          const Duration(milliseconds: 420),
        );
        await t.pumpAndSettle();
        MiniPlayer dock() => t.widget<MiniPlayer>(find.byType(MiniPlayer));
        expect(dock().compact, isTrue);
        final short = await t.startGesture(
          t.getCenter(button('Continue listening')),
        );
        await short.moveBy(const Offset(0, -28));
        await short.moveBy(const Offset(0, -93));
        await t.pump();
        await short.cancel();
        await t.pumpAndSettle();
        expect(dock().item.player, same(player));
        await t.timedDrag(
          button('Continue listening'),
          const Offset(0, -114),
          const Duration(milliseconds: 780),
        );
        await t.pumpAndSettle();
        expect(
          t.widget<ListenView>(find.byType(ListenView)).resume,
          same(player),
        );
        await t.drag(find.byType(PlayerPull), const Offset(0, 78));
        await t.pump(const Duration(milliseconds: 49));
        final second = await t.startGesture(const Offset(120, 205));
        await second.moveBy(const Offset(0, 48));
        await second.moveBy(const Offset(0, 75));
        await t.pump();
        await second.cancel();
        await t.pumpAndSettle();
        expect(
          t.widget<ListenView>(find.byType(ListenView)).resume,
          same(player),
        );
        await t.drag(find.byType(PlayerPull), const Offset(0, 285));
        await t.pumpAndSettle();
        expect(dock().compact, isTrue);
        expect(dock().item.player, same(player));
        await click(t, 'Navigation');
        expect(dock().compact, isFalse);
      }
      await click(t, 'Library');
      expect(button('Search'), findsOneWidget);
      if (!tv) {
        t.view.physicalSize = const Size(1194, 834);
        await t.pumpAndSettle();
        await click(t, 'Navigation');
        expect(button('Library'), findsOneWidget);
        await click(t, 'Navigation');
      }
      await click(t, 'Continue listening');
      final view = t.widget<ListenView>(find.byType(ListenView));
      expect(view.resume, same(player));
      expect(view.reader, same(source));
      expect(events, ['speak']);
      await click(t, 'Pause');
      expect(events, ['speak', 'stop']);
      await click(t, 'Minimize');
      expect(player.playing, isFalse);
      await click(t, 'Play');
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
      expect(events, ['speak', 'stop', 'speak', 'stop']);
    });
  }
  testWidgets('Opaque glass keeps the hit area and removes sampling', (
    t,
  ) async {
    for (final solid in [false, true]) {
      await t.pumpWidget(
        MaterialApp(
          home: AccessScope(
            solid: solid,
            boldRing: false,
            platformMotion: false,
            child: Center(
              child: GlassSurface(
                child: Press(
                  'Test',
                  () {},
                  const SizedBox(width: 124, height: 50),
                ),
              ),
            ),
          ),
        ),
      );
      expect(
        find.byType(BackdropFilter),
        solid ? findsNothing : findsOneWidget,
      );
      expect(t.getSize(button('Test')), const Size(124, 50));
    }
  });
}
