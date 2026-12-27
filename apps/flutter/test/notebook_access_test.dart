import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/broken_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _first = 'Notebook', _last = 'Suggested changes to notes';
const _anyLength = 99, _longestName = 30, _phone = Size(402, 874);

bool _excerpt(String broken) =>
    broken.contains('is cut off') && broken.lastIndexOf('"') - 1 > _longestName;

void main() {
  final binding = SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  final names = [for (final page in phonePages) page.name];
  final notebook = [
    for (final page in phonePages)
      if (page.name.startsWith('A note’s')) page,
    ...phonePages.sublist(names.indexOf(_first), names.indexOf(_last) + 1),
    PhonePage('Suggested changes to notes, made', (tour) async {
      await phonePages[names.indexOf(_last)].open(tour);
      await tour.tap('Suggest changes');
    }),
  ];

  Future<void> see(
    WidgetTester tester,
    PhonePage page,
    Future<void> Function(PhoneTour tour) look, {
    double scale = 1,
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await page.open(tour);
      await look(tour);
    },
    screen: _phone,
    textScale: scale,
    state: page.state,
    path: page.path,
    layout: page.layout,
    replies: page.replies,
  );

  Future<void> down(
    PhoneTour tour,
    Future<void> Function(int screen) look,
  ) async {
    await look(0);
    final position = PageMeasure(tour.tester).position;
    for (
      var screen = 1;
      position != null &&
          position.maxScrollExtent.isFinite &&
          position.pixels < position.maxScrollExtent;
      screen++
    ) {
      position.jumpTo(
        math.min(
          position.pixels + _phone.height * .6,
          position.maxScrollExtent,
        ),
      );
      await tour.settle(3);
      await look(screen);
    }
  }

  for (final page in notebook) {
    testWidgets(
      '${page.name} can be read out: it has a heading and every control a name',
      (tester) async {
        binding.headings.clear();
        final semantics = tester.ensureSemantics();
        await see(tester, page, (tour) async {
          await down(
            tour,
            (_) =>
                expectLater(tester, meetsGuideline(labeledTapTargetGuideline)),
          );
        });
        expect(
          binding.headings.entries.where((said) => said.value > 0),
          isNotEmpty,
          reason: 'no heading',
        );
        semantics.dispose();
      },
    );

    testWidgets('${page.name} keeps its words whole at the largest size', (
      tester,
    ) async {
      final folder = Platform.environment['HOME_PICTURES'];
      await see(tester, page, scale: 3.12, (tour) async {
        final broken = <String>{};
        await down(tour, (screen) async {
          broken.addAll(brokenWords(tester, upTo: _anyLength));
          if (folder != null) {
            final name = page.name.replaceAll(RegExp('[^A-Za-z]+'), '-');
            await tour.loadPictures();
            await tour.photograph('$folder/large-$name-$screen.png');
          }
        });
        broken.removeWhere(_excerpt);
        expect(broken, isEmpty, reason: broken.join('\n'));
      });
    });

    testWidgets('${page.name} stands still with reduced motion', (
      tester,
    ) async {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
      await see(tester, page, (tour) async {
        await tour.settle();
        expect(tester.binding.transientCallbackCount, 0);
      });
    });
  }
}
