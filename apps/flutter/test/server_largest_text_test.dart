import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/broken_words.dart';
import 'support/film_pages.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _largest = 3.12, _short = 9;
const _forReaders = {'Music for a book', 'An album', 'Music for some chapters'};

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  final names = [for (final page in phonePages) page.name];
  final first = names.indexOf('Your server');
  final last = names.indexOf('Trusted devices');
  final films = {for (final page in filmPages) page.name};
  for (final page in phonePages.sublist(first, last + 1)) {
    if (films.contains(page.name) || _forReaders.contains(page.name)) continue;
    testWidgets('${page.name} keeps its words whole', (tester) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          final broken = brokenWords(tester, upTo: _short);
          final position = PageMeasure(tester).position;
          while (position != null &&
              position.maxScrollExtent.isFinite &&
              position.pixels < position.maxScrollExtent) {
            position.jumpTo(
              math.min(position.pixels + 620, position.maxScrollExtent),
            );
            await tour.settle(3);
            broken.addAll(brokenWords(tester, upTo: _short));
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
