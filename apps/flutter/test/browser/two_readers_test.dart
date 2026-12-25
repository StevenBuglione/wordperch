@TestOn('browser')
library;

import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:flutter_test/flutter_test.dart';
import 'package:web/web.dart' as web;
import 'package:wordperch_playground/data/offline/storage_web.dart';

import '../support/two_readers.dart';

void main() {
  setUpAll(() {
    globalContext['wordperchQueues'] = JSObject()
      ..['lock'] = ((JSFunction work) {
        work.callAsFunction();
        return Future<JSAny?>.value().toJS;
      }).toJS
      ..['send'] =
          ((JSString kind, JSFunction work) =>
                  work.callAsFunction()! as JSPromise<JSAny?>)
              .toJS;
  });
  setUp(() => web.window.localStorage.clear());
  twoReaders(
    PlatformStore.new,
    (key, value) => web.window.localStorage.setItem('wordperch.$key', value),
    () => web.window.localStorage.clear(),
  );
}
