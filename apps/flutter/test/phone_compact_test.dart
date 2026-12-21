import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/reading_question.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/chat/reader_pane.dart';
import 'package:wordperch_playground/reader/cover_stage.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_heading.dart';
import 'package:wordperch_playground/reader/phone_xray_panel.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/glass_tabs.dart';

import 'library_test.dart' show click;
import 'reader_search_test.dart' show enter;
import 'review_test.dart' show button;

Future<void> openCompact(
  WidgetTester t, {
  bool longTitle = false,
  Display d = Display.small,
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
  addTearDown(t.view.reset);
  final sample = StudioLibrary('missing');
  if (longTitle) {
    sample.books.first['title'] = StudioLibrary('long').books.first['title'];
  }
  final api = sample.open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    await (FontLoader(
      'Inter',
    )..addFont(rootBundle.load('assets/inter.ttf'))).load();
  });

  testWidgets(
    'The cover glow scrolls with Home and stays put across a tab switch',
    (t) async {
      await openCompact(t);
      final shelf = find.byKey(const PageStorageKey('discovery'));
      double lightTop() => t.getTopLeft(find.byType(BookLight).first).dy;
      double titleTop() => t.getTopLeft(find.byType(PhoneCoverTitle)).dy;
      final top = lightTop(), title = titleTop();
      await t.drag(shelf, const Offset(0, -148));
      await t.pumpAndSettle();
      final shifted = lightTop();
      expect(shifted, lessThan(top - 80));
      expect(shifted - top, closeTo(titleTop() - title, 1));
      await click(t, 'Navigation');
      expect(lightTop(), closeTo(shifted, 1));
      await click(t, 'Library');
      await click(t, 'Home');
      expect(lightTop(), closeTo(shifted, 1));
      await t.drag(shelf, const Offset(0, 265));
      await t.pumpAndSettle();
      expect(lightTop(), closeTo(top, 1));
    },
  );

  testWidgets(
    'A long title is readable on both sides of the cover transition',
    (t) async {
      await openCompact(t, longTitle: true);
      final title = find.descendant(
        of: find.byType(PhoneCoverTitle),
        matching: find.byType(RichText),
      );
      for (final action in ['Details', 'Resume']) {
        final label = t.renderObject<RenderParagraph>(title);
        expect(label.text.toPlainText(), endsWith('Last Harbour'));
        expect(label.didExceedMaxLines, isFalse);
        expect(t.getCenter(title).dx, closeTo(180, 1));
        expect(button(action).hitTestable(), findsOneWidget);
        if (action == 'Details') await click(t, action);
      }
    },
  );

  testWidgets('Reduce Motion keeps the book title while the first page opens', (
    t,
  ) async {
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await openCompact(t);
    await t.tap(button('Continue reading'));
    await t.pump();
    final initial = find.descendant(
      of: find.byType(OpeningPage),
      matching: find.text('The River Gate'),
    );
    expect(initial, findsOneWidget);
    final at = t.getCenter(initial);
    expect(button('Close book').hitTestable(), findsOneWidget);
    await t.pumpAndSettle();
    final current = find.descendant(
      of: find.byType(PageHeading),
      matching: find.text('The River Gate'),
    );
    expect((t.getCenter(current) - at).distance, lessThan(2));
    expect(find.byType(OpeningPage), findsNothing);
  });

  for (final longTitle in [false, true]) {
    testWidgets(
      'iPhone keeps the shelf heading above tabs at double type (long title: $longTitle)',
      (t) async {
        t.platformDispatcher.textScaleFactorTestValue = 2;
        addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
        await openCompact(t, d: Display.phone, longTitle: longTitle);
        final shelf = button('Continue Reading, See all');
        expect(
          t.getBottomLeft(shelf).dy,
          lessThan(t.getTopLeft(find.byType(GlassTabs)).dy),
        );
        expect(button('Continue reading').hitTestable(), findsOneWidget);
        await click(t, 'Details');
        final title = find.descendant(
          of: find.byType(PhoneCoverTitle),
          matching: find.byType(RichText),
        );
        expect(
          t.renderObject<RenderParagraph>(title).didExceedMaxLines,
          isFalse,
        );
        if (longTitle) {
          expect(
            t.renderObject<RenderParagraph>(title).text.toPlainText(),
            endsWith('Last Harbour'),
          );
        } else {
          final notes = find.descendant(
            of: button('Notes'),
            matching: find.text('Notes'),
          );
          expect(t.getSize(notes).height, lessThan(48));
          expect(t.getSize(button('Notes')).height, greaterThanOrEqualTo(44));
        }
      },
    );
  }

  testWidgets(
    'iPhone X-Ray keeps a full touch row around the slim scope selector',
    (t) async {
      await openCompact(t, d: Display.phone);
      await click(t, 'Continue reading');
      await t.tapAt(t.getCenter(find.byType(PageBody)));
      await t.pump(const Duration(milliseconds: 370));
      await t.pumpAndSettle();
      await click(t, 'X-Ray');
      final page = find.descendant(
        of: find.byType(PhoneXrayPanel),
        matching: button('Page'),
      );
      final book = find.descendant(
        of: find.byType(PhoneXrayPanel),
        matching: button('Book'),
      );
      final rect = t.getRect(book);
      expect(rect.height, greaterThanOrEqualTo(44));
      await t.tapAt(Offset(rect.center.dx, rect.top + 1));
      await t.pumpAndSettle();
      expect(find.textContaining('in this chapter'), findsNothing);
      await t.dragFrom(rect.center, t.getCenter(page) - rect.center);
      await t.pumpAndSettle();
      expect(find.textContaining('on this page'), findsWidgets);
    },
  );

  testWidgets('Double-size progress and Resume stay clear of navigation', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await openCompact(t);
    final caption = find.textContaining('24% read');
    expect(caption, findsOneWidget);
    expect(t.widget<Text>(caption).data, contains('Chapter 1'));
    final bottom = t.getTopLeft(find.byType(GlassTabs)).dy;
    for (final label in ['Continue reading', 'Listen']) {
      final control = button(label).hitTestable();
      expect(t.getBottomLeft(control).dy, lessThan(bottom));
    }
  });

  testWidgets(
    'A question keeps its full source label beside both sheet controls',
    (t) async {
      await openCompact(t);
      await click(t, 'Continue reading');
      t
          .state<ReaderAskHostState>(find.byType(ReaderAskHost))
          .open(
            const ReadingQuestion(
              quote: 'Only the river had changed.',
              chapter: 1,
              explain: true,
            ),
          );
      await t.pumpAndSettle();
      final title = find.descendant(
        of: button('Selected passage'),
        matching: find.byType(RichText),
      );
      expect(
        t.renderObject<RenderParagraph>(title.first).didExceedMaxLines,
        isFalse,
      );
      expect(button('Selected passage').hitTestable(), findsOneWidget);
      expect(find.byTooltip('Open full screen').hitTestable(), findsOneWidget);
    },
  );

  testWidgets('A character keeps three reachable actions before the passage', (
    t,
  ) async {
    await openCompact(t);
    await click(t, 'Continue reading');
    await t.tapAt(t.getCenter(find.byType(PageBody)));
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    await click(t, 'X-Ray');
    await click(t, 'Book');
    await t.tap(find.text('Mara'));
    await t.pumpAndSettle();
    final panel = find.byType(PhoneXrayPanel);
    final centers = <double>[];
    for (final label in ['Ask', 'Mentions', 'Save']) {
      final target = find
          .descendant(of: panel, matching: button(label))
          .hitTestable();
      expect(t.getSize(target).shortestSide, greaterThanOrEqualTo(44));
      centers.add(t.getCenter(target).dy);
    }
    expect(centers.last, closeTo(centers.first, 1));
    expect(centers[1], closeTo(centers.first, 1));
    expect(find.text('Jory').hitTestable(), findsOneWidget);
  });

  testWidgets(
    'Search contracts around the same focused editor and restores the query',
    (t) async {
      await openCompact(t);
      await click(t, 'Search');
      final field = find.byType(TextField);
      final top = t.getTopLeft(field).dy;
      final focus = t.widget<TextField>(field).focusNode!;
      await t.tap(field);
      await t.pumpAndSettle();
      expect(t.getTopLeft(field).dy, lessThan(top - 40));
      expect(focus.hasFocus, isTrue);
      await enter(t, 'Mae');
      expect(button('Top results').hitTestable(), findsOneWidget);
      await click(t, 'Mae Linden');
      await click(t, 'Back');
      expect(t.widget<TextField>(field).controller!.text, 'Mae');
      expect(t.getTopLeft(field).dy, lessThan(top - 40));
      await click(t, 'Clear search');
      expect(t.widget<TextField>(field).focusNode!.hasFocus, isTrue);
      FocusManager.instance.primaryFocus?.unfocus();
      await t.pumpAndSettle();
      expect(t.getTopLeft(field).dy, closeTo(top, 1));
    },
  );
}
