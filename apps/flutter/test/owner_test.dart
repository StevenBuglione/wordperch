import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/home.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/metadata.dart';
import 'package:wordperch_playground/reader/admin/readers.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/admin/intelligence.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/presets.dart';

class _Server {
  final requests = <http.Request>[];
  final bool denied;
  _Server({this.denied = false});
  bool allowSchedules = false;
  late final api = Api(
    Uri.parse('https://example.test/private'),
    client: MockClient((r) async {
      requests.add(r);
      if (denied) return http.Response('{}', 403);
      final name = r.url.path.split('/api/v2/').last;
      final Object data = switch (name) {
        'admin/overview' => {
          'kavitaOrigin': 'https://example.test',
          'version': '0.1',
          'books': 43,
          'readers': 2,
          'devices': 1,
          'health': {'memoryPercent': 30},
        },
        'admin/libraries' => {
          'libraries': [
            {
              'id': 'a',
              'first': true,
              'name': 'Kavita',
              'location': 'https://example.test',
            },
            for (final id in ['b', 'c'])
              {
                'id': id,
                'name': 'Extra $id',
                'location': 'https://example.test',
                'accounts': true,
              },
          ],
        },
        'admin/home' => {
          'themes': [
            {'id': 'a', 'title': 'Autumn', 'window': 'Oct 1–31'},
          ],
          'today': {'day': '2026-11-01'},
          'tomorrow': {'day': '2026-11-02'},
        },
        'admin/readers' => {
          'readers': [
            {'id': 'user', 'name': 'A reader', 'active': true},
          ],
        },
        'admin/sign-in' => {
          'source': 'environment',
          'name': 'Identity',
          'groups': [
            {'group': 'Family'},
          ],
        },
        'admin/intelligence' ||
        'admin/intelligence/usage' ||
        'admin/local-provider/grants' ||
        'metadata/schedules' => <Json>[],
        'admin/settings' => {
          'name': 'Test server',
          'readerOpenCode': {'on': false, 'fixed': true},
          'claudeOffered': true,
        },
        'admin/plugins' => {
          'plugins': [
            {
              'id': 'book',
              'name': 'Catalog',
              'status': 'AWAITING_APPROVAL',
              'permissions': ['text:read'],
            },
          ],
        },
        'admin/feedback' => {
          'items': [
            {'id': 'f', 'reader': 'Test', 'state': 'new', 'body': 'A test'},
          ],
        },
        'reader/local-provider' => {
          'enabled': true,
          'ready': true,
          'canSchedule': allowSchedules,
        },
        'books' => {
          'books': [
            {'title': 'Sample', 'id': 'item', 'library': 'Books'},
          ],
          'libraries': ['Books'],
        },
        _ => <String, dynamic>{},
      };
      return http.Response.bytes(utf8.encode(jsonEncode(data)), 200);
    }),
  );
  Iterable<http.Request> get writes => requests.where((r) => r.method != 'GET');
}

void main() {
  test(
    'invitation links use the installation prefix and accept both Kotlin forms',
    () {
      final s = _Server();
      final uri = Uri.parse(invitationUrl(s.api, 'abc + &'));
      expect(uri.path, '/private/reader/');
      expect(invitationFrom(uri), 'abc + &');
      expect(
        invitationFrom(Uri.parse('https://example.test/reader/#/?invite=abcd')),
        'abcd',
      );
      expect(
        invitationFrom(Uri.parse('https://example.test/reader/?invite=')),
        isNull,
      );
    },
  );
  test('Kotlin calendar, price and limit rules', () {
    expect(homeWords(' S, s, A, B, C, D,E,F,G,H'), [
      'S',
      'A',
      'B',
      'C',
      'D',
      'E',
      'F',
      'G',
    ]);
    expect(validLimits({'dailyRequests': 20, 'monthlyRequests': 10}), isFalse);
    expect(validLimits({'monthlyRequests': 100}), isTrue);
    expect(price({'amount': 20, 'currency': 'USD'}), '<0.0001 USD');
  });
  testWidgets('owner controls stay off native clients and denied sessions', (
    t,
  ) async {
    for (final browser in [false, true]) {
      final s = _Server(denied: true);
      await t.pumpWidget(
        MaterialApp(
          home: OwnerPage(Access(s.api, browser: browser), key: UniqueKey()),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('Libraries'), findsNothing);
      expect(s.requests.length, browser ? 1 : 0);
    }
  });
  for (final d in Display.values) {
    testWidgets('browser owner pages at ${d.name} width never write on entry', (
      t,
    ) async {
      final s = _Server();
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(home: OwnerPage(Access(s.api, browser: true))),
      );
      await t.pumpAndSettle();
      expect(find.text('System health'), findsOneWidget);
      for (final name in [
        'Libraries',
        'Readers and devices',
        'Sign-in',
        'Home',
        'AI and X-Ray',
        'Plugins',
        'Jobs',
        'API keys',
        'Feedback',
        'Settings',
      ]) {
        if (d.w < 850) {
          await t.tap(find.byTooltip('Admin pages'));
          await t.pumpAndSettle();
        }
        final tab = find.text(name).first;
        await t.ensureVisible(tab);
        await t.pumpAndSettle();
        await t.tap(tab);
        await t.pumpAndSettle();
        expect(t.takeException(), isNull, reason: name);
      }
      expect(s.writes, isEmpty);
      expect(
        s.requests.any((r) => r.url.path.endsWith('reader/local-provider')),
        isFalse,
      );
      expect(
        s.requests.any((r) => r.url.path.endsWith('admin/settings')),
        isTrue,
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
  testWidgets('plugin approval transmits only permissions requested', (
    t,
  ) async {
    final s = _Server();
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(body: ListView(children: [OwnerPlugins(s.api)])),
      ),
    );
    await t.pumpAndSettle();
    expect(find.textContaining('Read book text'), findsOneWidget);
    expect(s.writes, isEmpty);
    await t.tap(find.text('Allow'));
    await t.pumpAndSettle();
    expect(s.writes.single.url.path, endsWith('/plugins/book/approve'));
    expect(jsonDecode(s.writes.single.body), {
      'permissions': ['text:read'],
    });
  });
  testWidgets(
    'Claude requires a second action and unavailable voice stays disabled',
    (t) async {
      final s = _Server();
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(child: OwnerIntelligence(s.api, false)),
          ),
        ),
      );
      await t.pumpAndSettle();
      final claude = find.textContaining(
        'Allow readers to connect their own Claude plan',
      );
      await t.ensureVisible(claude);
      await t.pumpAndSettle();
      await t.tap(claude);
      await t.pumpAndSettle();
      expect(s.writes, isEmpty);
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      expect(s.writes, isEmpty);
      final voice = find.widgetWithText(
        SwitchListTile,
        'Allow the operator’s ChatGPT voice through Codex',
      );
      expect(t.widget<SwitchListTile>(voice).onChanged, isNull);
    },
  );
  testWidgets('only an allowed reader can submit a private recap', (t) async {
    final s = _Server();
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(child: PrepareTitles(s.api, true)),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('Weekly'), findsNothing);
    expect(s.writes, isEmpty);
    await t.tap(find.text('Sample'));
    await t.pumpAndSettle();
    await t.tap(find.text('Prepare (1)'));
    await t.pumpAndSettle();
    final req = s.writes.single;
    expect(req.url.path, endsWith('/metadata/batches'));
    final body = jsonDecode(req.body) as Json;
    expect(body.remove('operationId'), isNotEmpty);
    expect(body, {
      'items': [
        {'seriesId': 'item'},
      ],
      'recipe': 'chapter_summary',
      'language': 'en',
      'visibility': 'private',
      'consent': true,
    });
  });
}
