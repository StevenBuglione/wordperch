import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chat/chats.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/speech_prompt.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/phone_composer.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<void> openAsk(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  await t.pumpWidget(ReaderApplication(fixture()));
  await t.pumpAndSettle();
  await click(t, 'Ask');
}

void main() {
  testWidgets(
    'The glass composer grows above its controls and clears the keyboard',
    (t) async {
      await openAsk(t, Display.phone);
      final composer = find.byType(PhoneComposer);
      final field = find.descendant(
        of: composer,
        matching: find.byType(TextField),
      );
      expect(
        find.descendant(of: composer, matching: find.byType(GlassSurface)),
        findsOneWidget,
      );
      final voice = t.widget<SpeechPrompt>(
        find.descendant(of: composer, matching: find.byType(SpeechPrompt)),
      );
      expect(voice.inComposer, isTrue);
      expect(voice.waveform, isFalse);
      expect(t.getSize(composer).height, closeTo(96, 1));
      expect(t.getSize(field).height, greaterThanOrEqualTo(44));
      expect(t.getSize(button('Choose a book')), const Size.square(44));
      await t.enterText(field, 'Why?');
      t.view.viewInsets = const FakeViewPadding(bottom: 332);
      await t.pumpAndSettle();
      final send = button('Send');
      expect(t.getSize(send), const Size.square(44));
      expect(
        t.getTopLeft(send).dy,
        greaterThanOrEqualTo(t.getBottomLeft(field).dy),
      );
      expect(
        t.getBottomLeft(composer).dy,
        lessThanOrEqualTo(Display.phone.h - 332),
      );
      await t.enterText(field, 'Why?\nCan you explain\nwhat happened?');
      await t.pumpAndSettle();
      expect(t.getSize(composer).height, greaterThan(130));
      expect(
        t.getBottomLeft(send).dy,
        closeTo(t.getBottomLeft(composer).dy - 4, 1),
      );
      expect(send.hitTestable(), findsOneWidget);
      expect(button('Choose a book').hitTestable(), findsOneWidget);
      expect(
        t.getBottomLeft(composer).dy,
        lessThanOrEqualTo(Display.phone.h - 332),
      );
    },
  );

  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('Ask can dismiss the picker by pulling down on ${d.name}', (
      t,
    ) async {
      await openAsk(t, d);
      await click(t, 'Choose a book');
      expect(button('Who’s who'), findsOneWidget);
      await t.fling(
        find.text('Choose a book').last,
        Offset(0, d.h * .66),
        1300,
      );
      await t.pumpAndSettle();
      expect(button('Who’s who'), findsNothing);
      expect(button('Send'), findsNothing);
      expect(
        find.byTooltip('Don’t include The Lantern · up to Chapter 1'),
        findsNothing,
      );
    });
    testWidgets('Pick a book with the keyboard open on ${d.name}', (t) async {
      await openAsk(t, d);
      await click(t, 'Choose a book');
      await t.tap(find.byType(TextField).last);
      t.view.viewInsets = FakeViewPadding(bottom: d.short ? 284 : 332);
      await t.pumpAndSettle();
      expect(find.byType(TextField).last.hitTestable(), findsOneWidget);
      t.view.resetViewInsets();
      await t.pumpAndSettle();
      await click(t, 'The Lantern');
      expect(
        find.byTooltip('Don’t include The Lantern · up to Chapter 1'),
        findsOneWidget,
      );
    });
    testWidgets(
      'Ask preserves focus, the draft and selection with keyboard on ${d.name}',
      (t) async {
        await openAsk(t, d);
        final edit = find.byType(EditableText).last;
        await t.enterText(find.byType(TextField).last, 'Why the river?');
        await t.pumpAndSettle();
        final old = t.widget<EditableText>(edit);
        const selected = TextSelection(baseOffset: 8, extentOffset: 13);
        old.controller.selection = selected;
        t.view.viewInsets = FakeViewPadding(bottom: d.short ? 250 : 332);
        await t.pumpAndSettle();
        expect(find.byType(PhoneBar), findsNothing);
        final now = t.widget<EditableText>(edit);
        expect(now.focusNode.hasFocus, isTrue);
        expect(now.controller.selection, selected);
        expect(now.controller.text, 'Why the river?');
        expect(button('Send').hitTestable(), findsOneWidget);
        t.view.resetViewInsets();
        await t.pumpAndSettle();
        await click(t, 'Choose a book');
        expect(button('Catch me up'), findsNothing);
        await t.tap(find.byTooltip('Close'));
        await t.pumpAndSettle();
        expect(find.text('Why the river?'), findsOneWidget);
      },
    );

    testWidgets(
      'History follows, cancels and finishes a dismissal on ${d.name}',
      (t) async {
        await openAsk(t, d);
        await click(t, 'Choose a book');
        await click(t, 'Who’s who');
        final question = t
            .widget<TextField>(find.byType(TextField).last)
            .controller!
            .text;
        expect(question, contains('people'));
        await click(t, 'Chats');
        final panel = find.byType(Chats);
        final left = t.getTopLeft(panel).dx;
        final drag = await t.startGesture(t.getCenter(panel));
        await drag.moveBy(const Offset(-25, 0));
        await drag.moveBy(const Offset(-50, 0));
        await t.pump();
        expect(t.getTopLeft(panel).dx, lessThan(left - 30));
        await drag.cancel();
        await t.pumpAndSettle();
        expect(t.getTopLeft(panel).dx, closeTo(left, .5));
        await t.drag(panel, Offset(-t.getSize(panel).width * .78, 0));
        await t.pumpAndSettle();
        expect(panel, findsNothing);
        expect(find.text(question), findsOneWidget);
        expect(button('Send').hitTestable(), findsOneWidget);
      },
    );

    testWidgets('Large text keeps the book chooser usable on ${d.name}', (
      t,
    ) async {
      await openAsk(t, d);
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await t.pumpAndSettle();
      await click(t, 'Choose a book');
      await click(t, 'The Lantern');
      expect(
        find.byTooltip('Don’t include The Lantern · up to Chapter 1'),
        findsOneWidget,
      );
    });
  }
}
