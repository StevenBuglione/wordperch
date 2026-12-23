import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/market/ai_to_add.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/market/plugins_page.dart';
import 'package:wordperch_playground/studio/owner.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

PluginPowers powersOf({required bool store}) => PluginPowers(store: store);
final store = powersOf(store: true);
final direct = powersOf(store: false);
const words = ReaderStrings('en');

class Server {
  final owner = SampleOwner();
  final asked = <String>[];
  late final api = Api(
    Uri.parse('https://example.test/books/'),
    client: MockClient((request) async {
      final path = request.url.path.split('/api/v2/').last;
      asked.add('${request.method} $path');
      final answer = path == 'admin/plugins'
          ? {
              'developer': {'on': false, 'kept': false},
              'plugins': <Json>[],
            }
          : owner.reply(
              request.method,
              path,
              request.body.isEmpty ? null : jsonDecode(request.body),
            );
      return http.Response.bytes(utf8.encode(jsonEncode(answer ?? {})), 200);
    }),
  );
}

Future<Server> show(WidgetTester t, Widget Function(Api api) page) async {
  final server = Server();
  addTearDown(server.api.close);
  t.view
    ..physicalSize = const Size(402, 3200)
    ..devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    DisplayScope(
      false,
      phoneScreen: true,
      child: MaterialApp(
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: page(server.api),
      ),
    ),
  );
  await t.pumpAndSettle();
  return server;
}

Widget body(Widget child) =>
    Scaffold(body: SingleChildScrollView(child: child));

void main() {
  test('one build setting decides what a store build may do', () {
    expect(storeBuild, const bool.fromEnvironment('WORDPERCH_STORE_BUILD'));
    expect(const PluginPowers().store, storeBuild);
    for (final powers in [store, direct]) {
      expect({powers.browse, powers.install, powers.develop}, {!powers.store});
    }
  });

  test('a store build never asks the server to install or update', () async {
    final server = Server();
    addTearDown(server.api.close);
    final listed = await PluginShop(server.api, powers: store).browse();
    final found = await PluginShop(server.api, powers: store).updates();
    server.asked.clear();
    final shop = PluginShop(server.api, powers: store);
    final refused = throwsA(
      isA<ApiFailure>().having((e) => e.code, 'code', 'not_in_this_app'),
    );
    for (final item in listed.items) {
      await expectLater(shop.get(item), refused);
    }
    for (final update in found.available) {
      await expectLater(shop.update(update), refused);
    }
    await expectLater(shop.goBack(found.recent.first), refused);
    await expectLater(shop.updateAll(), refused);
    expect(await shop.browseAsAdmin(), isNull);
    expect(server.asked, isEmpty);
  });

  test('a plugin from the admin’s own file is approved where it is', () async {
    final server = Server();
    addTearDown(server.api.close);
    final shop = PluginShop(server.api, powers: direct);
    final offered = (await shop.browse()).items.firstWhere(
      (item) => item.id == 'openlibrary',
    );
    final own = MarketplaceItem.fromJson({
      ...offered.toJson(),
      'reviewed': false,
      'state': 'NEEDS_APPROVAL',
    });
    server.asked.clear();
    expect(await shop.get(own), isNull);
    expect(server.asked, ['POST admin/plugins/openlibrary/approve']);
  });

  test('the browser link keeps the address of the server', () {
    final server = Server();
    addTearDown(server.api.close);
    expect(
      PluginShop(server.api).webPage.toString(),
      'https://example.test/books/reader/#/admin/plugins',
    );
  });

  testWidgets(
    'a store build lists installed plugins and links to the browser',
    (t) async {
      await show(t, (api) => body(PluginsBody(api, powers: store)));
      expect(find.text('Open Library'), findsOneWidget);
      expect(find.text('Claude'), findsOneWidget);
      expect(find.text(words.marketStoreOpen), findsOneWidget);
      for (final absent in [
        'ChatGPT',
        'Stump',
        words.marketGet,
        words.marketUpdates,
        words.marketCustom,
      ]) {
        expect(find.text(absent), findsNothing, reason: absent);
      }
    },
  );

  testWidgets('any other build browses, installs and updates', (t) async {
    await show(t, (api) => body(PluginsBody(api, powers: direct)));
    for (final present in [
      'ChatGPT',
      'Claude',
      'Stump',
      words.marketUpdates,
      words.marketCustom,
    ]) {
      expect(find.text(present), findsWidgets, reason: present);
    }
    expect(find.text(words.marketGet), findsWidgets);
    expect(find.text(words.marketStoreOpen), findsNothing);
  });

  testWidgets(
    'a store build has no upload, developer switch or added sources',
    (t) async {
      await show(t, (api) => body(OwnerPlugins(api, powers: store)));
      expect(find.text(words.clientInstallPlugin), findsNothing);
      expect(find.text(words.adminDeveloperPlugins), findsNothing);
      expect(find.text(words.clientPluginRegistries), findsNothing);
      expect(find.text(words.clientNoPluginsInstalled), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await show(t, (api) => body(OwnerPlugins(api, powers: direct)));
      expect(find.text(words.clientInstallPlugin), findsOneWidget);
      expect(find.text(words.adminDeveloperPlugins), findsOneWidget);
      expect(find.text(words.clientPluginRegistries), findsOneWidget);
    },
  );

  testWidgets('a store build has no install button and offers no AI to add', (
    t,
  ) async {
    final item = (await PluginShop(Server().api).browse()).items.first;
    await show(
      t,
      (api) => PluginItemPage(PluginShop(api, powers: store), item),
    );
    expect(find.text(item.name_), findsOneWidget);
    expect(find.text(words.marketInstall), findsNothing);
    await t.pumpWidget(const SizedBox());
    await show(
      t,
      (api) =>
          body(AiToAdd(api, powers: store, added: ({required connected}) {})),
    );
    expect(find.text(words.marketAddAi), findsNothing);
  });
}
