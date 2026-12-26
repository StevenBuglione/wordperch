import 'dart:convert';
import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/storage.dart';

import 'queue_fixture.dart';
import 'support/two_readers.dart';

const Json _hers = {
  'bookId': 'harbor',
  'title': 'The Harbor',
  'editionId': 'new',
  'manifest': {'editionId': 'new', 'title': 'The Harbor', 'chapters': <Json>[]},
  'savedAt': 1,
  'texts': <String, String>{},
};

class _Tabs extends MemoryStore {
  _Tabs(int seed, {required this.inTurn}) : _random = Random(seed);
  final Random _random;
  final bool inTurn;
  Future<void> _last = Future.value();

  Future<void> _pause() async {
    for (var i = _random.nextInt(6); i > 0; i--) {
      await Future<void>.value();
    }
  }

  @override
  Future<void> access(List<String> keys, Mutation change) async {
    await _pause();
    await super.access(keys, change);
    await _pause();
  }

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) async {
    await _pause();
    if (!inTurn) return work();
    final turn = _last.then((_) => work());
    _last = turn.then((_) {}, onError: (Object _) {});
    await turn;
  }
}

class _Stopped implements Exception {}

class _StopsWhileClearing extends ShelfFiles {
  @override
  Future<void> remove(String name) async => throw _Stopped();
}

Future<List<String>> _answer(SavedBooks books) async {
  final seen = <String>[];
  try {
    seen.addAll([for (final entry in await books.list()) entry.book.title]);
  } on StorageFailure catch (_) {}
  try {
    if (await books.open('harbor') case final copy?) seen.add(copy.id);
  } on StorageFailure catch (_) {}
  return seen;
}

Future<bool> _told(SavedBooks books) => books.takeDropped();

Future<Device> _used({bool waiting = false, MemoryStore? store}) async {
  final device = Device(store ?? MemoryStore());
  final books = device.books(device.ann);
  await books.connect();
  await books.keep({..._hers, if (waiting) 'placeUnsent': true});
  expect(await _answer(books), contains('The Harbor'));
  return device;
}

void main() {
  for (final waiting in [false, true]) {
    final place = waiting ? 'waiting' : 'sent';

    for (final (left, name) in [
      (true, 'signed out'),
      (false, 'crashed or ran out'),
    ]) {
      test('asked before the next reader is known, after the last one $name '
          '(place $place)', () async {
        final device = await _used(waiting: waiting);
        if (left) await device.leave();
        expect(await _answer(device.books(device.bob)), isEmpty);
      });
    }

    test('two tabs that never wait for each other, in 2,000 orders '
        '(place $place)', () async {
      for (var seed = 0; seed < 2000; seed++) {
        final store = _Tabs(seed, inTurn: seed.isEven);
        final device = await _used(waiting: waiting, store: store);
        final hers = device.books(device.ann), his = device.books(device.bob);
        final answers = await Future.wait([
          _answer(his),
          if (seed % 4 < 2) device.leave().then((_) => <String>[]),
          his.connect().then((_) => <String>[]),
          _answer(his),
          hers
              .keep({..._hers, 'bookId': 'quay', 'title': 'The Quay'})
              .then((_) => <String>[], onError: (Object _) => <String>[]),
          _answer(device.books(device.bob)),
        ]);
        expect(answers.expand((titles) => titles), isEmpty, reason: '$seed');
        expect(await _answer(his), isEmpty, reason: '$seed');
      }
    });
  }

  test('a crash while the last reader’s books are cleared away', () async {
    final device = await _used();
    final stopped = _StopsWhileClearing()
      ..contents.addAll(device.files.contents);
    await expectLater(
      SavedBooks(device.store, stopped, device.bob).connect(),
      throwsA(isA<_Stopped>()),
    );
    final his = SavedBooks(device.store, stopped, device.bob);
    expect(await _answer(his), isEmpty);
    await his.connect();
    expect(await _answer(his), isEmpty);
  });

  for (final connects in [true, false]) {
    test('a list an older version left without a name is nobody’s, but a place '
        'not sent yet stays (${connects ? 'online' : 'offline'})', () async {
      final store = MemoryStore(), device = Device(store);
      Json listed(String id, {bool waiting = false}) => {
        'bookId': id,
        'title': id,
        'editionId': 'new',
        'savedAt': 1,
        'bytes': 1,
        if (waiting) 'placeUnsent': true,
      };
      store.data.addAll({
        'notes.lastReader': device.bob,
        'saved.placesListed': '1',
        'saved.books': jsonEncode([
          listed('harbor'),
          listed('quay', waiting: true),
        ]),
      });
      device.files.contents.addAll({
        'book-harbor': jsonEncode(_hers),
        'book-quay': jsonEncode({..._hers, 'bookId': 'quay'}),
      });
      final his = device.books(device.bob);
      expect(await _told(device.books(device.ann)), isFalse);
      if (connects) await his.connect();
      for (var look = 0; look < 2; look++) {
        expect(await _answer(his), ['quay']);
        expect(device.files.contents.keys, ['book-quay']);
      }
      expect(await _told(his), isTrue);
      expect(await _told(his), isFalse);
    });
  }

  test('a list that never changed hands keeps its reader’s books', () async {
    final store = MemoryStore(), device = await _used(store: store);
    store.data
      ..remove('saved.reader')
      ..remove('saved.placesListed');
    final hers = device.books(device.ann);
    expect(await _answer(hers), ['The Harbor', 'harbor']);
    expect(await _answer(hers), ['The Harbor', 'harbor']);
    await hers.connect();
    expect(await _answer(hers), ['The Harbor', 'harbor']);
    expect(await _told(hers), isFalse);
  });
}
