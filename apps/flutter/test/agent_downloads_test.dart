import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/agent_downloads.dart';
import 'package:wordperch_playground/reader/admin/plugin_registry.dart';
import 'package:wordperch_playground/reader/admin/runtime.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

const _terms = 'https://example.com/terms';

Json _program({bool approved = false, bool reviewed = false}) => {
  'id': 'hello-agent',
  'name': 'Hello Agent',
  'version': '0.1.0',
  'revision': 1,
  'origin': reviewed ? 'bundled' : 'plugin',
  'reviewed': reviewed,
  'signedBy': null,
  'vendor': 'Example',
  'terms': _terms,
  'approved': approved,
  'approvedAt': approved ? 1766000000 : null,
  'sources': ['https://example.com/hello-agent'],
  'unavailable': null,
  'checkedAt': null,
  'problem': null,
};

Json _status(Json program, {Json? registry}) => {
  'engine': null,
  'warning': null,
  'unavailable': 'No container engine',
  'harnesses': <Json>[],
  'recipes': {
    'registry': registry,
    'programs': [program],
  },
};

Widget _app(Widget child) => MaterialApp(
  locale: const Locale('en'),
  supportedLocales: const [Locale('en'), Locale('es')],
  localizationsDelegates: const [
    ReaderStringsDelegate(),
    ...GlobalMaterialLocalizations.delegates,
  ],
  home: Scaffold(body: SingleChildScrollView(child: child)),
);

http.Response _json(Object value, [int status = 200]) => http.Response(
  jsonEncode(value),
  status,
  headers: {'content-type': 'application/json'},
);

void main() {
  const w = ReaderStrings('en');

  testWidgets('a download starts only after the owner reads the terms', (
    t,
  ) async {
    final sent = <(String, Json)>[];
    var approved = false;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        if (request.method == 'PUT') {
          final body = jsonDecode(request.body) as Json;
          sent.add((request.url.path, body));
          approved = body['approved'] == true;
        }
        return _json(_status(_program(approved: approved)));
      }),
    );
    await t.pumpWidget(_app(ContainerStatus(api)));
    await t.pumpAndSettle();
    expect(find.text(w.adminAgentWaiting), findsOneWidget);
    expect(find.text(w.adminAgentNotReviewed('Example')), findsOneWidget);

    await t.tap(find.text(w.adminAgentAllow));
    await t.pumpAndSettle();
    expect(find.textContaining(_terms), findsOneWidget);
    expect(sent, isEmpty);
    await t.tap(find.text(w.commonCancel));
    await t.pumpAndSettle();
    expect(sent, isEmpty);

    await t.tap(find.text(w.adminAgentAllow));
    await t.pumpAndSettle();
    await t.tap(find.text(w.adminAgentAllowConfirm));
    await t.pumpAndSettle();
    expect(sent.single.$1, endsWith('/agent-runtime/hello-agent/downloads'));
    expect(sent.single.$2, {'approved': true, 'terms': _terms});
    expect(find.text(w.adminAgentStop), findsOneWidget);
  });

  testWidgets('a refused registry says why', (t) async {
    final sent = <Json>[];
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        if (request.method == 'PUT') {
          sent.add(jsonDecode(request.body) as Json);
          return _json({
            'code': 'recipe_setting_refused',
            'message': 'Those keys sign for WordPerch only.',
          }, 422);
        }
        return _json(_status(_program(reviewed: true)));
      }),
    );
    await t.pumpWidget(_app(ContainerStatus(api)));
    await t.pumpAndSettle();
    expect(find.text(w.adminAgentNotReviewed('Example')), findsNothing);
    await t.ensureVisible(find.text(w.adminAgentRegistryChoose));
    await t.tap(find.text(w.adminAgentRegistryChoose));
    await t.pumpAndSettle();
    await t.enterText(
      find.byKey(const ValueKey('address')),
      'registry.example/recipes',
    );
    await t.enterText(
      find.byKey(const ValueKey('keys')),
      '-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----',
    );
    await t.pump();
    await t.tap(find.text(w.commonSave));
    await t.pumpAndSettle();
    expect(sent.single['address'], 'registry.example/recipes');
    expect(sent.single['publicKeys'], hasLength(1));
    expect(find.text('Those keys sign for WordPerch only.'), findsOneWidget);
  });

  test('pasted keys are separated, and anything else is left out', () {
    const key = '-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----';
    expect(publicKeys('$key\n\n$key'), ['$key\n', '$key\n']);
    expect(publicKeys('not a key'), isEmpty);
  });

  testWidgets('a plugin shows the program it runs before it is allowed', (
    t,
  ) async {
    await t.pumpWidget(
      _app(
        Builder(
          builder: (c) => supplied(c, {
            'runs': {
              'name': 'Hello Agent',
              'version': '0.1.0',
              'vendor': 'Example',
              'terms': _terms,
              'sources': ['https://example.com/hello-agent'],
              'hosts': ['api.example.com'],
              'signIn': 'login.example.com',
              'notice': 'Not reviewed',
            },
          }),
        ),
      ),
    );
    await t.pumpAndSettle();
    for (final line in [
      w.adminPluginRuns('Hello Agent 0.1.0', 'Example'),
      w.adminPluginRunsHosts('api.example.com'),
      w.adminPluginRunsSignIn('login.example.com'),
      w.adminAgentNotReviewed('Example'),
      w.adminAgentReadTerms,
    ]) {
      expect(find.text(line), findsOneWidget);
    }
  });
}
