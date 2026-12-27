import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/broken_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _largest = 3.12, _anyLength = 99;
const _notes = {'Notebook', 'Notebook without a library', 'Notes in a book'};

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  final names = [for (final page in phonePages) page.name];
  final first = names.indexOf('Settings');
  final last = names.indexOf('Trusted devices');
  for (final page in [
    ...phonePages.sublist(first, last + 1),
    ...phonePages.where((page) => _notes.contains(page.name)),
  ]) {
    testWidgets('${page.name} keeps its words whole', (tester) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          final broken = brokenWords(tester, upTo: _anyLength);
          final position = PageMeasure(tester).position;
          while (position != null &&
              position.maxScrollExtent.isFinite &&
              position.pixels < position.maxScrollExtent) {
            position.jumpTo(
              math.min(position.pixels + 620, position.maxScrollExtent),
            );
            await tour.settle(3);
            broken.addAll(brokenWords(tester, upTo: _anyLength));
          }
          expect(broken, isEmpty, reason: broken.join('\n'));
        },
        screen: const Size(402, 874),
        textScale: _largest,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
    });
  }
}
