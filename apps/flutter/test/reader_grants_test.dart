import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_grants.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/connections/grants.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'support/settings.dart';

void main() {
  test(
    'shared devices cannot make, change, list or revoke personal credentials',
    () async {
      var calls = 0;
      final api = fixture(
        tv: true,
        intercept: (r) async {
          calls++;
          return null;
        },
      );
      for (final grant in ReaderGrant.values) {
        final store = ReaderGrants(api, grant);
        await expectLater(store.load(), throwsUnsupportedError);
        await expectLater(
          store.issue({'label': 'blocked'}),
          throwsUnsupportedError,
        );
        await expectLater(store.revoke('id'), throwsUnsupportedError);
        if (grant == ReaderGrant.agent) {
          await expectLater(store.change('id', true), throwsUnsupportedError);
        }
      }
      await expectLater(ReaderPlugins(api).load(), throwsUnsupportedError);
      await expectLater(
        ReaderPlugins(api).choose([], 'id', true),
        throwsUnsupportedError,
      );
      expect(calls, 0);
    },
  );
  for (final d in Display.values) {
    testWidgets(
      '${d.name} personal access only, scoped script, approved plugin',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final writes = <Json>[];
        final api = fixture(
          tv: d.couch,
          ask: false,
          intercept: (r) async {
            final path = r.url.path;
            if (path.endsWith('/me/agents')) fail('agents disabled');
            if (path.endsWith('/me/keys')) {
              if (r.method == 'POST') {
                writes.add(jsonDecode(r.body) as Json);
                return http.Response(
                  jsonEncode({
                    'key': {'label': 'Script'},
                    'secret': 'synthetic-once',
                  }),
                  201,
                );
              }
              return http.Response(
                jsonEncode({
                  'keys': <Json>[],
                  'libraries': [
                    {'id': 'one', 'name': 'Stories'},
                    {'id': 'two', 'name': 'Reference'},
                  ],
                }),
                200,
              );
            }
            const plugin = {
              'name': 'Index',
              'id': 'idx',
              'publisher': 'Synthetic',
              'permissions': ['text:read', 'network:example.invalid'],
            };
            if (path.endsWith('/me/plugins')) {
              return http.Response(
                jsonEncode({
                  'plugins': [plugin],
                }),
                200,
              );
            }
            if (path.endsWith('/me/plugins/idx')) {
              expect(r.method, 'PUT');
              final body = jsonDecode(r.body) as Json;
              writes.add(body);
              return http.Response(jsonEncode({...plugin, ...body}), 200);
            }
            return null;
          },
        );
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        Future<void> tap(String name) async {
          if (find.text(name).evaluate().isEmpty) {
            await t.scrollUntilVisible(
              find.text(name),
              145,
              scrollable: settingsScroll(),
              maxScrolls: 20,
            );
          }
          final target = find.text(name).last;
          await t.ensureVisible(target);
          await t.pumpAndSettle();
          await t.tap(target);
          await t.pumpAndSettle();
        }

        Future<void> back() async {
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
        }

        await click(t, 'Account');
        await tap('Settings');
        await tap('Library and server');
        expect(find.text('AI agents'), findsNothing);
        if (d.couch) {
          expect(find.text('Plugins'), findsNothing);
          expect(find.text('API keys'), findsNothing);
          expect(find.text('Reading apps'), findsNothing);
        } else {
          await tap('API keys');
          expect(find.text('AI agents'), findsNothing);
          await tap('Read your library');
          await tap('Make key');
          expect(writes, isEmpty);
          await tap('Read your notes');
          await tap('All libraries');
          await tap('Make key');
          expect(writes, isEmpty);
          await tap('Reference');
          await tap('30 days');
          await tap('Make key');
          expect(writes.single, {
            'label': 'Script',
            'scopes': ['notes:read'],
            'libraries': ['two'],
            'expiresInDays': 30,
          });
          expect(find.text('synthetic-once'), findsOneWidget);
          await tap('Done');
          expect(find.text('synthetic-once'), findsNothing);
          await back();
          await tap('Plugins');
          expect(
            find.textContaining('Read passages only as far'),
            findsOneWidget,
          );
          expect(find.textContaining('example.invalid'), findsOneWidget);
          await tap('Index');
          expect(writes.last, {'on': true});
          await tap('Index');
          expect(writes.last, {'on': false});
        }
        await t.pumpWidget(const SizedBox.shrink());
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
      },
    );
  }
  testWidgets('direct requests cannot reopen a disabled agent page', (t) async {
    final api = fixture(
      ask: false,
      intercept: (r) async => fail('no requests allowed'),
    );
    await t.pumpWidget(
      MaterialApp(home: GrantPage(api, ReaderGrant.agent, agents: false)),
    );
    expect(find.text('Unavailable on this device.'), findsOneWidget);
  });
}
