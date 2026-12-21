import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/ui/navigation_mark.dart';
import 'package:wordperch_playground/ui/phone_transport.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  final bar = find.byType(PhoneBar);
  final resume = find.byType(ResumeStrip);
  final mini = find.byType(MiniPlayer);
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      'Equal slow drags fold the dock across phone routes on ${d.name}',
      (t) async {
        await openPhone(t);
        t.view.physicalSize = Size(d.w, d.h);
        t.view.padding = FakeViewPadding(
          top: d.top,
          bottom: d.bottom,
          left: d.side,
          right: d.side,
        );
        await t.pumpAndSettle();
        bool compact() => t.widget<PhoneBar>(bar).compact;
        IconData? mode() => t
            .widget<NavigationMark>(
              find.descendant(
                of: resume,
                matching: find.byType(NavigationMark),
              ),
            )
            .icon;
        final start = Offset(d.w * .45, d.h * .58);
        Future<void> check(String name) async {
          expect(compact(), isFalse, reason: name);
          final before = t.getRect(resume);
          expect(mode(), Icons.menu_book_rounded);
          final gesture = await t.startGesture(start);
          for (var i = 0; i < 11; i++) {
            await gesture.moveBy(const Offset(0, -4));
            await t.pump(const Duration(milliseconds: 44));
            expect(compact(), isFalse, reason: name);
          }
          await gesture.moveBy(const Offset(0, -4));
          await t.pump();
          expect(compact(), isTrue, reason: name);
          await t.pump(const Duration(milliseconds: 120));
          expect(
            t.widget<ResumeStrip>(resume).collapse,
            inExclusiveRange(0, 1),
            reason: name,
          );
          expect(mode(), Icons.menu_book_rounded);
          await gesture.up();
          await t.pumpAndSettle();
          final folded = t.getRect(resume);
          expect(mode(), Icons.menu_book_rounded);
          expect(folded.center.dx, closeTo(d.w / 2, 1));
          expect(
            folded.center.dy,
            closeTo(t.getCenter(button('Search').hitTestable()).dy, 1),
          );
          expect(button('Navigation').hitTestable(), findsOneWidget);
          await t.timedDragFrom(
            start,
            const Offset(0, 35),
            const Duration(milliseconds: 400),
          );
          await t.pumpAndSettle();
          expect(compact(), isFalse, reason: name);
          expect(t.getRect(resume), before);
        }

        await check('Home');
        await click(t, 'Details');
        await check('Details');
        if (!d.short) {
          await click(t, 'By Mae Linden');
          await check('Author');
          await click(t, 'The Harbour novels, See all');
          await check('Series');
        }
        for (final name in [
          'Library',
          'Authors',
          'Series',
          'Ask',
          'Notebook',
        ]) {
          await click(t, name);
          await check(name);
          if (name == 'Authors' || name == 'Series') await click(t, 'Back');
        }
        await t.pumpWidget(const SizedBox.shrink());
      },
      variant: TargetPlatformVariant.only(
        d == Display.small ? TargetPlatform.android : TargetPlatform.iOS,
      ),
    );
  }

  testWidgets(
    'Shelf swipes, two fingers and dock gestures leave the tabs alone',
    (t) async {
      await openPhone(t);
      const start = Offset(210, 530);
      await t.timedDragFrom(
        start,
        const Offset(-145, -78),
        const Duration(milliseconds: 430),
      );
      await t.pumpAndSettle();
      expect(t.widget<PhoneBar>(bar).compact, isFalse);
      final first = await t.startGesture(start);
      final other = await t.startGesture(const Offset(104, 355));
      await first.moveBy(const Offset(0, -80));
      await other.up();
      await first.moveBy(const Offset(0, -80));
      await first.up();
      await t.pumpAndSettle();
      expect(t.widget<PhoneBar>(bar).compact, isFalse);
      final dock = await t.startGesture(t.getCenter(resume));
      await dock.moveBy(const Offset(0, -90));
      await dock.cancel();
      await t.pumpAndSettle();
      expect(t.widget<PhoneBar>(bar).compact, isFalse);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Slow author and series folds preserve the audio session and play button',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'Listen');
      await click(t, 'Minimize');
      final session = t.widget<MiniPlayer>(mini).item.player;
      await click(t, 'Details');
      for (final label in ['Mae Linden', '2 of 2 in The Harbour novels']) {
        await click(t, label);
        final play = find.byKey(const ValueKey(TransportMark.play));
        expect(play, findsOneWidget);
        await t.timedDragFrom(
          const Offset(156, 492),
          const Offset(0, -64),
          const Duration(milliseconds: 920),
        );
        await t.pumpAndSettle();
        expect(t.widget<MiniPlayer>(mini).compact, isTrue);
        expect(t.widget<MiniPlayer>(mini).item.player, same(session));
        expect(play, findsOneWidget);
        expect(find.byKey(const ValueKey(TransportMark.next)), findsNothing);
        await click(t, 'Navigation');
        expect(t.widget<MiniPlayer>(mini).compact, isFalse);
        expect(find.byKey(const ValueKey(TransportMark.next)), findsOneWidget);
        await click(t, 'Back');
      }
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
}
