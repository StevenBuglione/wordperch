import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/replay.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/offline/watched_store.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notes/queue_words.dart';

import 'queue_fixture.dart';

void main() {
  late MemoryStore device;
  late ValueNotifier<bool> refused;
  late WatchedStore store;
  late int said;
  setUp(() {
    device = MemoryStore();
    refused = ValueNotifier(false);
    store = WatchedStore(device, refused: refused);
    said = 0;
  });

  Future<void> save() => store.access(['a'], (bucket) => bucket['a'] = '1');

  test('a device that refuses is said once, and again after it kept', () async {
    final stop = whenRefused(refused, () => said++);
    device.denied = true;
    await expectLater(save(), throwsA(isA<StorageFailure>()));
    await expectLater(save(), throwsA(isA<StorageFailure>()));
    expect(said, 1);
    device.denied = false;
    await save();
    expect((device.data['a'], refused.value, said), ('1', false, 1));
    device.denied = true;
    await expectLater(save(), throwsA(isA<StorageFailure>()));
    expect(said, 2);
    stop();
    refused
      ..value = false
      ..value = true;
    expect(said, 2);
  });

  test('a refusal from before anyone listened is said too', () async {
    device.denied = true;
    await expectLater(save(), throwsA(isA<StorageFailure>()));
    final stop = whenRefused(refused, () => said++);
    expect(said, 0);
    await pumpEventQueue();
    expect(said, 1);
    stop();
  });

  test('a change that fails by itself is not the device refusing', () async {
    whenRefused(refused, () => said++);
    await expectLater(
      store.access(['a'], (_) => throw const StorageFailure()),
      throwsA(isA<StorageFailure>()),
    );
    expect((refused.value, said), (false, 0));
  });

  test('the reader hears it in plain words', () {
    expect(
      queueNotice(const ReaderStrings('en'), (
        trouble: QueueTrouble.nothingKept,
        count: 1,
      )),
      'Changes can’t be saved on this device right now. '
      'Stay connected to your server so nothing is lost.',
    );
  });
}
