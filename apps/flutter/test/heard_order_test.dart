import 'package:flutter_test/flutter_test.dart';

import 'support/heard_order.dart';
import 'support/phone_pages.dart';

void main() {
  test('every page heard in another order is still a page', () {
    final names = {for (final page in phonePages) page.name};
    expect(names, containsAll(inAnotherOrder.keys));
  });
}
