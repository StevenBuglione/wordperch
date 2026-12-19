import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/admin/common.dart';
import 'package:wordperch_playground/reader/admin/home.dart';
import 'package:wordperch_playground/reader/admin/intelligence.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/admin/readers.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/studio/owner.dart';

class _Server {
  final requests = <http.Request>[];
  final bool denied;
  _Server({this.denied = false});
  late final api = Api(
    Uri.parse('https://example.test/private'),
    client: MockClient((r) async {
      requests.add(r);
      if (denied) return http.Response('{}', 403);
      final name = r.url.path.split('/api/v2/').last;
      final Object data = switch (name) {
        'books' => {
          'books': [
            {'title': 'Sample', 'id': 'item', 'library': 'Books'},
          ],
          'libraries': ['Books'],
        },
        _ => ownerData(name),
      };
      return http.Response.bytes(utf8.encode(jsonEncode(data)), 200);
    }),
  );
  Iterable<http.Request> get writes => requests.where((r) => r.method != 'GET');
}

void main() {
  test(
    'invitation links use the installation prefix and accept both link forms',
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
  test('owner calendar, price and limit rules', () {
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
        s.requests.where(
          (r) =>
              r.url.path.endsWith('reader/local-provider') ||
              r.url.path.endsWith('admin/intelligence') ||
              r.url.path.contains('admin/local-provider'),
        ),
        isEmpty,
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
            body: SingleChildScrollView(child: OwnerIntelligence(s.api)),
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
  testWidgets('a retired route shows the section error', (t) async {
    var asked = 0;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((r) async {
        asked++;
        return http.Response('', 404);
      }),
    );
    var built = false;
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: OwnerSection(api, Operation.adminOverview, (_, _, _) {
            built = true;
            return const SizedBox.shrink();
          }),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(built, isFalse);
    expect(t.takeException(), isNull);
    expect(
      find.text('This item is no longer in your library.'),
      findsOneWidget,
    );
    await t.tap(find.text('Try again'));
    await t.pumpAndSettle();
    expect(asked, 2);
  });
}
