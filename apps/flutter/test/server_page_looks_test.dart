import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _runs = [
  ('Your server', 'Updates, a reader'),
  ('Helpers on the server', 'Turn on a plugin for a library'),
  ('Films and trailers on the server', 'Films and trailers on the server'),
  ('Music on the server', 'Add a music folder'),
  ('A person’s devices', 'A person’s devices'),
  ('A person’s permissions', 'A person’s permissions'),
];
const _leastContrast = 3.0, _switchedOff = .38;

Iterable<RenderParagraph> _said() => find
    .byType(RichText)
    .hitTestable()
    .evaluate()
    .map((one) => one.renderObject! as RenderParagraph)
    .where((one) => one.text.toPlainText().trim().isNotEmpty);

List<String> _words() => [for (final one in _said()) one.text.toPlainText()];

double _contrast(Color a, Color b) {
  final (one, two) = (a.computeLuminance() + .05, b.computeLuminance() + .05);
  return one > two ? one / two : two / one;
}

Future<List<String>> _faint(PhoneTour tour) async {
  final seen = await tour.pixels();
  Color ground(Rect area) {
    var (red, green, blue, count) = (0, 0, 0, 0);
    void look(double across, double down) {
      final (x, y) = (across.round(), down.round());
      if (x < 0 || y < 0 || x >= seen.width || y >= seen.height) return;
      final at = (y * seen.width + x) * 4;
      red += seen.bytes[at];
      green += seen.bytes[at + 1];
      blue += seen.bytes[at + 2];
      count++;
    }

    for (var x = area.left; x < area.right; x++) {
      look(x, area.top - 1);
      look(x, area.bottom);
    }
    return Color.fromARGB(255, red ~/ count, green ~/ count, blue ~/ count);
  }

  final faint = <String>[];
  for (final one in _said()) {
    final ink = one.text.style?.color;
    if (ink == null || (ink.a - _switchedOff).abs() < .01) continue;
    final under = ground(one.localToGlobal(Offset.zero) & one.size);
    final contrast = _contrast(Color.alphaBlend(ink, under), under);
    if (contrast < _leastContrast) {
      faint.add('“${one.text.toPlainText()}” $contrast: $ink on $under');
    }
  }
  return faint;
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  final names = [for (final page in phonePages) page.name];
  final pages = [
    for (final (first, last) in _runs)
      ...phonePages.sublist(names.indexOf(first), names.indexOf(last) + 1),
  ];

  Future<void> open(
    WidgetTester tester,
    PhonePage page,
    String look,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(
    tester,
    (tour) async {
      await page.open(tour);
      await tour.settle(40);
      await body(tour);
    },
    screen: const Size(402, 874),
    appearance: look,
    state: page.state,
    signedOut: page.signedOut,
    welcomed: page.welcomed,
    path: page.path,
    layout: page.layout,
    replies: page.replies,
    music: page.sampleMusic,
  );

  for (final page in pages) {
    testWidgets('${page.name} can be read in dark and light', (tester) async {
      for (final look in ['DARK', 'PAPER']) {
        await open(tester, page, look, (tour) async {
          expect(await _faint(tour), isEmpty, reason: look);
        });
      }
    });

    testWidgets('${page.name} says the same and rests with Reduce Motion', (
      tester,
    ) async {
      final moving = <String>[];
      await open(tester, page, 'DARK', (_) async => moving.addAll(_words()));
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
      await open(tester, page, 'DARK', (_) async {
        expect(_words(), moving);
        final spinners = find.byType(CircularProgressIndicator).evaluate();
        expect(
          tester.binding.transientCallbackCount,
          spinners.length,
          reason: 'only a spinner for work in progress may move',
        );
      });
    });
  }
}
