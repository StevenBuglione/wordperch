@TestOn('browser')
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:web/web.dart' as web;
import 'package:wordperch_playground/data/offline/storage_web.dart';

import '../support/browser_queues.dart';
import '../support/two_readers.dart';

void main() {
  final queues = BrowserQueues();
  setUpAll(queues.install);
  setUp(() {
    queues.entries.clear();
    web.window.localStorage.clear();
  });
  twoReaders(
    PlatformStore.new,
    (key, value) {
      web.window.localStorage.setItem('wordperch.$key', value);
      queues.olderBuildWrote = true;
    },
    () {
      queues.entries.clear();
      web.window.localStorage.clear();
    },
  );
}
