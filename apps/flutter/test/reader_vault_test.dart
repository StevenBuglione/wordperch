import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show AiConnection, CredentialList;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/vault.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/connections/credentials.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const _library = {
  'kind': 'library',
  'provider': 'kavita',
  'method': 'api_key',
  'title': 'Kavita account',
};
const _model = {
  'kind': 'intelligence',
  'provider': 'codex',
  'method': 'oauth',
  'title': 'Codex sign-in',
  'state': 'expired',
  'handle': 'opaque-sign-in',
  'createdAt': 1,
  'updatedAt': 1,
};
const _status = {
  'slots': [_library],
  'credentials': [
    {
      ..._library,
      'handle': 'opaque-library',
      'state': 'needs_relink',
      'createdAt': 1,
      'updatedAt': 1,
    },
    {
      'kind': 'library',
      'provider': 'member-14',
      'method': 'api_key',
      'createdAt': 1,
      'updatedAt': 1,
      'title': 'Other library',
      'handle': 'other',
      'state': 'linked',
    },
    _model,
  ],
};
AiConnection connection(String provider, {String? credential}) =>
    AiConnection.fromJson({
      'provider': provider,
      'label': provider,
      'domain': 'example.test',
      'state': 'connected',
      'credential': ?credential,
    });

void main() {
  test('Do not offer a second row for a provider or a shared credential', () {
    final list = VaultList(CredentialList.fromJson(_status));
    expect(list.retired([]).single.title, 'Codex sign-in');
    expect(list.retired([connection('codex')]), isEmpty);
    expect(
      list.retired([connection('chatgpt', credential: 'intelligence/codex')]),
      isEmpty,
    );
  });
  test(
    'TV uses display credentials only and cannot replace or remove',
    () async {
      final calls = <String>[];
      final client = ReaderVault(
        fixture(
          tv: true,
          intercept: (r) async {
            calls.add('${r.method} ${r.url.path}');
            return ok(_status);
          },
        ),
        'test',
      );
      final list = await client.list();
      await expectLater(
        client.linkKavita(list, 'sample'),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(
        client.remove(list.kavita!),
        throwsA(isA<ApiFailure>()),
      );
      await expectLater(
        client.remove(list.retired([]).single),
        throwsA(isA<ApiFailure>()),
      );
      expect(calls, ['GET /api/v2/display/me/credentials']);
    },
  );
  testWidgets(
    'A retained AI credential is removable only in a personal account, never replaceable by hand',
    (t) async {
      final removed = <String>[];
      int reloaded = 0;
      final api = fixture(
        intercept: (r) async {
          removed.add('${r.method} ${r.url.path}');
          return http.Response('', 204);
        },
      );
      final session = LibrarySession(
        Access(api, browser: true),
        ReaderIdentity.fromJson({
          'id': 'reader',
          'name': 'Example',
          'role': 'reader',
        }),
      );
      final retired = VaultList(
        CredentialList.fromJson(_status),
      ).retired([]).single;
      Future<void> mount(bool manage) async {
        await t.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: VaultRow(
                session,
                retired,
                () => reloaded++,
                manage: manage,
              ),
            ),
          ),
        );
        await t.tap(find.text('Codex sign-in'));
        await t.pumpAndSettle();
      }

      await mount(false);
      expect(find.text('Remove'), findsNothing);
      await mount(true);
      expect(find.text('Replace'), findsNothing);
      expect(find.textContaining('opaque-sign-in'), findsNothing);
      await t.tap(find.text('Remove'));
      await t.pumpAndSettle();
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      expect(removed, isEmpty);
      await t.tap(find.text('Remove'));
      await t.pumpAndSettle();
      await t.tap(find.text('Remove').last);
      await t.pumpAndSettle();
      expect(removed, ['DELETE /api/v2/me/credentials/opaque-sign-in']);
      expect(reloaded, 1);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      session.dispose();
    },
  );
  for (final d in Display.values) {
    testWidgets('Connected accounts status and ownership ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final writes = <String>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.method == 'GET') return ok(_status);
          expect(r.headers['X-WordPerch-Reader'], 'reader');
          writes.add(r.method);
          expect(r.url.path, '/api/v2/me/credentials/library/kavita');
          expect(jsonDecode(r.body), {'secret': 'example-input'});
          return http.Response('{"code":"upstream_identity_changed"}', 409);
        },
      );
      final session = LibrarySession(
        Access(api, browser: false),
        ReaderIdentity.fromJson({
          'id': 'reader',
          'name': 'Example',
          'role': 'reader',
        }),
      );
      await t.pumpWidget(
        MaterialApp(
          home: DisplayScope(d.couch, child: ConnectedAccounts(session)),
        ),
      );
      await t.pumpAndSettle();
      expect(find.textContaining('Needs relinking'), findsOneWidget);
      expect(find.text('Other library'), findsNothing);
      expect(find.text('Codex sign-in'), findsNothing);
      expect(find.textContaining('opaque'), findsNothing);
      await t.tap(find.text('Kavita account'));
      await t.pumpAndSettle();
      if (d.couch) {
        expect(find.text('Replace'), findsNothing);
        expect(find.text('Remove'), findsNothing);
        expect(writes, isEmpty);
      } else {
        await t.ensureVisible(find.text('Replace'));
        await t.pumpAndSettle();
        await t.tap(find.text('Replace'));
        await t.pumpAndSettle();
        expect(t.widget<TextField>(find.byType(TextField)).obscureText, isTrue);
        await t.enterText(find.byType(TextField), ' example-input ');
        await t.pumpAndSettle();
        await t.tap(d.mobile ? button('Save') : find.text('Save'));
        await t.pumpAndSettle();
        expect(find.textContaining('another Kavita account'), findsOneWidget);
        await t.tap(d.mobile ? button('Cancel') : find.text('Cancel'));
        await t.pumpAndSettle();
        await t.tap(find.text('Replace'));
        await t.pumpAndSettle();
        expect(
          t.widget<TextField>(find.byType(TextField)).controller!.text,
          isEmpty,
        );
        expect(writes, ['PUT']);
      }
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      session.dispose();
    });
  }
}
