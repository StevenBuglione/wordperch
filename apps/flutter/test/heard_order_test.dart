import 'package:flutter/widgets.dart' show Size;
import 'package:flutter_test/flutter_test.dart';

import 'support/heard_order.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  test('every page named here is still a page', () {
    final names = {for (final page in phonePages) page.name};
    expect(names, containsAll(inAnotherOrder.keys));
  });

  for (final page in phonePages.where(
    (page) => !inAnotherOrder.containsKey(page.name),
  )) {
    testWidgets('${page.name} is heard from its top', (tester) async {
      final handle = tester.ensureSemantics();
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          expect(heardOutOfOrder(tester, page.name), isNull);
        },
        screen: const Size(402, 874),
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
      handle.dispose();
    });
  }
}
