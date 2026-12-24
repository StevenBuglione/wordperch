import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chapter_scroll.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/phone_clock.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const _names = [
  'Close book',
  'Add bookmark',
  'More',
  'Reading mode',
  'Contents',
  'Ask',
];

Finder _named(String name) => find.byWidgetPredicate(
  (widget) =>
      widget is Tooltip && widget.message == name ||
      widget is Semantics && widget.properties.label == name,
);

class _Reading {
  _Reading(this.tour, this.clock);
  final PhoneTour tour;
  final List<List<String>> clock;
  WidgetTester get tester => tour.tester;

  static Future<void> open(
    WidgetTester tester,
    String layout,
    Future<void> Function(_Reading reading) body,
  ) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    settings: {'reader.layout': layout},
    (tour) async {
      final clock = <List<String>>[];
      final messenger = tester.binding.defaultBinaryMessenger
        ..setMockMethodCallHandler(SystemChannels.platform, (call) async {
          if (call.method == 'SystemChrome.setEnabledSystemUIOverlays') {
            clock.add((call.arguments as List).cast());
          }
          return null;
        });
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      await body(_Reading(tour, clock));
      messenger.setMockMethodCallHandler(SystemChannels.platform, null);
    },
  );

  List<Rect> get lines => [
    for (final line
        in find
            .descendant(
              of: find.byType(PageBody),
              matching: find.byType(EditableText),
            )
            .evaluate())
      placeOf(line)!,
  ];

  void shows({required bool controls}) {
    for (final name in _names) {
      final button = _named(name).hitTestable();
      expect(button, controls ? findsWidgets : findsNothing, reason: name);
      for (final fade
          in find
              .ancestor(of: _named(name), matching: find.byType(FadedGlass))
              .evaluate()
              .take(1)) {
        final opacity = (fade.widget as FadedGlass).shown;
        expect(opacity, controls ? 1 : 0, reason: name);
      }
    }
    expect(PhoneClock.hidden.value, !controls);
    if (clock.isNotEmpty) {
      expect(clock.last.contains('SystemUiOverlay.top'), controls);
    } else {
      expect(controls, isTrue);
    }
  }

  Future<void> tapPage() async {
    await tester.tapAt(const Offset(200, 430));
    await tour.settle();
  }

  Future<void> scroll(double distance) async {
    await tester.timedDragFrom(
      const Offset(200, 430),
      Offset(0, -distance),
      const Duration(milliseconds: 300),
    );
    await tour.settle();
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'Scrolling leaves only the book, and back up brings it all back',
    (tester) async {
      await _Reading.open(tester, 'scroll', (reading) async {
        reading.shows(controls: true);
        await reading.scroll(200);
        reading.shows(controls: false);
        await reading.scroll(200);
        reading.shows(controls: false);
        await reading.scroll(-60);
        reading.shows(controls: true);
      });
    },
  );

  for (final canHide in [true, false]) {
    testWidgets(
      canHide
          ? 'The fade leaves with the controls and the clock'
          : 'The fade stays behind a clock that cannot be hidden',
      (tester) async {
        final before = PhoneClock.canHide;
        PhoneClock.canHide = canHide;
        addTearDown(() => PhoneClock.canHide = before);
        await _Reading.open(tester, 'scroll', (reading) async {
          double fade() => tester
              .widget<TopBarShown>(find.byType(TopBarShown).first)
              .amount
              .value;
          expect(fade(), 1);
          await reading.scroll(200);
          reading.shows(controls: false);
          expect(fade(), canHide ? 0 : 1);
          await reading.scroll(-60);
          expect(fade(), 1);
        });
      },
    );
  }

  for (final layout in ['scroll', 'pages']) {
    testWidgets('A tap hides and shows the controls in $layout', (
      tester,
    ) async {
      await _Reading.open(tester, layout, (reading) async {
        final still = reading.lines;
        expect(still, isNotEmpty);
        await reading.tapPage();
        reading.shows(controls: false);
        expect(reading.lines, still);
        await reading.tapPage();
        reading.shows(controls: true);
        expect(reading.lines, still);
      });
    });

    testWidgets('Print stays put as the clock leaves in $layout', (
      tester,
    ) async {
      await _Reading.open(tester, layout, (reading) async {
        final still = reading.lines;
        await reading.tapPage();
        const bare = FakeViewPadding(bottom: 34);
        tester.view
          ..padding = bare
          ..viewPadding = bare;
        await reading.tour.settle();
        reading.shows(controls: false);
        expect(reading.lines, still);
        const barred = FakeViewPadding(top: 59, bottom: 34);
        tester.view
          ..padding = barred
          ..viewPadding = barred;
        await reading.tapPage();
        reading.shows(controls: true);
        expect(reading.lines, still);
      });
    });

    testWidgets('A screen reader keeps the controls in $layout', (
      tester,
    ) async {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(accessibleNavigation: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
      await _Reading.open(tester, layout, (reading) async {
        reading.shows(controls: true);
        await reading.scroll(200);
        reading.shows(controls: true);
        await reading.tapPage();
        reading.shows(controls: true);
      });
    });

    testWidgets('Tab brings the controls back in $layout', (tester) async {
      await _Reading.open(tester, layout, (reading) async {
        await reading.tapPage();
        reading.shows(controls: false);
        for (var i = 0; i < 12 && PhoneClock.hidden.value; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await reading.tour.settle(3);
        }
        reading.shows(controls: true);
      });
    });

    testWidgets('Switch control reaches hidden buttons in $layout', (
      tester,
    ) async {
      final semantics = tester.ensureSemantics();
      await _Reading.open(tester, layout, (reading) async {
        await reading.tapPage();
        reading.shows(controls: false);
        for (final name in ['Close book', 'Contents', 'Reading mode']) {
          expect(find.semantics.byLabel(name), findsOne, reason: name);
        }
        tester.semantics.performAction(
          find.semantics.byLabel('Reading mode'),
          SemanticsAction.tap,
        );
        await reading.tour.settle();
        reading.shows(controls: true);
        expect(_named('Listen').hitTestable(), findsOneWidget);
      });
      semantics.dispose();
    });

    testWidgets('Back leaves the book with the controls hidden in $layout', (
      tester,
    ) async {
      await _Reading.open(tester, layout, (reading) async {
        await reading.tapPage();
        reading.shows(controls: false);
        await tester.binding.handlePopRoute();
        await reading.tour.settle(20);
        expect(find.byType(ReadingPage), findsNothing);
        expect(PhoneClock.hidden.value, isFalse);
        expect(reading.clock.last, contains('SystemUiOverlay.top'));
      });
    });
  }

  testWidgets('Turning a page puts the controls away', (tester) async {
    await _Reading.open(tester, 'pages', (reading) async {
      reading.shows(controls: true);
      await tester.timedDragFrom(
        const Offset(330, 430),
        const Offset(-220, 0),
        const Duration(milliseconds: 200),
      );
      await reading.tour.settle();
      reading.shows(controls: false);
    });
  });

  testWidgets('The clock returns while a sheet covers the page', (
    tester,
  ) async {
    await _Reading.open(tester, 'scroll', (reading) async {
      expect(find.byType(ChapterScroll), findsOneWidget);
      await tester.tap(_named('More').hitTestable());
      await reading.tour.settle();
      await tester.tap(_named('Display').hitTestable());
      await reading.tour.settle();
      expect(PhoneClock.hidden.value, isFalse);
      await tester.binding.handlePopRoute();
      await reading.tour.settle();
      reading.shows(controls: false);
    });
  });
}
