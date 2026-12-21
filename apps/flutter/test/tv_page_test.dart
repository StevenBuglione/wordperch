import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chapter_scroll.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_heading.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  const select = LogicalKeyboardKey.select,
      down = LogicalKeyboardKey.arrowDown,
      up = LogicalKeyboardKey.arrowUp,
      right = LogicalKeyboardKey.arrowRight,
      left = LogicalKeyboardKey.arrowLeft;
  testWidgets('TV keeps the title in place when opening with reduced motion', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(1920, 1080);
    addTearDown(t.view.reset);
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    final api = StudioLibrary('missing').open(tv: true);
    addTearDown(api.close);
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    await t.tap(button('Continue reading'));
    await t.pump();
    final title = find.descendant(
      of: find.byType(TvPageHeading),
      matching: find.textContaining('The River Gate'),
    );
    expect(find.byType(OpeningPage), findsOneWidget);
    final at = t.getCenter(title);
    expect(at.dx, closeTo(960, 1));
    expect(button('Close book').hitTestable(), findsOneWidget);
    await t.pumpAndSettle();
    expect(find.byType(OpeningPage), findsNothing);
    expect((t.getCenter(title) - at).distance, lessThan(2));
  });
  for (final ask in [true, false]) {
    testWidgets(
      'paired TV preserves the passage through menus and the end step, Ask $ask',
      (t) async {
        t.view.devicePixelRatio = 2;
        t.view.physicalSize = const Size(1920, 1080);
        addTearDown(t.view.reset);
        await t.pumpWidget(ReaderApplication(fixture(tv: true, ask: ask)));
        await t.pumpAndSettle();
        Future<void> key(LogicalKeyboardKey k) async {
          await t.sendKeyEvent(k);
          await t.pumpAndSettle();
        }

        Future<void> back() async {
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
        }

        await click(t, 'Continue reading');
        final r = t.widget<PageBody>(find.byType(PageBody)).reader;
        final state = t.state(find.byType(ChapterScroll));
        expect(button('Contents'), findsNothing);
        await key(left);
        expect(r.offset, 0);
        await key(right);
        final here = r.offset;
        expect(here, greaterThan(0));
        await key(down);
        expect(FocusManager.instance.primaryFocus?.debugLabel, 'contents');
        expect(
          button('Ask about this page'),
          ask ? findsOneWidget : findsNothing,
        );
        expect(button('X-Ray'), ask ? findsOneWidget : findsNothing);
        await key(up);
        expect(FocusManager.instance.primaryFocus?.debugLabel, 'track');
        await key(right);
        await back();
        expect(r.offset, here);
        expect(FocusManager.instance.primaryFocus?.debugLabel, 'contents');
        await key(up);
        await key(up);
        expect(FocusManager.instance.primaryFocus?.debugLabel, 'display');
        final trigger = t.getRect(button('Display'));
        await key(select);
        final surface = t.getRect(find.byType(GlassMenuReveal));
        final scale =
            surface.width / t.getSize(find.byType(GlassMenuReveal)).width;
        expect(surface.bottom, closeTo(trigger.top - 8 * scale, .5));
        expect(surface.right, lessThanOrEqualTo(trigger.right + 1));
        expect(button('Theme, Night'), findsOneWidget);
        await key(select);
        expect(button('Paper'), findsOneWidget);
        await back();
        await back();
        await key(left);
        expect(FocusManager.instance.primaryFocus?.debugLabel, 'more');
        await key(select);
        expect(button('Bookmarks'), findsOneWidget);
        await key(select);
        expect(find.text('Bookmark this page'), findsOneWidget);
        await back();
        expect(t.state(find.byType(ChapterScroll)), same(state));
        expect(r.offset, here);
        expect(find.text('Select for controls'), findsOneWidget);
        await key(select);
        await key(select);
        expect(find.text('Chapter 1'), findsWidgets);
        await back();
        expect(t.state(find.byType(ChapterScroll)), same(state));
        expect(r.offset, here);
        for (
          var i = 0;
          i < 10 && find.text('End of Chapter 1').evaluate().isEmpty;
          i++
        ) {
          await key(right);
        }
        expect(find.text('End of Chapter 1'), findsOneWidget);
        final end = r.offset;
        expect(end, greaterThan(here));
        expect(r.completed, isEmpty);
        await back();
        expect(r.offset, end);
        await key(left);
        expect(r.offset, lessThan(end));
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}
