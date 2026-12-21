import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/speed.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/studio/fixture.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

export 'package:wordperch_playground/studio/fixture.dart' show fixture;

void main() {
  testWidgets('late annotations leave a selected word actionable', (t) async {
    final loaded = Completer<void>();
    final api = fixture(
      intercept: (request) async {
        if (request.url.path.endsWith('/markup')) await loaded.future;
        return null;
      },
    );
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    final page = t.widget<SelectableText>(find.byType(SelectableText).first);
    page.onSelectionChanged!(
      const TextSelection(baseOffset: 2, extentOffset: 6),
      SelectionChangedCause.doubleTap,
    );
    await t.pump();
    expect(button('Look up'), findsOneWidget);
    loaded.complete();
    await t.pumpAndSettle();
    expect(button('Look up'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.pageDown);
    await t.pumpAndSettle();
    expect(button('Look up'), findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
    await t.pump();
  });
  for (final density in [1.0, 2.0]) {
    testWidgets('TV remote reads at density $density', (t) async {
      t.view.devicePixelRatio = density;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: true)));
      await t.pumpAndSettle();
      Future<void> press(LogicalKeyboardKey key) async {
        await t.sendKeyEvent(key);
        await t.pumpAndSettle();
      }

      expect(button('Continue reading'), findsOneWidget);
      await press(LogicalKeyboardKey.arrowDown);
      await press(LogicalKeyboardKey.select);
      expect(find.text('Select for controls'), findsOneWidget);
      final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
      expect(reader.offset, 0);
      await press(LogicalKeyboardKey.arrowRight);
      expect(reader.offset, greaterThan(0));
      await press(LogicalKeyboardKey.arrowLeft);
      expect(reader.offset, 0);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }

  for (final display in Display.values) {
    testWidgets('connected reader ${display.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        presetWindow(display, ReaderApplication(fixture()), tv: false),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      await click(t, 'The Lantern');
      await click(t, display.w < 900 ? 'Resume' : 'Continue reading');
      expect(button('Reading mode'), findsOneWidget);
      expect(button('Play'), findsNothing);
      await click(t, 'Display');
      await t.tap(materialTooltip('Sepia'));
      await t.pumpAndSettle();
      await click(t, 'Close');
      expect(
        t
            .widget<SelectableText>(find.byType(SelectableText).first)
            .style!
            .color,
        const Color(0xff4b3a2a),
      );
      if (button('Contents').evaluate().isEmpty) await click(t, 'Reading mode');
      await click(t, 'Contents');
      await t.tap(find.text('Bookmarks'));
      await t.pumpAndSettle();
      expect(find.textContaining('Mark a place'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await t.tap(find.text('Focus'));
      await t.pumpAndSettle();
      expect(t.getCenter(button('Play')).dx, closeTo(display.w / 2, 1));
      final stage = find.byType(FocusWord);
      final anchor = t.getCenter(stage);
      expect(button('Back a sentence'), findsOneWidget);
      expect(button('Ahead a sentence'), findsOneWidget);
      expect(find.text('350 wpm'), findsOneWidget);
      await t.tap(find.byType(FocusSpeed));
      await t.pumpAndSettle();
      if (display.mobile) {
        for (var step = 0; step < 5; step++) {
          await click(t, 'Faster');
        }
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, '400 words a minute');
      }
      expect(find.text('400 wpm'), findsOneWidget);
      await t.tap(button('Play'));
      await t.pump();
      expect(t.getCenter(stage), anchor);
      expect(button('Close book').hitTestable(), findsNothing);
      await t.tapAt(anchor);
      await t.pumpAndSettle();
      expect(t.getCenter(stage), anchor);
      expect(button('Play').hitTestable(), findsOneWidget);
      await click(t, 'Close book');
      await click(t, 'Back');
      await click(t, 'Ask');
      final compactComposer = display.readerChrome || display.couch;
      expect(button('Send'), compactComposer ? findsNothing : findsOneWidget);
      await click(t, 'Chats');
      expect(find.text('No chats yet'), findsOneWidget);
      await click(t, 'New chat');
      if (compactComposer && !display.short) {
        expect(button('Send'), findsNothing);
        await t.enterText(
          find.byType(TextField).last,
          'Tell me about this book',
        );
        await t.pumpAndSettle();
      }
      expect(button('Send'), findsOneWidget);
      await click(t, 'Back');
      await click(t, 'Close');
      await click(t, 'Notebook');
      expect(find.text('Keep a passage'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
  testWidgets('restricted reader has no Chats destination', (t) async {
    await t.pumpWidget(ReaderApplication(fixture(ask: false)));
    await t.pumpAndSettle();
    expect(button('Home'), findsOneWidget);
    expect(button('Chats'), findsNothing);
  });
}
