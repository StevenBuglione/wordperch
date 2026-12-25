import 'package:flutter_test/flutter_test.dart';

import 'support/phone_store.dart';
import 'support/two_readers.dart';

void main() {
  for (final MapEntry(key: name, value: open) in PhoneStore.kinds.entries) {
    group(name, () {
      late PhoneStore store;
      setUp(() => store = open());
      twoReaders(
        () => store,
        (key, value) => store.data[key] = value,
        () => store.data.clear(),
      );
    });
  }
}
