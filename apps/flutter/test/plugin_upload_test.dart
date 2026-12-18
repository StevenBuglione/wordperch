import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

final _component = Uint8List.fromList([0, 0x61, 0x73, 0x6d, 0x0d, 0, 1, 0]);
final _jar = Uint8List.fromList([0x50, 0x4b, 3, 4, 20, 0, 0, 0]);

/// Answers an upload the way the server under test would: the WebAssembly
/// host (201 or 422 with a reason) or a server that still runs Java plugins (415).
class _Server {
  _Server(this.answer);
  final http.Response Function(http.Request) answer;
  final uploads = <http.Request>[];
  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((r) async {
      if (r.method == 'POST' && r.url.path.endsWith('/admin/plugins')) {
        uploads.add(r);
        return answer(r);
      }
      return http.Response('{"plugins":[],"registries":[]}', 200);
    }),
  );
}

http.Response _problem(int status, String code, [String? detail]) =>
    http.Response(
      jsonEncode({'code': code, 'detail': ?detail}),
      status,
      headers: {'content-type': 'application/json'},
    );

Future<void> _upload(
  WidgetTester t,
  _Server s,
  Uint8List? file, {
  String language = 'en',
}) async {
  await t.pumpWidget(
    MaterialApp(
      locale: Locale(language),
      supportedLocales: const [Locale('en'), Locale('es')],
      localizationsDelegates: const [
        ReaderStringsDelegate(),
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: Scaffold(
        body: ListView(children: [OwnerPlugins(s.api, pick: () async => file)]),
      ),
    ),
  );
  await t.pumpAndSettle();
  await t.tap(find.text(ReaderStrings(language).clientInstallPlugin));
  await t.pumpAndSettle();
}

void main() {
  const en = ReaderStrings('en');

  testWidgets('a package is sent as application/wasm and installs', (t) async {
    final s = _Server((_) => http.Response('{"id":"probe"}', 201));
    await _upload(t, s, _component);
    final sent = s.uploads.single;
    expect(sent.headers['content-type'], 'application/wasm');
    expect(sent.bodyBytes, _component);
    expect(find.byType(SnackBar), findsNothing);
  });

  testWidgets('a cancelled choice sends nothing', (t) async {
    final s = _Server((_) => http.Response('{}', 201));
    await _upload(t, s, null);
    expect(s.uploads, isEmpty);
  });

  testWidgets('a JAR refused by the WebAssembly host names the reason', (
    t,
  ) async {
    final s = _Server(
      (_) => _problem(422, 'invalid_plugin', 'Java plugins no longer run.'),
    );
    await _upload(t, s, _jar);
    expect(find.text(en.clientJavaPluginsNoLongerRun), findsOneWidget);
  });

  testWidgets('a server that still runs Java plugins refuses gracefully', (
    t,
  ) async {
    final s = _Server((_) => _problem(415, 'expected_plugin_jar'));
    await _upload(t, s, _component);
    expect(
      find.text(en.clientYourServerCantInstallWebAssemblyPlugins),
      findsOneWidget,
    );
    await _upload(t, s, _jar);
    expect(find.text(en.clientJavaPluginsNoLongerRun), findsOneWidget);
  });

  testWidgets('an invalid package shows the server reason in Spanish', (
    t,
  ) async {
    const reason = 'This is a WebAssembly module, not a component.';
    final s = _Server((_) => _problem(422, 'invalid_plugin', reason));
    await _upload(t, s, _component, language: 'es');
    const es = ReaderStrings('es');
    expect(find.text(es.clientCouldntInstallThisPlugin(reason)), findsOne);
  });

  test('refusals map to the owner messages', () {
    String say(int status, String code, {bool java = false, String? why}) =>
        pluginRefusal(en, ApiFailure(status, code), java: java, detail: why);
    expect(
      say(415, 'expected_plugin_package'),
      en.clientChooseAWebAssemblyPluginPackage,
    );
    expect(
      say(415, 'expected_plugin_package', java: true),
      en.clientJavaPluginsNoLongerRun,
    );
    expect(say(422, 'invalid_plugin'), en.clientThisFileIsntAWordPerchPlugin);
    expect(
      say(422, 'invalid_plugin', why: ' '),
      en.clientThisFileIsntAWordPerchPlugin,
    );
    expect(say(413, 'request_too_large'), en.clientPluginPackagesCanBeUpTo64MB);
    expect(say(403, 'owner_required'), 'This account doesn’t have access.');
    expect(javaArchive(_jar), isTrue);
    expect(javaArchive(_component), isFalse);
    expect(javaArchive(Uint8List(0)), isFalse);
  });
}
