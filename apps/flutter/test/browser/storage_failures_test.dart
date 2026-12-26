@TestOn('browser')
library;

import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:flutter_test/flutter_test.dart';
import 'package:web/web.dart' as web;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/offline/storage_web.dart';

void _queues({required bool open}) {
  JSPromise<JSAny?> refused() => Future<JSAny?>.error(StateError('shut')).toJS;
  globalContext['wordperchQueues'] = JSObject()
    ..['lock'] = ((JSFunction work) {
      if (!open) return refused();
      try {
        work.callAsFunction();
      } on Object catch (_) {
        return refused();
      }
      return Future<JSAny?>.value().toJS;
    }).toJS
    ..['send'] =
        ((JSString kind, JSFunction work) =>
                open ? work.callAsFunction()! as JSPromise<JSAny?> : refused())
            .toJS;
}

void main() {
  setUp(() => web.window.localStorage.clear());

  test('a change that is refused fails with its own reason', () async {
    _queues(open: true);
    final store = PlatformStore();
    await expectLater(
      store.access(['a'], (_) => throw const StorageFailure()),
      throwsA(isA<StorageFailure>()),
    );
    await expectLater(
      store.access(['a'], (_) => throw const FormatException('torn')),
      throwsA(isA<FormatException>()),
    );
  });

  test('work done in turn fails with its own reason', () async {
    _queues(open: true);
    await expectLater(
      PlatformStore().sendInTurn(
        'books',
        () async => throw const ApiFailure(409, 'changed'),
      ),
      throwsA(isA<ApiFailure>().having((e) => e.status, 'status', 409)),
    );
  });

  test('a browser that keeps nothing is a storage failure', () async {
    _queues(open: false);
    final store = PlatformStore();
    await expectLater(
      store.access(['a'], (_) {}),
      throwsA(isA<StorageFailure>()),
    );
    await expectLater(
      store.sendInTurn('books', () async {}),
      throwsA(isA<StorageFailure>()),
    );
  });
}
