import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/cards.dart';
import 'package:wordperch_playground/data/offline/storage.dart';

import 'queue_fixture.dart';

const review = <String, dynamic>{
  'id': 'r',
  'revision': 2,
  'due': true,
  'quote': 'private',
};
const grade = {
  'reviewId': 'r',
  'revision': 2,
  'recalled': true,
  'operationId': 'old',
};
const owner = 'https://library.example/tenant.reader.alice';
const key = 'cards.waiting.$owner';
Future<Json> unavailable(Json r, bool yes, {String? operation}) async =>
    throw const ApiFailure(503, 'unavailable');
void main() {
  late MemoryStore store;
  setUp(() {
    store = MemoryStore();
  });
  test('readers and paired TVs on the same origin never share a queue', () {
    final url = Uri.parse('https://library.example/tenant/');
    expect(ownerKey(url, 'alice', display: false), owner);
    expect(
      ownerKey(url, 'alice', display: true),
      'https://library.example/tenant.display.alice',
    );
  });
  test(
    'an interrupted review stores only its opaque grade and retries it once with the same operation',
    () async {
      final q = CardQueue(store, owner, unavailable);
      addTearDown(q.dispose);
      expect(await q.record(review, true), isTrue);
      expect(q.available(review), isFalse);
      final raw = store.data[key]!;
      final entry = (jsonDecode(raw) as List).single as Json;
      expect(entry.keys, unorderedEquals(grade.keys));
      expect(raw, isNot(contains('private')));
      final next = CardQueue(store, owner, (r, yes, {operation}) async {
        expect(operation, entry['operationId']);
        expect(yes, isTrue);
        return {'id': 'r', 'revision': 3};
      });
      addTearDown(next.dispose);
      expect(await next.record(review, false), isFalse);
      await Future<void>.delayed(Duration.zero);
      expect(store.data[key], isNull);
      expect(next.available(review), isFalse);
      expect(next.available({...review, 'revision': 3}), isTrue);
      expect(next.available({...review, 'revision': 3, 'due': false}), isFalse);
    },
  );
  test('a rejected grade suppresses only its old revision', () async {
    store.data[key] = jsonEncode([grade]);
    final q = CardQueue(
      store,
      owner,
      (r, yes, {operation}) async =>
          throw const ApiFailure(409, 'card_review_changed'),
    );
    addTearDown(q.dispose);
    await q.send();
    expect(q.conflicts, 1);
    expect(q.available(review), isFalse);
    expect(store.data[key], isNull);
  });
  test(
    'foreign acknowledgement or timeout cannot remove a queued grade',
    () async {
      store.data[key] = jsonEncode([grade]);
      for (final result in [
        {'id': 'foreign', 'revision': 4},
        {'id': 'r', 'revision': 2},
        null,
      ]) {
        final q = CardQueue(
          store,
          owner,
          (r, yes, {operation}) async =>
              result ?? (throw TimeoutException('offline')),
        );
        addTearDown(q.dispose);
        await q.send();
        expect(store.data[key], jsonEncode([grade]));
      }
    },
  );
  test('a reply cannot clear a replacement or mutate after sign-out', () async {
    for (final signOut in [false, true]) {
      store.data[key] = jsonEncode([grade]);
      final other = {...grade, 'operationId': 'new'};
      final done = Completer<Json>();
      final q = CardQueue(
        store,
        owner,
        (r, yes, {operation}) =>
            operation == 'old' ? done.future : unavailable(r, yes),
      );
      final run = q.send();
      await Future<void>.delayed(Duration.zero);
      if (signOut) {
        q.dispose();
      } else {
        store.data[key] = jsonEncode([other]);
      }
      done.complete({'id': 'r', 'revision': 3});
      await run;
      expect(store.data[key], jsonEncode([signOut ? grade : other]));
      if (!signOut) q.dispose();
    }
  });
  test('full, damaged or inaccessible queues never overwrite grades', () async {
    final q = CardQueue(store, owner, unavailable);
    addTearDown(q.dispose);
    for (final raw in ['{', '[]invalid', '[{}]', '[123]']) {
      store.data[key] = raw;
      await expectLater(q.record(review, true), throwsA(isA<StorageFailure>()));
      expect(store.data[key], raw);
    }
    store.data[key] = jsonEncode(List.filled(500, grade));
    expect(await q.record({...review, 'id': 'another'}, false), isFalse);
    expect(q.storage.items.length, 500);
    store.denied = true;
    await expectLater(q.record(review, true), throwsA(isA<StorageFailure>()));
  });
}
