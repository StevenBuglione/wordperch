import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_check.dart';

import 'support/phone_tour.dart';
import 'support/sample_covers.dart';

const _tuning = bool.fromEnvironment('TUNING');
const _each = 60;
const _replaced = {CoverVerdict.printedPage, CoverVerdict.blank};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('good covers stay and pages of text are found', (tester) async {
    final seeds = [for (var i = 0; i < _each; i++) (_tuning ? 0 : 5000) + i];
    final kept = <String, int>{}, found = <String, int>{};
    final wrong = <String>[];
    var good = 0;
    await tester.runAsync(() async {
      for (final MapEntry(key: name, value: image)
          in (await SampleCovers.art()).entries) {
        for (final how in SampleCovers.treatments) {
          final check = await SampleCovers.check(
            await SampleCovers.treated(image, how),
          );
          good++;
          if (_replaced.contains(check.verdict)) wrong.add('$name, $how');
        }
      }
      for (final kind in SampleCovers.covers.entries) {
        for (final seed in seeds) {
          final check = await SampleCovers.check(
            await SampleCovers.draw(kind.value, seed),
          );
          good++;
          if (_replaced.contains(check.verdict)) {
            wrong.add('${kind.key} $seed');
          } else {
            kept.update(kind.key, (n) => n + 1, ifAbsent: () => 1);
          }
        }
      }
      for (final kind in {
        ...SampleCovers.pages,
        ...SampleCovers.titlePages,
      }.entries) {
        for (final seed in seeds) {
          final check = await SampleCovers.check(
            await SampleCovers.draw(kind.value, seed),
          );
          final hit = _replaced.contains(check.verdict) ? 1 : 0;
          found.update(kind.key, (n) => n + hit, ifAbsent: () => hit);
        }
      }
    });
    printOnFailure('$found');
    if (_tuning) debugPrint('good $good wrong $wrong\nkept $kept\n$found');
    expect(wrong, isEmpty);
    expect(good, greaterThan(400));
    final pages = SampleCovers.pages.keys.map((name) => found[name]!);
    expect(
      pages.reduce((a, b) => a + b),
      greaterThan(pages.length * _each * .7),
    );
  });
}
