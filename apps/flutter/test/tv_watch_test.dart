import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/tv_watch.dart';

class _Server extends http.BaseClient {
  bool reachable = true;
  int asked = 0, held = 0;

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    asked++;
    if (!reachable) throw http.ClientException('no network');
    if (request.url.queryParameters['after'] != null) {
      held++;
      final ended = Completer<void>();
      final wait = Timer(TvWatch.wait, ended.complete);
      if (request case http.Abortable(:final abortTrigger?)) {
        unawaited(
          abortTrigger.then((_) {
            if (!ended.isCompleted) ended.complete();
          }),
        );
      }
      await ended.future;
      held--;
      if (wait.isActive) {
        wait.cancel();
        throw http.RequestAbortedException(request.url);
      }
    }
    return http.StreamedResponse(
      Stream.value(utf8.encode('{"version":"v-1","devices":[]}')),
      200,
      headers: {'content-type': 'application/json'},
    );
  }
}

const _hiding = [AppLifecycleState.inactive, AppLifecycleState.hidden];
const _locking = [..._hiding, AppLifecycleState.paused];
const _opening = [
  AppLifecycleState.hidden,
  AppLifecycleState.inactive,
  AppLifecycleState.resumed,
];

void main() {
  Future<void> watching(
    WidgetTester tester,
    Future<void> Function(_Server server, TvWatch watch) body, {
    bool offline = false,
    List<AppLifecycleState> before = const [],
  }) async {
    void still() {}
    final binding = tester.binding;
    binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    before.forEach(binding.handleAppLifecycleStateChanged);
    final server = _Server();
    final api = Api(Uri.parse('https://example.test/'), client: server);
    final watch = TvWatch(api, offline: offline)..addListener(still);
    await tester.pump(const Duration(seconds: 1));
    try {
      await body(server, watch);
    } finally {
      watch
        ..removeListener(still)
        ..dispose();
      api.close();
      if (binding.lifecycleState != AppLifecycleState.resumed) {
        _opening.forEach(binding.handleAppLifecycleStateChanged);
      }
      await tester.pump(const Duration(minutes: 1));
    }
  }

  void app(WidgetTester tester, List<AppLifecycleState> states) =>
      states.forEach(tester.binding.handleAppLifecycleStateChanged);

  for (final (name, away) in [
    ('the app goes to the background', _hiding),
    ('the screen locks', _locking),
  ]) {
    testWidgets('the held request ends when $name', (tester) async {
      await watching(tester, (server, watch) async {
        expect(server.held, 1);
        app(tester, away);
        await tester.pump();
        expect(server.held, 0);
        final before = server.asked;
        await tester.pump(const Duration(minutes: 10));
        watch.look();
        await tester.pump(const Duration(minutes: 1));
        expect(server.asked, before);
        app(tester, [
          if (away.last == AppLifecycleState.paused) AppLifecycleState.hidden,
          AppLifecycleState.inactive,
          AppLifecycleState.resumed,
        ]);
        await tester.pump(const Duration(seconds: 1));
        expect(server.held, 1);
      });
    });
  }

  testWidgets('an app started in the background asks once it is seen', (
    tester,
  ) async {
    await watching(tester, before: _locking, (server, watch) async {
      await tester.pump(const Duration(minutes: 5));
      expect(server.asked, 0);
      app(tester, _opening);
      await tester.pump(const Duration(seconds: 1));
      expect(server.held, 1);
    });
  });

  testWidgets('a library opened offline never asks', (tester) async {
    await watching(tester, offline: true, (server, watch) async {
      watch.look();
      await tester.pump(const Duration(minutes: 5));
      app(tester, _locking);
      app(tester, _opening);
      await tester.pump(const Duration(minutes: 5));
      expect(server.asked, 0);
    });
  });

  testWidgets('a lost connection holds nothing and is tried ever less often', (
    tester,
  ) async {
    await watching(tester, (server, watch) async {
      server.reachable = false;
      await tester.pump(TvWatch.wait);
      await tester.pump(const Duration(seconds: 30));
      final before = server.asked;
      expect(server.held, 0);
      await tester.pump(const Duration(seconds: 60));
      expect(server.asked - before, lessThanOrEqualTo(7));
      server.reachable = true;
      await tester.pump(const Duration(seconds: 11));
      await tester.pump(const Duration(seconds: 1));
      expect(server.held, 1);
    });
  });
}
