import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/data/store_rules.dart';
import 'package:wordperch_playground/domain/owner_place.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/admin/runtime.dart';
import 'package:wordperch_playground/reader/components.dart' show humanError;
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/market/ai_to_add.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/market/plugins_page.dart';
import 'package:wordperch_playground/studio/owner.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

PluginPowers powersOf({required bool store}) => PluginPowers(store: store);
final store = powersOf(store: true);
final direct = powersOf(store: false);
const words = ReaderStrings('en');

const allowedInStores = {
  Operation.reviewAgentAccess,
  Operation.approveAgentAccess,
  Operation.refuseAgentAccess,
  Operation.adminAgentRuntime,
  Operation.getAdminPlugins,
  Operation.adminPluginEnable,
  Operation.adminPluginDisable,
  Operation.adminPluginSettings,
  Operation.getAdminPluginFolders,
  Operation.addAdminPluginFolder,
  Operation.removeAdminPluginFolder,
  Operation.lookAdminPluginFolders,
  Operation.deleteAdminPluginsId,
  Operation.getMarketplace,
  Operation.removeMarketplaceItem,
  Operation.cancelMarketplaceItem,
};
const askers = {
  'lib/data/marketplace.dart',
  'lib/reader/admin/agent_downloads.dart',
  'lib/reader/admin/agent_programs.dart',
  'lib/reader/admin/plugin_registry.dart',
  'lib/reader/admin/plugins.dart',
};
final offers = {
  words.marketGet,
  words.marketInstall,
  words.marketUpdate,
  words.marketUpdateAll,
  words.marketUpdates,
  words.marketGoBack,
  words.marketCustom,
  words.marketAddAi,
  words.marketManageAi,
  words.adminDeveloperPlugins,
  words.adminAgentRegistry,
  words.adminBrowse,
  words.clientAllow,
  humanError(const ApiFailure(403, 'not_in_this_app')),
};
final offering = RegExp(
  r'\b(?:install(?!ed\b)\w*|registr(?:y|ies)|marketplace)\b',
  caseSensitive: false,
);
const harmless = {'Only the person who installs it can use it for now.'};
final aboutTheServerItself = {
  'Updates, asking first': {words.updatesConfirm},
  'Updates, going back asks first': {words.updatesBackConfirm},
};
const absentInStores = {
  'Plugin updates',
  'A plugin',
  'The S3 storage plugin',
  'Plugins from AI programs',
};

Map<String, Object> runtime({bool own = false}) => {
  'engine': {'kind': 'podman', 'version': '5.4', 'rootless': true},
  'harnesses': [
    {
      'id': 'claude',
      'label': 'Claude Code',
      'version': '2.1.9',
      'installed': '2.1.4',
      'state': 'outdated',
    },
    {'id': 'codex', 'label': 'ChatGPT', 'version': '2.1.9', 'state': 'missing'},
  ],
  'recipes': {
    'registry': own
        ? {
            'address': 'example.test/recipes',
            'keyIds': ['0a1b'],
          }
        : null,
    'programs': [
      {
        'id': 'claude',
        'name': 'Claude Code',
        'version': '2.1.9',
        'origin': 'bundled',
        'reviewed': true,
        'vendor': 'Anthropic',
        'terms': 'https://example.test/terms',
        'approved': true,
        'sources': ['example.test'],
      },
    ],
  },
};
final everything = <String, Object>{'admin/agent-runtime': runtime()};

class Server {
  Server([PluginPowers? powers]) : powers = powers ?? direct;
  final PluginPowers powers;
  final owner = SampleOwner();
  final asked = <String>[];
  String? lastPost;
  late final api = Api(
    Uri.parse('https://example.test/books/'),
    powers: powers,
    client: MockClient((request) async {
      final path = request.url.path.split('/api/v2/').last;
      if (request.method == 'POST') lastPost = request.body;
      asked.add('${request.method} $path');
      final answer = path == 'admin/agent-runtime'
          ? runtime()
          : path == 'admin/plugins'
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

Future<Server> show(
  WidgetTester t,
  Widget Function(Api api) page, {
  PluginPowers? powers,
  Display? screen,
}) async {
  final server = Server(powers);
  addTearDown(server.api.close);
  t.view
    ..physicalSize = screen == null
        ? const Size(402, 3200)
        : Size(screen.w, screen.h)
    ..devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    DisplayScope(
      screen?.couch ?? false,
      phoneScreen: screen?.mobile ?? true,
      tabletScreen: screen?.tabletTools,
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
  for (final display in Display.values) {
    testWidgets('approval stays bound to the release on ${display.name}', (
      t,
    ) async {
      final source = Server();
      addTearDown(source.api.close);
      final offer = (await PluginShop(
        source.api,
      ).browse()).items.firstWhere((item) => item.id == 'wordperch-stump');
      final server = await show(
        t,
        (api) => PluginItemPage(PluginShop(api), offer),
        screen: display,
      );
      expect(find.text('Reading room · stable'), findsOneWidget);
      final review = find.text(words.marketInstall);
      await t.ensureVisible(review);
      await t.pumpAndSettle();
      expect(find.bySemanticsLabel(words.marketInstall), findsWidgets);
      await t.tap(review);
      await t.pumpAndSettle();
      expect(find.text('a3f759c674fbba32'), findsOneWidget);
      expect(find.text(words.marketFingerprint), findsOneWidget);
      expect(server.lastPost, isNull);
      if (display.couch) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
        expect(FocusManager.instance.primaryFocus, isNotNull);
      }
      await t.tap(find.text(words.commonCancel).last);
      await t.pumpAndSettle();
      expect(server.lastPost, isNull);
      await t.tap(review);
      await t.pumpAndSettle();
      if (display.couch) {
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
        final approve = t.element(find.text(words.marketInstall).last);
        if (!Focus.of(approve).hasFocus) {
          await t.sendKeyEvent(LogicalKeyboardKey.arrowUp);
          await t.pumpAndSettle();
        }
        expect(Focus.of(approve).hasFocus, isTrue);
        await t.sendKeyEvent(LogicalKeyboardKey.enter);
      } else {
        await t.tap(find.text(words.marketInstall).last);
      }
      await t.pumpAndSettle();
      expect((jsonDecode(server.lastPost!) as Json)['receipt'], 'studio-stump');
    });
  }

  test('one build setting decides what a store build may do', () {
    expect(storeBuild, const bool.fromEnvironment('WORDPERCH_STORE_BUILD'));
    expect(const PluginPowers().store, storeBuild);
    for (final powers in [store, direct]) {
      expect({powers.browse, powers.install, powers.develop}, {!powers.store});
    }
  });

  test('every admin request about plugins and AI programs is sorted', () {
    final about = RegExp(r'^/api/v2/admin/(?:plugin|marketplace|agent)');
    expect(
      {
        for (final operation in Operation.values)
          if (about.hasMatch(operation.path)) operation,
      },
      {...leftOutOfStores, ...allowedInStores},
    );
    expect(leftOutOfStores.intersection(allowedInStores), isEmpty);
  });

  test('a store build sends none of the requests it leaves out', () async {
    final server = Server(store);
    addTearDown(server.api.close);
    for (final operation in leftOutOfStores) {
      await expectLater(
        server.api.call(operation),
        throwsA(
          isA<ApiFailure>().having((e) => e.code, 'code', 'not_in_this_app'),
        ),
        reason: operation.name,
      );
    }
    expect(await PluginShop(server.api).browseAsAdmin(), isNull);
    expect(server.asked, isEmpty);
  });

  test('only the pages checked here can ask for what a store leaves out', () {
    final names = leftOutOfStores.map((operation) => operation.name).join('|');
    final asks = RegExp('\\bOperation\\.(?:$names)\\b|\\)\\.(?:$names)\\(');
    expect({
      for (final file in Directory(
        'lib',
      ).listSync(recursive: true).whereType<File>())
        if (file.path.endsWith('.dart') &&
            !file.path.startsWith('lib/data/api') &&
            file.path != 'lib/data/store_rules.dart' &&
            asks.hasMatch(file.readAsStringSync()))
          file.path,
    }, askers);
  });

  test('a plugin from the admin’s own file is approved where it is', () async {
    final server = Server();
    addTearDown(server.api.close);
    final shop = PluginShop(server.api);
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
      await show(t, (api) => body(PluginsBody(api)), powers: store);
      expect(find.text('Open Library'), findsOneWidget);
      expect(find.text('ChatGPT'), findsOneWidget);
      expect(find.text(words.marketStoreOpen), findsOneWidget);
      for (final absent in [
        'Claude',
        'Stump',
        words.marketGet,
        words.marketUpdates,
        words.marketCustom,
      ]) {
        expect(find.text(absent), findsNothing, reason: absent);
      }
    },
  );

  testWidgets('music from files can be turned off and removed on a phone', (
    t,
  ) async {
    final server = await show(t, (api) => body(PluginsBody(api)));
    await t.tap(find.text('Music files'));
    await t.pumpAndSettle();
    expect(find.text(words.marketVersion), findsOneWidget);
    expect(find.text('1.0.0'), findsOneWidget);
    expect(find.text(words.commonRemove), findsOneWidget);
    expect(find.text('Albums'), findsOneWidget);
    await t.tap(find.text(words.marketTurnOff));
    await t.pumpAndSettle();
    expect(
      server.asked,
      contains('POST admin/plugins/wordperch-music-files/disable'),
    );
  });

  testWidgets('any other build browses, installs and updates', (t) async {
    await show(t, (api) => body(PluginsBody(api)));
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
      await show(t, (api) => body(OwnerPlugins(api)), powers: store);
      expect(find.text(words.clientInstallPlugin), findsNothing);
      expect(find.text(words.adminDeveloperPlugins), findsNothing);
      expect(find.text(words.clientPluginRegistries), findsNothing);
      expect(find.text(words.clientNoPluginsInstalled), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await show(t, (api) => body(OwnerPlugins(api)));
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
      (api) => PluginItemPage(PluginShop(api), item),
      powers: store,
    );
    expect(find.text(item.name_), findsOneWidget);
    expect(find.text(words.marketInstall), findsNothing);
    await t.pumpWidget(const SizedBox());
    await show(
      t,
      (api) => body(AiToAdd(api, added: ({required connected}) {})),
      powers: store,
    );
    expect(find.text(words.marketAddAi), findsNothing);
  });

  testWidgets('AI program details name a registry only outside a store', (
    t,
  ) async {
    for (final (powers, shown) in [(store, findsNothing), (direct, findsOne)]) {
      await show(t, (api) => body(ContainerStatus(api)), powers: powers);
      await t.tap(find.text(words.adminProgramActivity));
      await t.pumpAndSettle();
      expect(find.textContaining('podman'), findsOne);
      expect(find.text(words.adminAgentRegistry), shown);
      expect(find.text(words.adminAgentRegistryChoose), shown);
      await t.pumpWidget(const SizedBox());
    }
  });

  group('A store build offers nothing to install on', () {
    for (final page in phonePages) {
      testWidgets(page.name, (tester) async {
        await _visit(tester, page, const Size(402, 3200), (tour) async {
          var opened = true;
          try {
            await page.open(tour);
          } on StateError catch (_) {
            opened = false;
          }
          expect(opened, !absentInStores.contains(page.name));
          await _offersNothing(tour, {...?aboutTheServerItself[page.name]});
        });
      });
    }
    for (final place in OwnerPlace.values) {
      testWidgets('${place.name} on a tablet', (tester) async {
        final page = PhonePage(place.name, (_) async {}, music: true);
        await _visit(tester, page, const Size(1180, 2400), (tour) async {
          await tour.visit(['admin', place.path]);
          await _offersNothing(tour);
        });
      });
    }
  });

  testWidgets('the same check finds the offers in any other build', (
    tester,
  ) async {
    final page = PhonePage('AI', (_) async {});
    await _visit(tester, page, const Size(402, 3200), store: false, (
      tour,
    ) async {
      await tour.visit(['admin', 'ai']);
      await _expand(tour);
      expect(_found(tour), contains(words.adminAgentRegistryChoose));
      await tour.visit(['admin', 'custom-plugins']);
      expect(
        _found(tour),
        containsAll([words.clientInstallPlugin, words.adminAddRegistry]),
      );
    });
  });
}

Future<void> _visit(
  WidgetTester tester,
  PhonePage page,
  Size screen,
  Future<void> Function(PhoneTour tour) body, {
  bool store = true,
}) => PhoneTour.run(
  tester,
  body,
  screen: screen,
  state: page.state,
  signedOut: page.signedOut,
  welcomed: page.welcomed,
  path: page.path,
  layout: page.layout,
  replies: {...everything, ...page.replies},
  music: page.sampleMusic,
  store: store,
);

Future<void> _expand(PhoneTour tour) async {
  final folded = find.byWidgetPredicate(
    (widget) => widget is Semantics && widget.properties.expanded == false,
  );
  for (var i = folded.evaluate().length - 1; i >= 0; i--) {
    final one = folded.hitTestable();
    if (i >= one.evaluate().length) continue;
    await tour.tester.tap(one.at(i), warnIfMissed: false);
    await tour.settle(3);
  }
}

Set<String> _found(PhoneTour tour) => {
  for (final label in tour.labels)
    if (offers.contains(label) ||
        offers.any((offer) => label.startsWith('$offer, ')) ||
        offering.hasMatch(label) && !harmless.contains(label))
      label,
};

Future<void> _offersNothing(
  PhoneTour tour, [
  Set<String> known = const {},
]) async {
  expect(_found(tour), known);
  await _expand(tour);
  expect(_found(tour), known);
}
