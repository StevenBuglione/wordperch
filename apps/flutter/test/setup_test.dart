import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_link.dart';
import 'package:wordperch_playground/data/setup.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/cover_wall.dart';
import 'package:wordperch_playground/reader/pair_screen.dart';
import 'package:wordperch_playground/reader/television.dart';
import 'package:wordperch_playground/ui/scan_code.dart';

Api _fixture(
  FutureOr<http.Response> Function(String path) action, {
  bool tv = false,
}) => Api(
  Uri.parse('https://example.test/base/'),
  isDisplay: tv,
  client: MockClient((r) async => action(r.url.path.split('/api/v2/').last)),
);
http.Response _ok(Object body) => http.Response(jsonEncode(body), 200);

void main() {
  test('scan survives a redirect once and never extends the original time', () {
    var now = 2400;
    String? stored;
    PairLink link() => PairLink(
      read: () => stored,
      write: (s) => stored = s,
      clock: () => now,
    );
    expect(link().receive(' Abcd-129 '), isTrue);
    expect(stored, 'Abcd-129 2400');
    now += 600;
    final restored = link();
    expect(restored.receive(null), isTrue);
    expect(restored.take(), 'Abcd-129');
    expect(stored, isNull);
    expect(restored.take(), isNull);
    for (final bad in [
      'AAAA 2399',
      'AAAA 3001',
      'AAAA 3000 3000',
      'AAAA x',
      '../etc 3000',
    ]) {
      stored = bad;
      expect(link().receive(null), isFalse);
      expect(stored, isNull);
    }
    for (final bad in ['x', 'bad code', 'a' * 17, '/1234']) {
      expect(link().receive(bad), isFalse);
    }
    final timed = link();
    expect(timed.receive('AAAA'), isTrue);
    now += 601;
    expect(timed.take(), isNull);
    expect(stored, isNull);
  });

  test(
    'storage failure still permits explicit approval in the current tab',
    () {
      final link = PairLink(
        read: () => throw StateError('blocked'),
        write: (_) => throw StateError('blocked'),
        clock: () => 123,
      );
      expect(link.receive(null), isFalse);
      expect(link.receive('12345678'), isTrue);
      expect(link.take(), '12345678');
      expect(link.take(), isNull);
    },
  );

  test(
    'only public numbered slots may be fetched before authentication',
    () async {
      final paths = <String>[];
      final api = _fixture((path) {
        paths.add(path);
        if (path == 'showcase') {
          return _ok({
            'covers': [
              'showcase/3',
              'showcase/3',
              'showcase/31',
              'showcase/120',
              'showcase/../me',
              'http://example.test',
              'covers/32',
              null,
            ],
          });
        }
        return path == 'showcase/3'
            ? http.Response.bytes([5], 200)
            : http.Response('', 404);
      }, tv: true);
      final bytes = await showcase(api);
      expect(paths, ['showcase', 'showcase/3', 'showcase/31']);
      expect(bytes.single, [5]);
    },
  );

  test('native readers and TVs never enter the owner flow', () async {
    for (final tv in [false, true]) {
      final paths = <String>[];
      final api = _fixture((path) {
        paths.add(path);
        return _ok({});
      }, tv: tv);
      final setup = SetupSession(Access(api, browser: tv), reading: false);
      await setup.refresh();
      await setup.claim('Owner', 'fake');
      await setup.connect('https://library.test', 'sample');
      await setup.move('dismiss');
      await setup.invite('Someone');
      expect(paths, isEmpty);
      expect(setup.problem, isNotNull);
      setup.dispose();
    }
  });

  test(
    'closing while the library connects releases all temporary credentials',
    () async {
      final finish = Completer<http.Response>();
      final api = _fixture((_) => finish.future);
      final setup = SetupSession(Access(api, browser: true), reading: false);
      final request = setup.connect('https://library.test', 'fake');
      setup.dispose();
      finish.complete(
        _ok({
          'found': {'books': 15},
        }),
      );
      await request;
      expect(setup.canStart, isFalse);
      expect(setup.invitation, isNull);
    },
  );

  for (final d in Display.values) {
    testWidgets('first run and owner field layout on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final api = _fixture(
        (path) => path == 'setup/status'
            ? _ok({'state': 'claim_required'})
            : http.Response('', 401),
      );
      await t.pumpWidget(
        ReaderApplication(api, browser: true, startPath: const ['setup']),
      );
      await t.pumpAndSettle();
      final begin = find.text('Set up your server');
      await t.ensureVisible(begin);
      await t.pumpAndSettle();
      await t.tap(begin);
      await t.pumpAndSettle();
      expect(find.text('Claim this server'), findsOneWidget);
      expect(
        t.widget<TextField>(find.byType(TextField).last).obscureText,
        isTrue,
      );
      await t.enterText(find.byType(TextField).first, 'Owner');
      await t.enterText(find.byType(TextField).last, 'sample');
      expect(
        t.widget<FilledButton>(find.byType(FilledButton)).onPressed,
        isNull,
      );
    });
  }

  testWidgets(
    'TV renews expired codes and never exposes exchange proof through QR',
    (t) async {
      int issued = 0;
      final paths = <String>[];
      final api = _fixture((path) {
        paths.add(path);
        if (path == 'showcase') return _ok({'covers': <String>[]});
        if (path == 'pairings') {
          return _ok({
            'code': 'ABCD123${++issued}',
            'proof': 'private',
            'id': 'r$issued',
          });
        }
        if (path.endsWith('exchange')) return http.Response('', 404);
        return http.Response('', 204);
      }, tv: true);
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(960, 540);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(
          home: Television(
            child: Scaffold(
              body: PairScreen(api, () => fail('unexpected approval'), () {}),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      String url() => t.widget<ScanCode>(find.byType(ScanCode)).url;
      expect(url(), 'https://example.test/base/reader/?pair=ABCD1231');
      expect(find.text('ABCD 1231'), findsOneWidget);
      await t.pump(const Duration(seconds: 3));
      await t.pumpAndSettle();
      expect(url(), endsWith('ABCD1232'));
      await t.tap(find.text('New code'));
      await t.pumpAndSettle();
      expect(url(), endsWith('ABCD1233'));
      await t.pumpWidget(const SizedBox());
      await t.pump();
      for (final id in [1, 2, 3]) {
        expect(paths, contains('pairings/r$id/cancel'));
      }
    },
  );
}
