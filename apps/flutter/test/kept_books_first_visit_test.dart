import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/storage.dart';

import 'queue_fixture.dart';
import 'support/two_readers.dart';

class _LateFirstTurn extends MemoryStore {
  final first = Completer<void>();
  int _asked = 0;

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) async {
    if (_asked++ == 0) await first.future;
    await work();
  }
}

void main() {
  test('books are listed only once the device knows whose they are', () async {
    final store = _LateFirstTurn();
    final books = SavedBooks(store, ShelfFiles(), 'ann');
    final connected = books.connect();
    final listed = books.list();
    await pumpEventQueue();
    store.first.complete();
    expect(await listed, isEmpty);
    expect(await connected, isFalse);
  });

  test('a device that keeps nothing says so instead of waiting', () async {
    final store = MemoryStore()..denied = true;
    final books = SavedBooks(store, ShelfFiles(), 'ann');
    await expectLater(books.connect(), throwsA(isA<StorageFailure>()));
    await expectLater(books.list(), throwsA(isA<StorageFailure>()));
  });
}
