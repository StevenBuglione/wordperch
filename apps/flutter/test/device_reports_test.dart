import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show DeviceActionKind;
import 'package:wordperch_playground/data/diagnostics/last_run.dart';
import 'package:wordperch_playground/data/diagnostics/reports.dart';
import 'package:wordperch_playground/data/diagnostics/store.dart';
import 'package:wordperch_playground/domain/device_report.dart';
import 'package:wordperch_playground/domain/voice_quality.dart';

const owner = 'https://books.test.reader.ada';
const title = 'The Salt Road';

class Phone implements DeviceSystem {
  Phone([this.reports = const []]);
  List<Json> reports;
  int thanked = 0;
  @override
  String get platform => 'ios';
  @override
  Future<LastRun?> lastRun() async => (
    system: '26.1',
    model: 'iPhone17,1',
    sinceStart: const Duration(milliseconds: 400),
    reports: reports,
  );
  @override
  Future<void> taken(int count) async {
    thanked++;
    reports = reports.sublist(count);
  }

  @override
  void watch(void Function() more) {}
}

class Full implements ReportStore {
  @override
  Future<String?> read(String owner) async => throw StateError('no disk');
  @override
  Future<void> write(String owner, String? saved) async =>
      throw StateError('no disk');
}

class Home {
  Home({ReportStore? store, Phone? phone, ReportQueue? queue})
    : store = store ?? MemoryReports(),
      phone = phone ?? Phone() {
    reports = DeviceReports(
      store: this.store,
      system: this.phone,
      version: '1.0',
      queue: queue,
      now: () => clock,
      idle: () => idle,
    );
    api = Api(
      Uri.parse('https://books.test'),
      client: MockClient((request) async {
        requests.add(request);
        if (!request.url.path.endsWith('/reports')) return other(request);
        final batch = jsonDecode(request.body) as Json;
        batches.add(batch);
        return answer(batch);
      }),
      watch: reports,
    );
    addTearDown(() {
      reports.dispose();
      api.close();
    });
  }
  final ReportStore store;
  final Phone phone;
  late final DeviceReports reports;
  late final Api api;
  DateTime clock = DateTime.utc(2026, 12, 23, 9);
  bool idle = true, development = false;
  final batches = <Json>[];
  final requests = <http.Request>[];
  FutureOr<http.Response> Function(http.Request) other = (_) =>
      http.Response('{}', 200);
  late FutureOr<http.Response> Function(Json) answer = (_) => http.Response(
    jsonEncode({'recorded': true, 'development': development}),
    200,
  );

  Future<void> open() => reports.signedIn(api, owner);
  void later(Duration time) => clock = clock.add(time);
  Future<void> send() async {
    later(const Duration(minutes: 1));
    await reports.send();
  }

  List<Json> get sent => [
    for (final batch in batches) ...(batch['entries'] as List).cast<Json>(),
  ];
  List<Json> of(String kind) => [
    for (final entry in sent)
      if (entry['kind'] == kind) entry,
  ];
  void breaks(int number) => reports.failed(
    StateError('$title $number'),
    StackTrace.fromString('#$number'),
  );
}

void main() {
  test('a page turn is a part of reader, and Focus is a screen', () async {
    final home = Home();
    await home.open();
    var focus = false;
    void shown(int frame, int raster) => home.reports.framed(
      build: const Duration(milliseconds: 2),
      raster: Duration(milliseconds: raster),
      total: Duration(milliseconds: raster + 2),
      frame: frame,
    );
    home.reports
      ..shows('reader')
      ..focusing = (() => focus)
      ..turns.note(11, 'page_curl')
      ..turns.note(12, 'page_curl')
      ..turns.note(14, 'page_scroll');
    shown(10, 3);
    shown(11, 30);
    shown(12, 3);
    shown(13, 3);
    focus = true;
    shown(14, 3);
    shown(15, 40);
    home.reports.shows('library');
    shown(16, 3);
    await home.send();
    expect(
      {
        for (final entry in home.of('frames'))
          entry['screen']: (entry['shown'], entry['slow']),
      },
      {
        'reader': (5, 1),
        'page_curl': (2, 1),
        'page_scroll': (1, 0),
        'focus': (1, 1),
        'library': (1, 0),
      },
    );
  });

  test('what a phone sends every day holds no words', () async {
    final home = Home();
    await home.reports.findLastRun();
    await home.open();
    home.reports
      ..shows('reader', book: '7')
      ..failed(StateError(title), StackTrace.current)
      ..did(DeviceActionKind.tapped, target: 'Cover', text: title)
      ..started()
      ..bookOpened(const Duration(milliseconds: 90))
      ..framed(
        build: const Duration(milliseconds: 4),
        raster: const Duration(milliseconds: 30),
        total: const Duration(milliseconds: 40),
      )
      ..framed(
        build: const Duration(milliseconds: 2),
        raster: const Duration(milliseconds: 3),
        total: const Duration(milliseconds: 800),
      )
      ..talked(
        VoiceQuality(0)
          ..connects(300)
          ..asks(1000)
          ..sounds(1, 1700)
          ..runsOut(1)
          ..sounds(1, 2000),
        2,
      );
    await home.api.call(Operation.readerSearch, query: {'q': title});
    home.other = (_) => http.Response('{}', 503);
    await expectLater(
      home.api.call(Operation.bookDetail, path: {'id': '7'}),
      throwsA(isA<ApiFailure>()),
    );
    await home.send();

    expect(jsonEncode(home.batches), isNot(contains(title)));
    expect(home.of('action'), isEmpty);
    expect(home.of('error').single['errorType'], 'StateError');
    expect(home.of('error').single['stack'], isNotEmpty);
    expect(home.of('start').single['durationMs'], greaterThanOrEqualTo(399));
    expect(home.of('book_open').single['durationMs'], 90);
    expect(home.of('frames').single, containsPair('slow', 1));
    expect(home.of('frames').single, containsPair('frozen', 1));
    expect(home.of('frames').single, containsPair('longestMs', 800));
    expect(home.of('voice').single, containsPair('connectMs', 300));
    expect(home.of('voice').single, containsPair('firstSoundMs', 700));
    expect(home.of('voice').single, containsPair('dropouts', 1));
    expect(home.of('voice').single, containsPair('routeChanges', 2));
    final failed = home.of('request').single;
    expect(failed['route'], Operation.bookDetail.path);
    expect(failed['status'], 503);
    expect(home.batches.single['app'], {
      'platform': 'ios',
      'version': '1.0',
      'system': '26.1',
      'model': 'iPhone17,1',
    });
  });

  test('every request carries a trace that is new for each tap', () async {
    final home = Home();
    await home.open();
    Future<String> trace() async {
      await home.api.call(Operation.bookDetail, path: {'id': '7'});
      final sent = home.requests.last.headers['traceparent']!;
      expect(sent, matches(RegExp(r'^00-[0-9a-f]{32}-[0-9a-f]{16}-01$')));
      return sent;
    }

    String part(String sent) => sent.split('-')[1];
    home.reports.tapped();
    final (first, second) = (await trace(), await trace());
    expect(part(first), part(second));
    expect(first, isNot(second), reason: 'each request is its own span');
    home.reports.tapped();
    final third = await trace();
    expect(part(third), isNot(part(first)));
    home.later(const Duration(seconds: 11));
    final (fourth, fifth) = (await trace(), await trace());
    expect({third, fourth, fifth}.map(part).toSet(), hasLength(3));
  });

  test('detail is sent only while the server says so', () async {
    final home = Home()..development = true;
    await home.open();
    await home.send();
    expect(home.reports.development.value, isTrue);
    home.reports
      ..shows('book', book: '7')
      ..did(DeviceActionKind.tapped, target: 'Cover', text: title);
    home.breaks(1);
    await home.api.call(Operation.readerSearch, query: {'q': title});
    await home.send();
    expect(home.of('action').map((entry) => entry['action']), [
      'closed',
      'opened',
      'tapped',
      'searched',
    ]);
    expect(home.of('action')[1]['book'], '7');
    expect(home.of('error').single['text'], contains(title));

    home.reports.did(DeviceActionKind.tapped, text: title);
    home.breaks(2);
    home.reports.developing(on: false);
    final before = home.batches.length;
    await home.send();
    final last = home.batches.sublist(before);
    expect(jsonEncode(last), isNot(contains(title)));
    expect(
      (last.single['entries'] as List).single,
      containsPair('kind', 'error'),
    );
  });

  test('a phone without a connection keeps and later sends once', () async {
    final home = Home();
    final works = home.answer;
    await home.open();
    home
      ..breaks(1)
      ..answer = (_) => throw http.ClientException('offline');
    await home.send();
    await home.send();
    expect(home.batches.map((batch) => batch['batch']).toSet(), hasLength(1));
    expect(home.reports.waiting, 1);
    home
      ..breaks(2)
      ..answer = works;
    await home.send();
    await home.send();
    final ids = home.batches.map((batch) => batch['batch']).toList();
    expect(ids.take(3).toSet(), hasLength(1));
    expect(home.reports.waiting, 0);
    final landed = home.batches.skip(2).toList();
    expect(landed.map((one) => (one['entries'] as List).length), [1, 1]);
  });

  test('an app that was killed sends the same batch again', () async {
    final store = MemoryReports();
    final killed = Home(store: store);
    await killed.open();
    killed
      ..breaks(1)
      ..answer = (_) => Completer<http.Response>().future;
    killed.later(const Duration(minutes: 1));
    unawaited(killed.reports.send());
    await pumpEventQueue();
    expect(killed.batches, hasLength(1));

    final next = Home(store: store);
    next.breaks(2);
    await next.open();
    await next.send();
    expect(next.batches.first['batch'], killed.batches.single['batch']);
    expect(next.batches.first['entries'], killed.batches.single['entries']);
    await next.send();
    expect(next.of('error'), hasLength(2));
    expect(store.kept, isEmpty);
  });

  test('a full queue drops the oldest', () async {
    final queue = ReportQueue(most: 5);
    for (var i = 0; i < 8; i++) {
      queue.add({'at': i});
    }
    expect(queue.entries.map((entry) => entry['at']), [3, 4, 5, 6, 7]);
    final batch = queue.batch(() => 'first')!;
    expect(batch.entries, hasLength(5));
    queue
      ..add({'at': 8})
      ..settle('first');
    expect(queue.entries.single['at'], 8, reason: 'a dropped batch is whole');

    final small = ReportQueue(mostBytes: 2000);
    for (var i = 0; i < 50; i++) {
      small.add({'at': i, 'text': 'é' * 100});
    }
    expect(small.bytes, lessThanOrEqualTo(2000));
    expect(small.entries.last['at'], 49);

    final long = ReportQueue();
    for (var i = 0; i < 450; i++) {
      long.add({'at': i});
    }
    expect(long.batch(() => 'a')!.entries, hasLength(200));
  });

  test('an older server is asked once and left alone', () async {
    final home = Home()..answer = (_) => http.Response('{}', 404);
    await home.open();
    home.breaks(1);
    await home.send();
    home.breaks(2);
    await home.send();
    expect(home.batches, hasLength(1));
    expect(home.reports.waiting, 0);
    home.later(const Duration(days: 1));
    home.breaks(3);
    await home.send();
    expect(home.batches, hasLength(2), reason: 'it may have been updated');
  });

  test('a refused batch is dropped and a busy server is tried again', () async {
    final home = Home()..answer = (_) => http.Response('{}', 429);
    await home.open();
    home.breaks(1);
    await home.send();
    expect(home.reports.waiting, 1);
    home.answer = (_) => http.Response('{}', 400);
    await home.send();
    expect(home.reports.waiting, 0);
  });

  test('a report never signs the reader out or breaks the app', () async {
    final home = Home(store: Full())
      ..answer = (_) => http.Response('{"code":"sign_in_required"}', 401);
    var out = false;
    home.api.onUnauthorized = () => out = true;
    await home.open();
    home.breaks(1);
    await home.send();
    expect(home.batches, hasLength(1));
    expect(out, isFalse);
  });

  testWidgets('nothing is sent while a page may be turning', (tester) async {
    final home = Home()..idle = false;
    await home.open();
    home.breaks(1);
    await tester.pump(const Duration(minutes: 10));
    expect(home.batches, isEmpty);
    home.idle = true;
    await tester.pump(DeviceReports.patience);
    await tester.pump();
    expect(home.batches, hasLength(1));
    await home.reports.leaving();
    home
      ..breaks(2)
      ..later(const Duration(minutes: 1));
    await tester.pump(const Duration(minutes: 10));
    expect(home.batches, hasLength(1), reason: 'the app is in the background');
    home.reports.resumed();
    await tester.pump(DeviceReports.settles);
    await tester.pump();
    expect(home.batches, hasLength(2));
    await home.reports.signedOut();
  });

  test('what the last run left is kept before the phone forgets it', () async {
    final phone = Phone([
      {
        'kind': 'crash',
        'at': 5,
        'errorType': 'SIGSEGV',
        'stack': ['Runner 0x10 0x1 + 3'],
      },
    ]);
    final home = Home(phone: phone);
    await home.reports.findLastRun();
    await home.reports.findLastRun();
    expect(phone.thanked, 0);
    await home.open();
    await home.send();
    expect(phone.thanked, 1);
    expect(home.of('crash').single['errorType'], 'SIGSEGV');
  });

  test('another account never sends what the first one left', () async {
    final store = MemoryReports();
    final home = Home(store: store);
    await home.open();
    home.breaks(1);
    await home.reports.signedIn(home.api, 'https://books.test.reader.ben');
    await home.send();
    expect(home.of('error'), isEmpty);
    expect(store.kept.keys, [owner]);
    await home.reports.signedIn(home.api, owner);
    expect(home.reports.waiting, 1);
    await home.reports.signedOut();
    expect(store.kept, isEmpty);
    expect(home.reports.waiting, 0);
  });

  test('the same trouble again and again is told once a minute', () async {
    final home = Home();
    await home.open();
    for (var i = 0; i < 100; i++) {
      home.breaks(1);
    }
    expect(home.reports.waiting, 1);
    for (var i = 0; i < 100; i++) {
      home.breaks(i);
    }
    expect(home.reports.waiting, 10);
  });

  test('screens go by the names the server knows', () {
    for (final (place, name) in [
      (<String>[], 'home'),
      (['reader', '7'], 'reader'),
      (['shelf', 'author', '3', title], 'author'),
      (['settings', 'devices'], 'devices'),
      (['settings', 'fonts'], 'settings'),
      (['search', title], 'search'),
      (['admin', 'backups'], 'server'),
      (['chats', 'x'], 'chat'),
    ]) {
      expect(screenName(place, tv: false), name);
    }
    expect(screenName(const [], tv: true), 'tv_home');
  });
}
