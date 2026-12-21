import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/remote.dart';
import 'package:wordperch_playground/reader/focus/word.dart';

import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final density in [1.0, 2.0]) {
    testWidgets('TV Focus remote at density $density', (t) async {
      t.view.devicePixelRatio = density;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: true)));
      await t.pumpAndSettle();
      Future<void> key(LogicalKeyboardKey k) async {
        await t.sendKeyEvent(k);
        await t.pumpAndSettle();
      }

      const down = LogicalKeyboardKey.arrowDown,
          up = LogicalKeyboardKey.arrowUp,
          left = LogicalKeyboardKey.arrowLeft,
          right = LogicalKeyboardKey.arrowRight,
          ok = LogicalKeyboardKey.select;
      await key(down);
      await key(ok);
      await key(down);
      expect(button('Reading mode'), findsOneWidget);
      expect(button('Focus'), findsNothing);
      await key(left);
      expect(button('Focus'), findsOneWidget);
      await key(left);
      await key(left);
      await key(ok);
      await t.pumpAndSettle();
      final r = t.widget<RemotePlayer>(find.byType(RemotePlayer)).r;
      final anchor = t.getCenter(find.byType(FocusWord));
      expect(t.getCenter(button('Play')).dx, closeTo(960 / density, 1));
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'play');
      await t.sendKeyEvent(ok);
      await t.pump();
      expect(r.playing, isTrue);
      expect(t.getCenter(find.byType(FocusWord)), anchor);
      await t.sendKeyEvent(right);
      await t.pump();
      expect(r.offset, greaterThan(0));
      await key(down);
      expect(r.playing, isFalse);
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'play');
      final before = r.offset;
      await key(down);
      expect(find.textContaining(RegExp(r'^Book [0-9]+%')), findsOneWidget);
      await t.pump(const Duration(seconds: 3));
      expect(find.textContaining(RegExp(r'^Book [0-9]+%')), findsNothing);
      await key(LogicalKeyboardKey.mediaFastForward);
      expect(r.offset, before);
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'track');
      final keyboard = HardwareKeyboard.instance;
      keyboard.handleKeyEvent(
        const KeyDownEvent(
          logicalKey: LogicalKeyboardKey.goBack,
          physicalKey: PhysicalKeyboardKey.browserBack,
          timeStamp: Duration.zero,
        ),
      );
      keyboard.handleKeyEvent(
        const KeyUpEvent(
          logicalKey: LogicalKeyboardKey.goBack,
          physicalKey: PhysicalKeyboardKey.browserBack,
          timeStamp: Duration(milliseconds: 1),
        ),
      );
      await t.pumpAndSettle();
      expect(r.cancelSeek, isNotNull);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(r.offset, before);
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'play');
      await key(down);
      await key(right);
      await key(ok);
      expect(r.offset, greaterThan(before));
      await key(right);
      await key(right);
      await key(ok);
      expect(r.wpm, 400);
      await key(right);
      await key(ok);
      expect(button('Speed, 400 wpm'), findsOneWidget);
      await key(ok);
      expect(button('Speed'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Speed, 400 wpm'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'more');
      await key(down);
      await key(down);
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'focus');
      await key(up);
      await key(up);
      await key(left);
      expect(FocusManager.instance.primaryFocus?.debugLabel, 'previous');
      await key(down);
      await key(down);
      await key(right);
      await key(right);
      await key(ok);
      expect(r.focus, isFalse);
      expect(find.text('Select for controls'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
