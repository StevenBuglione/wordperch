import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/reader/admin/common.dart';
import 'package:wordperch_playground/reader/admin/intelligence.dart';
import 'package:wordperch_playground/reader/admin/plugin_registry.dart';
import 'package:wordperch_playground/reader/market/release_review.dart';

Future<void> _phone(WidgetTester tester, Widget page) async {
  tester.view
    ..physicalSize = const Size(402, 874)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    DisplayScope(
      false,
      phoneScreen: true,
      child: MaterialApp(
        home: Scaffold(body: SingleChildScrollView(child: page)),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('readers can be let into OpenRouter and kept out again', (
    tester,
  ) async {
    final sent = <Object?>[];
    var on = true;
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        if (!request.url.path.endsWith('/admin/settings')) {
          return http.Response('{}', 404);
        }
        if (request.method == 'PUT') {
          final asked = jsonDecode(request.body) as Map;
          sent.add(asked);
          on = (asked['readerOpenCode'] as Map)['on'] as bool;
        }
        return http.Response(
          jsonEncode({
            'readerOpenCode': {'on': on, 'freeModel': 'a/b:free'},
            'harnesses': <Object>[],
          }),
          200,
        );
      }),
    );
    addTearDown(api.close);
    await _phone(tester, OwnerIntelligence(api));
    final toggle = find.text('Let readers use OpenRouter');
    expect(toggle, findsOneWidget);
    await tester.tap(toggle);
    await tester.pumpAndSettle();
    expect(sent, [
      {
        'readerOpenCode': {'on': false},
      },
    ]);
    expect(toggle, findsOneWidget);
  });

  testWidgets('a registry that is refused keeps what was typed and says why', (
    tester,
  ) async {
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient(
        (request) async => request.method == 'POST'
            ? http.Response(jsonEncode({'code': 'invalid_registry_key'}), 422)
            : http.Response(jsonEncode({'registries': <Object>[]}), 200),
      ),
    );
    addTearDown(api.close);
    await _phone(
      tester,
      OwnerSection(
        api,
        Operation.pluginRegistriesList,
        (_, _, page) => PluginRegistries(page),
      ),
    );
    await tester.tap(find.text('Add registry'));
    await tester.pumpAndSettle();
    final fields = find.byType(TextField);
    await tester.enterText(fields.at(0), 'Friends');
    await tester.enterText(fields.at(1), 'registry.invalid/plugins');
    await tester.enterText(fields.at(2), 'half a key');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add registry').last);
    await tester.pumpAndSettle();
    expect(find.textContaining('That isn’t a public key'), findsOneWidget);
    expect(find.text('registry.invalid/plugins'), findsOneWidget);
  });

  testWidgets('a registry that does not answer is not called your server', (
    tester,
  ) async {
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient(
        (request) async => request.url.path.endsWith('/admin/plugin-registries')
            ? http.Response(
                jsonEncode({
                  'registries': [
                    {
                      'id': 'r1',
                      'label': 'Friends',
                      'url': 'registry.invalid/plugins',
                      'keys': <Object>[],
                    },
                  ],
                }),
                200,
              )
            : http.Response(jsonEncode({'code': 'registry_unreachable'}), 502),
      ),
    );
    addTearDown(api.close);
    await _phone(
      tester,
      OwnerSection(
        api,
        Operation.pluginRegistriesList,
        (_, _, page) => PluginRegistries(page),
      ),
    );
    await tester.tap(find.text('Browse'));
    await tester.pumpAndSettle();
    expect(find.textContaining('That registry didn’t answer'), findsOneWidget);
    expect(find.textContaining('your server'), findsNothing);
  });

  testWidgets('a registry plugin that needs the developer switch says so', (
    tester,
  ) async {
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient(
        (request) async => switch (request.url.path.split('/').last) {
          'plugin-registries' => http.Response(
            jsonEncode({
              'registries': [
                {
                  'id': 'r1',
                  'label': 'Friends',
                  'url': 'registry.invalid/plugins',
                  'keys': <Object>[],
                },
              ],
            }),
            200,
          ),
          'listing' => http.Response(
            jsonEncode({
              'plugins': [
                {
                  'id': 'greeter',
                  'name': 'Greeter',
                  'version': '1.0.0',
                  'publisher': 'Made-up Workshop',
                  'permissions': <String>[],
                  'action': 'install',
                },
              ],
            }),
            200,
          ),
          _ => http.Response(
            jsonEncode({'code': 'developer_plugins_off'}),
            422,
          ),
        },
      ),
    );
    addTearDown(api.close);
    await _phone(
      tester,
      OwnerSection(
        api,
        Operation.pluginRegistriesList,
        (_, _, page) => PluginRegistries(page),
      ),
    );
    await tester.tap(find.text('Browse'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Approve and install'));
    await tester.pumpAndSettle();
    expect(
      find.textContaining('turn on Developer plugins on this page'),
      findsOneWidget,
    );
    await tester.pumpAndSettle(const Duration(seconds: 10));
  });

  for (final (channel, technical) in [('bundled', false), ('stable', true)]) {
    testWidgets('what a $channel plugin asks for is said in words', (
      tester,
    ) async {
      await _phone(
        tester,
        Builder(
          builder: (context) => TextButton(
            onPressed: () => reviewRelease(
              context,
              MarketplaceRelease(
                source: 'WordPerch',
                signer: 'a3f7',
                digest: 'sha256:73',
                channel: channel,
                receipt: 'r',
              ),
              title: 'Stump',
              version: '1.0.0',
              maker: 'WordPerch',
              confirm: (w) => w.marketInstall,
              permissions: const ['library:provide', 'folders:read', 'storage'],
              additions: const ['network:service'],
            ),
            child: const Text('open'),
          ),
        ),
      );
      await tester.tap(find.text('open'));
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Show the books of another library here'),
        findsOneWidget,
      );
      expect(find.textContaining('WordPerch'), findsOneWidget);
      expect(find.textContaining('library:provide'), findsNothing);
      expect(find.textContaining('network:'), findsNothing);
      expect(find.text('sha256:73'), technical ? findsOneWidget : findsNothing);
    });
  }
}
